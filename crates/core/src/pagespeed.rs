//! Vitesse mesurée par Google (P12). Facultatif : avec la clé de l'utilisateur, un site à la fois, à sa demande.

use std::time::Duration;

use chrono::NaiveDate;
use rusqlite::{Transaction, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::reseau::{Reseau, cause};
use crate::secrets::Secret;
use crate::{Erreur, Res, temps};

pub const ADRESSE: &str = "https://www.googleapis.com/pagespeedonline/v5/runPagespeed";
/// Google charge vraiment la page : une mesure prend souvent 20 à 40 secondes.
const DELAI: Duration = Duration::from_secs(100);

/// Une mesure sur mobile, telle qu'elle est gardée en base.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mesure {
    pub url: String,
    pub mesuree_le: String,
    /// Note de Google, de 0 à 100.
    pub note: u8,
    /// Temps d'affichage du contenu principal, en secondes.
    pub affichage_s: f64,
}

impl Mesure {
    /// La phrase cite sa source et sa date : la mesure change d'un jour à l'autre.
    pub fn phrase(&self) -> String {
        let secondes = format!("{:.1}", self.affichage_s).replace('.', ",");
        let jour: Option<NaiveDate> = temps::jour_local(&self.mesuree_le);
        let le = jour.map(|j| format!(", le {}", j.format("%d/%m/%Y"))).unwrap_or_default();
        format!("Google mesure {secondes} s avant l'affichage du contenu principal sur mobile{le}.")
    }
}

/// Mesure un site sur mobile. Peut durer plus d'une minute.
pub async fn mesurer(reseau: &Reseau, cle: &Secret, url: &str) -> Res<Mesure> {
    mesurer_sur(reseau, ADRESSE, cle, url).await
}

/// Comme [`mesurer`], sur le service donné.
pub async fn mesurer_sur(reseau: &Reseau, service: &str, cle: &Secret, url: &str) -> Res<Mesure> {
    let parametres = [("url", url), ("strategy", "mobile"), ("category", "performance"), ("locale", "fr")];
    let adresse = Url::parse_with_params(service, parametres)
        .map_err(|e| Erreur::interne(format!("Adresse du service de mesure invalide : {e}")))?;
    let requete = reseau
        .services
        .get(adresse)
        // La clé voyage dans un en-tête : une adresse se retrouve dans des journaux.
        .header("X-Goog-Api-Key", cle.reveler())
        .timeout(DELAI);
    let echec = |e: reqwest::Error| {
        Erreur::service(format!("Google n'a pas répondu ({}). Réessayez dans un moment.", cause(&e.without_url())))
    };
    let reponse = requete.send().await.map_err(echec)?;
    let statut = reponse.status().as_u16();
    // Une réponse qui n'est pas du JSON vient d'un pare-feu de Google : le code suffit à l'expliquer.
    let corps: Value = serde_json::from_slice(&reponse.bytes().await.map_err(echec)?).unwrap_or_default();
    if statut != 200 {
        return Err(refus(statut, &corps));
    }
    let lighthouse = &corps["lighthouseResult"];
    let note = lighthouse["categories"]["performance"]["score"].as_f64();
    let affichage = lighthouse["audits"]["largest-contentful-paint"]["numericValue"].as_f64();
    match (note, affichage) {
        (Some(note), Some(millisecondes)) => Ok(Mesure {
            url: url.into(),
            mesuree_le: temps::maintenant(),
            note: (note * 100.0).round().clamp(0.0, 100.0) as u8,
            affichage_s: millisecondes / 1000.0,
        }),
        _ => Err(Erreur::service("Google n'a pas réussi à mesurer cette page. Réessayez dans un moment.")),
    }
}

fn refus(statut: u16, corps: &Value) -> Erreur {
    let erreur = &corps["error"];
    let raison = |r: &str| erreur["details"].as_array().is_some_and(|d| d.iter().any(|x| x["reason"] == r));
    let message = erreur["message"].as_str().unwrap_or_default().to_lowercase();
    Erreur::service(if raison("API_KEY_INVALID") || message.contains("api key not valid") || statut == 401 {
        "Google refuse la clé PageSpeed. Vérifiez-la dans les Réglages."
    } else if statut == 429 || raison("RATE_LIMIT_EXCEEDED") || message.contains("quota") {
        "Le quota de mesures de votre clé Google est atteint. Réessayez plus tard."
    } else if statut == 403 {
        "Votre clé Google n'a pas accès à PageSpeed Insights. Activez cette API dans votre projet Google Cloud."
    } else if statut == 400 || message.contains("lighthouse") {
        "Google n'a pas réussi à ouvrir ce site, il ne peut donc pas le mesurer."
    } else {
        "Le service de mesure de Google est en panne. Réessayez dans un moment."
    })
}

/// Garde la mesure. Rend faux si le site du commerce a changé entre-temps.
pub fn enregistrer(tx: &Transaction<'_>, osm_id: &str, site: &str, mesure: &Mesure) -> Res<bool> {
    let lignes = tx
        .prepare_cached("UPDATE businesses SET pagespeed=?3 WHERE osm_id=?1 AND website=?2")?
        .execute(params![osm_id, site, serde_json::to_string(mesure)?])?;
    Ok(lignes > 0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::base::Base;
    use crate::base::commerces::DonneesOsm;
    use crate::base::commerces::tests::{ajouter, donnees, relire};
    use crate::essais::{Reponse, Serveur};

    async fn mesurer_avec(statut: u16, corps: Value) -> (Res<Mesure>, Serveur) {
        let serveur = Serveur::nouveau(move |_| Reponse::json(statut, &corps)).await;
        let cle = Secret::nouveau("cle-de-test");
        let r = mesurer_sur(&Reseau::d_essai(&[]), &serveur.url(), &cle, "https://a.test/?x=1&y=2").await;
        (r, serveur)
    }

    fn resultat() -> Value {
        json!({"lighthouseResult": {
            "categories": {"performance": {"score": 0.42}},
            "audits": {"largest-contentful-paint": {"numericValue": 6432.1}},
        }})
    }

    #[tokio::test]
    async fn p12_une_mesure_cite_sa_source_et_sa_date() {
        let (mesure, serveur) = mesurer_avec(200, resultat()).await;
        let mesure = Mesure { mesuree_le: "2026-12-21T10:00:00+00:00".into(), ..mesure.unwrap() };
        assert_eq!((mesure.note, mesure.affichage_s), (42, 6.4321));
        assert_eq!(
            mesure.phrase(),
            "Google mesure 6,4 s avant l'affichage du contenu principal sur mobile, le 21/12/2026."
        );
        let q = &serveur.recues()[0];
        assert_eq!(q.entetes["x-goog-api-key"], "cle-de-test");
        assert!(q.chemin.contains("url=https%3A%2F%2Fa.test%2F%3Fx%3D1%26y%3D2&strategy=mobile"), "{}", q.chemin);
        assert!(!q.chemin.contains("cle-de-test"));
    }

    #[tokio::test]
    async fn p12_chaque_refus_a_son_message() {
        let invalide = json!({"error": {"code": 400, "message": "API key not valid. Please pass a valid API key.",
            "status": "INVALID_ARGUMENT", "details": [{"reason": "API_KEY_INVALID"}]}});
        let quota = json!({"error": {"code": 429, "message": "Quota exceeded for quota metric 'Queries'"}});
        let ferme = json!({"error": {"code": 403, "message": "PageSpeed Insights API has not been used in project 1"}});
        let page = json!({"error": {"code": 500, "message": "Lighthouse returned error: FAILED_DOCUMENT_REQUEST."}});
        for (statut, corps, attendu) in [
            (400, invalide, "refuse la clé"),
            (429, quota, "quota"),
            (429, Value::Null, "quota"),
            (403, ferme, "n'a pas accès"),
            (500, page, "n'a pas réussi à ouvrir"),
            (503, Value::Null, "en panne"),
            (200, json!({}), "n'a pas réussi à mesurer"),
        ] {
            let (r, _serveur) = mesurer_avec(statut, corps).await;
            let message = r.unwrap_err().to_string();
            assert!(message.contains(attendu), "{statut} : {message}");
            assert!(!message.contains("cle-de-test"));
        }
    }

    #[tokio::test]
    async fn p12_une_mesure_ne_suit_pas_un_site_change() {
        let (_d, base) = Base::d_essai();
        ajouter(&base, &DonneesOsm { website: "https://a.test".into(), ..donnees("node/1", "A") }, "Lyon");
        let mesure = mesurer_avec(200, resultat()).await.0.unwrap();
        assert!(!base.ecrire(|tx| enregistrer(tx, "node/1", "https://b.test", &mesure)).unwrap());
        assert!(base.ecrire(|tx| enregistrer(tx, "node/1", "https://a.test", &mesure)).unwrap());
        let gardee: Mesure = serde_json::from_value(relire(&base, "node/1").pagespeed.unwrap()).unwrap();
        assert_eq!(gardee, mesure);
    }
}
