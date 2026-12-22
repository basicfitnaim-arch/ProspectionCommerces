//! Lieux, régions, aperçu, recherche et analyse des sites.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::Rien;
use super::entretien::A_ANALYSER;
use crate::app::App;
use crate::categories::{ChoixGroupe, choix};
use crate::deroule::{self, Depart, contexte};
use crate::osm::lieux::{self, Lieu};
use crate::osm::regions::{self as fichiers, Annonce, RegionLocale};
use crate::recherche::{self as chercheur, Criteres, ZoneCherchee};
use crate::taches::Genre;
use crate::texte::{cle_zone, pluriel};
use crate::{Erreur, Res, notion};

pub(super) async fn types(_: &Arc<App>, _: Rien) -> Res<Vec<ChoixGroupe>> {
    Ok(choix())
}

pub(super) async fn zones(app: &Arc<App>, _: Rien) -> Res<Vec<ZoneCherchee>> {
    app.base.lire(chercheur::zones)
}

#[derive(Deserialize)]
pub(super) struct UnLieu {
    texte: String,
    /// « Chercher à nouveau », sans les réponses déjà gardées.
    #[serde(default)]
    refaire: bool,
}

/// Lieux possibles, le plus probable d'abord. Seul le premier a son contour.
pub(super) async fn situer(app: &Arc<App>, a: UnLieu) -> Res<Vec<Lieu>> {
    if a.texte.trim().is_empty() {
        return Err(Erreur::saisie("Indiquez une ville, un quartier ou une adresse."));
    }
    let r = app.reglages.lire();
    chercheur::situer(contexte(app, &r), &a.texte, a.refaire).await
}

#[derive(Deserialize)]
pub(super) struct ChoixDuLieu {
    texte: String,
    /// Place du bon lieu dans la réponse de `situer`.
    rang: usize,
}

pub(super) async fn choisir_lieu(app: &Arc<App>, a: ChoixDuLieu) -> Res<Lieu> {
    let texte = crate::osm::DefinitionZone::depuis_nom(&a.texte).texte;
    lieux::retenir(&app.base, &app.reglages.lire().pays, &texte, a.rang)
}

#[derive(Deserialize)]
pub(super) struct Demande {
    criteres: Criteres,
    /// L'utilisateur accepte de télécharger les régions qui manquent. Sinon la tâche s'arrête avec le code `region`.
    #[serde(default)]
    telecharger: bool,
    /// Analyser aussi les sites déjà vus.
    #[serde(default)]
    reanalyser: bool,
}

/// Régions à télécharger avant de chercher, avec leur taille (OSM-10).
pub(super) async fn regions_necessaires(app: &Arc<App>, a: Demande) -> Res<Vec<Annonce>> {
    let r = app.reglages.lire();
    chercheur::regions_necessaires(contexte(app, &r), &a.criteres).await
}

pub(super) async fn apercu(app: &Arc<App>, a: Demande) -> Res<u64> {
    a.criteres.selection()?;
    let app_ = app.clone();
    app.taches.lancer(Genre::Preview, |t| async move {
        if a.telecharger {
            deroule::telecharger_regions(&app_, &t, &a.criteres).await?;
        }
        let r = app_.reglages.lire();
        let apercu = chercheur::apercu(contexte(&app_, &r), &t, &a.criteres, a.reanalyser).await?;
        if let serde_json::Value::Object(champs) = serde_json::to_value(apercu)? {
            for (cle, valeur) in champs {
                t.resultat(&cle, valeur);
            }
        }
        Ok(())
    })
}

pub(super) async fn chercher(app: &Arc<App>, a: Demande) -> Res<u64> {
    a.criteres.selection()?;
    if a.criteres.auto_notion && !notion::est_pret(&app.reglages.lire(), &app.secrets) {
        return Err(Erreur::saisie("Notion n'est pas connecté : ajoutez sa clé et votre base dans Réglages, Notion."));
    }
    let app_ = app.clone();
    app.taches.lancer(Genre::Search, |t| async move {
        if a.telecharger {
            deroule::telecharger_regions(&app_, &t, &a.criteres).await?;
        }
        let resultat = deroule::rechercher(&app_, &t, Depart::Demande(&a.criteres), a.reanalyser).await?;
        if resultat.auto_notion {
            deroule::envoyer_a_notion(&app_, &t, resultat.gardes).await?;
        }
        t.noter(format!("Recherche terminée : {}.", pluriel(resultat.found, "commerce")));
        Ok(())
    })
}

#[derive(Deserialize)]
pub(super) struct EnAttente {
    /// Vide : toutes les zones.
    #[serde(default)]
    zone: String,
}

/// Analyse les sites jamais regardés, ou changés depuis.
pub(super) async fn analyser_en_attente(app: &Arc<App>, a: EnAttente) -> Res<u64> {
    let ids: Vec<String> = app.base.lire(|c| {
        let mut requete = c.prepare(&format!(
            "SELECT b.osm_id FROM businesses b WHERE {A_ANALYSER}
             AND (?1='' OR EXISTS (SELECT 1 FROM business_zones l WHERE l.osm_id=b.osm_id AND l.zone=?1))
             ORDER BY b.priority DESC, b.osm_id"
        ))?;
        Ok(requete.query_map([cle_zone(&a.zone)], |l| l.get(0))?.collect::<Result<_, _>>()?)
    })?;
    if ids.is_empty() {
        return Err(Erreur::saisie("Aucun site n'attend d'être analysé."));
    }
    let app_ = app.clone();
    app.taches.lancer(Genre::Pending, |t| async move {
        let r = app_.reglages.lire();
        deroule::analyser(&app_, &r, &t, &ids, false).await?;
        t.noter("Analyse terminée.");
        Ok(())
    })
}

pub(super) async fn regions(app: &Arc<App>, _: Rien) -> Res<Vec<RegionLocale>> {
    app.base.lire(fichiers::liste)
}

#[derive(Deserialize)]
pub(super) struct UneRegion {
    region: String,
}

/// Télécharge une région, ou rafraîchit celle qui est là.
pub(super) async fn telecharger_region(app: &Arc<App>, a: UneRegion) -> Res<u64> {
    let app_ = app.clone();
    app.taches.lancer(Genre::Region, |t| async move {
        let r = app_.reglages.lire();
        let n = fichiers::telecharger(&app_.base, &app_.chemins, &app_.reseau, &r, &t, &a.region).await?;
        t.resultat("commerces", n);
        t.noter(format!("Région prête : {}.", pluriel(n, "commerce")));
        Ok(())
    })
}

pub(super) async fn supprimer_region(app: &Arc<App>, a: UneRegion) -> Res<Vec<RegionLocale>> {
    app.taches.exiger_libre()?;
    fichiers::supprimer(&app.base, &app.chemins, &a.region)?;
    app.base.lire(fichiers::liste)
}

/// Met à jour les zones suivies tout de suite, sans attendre le créneau.
pub(super) async fn lancer_hebdo(app: &Arc<App>, _: Rien) -> Res<u64> {
    if app.reglages.lire().hebdo.zones.is_empty() {
        return Err(Erreur::saisie("Choisissez d'abord au moins une zone à suivre."));
    }
    deroule::lancer_hebdomadaire(app)
}

/// Une recherche coupée par la fermeture de l'app, à proposer de nouveau.
#[derive(Serialize)]
pub(super) struct Interrompue {
    nom: String,
    criteres: Criteres,
}

pub(super) async fn interrompues(app: &Arc<App>, _: Rien) -> Res<Vec<Interrompue>> {
    let nommer = |criteres: Criteres| Interrompue { nom: criteres.definition().nom(), criteres };
    Ok(app.prendre_interrompues().into_iter().map(nommer).collect())
}
