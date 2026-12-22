//! « Tester » un service extérieur, sans rien y écrire et sans rien payer (PL-5, OSM-2).

use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;

use crate::app::App;
use crate::emails::claude::Claude;
use crate::emails::smtp::{Compte, aide};
use crate::reseau::{cause, user_agent};
use crate::secrets::Cle;
use crate::{Erreur, Res, notion};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Service {
    Notion,
    Anthropic,
    Smtp,
    Overpass,
    Nominatim,
    Tuiles,
    Geofabrik,
}

#[derive(Deserialize)]
pub(super) struct UnService {
    service: Service,
}

/// Rend une phrase à afficher.
pub(super) async fn tester_service(app: &Arc<App>, a: UnService) -> Res<String> {
    let r = app.reglages.lire();
    let cle =
        |c: Cle| app.secrets.lire(c).ok_or_else(|| Erreur::Saisie(format!("{} : rien n'est enregistré.", c.nom())));
    match a.service {
        Service::Notion => Ok(notion::verifier(&notion::client(app)?, &r).await?.message),
        Service::Anthropic => {
            let claude = Claude::nouveau(&app.reseau, &app.adresses.anthropic, cle(Cle::Anthropic)?, &r.claude_modele);
            claude.verifier().await.map_err(|e| Erreur::Service(e.message))?;
            Ok(format!("Clé acceptée. Le modèle {} est disponible.", r.claude_modele))
        }
        Service::Smtp => {
            if r.emails.hote.trim().is_empty() {
                return Err(Erreur::saisie("Indiquez d'abord le serveur SMTP."));
            }
            app.courrier.connecter(&Compte::nouveau(&r, cle(Cle::Smtp)?)).await?.fermer().await;
            Ok("Connexion réussie. Aucun email n'a été envoyé.".into())
        }
        Service::Overpass => {
            let adresse = cle(Cle::Overpass)?;
            joindre(app, &format!("{}?data=[out:json];out;", adresse.reveler().trim()), &r.contact_osm).await
        }
        Service::Nominatim => {
            let base = r.services.nominatim().trim_end_matches('/').trim_end_matches("/search").to_string();
            joindre(app, &format!("{base}/status"), &r.contact_osm).await
        }
        Service::Tuiles => {
            let adresse = r.services.tuiles().replace("{z}", "0").replace("{x}", "0").replace("{y}", "0");
            joindre(app, &adresse, "").await
        }
        Service::Geofabrik => {
            joindre(app, &format!("{}/index-v1.json", r.services.geofabrik().trim_end_matches('/')), "").await
        }
    }
}

async fn joindre(app: &App, adresse: &str, contact: &str) -> Res<String> {
    let requete = app.reseau.services.get(adresse).timeout(Duration::from_secs(20));
    let requete = if contact.is_empty() {
        requete
    } else {
        requete.header(reqwest::header::USER_AGENT, user_agent(Some(contact)))
    };
    let reponse =
        requete.send().await.map_err(|e| Erreur::Service(format!("Le serveur ne répond pas ({}).", cause(&e))))?;
    let code = reponse.status();
    if code.is_success() {
        Ok("Le serveur répond.".into())
    } else {
        Err(Erreur::Service(format!("Le serveur a répondu par une erreur (code {}).", code.as_u16())))
    }
}

#[derive(Deserialize)]
pub(super) struct UnHote {
    hote: String,
}

/// Ce qu'il faut savoir avant d'essayer avec ce serveur (MAIL-4). Accepte une adresse email ou un serveur.
pub(super) async fn aide_smtp(_: &Arc<App>, a: UnHote) -> Res<Option<&'static str>> {
    Ok(aide(&a.hote))
}
