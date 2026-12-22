//! Seule porte d'entrée de l'interface. Une commande reçoit des paramètres typés et rend du JSON.
//!
//! La fenêtre Tauri appelle [`executer`] ; un serveur web pourra faire de même.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::app::App;
use crate::{Erreur, Res, deroule, hebdo};

mod emails;
mod entretien;
mod notion;
mod recherche;
mod reglages;
mod resultats;
mod services;
mod sites;
mod suivi;

/// Paramètres d'une commande qui n'en prend pas.
#[derive(Deserialize)]
struct Rien {}

/// Paramètre des commandes qui portent sur un seul commerce.
#[derive(Deserialize)]
struct UnCommerce {
    osm_id: String,
}

/// Un paramètre de mauvais type est refusé avec une phrase, jamais une panne (B71).
fn lire<T: DeserializeOwned>(parametres: Value) -> Res<T> {
    let parametres = if parametres.is_null() { Value::Object(serde_json::Map::new()) } else { parametres };
    if !parametres.is_object() {
        return Err(Erreur::saisie("Demande illisible."));
    }
    serde_json::from_value(parametres).map_err(|e| Erreur::Saisie(format!("Demande illisible : {e}.")))
}

fn rendre(valeur: impl Serialize) -> Res<Value> {
    Ok(serde_json::to_value(valeur)?)
}

macro_rules! table {
    ($($module:ident : $($nom:ident),+ ;)+) => {
        /// Noms de toutes les commandes.
        pub const NOMS: &[&str] = &[$($(stringify!($nom)),+),+];

        /// Exécute une commande.
        pub async fn executer(app: &Arc<App>, nom: &str, parametres: Value) -> Res<Value> {
            match nom {
                $($(stringify!($nom) => rendre($module::$nom(app, lire(parametres)?).await?),)+)+
                _ => Err(Erreur::Introuvable(format!("Commande inconnue : {nom}."))),
            }
        }
    };
}

table! {
    entretien: etat, tache, annuler_tache, avertissements, diagnostic, qui_recoit_quoi, tout_effacer, hebdo,
        actualiser_services;
    recherche: types, zones, situer, choisir_lieu, regions_necessaires, apercu, chercher, analyser_en_attente, regions,
        telecharger_region, supprimer_region, lancer_hebdo, interrompues;
    sites: analyser, changer_site, verifier_sans_site, repondre_site_possible, mesurer_vitesse;
    services: tester_service, aide_smtp;
    notion: notion_resume, notion_etat, notion_colonnes, notion_refuser_colonnes, synchroniser;
    resultats: commerces, points, facettes, commerce, export_csv, tournee, constat, filtres_enregistres,
        enregistrer_filtres, supprimer_filtres;
    suivi: modifier_suivi, noter_resultat, annuler_resultat, tableau, exclusions, exclure, retirer_exclusion;
    emails: emails_choix, emails_estimer, emails_preparer, emails_brouillons, emails_modifier, emails_regenerer,
        emails_retirer, emails_verifier, emails_envoyer, emails_historique, emails_trancher, emails_essai, pied_email;
    reglages: reglages, enregistrer_reglages, enregistrer_cle, effacer_cle;
}

/// Lance la mise à jour hebdomadaire quand son heure est venue, tant que l'app est ouverte (P11).
/// Après un échec, elle attend une heure avant de réessayer.
pub async fn surveiller(app: &Arc<App>) {
    let mut essai: Option<Instant> = None;
    loop {
        let repos = essai.is_some_and(|e| e.elapsed() < Duration::from_secs(3600));
        if !repos && hebdo::est_due(&app.reglages.lire().hebdo, chrono::Local::now()) {
            // Une autre tâche tourne : au prochain tour.
            if deroule::lancer_hebdomadaire(app).is_ok() {
                app.journal.info("Mise à jour hebdomadaire");
                essai = Some(Instant::now());
            }
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Adresses;
    use serde_json::json;

    #[tokio::test]
    async fn b71_d61_aucun_parametre_ne_fait_planter() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        let bizarres = [
            Value::Null,
            json!([]),
            json!("texte"),
            json!(12),
            json!({"osm_id": 12}),
            json!({"osm_id": "node/404"}),
            json!({"filtres": "Lyon"}),
            json!({"filtres": {"smin": 1e300, "zones": 3}}),
            json!({"changements": {"emails": {"port": 99999}}}),
            json!({"changements": {"inconnu": 1}}),
        ];
        for nom in NOMS.iter().filter(|n| **n != "tout_effacer") {
            for p in &bizarres {
                if let Err(Erreur::Interne(message)) = executer(&app, nom, p.clone()).await {
                    panic!("{nom} {p} : {message}");
                }
            }
        }
        assert!(matches!(executer(&app, "rien", Value::Null).await, Err(Erreur::Introuvable(_))));
    }
}
