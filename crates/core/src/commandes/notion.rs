//! Connexion à Notion et synchronisation (P9).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::Rien;
use crate::app::App;
use crate::base::filtres::Filtres;
use crate::notion::{self as base, LU_LE, Options, Verification};
use crate::taches::Genre;
use crate::{Erreur, Res};

/// Ce que l'app sait sans rien demander à Notion.
#[derive(Serialize)]
pub(super) struct Resume {
    pret: bool,
    /// Commerces qui ont une fiche.
    fiches: i64,
    /// Saisies de l'app pas encore parties.
    en_attente: i64,
    /// Dernière lecture complète.
    lu_le: Option<String>,
}

pub(super) async fn notion_resume(app: &Arc<App>, _: Rien) -> Res<Resume> {
    let nombre = |sql: &str| app.base.lire(|c| Ok(c.query_row(sql, [], |l| l.get(0))?));
    Ok(Resume {
        pret: base::est_pret(&app.reglages.lire(), &app.secrets),
        fiches: nombre("SELECT count(*) FROM notion_links")?,
        en_attente: nombre("SELECT count(*) FROM followups WHERE dirty=1")?,
        lu_le: app.base.meta(LU_LE)?,
    })
}

/// Teste la clé, puis la base ou la page.
pub(super) async fn notion_etat(app: &Arc<App>, _: Rien) -> Res<Verification> {
    base::verifier(&base::client(app)?, &app.reglages.lire()).await
}

/// Ajoute les colonnes manquantes, après l'accord de l'utilisateur (OPT-5).
pub(super) async fn notion_colonnes(app: &Arc<App>, _: Rien) -> Res<Vec<&'static str>> {
    base::ajouter_colonnes(&base::client(app)?, &app.reglages.lire()).await
}

#[derive(Deserialize)]
pub(super) struct Colonnes {
    noms: Vec<String>,
}

/// Continuer sans ces colonnes. L'app ne les redemande plus.
pub(super) async fn notion_refuser_colonnes(app: &Arc<App>, a: Colonnes) -> Res<()> {
    base::refuser_colonnes(&app.reglages, &a.noms)
}

#[derive(Deserialize)]
pub(super) struct Demande {
    #[serde(default)]
    filtres: Filtres,
    /// Recréer les fiches supprimées dans Notion.
    #[serde(default)]
    recreer: bool,
}

pub(super) async fn synchroniser(app: &Arc<App>, a: Demande) -> Res<u64> {
    if !base::est_pret(&app.reglages.lire(), &app.secrets) {
        return Err(Erreur::saisie("Notion n'est pas connecté : ajoutez sa clé et votre base dans Réglages, Notion."));
    }
    let client = base::client(app)?;
    let app_ = app.clone();
    app.taches.lancer(Genre::Sync, |t| async move {
        let options = Options { filtres: a.filtres, recreer: a.recreer };
        base::synchroniser(&app_.base, &app_.reglages, &client, &t, &options).await.map(|_| ())
    })
}
