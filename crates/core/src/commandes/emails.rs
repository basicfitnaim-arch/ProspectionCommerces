//! Emails : choix, rédaction, relecture, envoi (P8).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::Rien;
use crate::analyse::EtatSite;
use crate::app::App;
use crate::base::commerces;
use crate::emails::brouillons::{self, Brouillon, Origine, Texte};
use crate::emails::envoi::{self, Controle, Postier};
use crate::emails::preparation::{self, Estimation, Redaction};
use crate::emails::{choix, message};
use crate::potentiel::Potentiel;
use crate::taches::Genre;
use crate::{Res, notion};

fn redaction(app: &App) -> Redaction {
    Redaction {
        base: app.base.clone(),
        reglages: app.reglages.lire(),
        secrets: app.secrets.clone(),
        reseau: app.reseau.clone(),
        adresse_claude: app.adresses.anthropic.clone(),
    }
}

async fn postier(app: &App) -> Postier {
    Postier {
        base: app.base.clone(),
        magasin: app.reglages.clone(),
        secrets: app.secrets.clone(),
        courrier: app.courrier.clone(),
        fiches: notion::fiches(app).await,
    }
}

/// Un commerce proposé dans « Choisir ».
#[derive(Serialize)]
struct Propose {
    osm_id: String,
    name: String,
    site_state: Option<EtatSite>,
    potential: Potentiel,
    email: String,
}

#[derive(Serialize)]
pub(super) struct Choix {
    retenus: Vec<Propose>,
    ecartes: Vec<choix::Ecarte>,
    estimation: Estimation,
    /// Emails encore permis aujourd'hui.
    restants: u32,
}

pub(super) async fn emails_choix(app: &Arc<App>, a: preparation::Demande) -> Res<Choix> {
    let r = app.reglages.lire();
    let (trouves, deja) = app.base.lire(|c| {
        Ok((choix::choisir(c, &r.statuts, &a.selection)?, envoi::envoyes_aujourdhui(c, &r.emails.adresse)?))
    })?;
    let retenus = trouves.retenus.into_iter().map(|d| Propose {
        potential: d.commerce.potentiel(),
        osm_id: d.commerce.osm_id,
        name: d.commerce.name,
        site_state: d.commerce.site_state,
        email: d.adresse,
    });
    Ok(Choix {
        retenus: retenus.collect(),
        ecartes: trouves.ecartes,
        estimation: redaction(app).estimer(&a)?,
        restants: r.emails.max_par_jour.saturating_sub(deja),
    })
}

pub(super) async fn emails_estimer(app: &Arc<App>, a: preparation::Demande) -> Res<Estimation> {
    redaction(app).estimer(&a)
}

pub(super) async fn emails_preparer(app: &Arc<App>, a: preparation::Demande) -> Res<u64> {
    let redaction = redaction(app);
    redaction.verifier(&a)?;
    app.taches.lancer(Genre::Emails, |t| async move { redaction.preparer(&t, &a).await })
}

#[derive(Serialize)]
pub(super) struct Brouillons {
    drafts: Vec<Brouillon>,
    footer: String,
}

pub(super) async fn emails_brouillons(app: &Arc<App>, _: Rien) -> Res<Brouillons> {
    Ok(Brouillons { drafts: app.base.lire(brouillons::lister)?, footer: pied(app) })
}

fn pied(app: &App) -> String {
    message::pied(&app.reglages.lire(), "", true)
}

pub(super) async fn pied_email(app: &Arc<App>, _: Rien) -> Res<String> {
    Ok(pied(app))
}

#[derive(Deserialize)]
pub(super) struct Correction {
    id: i64,
    objet: String,
    corps: String,
}

pub(super) async fn emails_modifier(app: &Arc<App>, a: Correction) -> Res<Brouillon> {
    let texte = Texte { objet: &a.objet, corps: &a.corps, origine: None, site_vu: None };
    app.base.ecrire(|tx| brouillons::modifier(tx, a.id, &texte))
}

#[derive(Deserialize)]
pub(super) struct Regeneration {
    id: i64,
    #[serde(default)]
    origine: Option<Origine>,
}

pub(super) async fn emails_regenerer(app: &Arc<App>, a: Regeneration) -> Res<Brouillon> {
    redaction(app).regenerer(a.id, a.origine).await
}

#[derive(Deserialize)]
pub(super) struct UnBrouillon {
    id: i64,
}

pub(super) async fn emails_retirer(app: &Arc<App>, a: UnBrouillon) -> Res<()> {
    app.base.ecrire(|tx| brouillons::retirer(tx, a.id))
}

#[derive(Deserialize)]
pub(super) struct Verification {
    ids: Vec<i64>,
    #[serde(default)]
    relance: bool,
}

pub(super) async fn emails_verifier(app: &Arc<App>, a: Verification) -> Res<Controle> {
    postier(app).await.controler(&a.ids, a.relance).await
}

pub(super) async fn emails_envoyer(app: &Arc<App>, a: envoi::Demande) -> Res<u64> {
    let postier = postier(app).await;
    postier.verifier(&a)?;
    app.taches.lancer(Genre::Send, |t| async move { postier.envoyer(&t, &a).await })
}

pub(super) async fn emails_historique(app: &Arc<App>, _: Rien) -> Res<Vec<Brouillon>> {
    app.base.lire(brouillons::historique)
}

#[derive(Deserialize)]
pub(super) struct Reponse {
    id: i64,
    /// L'email est-il bien parti ?
    parti: bool,
}

/// Un envoi coupé au mauvais moment : l'utilisateur regarde dans sa boîte et répond (B30).
pub(super) async fn emails_trancher(app: &Arc<App>, a: Reponse) -> Res<()> {
    let r = app.reglages.lire();
    app.base.ecrire(|tx| brouillons::trancher(tx, &r, a.id, a.parti))?;
    if a.parti {
        return Ok(());
    }
    // La date réservée dans Notion ferait croire à l'équipe que le commerce a reçu un email.
    let Some(b) = app.base.lire(|c| brouillons::lire(c, a.id))? else { return Ok(()) };
    let Some(fiches) = notion::fiches(app).await else { return Ok(()) };
    let avant = app.base.lire(|c| commerces::lire(c, &b.osm_id))?.and_then(|c| c.email_sent_at);
    if let Err(raison) = fiches.liberer(&b.osm_id, avant.as_deref()).await {
        app.avertir(format!("{} : la date d'envoi est restée dans Notion. {raison}", b.name));
    }
    Ok(())
}

/// Envoie un email de test à l'utilisateur. Rend l'adresse.
pub(super) async fn emails_essai(app: &Arc<App>, _: Rien) -> Res<String> {
    app.taches.exiger_libre()?;
    postier(app).await.essayer().await
}
