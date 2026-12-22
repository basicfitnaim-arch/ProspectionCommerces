//! Site d'un seul commerce : analyse, correction, vérification, vitesse.

use std::sync::Arc;

use serde::Deserialize;

use super::UnCommerce;
use super::resultats::{Detail, detail};
use crate::app::App;
use crate::base::commerces;
use crate::secrets::Cle;
use crate::{Erreur, Res, analyse, pagespeed, trouver_site};

/// Analyse tout de suite, même une enseigne ou un site vu hier (D49).
pub(super) async fn analyser(app: &Arc<App>, a: UnCommerce) -> Res<Detail> {
    if !analyse::un_seul(&app.base, &app.reseau, &app.reglages.lire(), &a.osm_id).await? {
        return Err(Erreur::service("La connexion internet de ce poste ne répond pas. Rien n'a été changé."));
    }
    detail(app, &a.osm_id)
}

/// Analyse un site qui vient d'être enregistré. Si elle échoue, le site reste : la fiche le montre et le dit.
async fn analyser_le_nouveau(app: &App, osm_id: &str) -> Res<Detail> {
    let avis = match analyse::un_seul(&app.base, &app.reseau, &app.reglages.lire(), osm_id).await {
        Ok(true) => String::new(),
        Ok(false) => "Site enregistré. La connexion ne répond pas : il reste à analyser.".into(),
        Err(e) => format!("Site enregistré, mais pas analysé. {e}"),
    };
    Ok(detail(app, osm_id)?.avec_avis(&avis))
}

#[derive(Deserialize)]
pub(super) struct NouveauSite {
    osm_id: String,
    adresse: String,
}

pub(super) async fn changer_site(app: &Arc<App>, a: NouveauSite) -> Res<Detail> {
    app.base.ecrire(|tx| trouver_site::ajouter(tx, &a.osm_id, &a.adresse))?;
    analyser_le_nouveau(app, &a.osm_id).await
}

pub(super) async fn verifier_sans_site(app: &Arc<App>, a: UnCommerce) -> Res<Detail> {
    app.base.ecrire(|tx| trouver_site::verifier_sans_site(tx, &a.osm_id))?;
    detail(app, &a.osm_id)
}

#[derive(Deserialize)]
pub(super) struct Reponse {
    osm_id: String,
    /// « C'est le bon ».
    oui: bool,
}

/// Répond à « Site possible », ou retire un site que l'app a trouvé seule.
pub(super) async fn repondre_site_possible(app: &Arc<App>, a: Reponse) -> Res<Detail> {
    if a.oui {
        app.base.ecrire(|tx| trouver_site::confirmer(tx, &a.osm_id))?;
        return analyser_le_nouveau(app, &a.osm_id).await;
    }
    app.base.ecrire(|tx| trouver_site::ecarter(tx, &a.osm_id))?;
    detail(app, &a.osm_id)
}

/// Mesure de Google, à la demande (P12).
pub(super) async fn mesurer_vitesse(app: &Arc<App>, a: UnCommerce) -> Res<Detail> {
    let cle = app.secrets.lire(Cle::PageSpeed);
    let cle =
        cle.ok_or_else(|| Erreur::saisie("Ajoutez une clé Google PageSpeed dans Réglages, Recherche et analyse."))?;
    let site = app.base.lire(|c| commerces::exiger(c, &a.osm_id))?.website;
    if site.is_empty() {
        return Err(Erreur::saisie("Ce commerce n'a pas de site à mesurer."));
    }
    let mesure = pagespeed::mesurer_sur(&app.reseau, &app.adresses.pagespeed, &cle, &site).await?;
    app.base.ecrire(|tx| pagespeed::enregistrer(tx, &a.osm_id, &site, &mesure))?;
    detail(app, &a.osm_id)
}
