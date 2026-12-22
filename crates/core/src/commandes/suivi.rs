//! Suivi commercial, tableau de bord et liste d'exclusion.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::Rien;
use super::resultats::{Detail, detail};
use crate::app::App;
use crate::reglages::adresse_plausible;
use crate::suivi::{self, Changements, Exclusion, NouveauResultat, Resultat};
use crate::tableau::{self as calcul, Tableau};
use crate::{Erreur, Res, potentiel};

#[derive(Deserialize)]
pub(super) struct Modification {
    osm_id: String,
    changements: Changements,
}

pub(super) async fn modifier_suivi(app: &Arc<App>, a: Modification) -> Res<Detail> {
    app.base.ecrire(|tx| {
        suivi::modifier(tx, &a.osm_id, &a.changements)?;
        potentiel::recalculer(tx, Some(&a.osm_id))
    })?;
    detail(app, &a.osm_id)
}

#[derive(Serialize)]
pub(super) struct Note {
    /// Numéro du résultat, pour l'annuler.
    id: i64,
    commerce: Detail,
}

pub(super) async fn noter_resultat(app: &Arc<App>, a: NouveauResultat) -> Res<Note> {
    if matches!(a.resultat, Resultat::EmailEnvoye | Resultat::RelanceEnvoyee) {
        return Err(Erreur::saisie("Un email envoyé se note tout seul."));
    }
    let id = app.base.ecrire(|tx| {
        let id = suivi::noter(tx, &a)?;
        potentiel::recalculer(tx, Some(&a.osm_id))?;
        Ok(id)
    })?;
    Ok(Note { id, commerce: detail(app, &a.osm_id)? })
}

#[derive(Deserialize)]
pub(super) struct UnNumero {
    id: i64,
}

pub(super) async fn annuler_resultat(app: &Arc<App>, a: UnNumero) -> Res<Detail> {
    let osm_id = app.base.ecrire(|tx| {
        let osm_id = suivi::annuler(tx, a.id)?;
        potentiel::recalculer(tx, Some(&osm_id))?;
        Ok(osm_id)
    })?;
    detail(app, &osm_id)
}

#[derive(Deserialize)]
pub(super) struct Periode {
    #[serde(default = "trente")]
    jours: u32,
}

fn trente() -> u32 {
    30
}

pub(super) async fn tableau(app: &Arc<App>, a: Periode) -> Res<Tableau> {
    app.base.lire(|c| calcul::calculer(c, a.jours.min(3650)))
}

pub(super) async fn exclusions(app: &Arc<App>, _: Rien) -> Res<Vec<Exclusion>> {
    app.base.lire(suivi::exclusions)
}

#[derive(Deserialize)]
pub(super) struct UneAdresse {
    email: String,
}

/// Accepte plusieurs adresses collées, séparées par des espaces, des virgules ou des retours à la ligne (ID-4).
pub(super) async fn exclure(app: &Arc<App>, a: UneAdresse) -> Res<Vec<Exclusion>> {
    let separateur = |c: char| c.is_whitespace() || matches!(c, ',' | ';' | '<' | '>');
    let adresses: Vec<&str> = a.email.split(separateur).filter(|t| t.contains('@')).collect();
    if adresses.is_empty() {
        return Err(Erreur::saisie("Collez au moins une adresse email."));
    }
    if let Some(fausse) = adresses.iter().find(|t| !adresse_plausible(t)) {
        return Err(Erreur::Saisie(format!("« {fausse} » n'est pas une adresse email.")));
    }
    app.base.ecrire(|tx| {
        for adresse in &adresses {
            suivi::exclure(tx, adresse, "Demande reçue")?;
        }
        suivi::exclusions(tx)
    })
}

pub(super) async fn retirer_exclusion(app: &Arc<App>, a: UneAdresse) -> Res<Vec<Exclusion>> {
    app.base.ecrire(|tx| {
        suivi::retirer_exclusion(tx, &a.email)?;
        suivi::exclusions(tx)
    })
}

#[cfg(test)]
mod tests {
    use crate::app::{Adresses, App};
    use crate::base::commerces::tests::{ajouter, donnees};
    use crate::commandes::executer;
    use serde_json::json;

    #[tokio::test]
    async fn un_resultat_se_note_puis_s_annule() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        ajouter(&app.base, &donnees("node/1", "Le Fournil"), "Lyon");
        let demande = json!({"osm_id": "node/1", "canal": "appel", "resultat": "ne_plus_contacter"});
        let note = executer(&app, "noter_resultat", demande).await.unwrap();
        assert_eq!(
            (&note["commerce"]["status"], &note["commerce"]["potential"]),
            (&json!("ne_pas_contacter"), &json!("Aucun"))
        );
        let fiche = executer(&app, "annuler_resultat", json!({"id": note["id"]})).await.unwrap();
        assert_eq!((&fiche["status"], &fiche["historique"][0]["annulee"]), (&json!("a_contacter"), &json!(true)));
        let faux = json!({"osm_id": "node/1", "canal": "email", "resultat": "email_envoye"});
        assert!(executer(&app, "noter_resultat", faux).await.is_err());
    }

    #[tokio::test]
    async fn id4_coller_plusieurs_adresses() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        let collees = json!({"email": "Paul <Paul@Exemple.test>, marie@exemple.test\nstop"});
        assert_eq!(executer(&app, "exclure", collees).await.unwrap().as_array().unwrap().len(), 2);
        assert!(executer(&app, "exclure", json!({"email": "rien"})).await.is_err());
        let reste = executer(&app, "retirer_exclusion", json!({"email": "PAUL@exemple.test"})).await.unwrap();
        assert_eq!(reste[0]["email"], "marie@exemple.test");
    }
}
