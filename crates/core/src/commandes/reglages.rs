//! Réglages et clés.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Rien;
use crate::app::App;
use crate::reglages::{GEOFABRIK, NOMINATIM, Reglages, TUILES};
use crate::secrets::{Cle, Etat};
use crate::{Erreur, Res, hebdo, temps};

/// Mot à taper pour envoyer aux vrais commerces (MAIL-6).
const CONFIRMATION: &str = "ENVOYER";

#[derive(Serialize)]
pub(super) struct Vue {
    reglages: Reglages,
    /// État de chaque clé, jamais sa valeur (SEC-4).
    cles: BTreeMap<Cle, Etat>,
    par_defaut: ParDefaut,
    /// Ce qui manque pour un envoi réel.
    identite_incomplete: Option<&'static str>,
}

#[derive(Serialize)]
struct ParDefaut {
    nominatim: String,
    tuiles: String,
    geofabrik: String,
}

fn vue(app: &App) -> Vue {
    let reglages = app.reglages.lire();
    let p = &reglages.services.publiees;
    let ou = |publiee: &str, usine: &str| if publiee.is_empty() { usine.to_string() } else { publiee.to_string() };
    Vue {
        par_defaut: ParDefaut {
            nominatim: ou(&p.nominatim, NOMINATIM),
            tuiles: ou(&p.tuiles, TUILES),
            geofabrik: ou(&p.geofabrik, GEOFABRIK),
        },
        cles: Cle::TOUTES.into_iter().map(|c| (c, app.secrets.etat(c))).collect(),
        identite_incomplete: reglages.identite_incomplete(),
        reglages,
    }
}

pub(super) async fn reglages(app: &Arc<App>, _: Rien) -> Res<Vue> {
    Ok(vue(app))
}

#[derive(Deserialize)]
pub(super) struct Modification {
    /// Seulement les champs à changer, avec la même forme que les réglages.
    changements: Value,
    #[serde(default)]
    confirmation: String,
}

/// Reporte les champs présents. Un champ qui n'existe pas est refusé.
fn fusionner(cible: &mut Value, changement: Value, chemin: &str) -> Res<()> {
    match (cible, changement) {
        // Les colonnes de Notion sont un tableau de correspondances libre : il se remplace en entier.
        (Value::Object(cible), Value::Object(changement)) if chemin != "notion.colonnes" => {
            for (cle, valeur) in changement {
                let complet = if chemin.is_empty() { cle.clone() } else { format!("{chemin}.{cle}") };
                if matches!(complet.as_str(), "services.publiees" | "hebdo.dernier_passage") {
                    return Err(Erreur::Saisie(format!("Ce réglage ne se change pas : {complet}.")));
                }
                let place =
                    cible.get_mut(&cle).ok_or_else(|| Erreur::Saisie(format!("Réglage inconnu : {complet}.")))?;
                fusionner(place, valeur, &complet)?;
            }
        }
        (cible, changement) => *cible = changement,
    }
    Ok(())
}

pub(super) async fn enregistrer_reglages(app: &Arc<App>, a: Modification) -> Res<Vue> {
    app.reglages.modifier(|r| {
        let avant = r.clone();
        let mut valeur = serde_json::to_value(&*r)?;
        fusionner(&mut valeur, a.changements, "")?;
        *r = serde_json::from_value(valeur).map_err(|e| Erreur::Saisie(format!("Réglage refusé : {e}.")))?;
        if avant.emails.mode_test && !r.emails.mode_test && a.confirmation != CONFIRMATION {
            return Err(Erreur::Saisie(format!("Tapez {CONFIRMATION} pour envoyer aux vrais commerces.")));
        }
        if !avant.hebdo.actif && r.hebdo.actif {
            let creneau = |h: &crate::reglages::Hebdo| (h.jour, h.heure, h.minute);
            // Jamais réglé : au hasard (OSM-6). Un créneau déjà choisi est gardé.
            if creneau(&r.hebdo) == (0, 0, 0) {
                hebdo::tirer_au_hasard(&mut r.hebdo);
            }
            r.hebdo.dernier_passage = temps::maintenant();
        }
        Ok(())
    })?;
    Ok(vue(app))
}

#[derive(Deserialize)]
pub(super) struct NouvelleCle {
    cle: Cle,
    valeur: String,
}

pub(super) async fn enregistrer_cle(app: &Arc<App>, a: NouvelleCle) -> Res<Vue> {
    let etat = app.secrets.ecrire(a.cle, &a.valeur)?;
    app.journal.proteger(app.secrets.valeurs());
    if etat == Etat::EnMemoire {
        app.avertir(
            "Le trousseau du système n'est pas disponible : la clé sera oubliée à la fermeture de l'app.".into(),
        );
    }
    Ok(vue(app))
}

#[derive(Deserialize)]
pub(super) struct UneCle {
    cle: Cle,
}

pub(super) async fn effacer_cle(app: &Arc<App>, a: UneCle) -> Res<Vue> {
    app.secrets.effacer(a.cle)?;
    Ok(vue(app))
}

#[cfg(test)]
mod tests {
    use crate::app::{Adresses, App};
    use crate::commandes::executer;
    use serde_json::{Value, json};

    async fn changer(app: &std::sync::Arc<App>, changements: Value) -> crate::Res<Value> {
        executer(app, "enregistrer_reglages", json!({"changements": changements})).await
    }

    #[tokio::test]
    async fn b73_b101_tout_ou_rien_et_vider_efface() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        changer(&app, json!({"nom": "Camille", "ville": "Lyon", "emails": {"port": 465}})).await.unwrap();
        assert!(changer(&app, json!({"nom": "Autre", "emails": {"port": 0}})).await.is_err());
        assert!(changer(&app, json!({"nom": "Autre", "emails": {"porte": 1}})).await.is_err());
        assert!(changer(&app, json!({"services": {"publiees": {"nominatim": "https://x.test"}}})).await.is_err());
        let vue = changer(&app, json!({"ville": ""})).await.unwrap();
        assert_eq!(vue["reglages"]["nom"], "Camille");
        assert_eq!((&vue["reglages"]["ville"], &vue["reglages"]["emails"]["port"]), (&json!(""), &json!(465)));
    }

    #[tokio::test]
    async fn mail6_le_mode_test_demande_une_confirmation() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        assert!(changer(&app, json!({"emails": {"mode_test": false}})).await.is_err());
        assert!(app.reglages.lire().emails.mode_test);
        let p = json!({"changements": {"emails": {"mode_test": false}}, "confirmation": "ENVOYER"});
        executer(&app, "enregistrer_reglages", p).await.unwrap();
        assert!(!app.reglages.lire().emails.mode_test);
    }

    #[tokio::test]
    async fn osm6_l_activation_attend_le_premier_creneau() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        changer(&app, json!({"hebdo": {"actif": true, "zones": ["Lyon"]}})).await.unwrap();
        let h = app.reglages.lire().hebdo;
        assert!((8..20).contains(&h.heure));
        assert!(!crate::hebdo::est_due(&h, chrono::Local::now()));
    }

    #[tokio::test]
    async fn sec4_une_cle_n_est_jamais_rendue() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        let cle = "ntn_FAUX00000000000000000000000000001";
        let vue = executer(&app, "enregistrer_cle", json!({"cle": "notion", "valeur": cle})).await.unwrap();
        assert!(!vue.to_string().contains("FAUX"));
        app.journal.erreur(&format!("échec avec {cle}"));
        for nom in ["reglages", "etat", "diagnostic"] {
            assert!(!executer(&app, nom, Value::Null).await.unwrap().to_string().contains("FAUX"), "{nom}");
        }
        assert_eq!(vue["cles"]["notion"], "enregistre");
        let vue = executer(&app, "effacer_cle", json!({"cle": "notion"})).await.unwrap();
        assert_eq!(vue["cles"]["notion"], "absent");
    }
}
