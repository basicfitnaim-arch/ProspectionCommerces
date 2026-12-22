//! Notion : copie facultative du suivi (P9).
//!
//! L'app marche sans Notion. Quand une base est connectée, la synchro y lit d'abord ce que l'équipe a
//! rempli, puis y écrit ce que l'app sait. Un commerce a une seule fiche, reconnue à sa colonne « ID OSM ».

mod avant_envoi;
mod client;
pub mod colonnes;
#[cfg(any(test, feature = "essais"))]
pub mod faux;
pub mod fusion;
mod synchro;

use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;

use crate::app::App;
use crate::emails::fiches::Fiches;
use crate::reglages::{Magasin, Reglages};
use crate::secrets::{Cle, Secrets};
use crate::suivi::Statut;
use crate::texte::pluriel;
use crate::{Erreur, Res};

pub use avant_envoi::Controle;
pub use client::{ADRESSE, Client, Echec, identifiant};
pub use colonnes::{ColonneNotion, Structure};
pub use synchro::{Bilan, Doublon, LU_LE, Options, synchroniser};

/// Vrai si une synchro peut partir : une clé, et une base ou une page où en créer une (B107).
pub fn est_pret(reglages: &Reglages, secrets: &Secrets) -> bool {
    let n = &reglages.notion;
    secrets.present(Cle::Notion) && !(n.base_id.trim().is_empty() && n.page_parente_id.trim().is_empty())
}

/// Vrai si le statut des commerces doit être relu dans Notion avant un envoi d'emails.
pub fn est_connecte(reglages: &Reglages, secrets: &Secrets) -> bool {
    secrets.present(Cle::Notion) && !reglages.notion.base_id.trim().is_empty()
}

/// Client de l'app. Refusé tant qu'aucune clé n'est enregistrée.
pub fn client(app: &App) -> Res<Client> {
    let cle = app.secrets.lire(Cle::Notion);
    let cle = cle.ok_or_else(|| Erreur::saisie("Notion n'est pas connecté : ajoutez sa clé dans Réglages, Notion."))?;
    Ok(Client::vers(&app.reseau, cle, &app.adresses.notion))
}

/// Fiches Notion pour les contrôles avant envoi. Rien si Notion n'est pas connecté.
pub async fn fiches(app: &App) -> Option<Arc<dyn Fiches>> {
    let reglages = app.reglages.lire();
    if !est_connecte(&reglages, &app.secrets) {
        return None;
    }
    let client = client(app).ok()?;
    Some(Arc::new(Controle::ouvrir(&app.base, &client, &reglages).await))
}

/// Une base ouverte : ses colonnes sont lues, rien n'est encore vérifié.
struct Ouverte {
    base_id: String,
    titre: String,
    url: String,
    structure: Structure,
}

fn titre(objet: &Value) -> String {
    objet["title"].as_array().into_iter().flatten().filter_map(|m| m["plain_text"].as_str()).collect()
}

/// Ouvre la base des réglages.
async fn ouvrir(client: &Client, reglages: &Reglages) -> Res<Ouverte> {
    let base_id = identifiant(&reglages.notion.base_id)?;
    let base = client.base(&base_id).await?;
    let source = base["data_sources"][0]["id"].as_str().ok_or_else(|| {
        Erreur::service("La base Notion indiquée est vide : ouvrez-la dans Notion et vérifiez qu'elle a des colonnes.")
    })?;
    let structure = Structure::lire(source, &client.source(source).await?, reglages)?;
    Ok(Ouverte { base_id, titre: titre(&base), url: base["url"].as_str().unwrap_or_default().into(), structure })
}

/// Crée la base dans la page choisie, ou reprend celle qui y est déjà, puis l'enregistre dans les réglages.
///
/// Une création dont la réponse s'est perdue n'est jamais rejouée sans regarder la page (B25).
async fn creer(client: &Client, magasin: &Magasin) -> Res<Ouverte> {
    let reglages = magasin.lire();
    let page = identifiant(&reglages.notion.page_parente_id)?;
    let definitions = colonnes::definitions(&colonnes::COLONNES.map(|c| c.nom), &reglages);
    let mut essai = 0;
    let id = loop {
        let bases = client.bases_de_la_page(&page).await?;
        if let Some((id, _)) = bases.into_iter().find(|(_, titre)| titre.trim() == colonnes::TITRE_BASE) {
            break id;
        }
        match client.creer_base(&page, colonnes::TITRE_BASE, &definitions).await {
            Ok(base) => {
                let id = base["id"].as_str();
                break id.ok_or_else(|| Erreur::service("Notion n'a pas donné l'adresse de la base."))?.to_string();
            }
            Err(e) if e.incertain && essai < 2 => client.patienter(essai).await,
            Err(e) => return Err(e.into()),
        }
        essai += 1;
    };
    let id = identifiant(&id)?;
    magasin.modifier(|r| {
        r.notion.base_id.clone_from(&id);
        Ok(())
    })?;
    ouvrir(client, &magasin.lire()).await
}

/// État de la connexion, pour les Réglages et l'assistant.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Verification {
    /// Nom de l'intégration.
    pub bot: String,
    pub database_title: String,
    pub database_url: String,
    pub message: String,
    /// Colonnes de la base, à associer à celles de l'app.
    pub colonnes: Vec<ColonneNotion>,
    /// Colonnes de l'app absentes de la base, sans celles que l'utilisateur a refusées.
    pub manquantes: Vec<&'static str>,
    /// Une phrase par colonne qui n'a pas le bon type.
    pub mauvais_types: Vec<String>,
    /// Statuts de l'app sans choix correspondant dans Notion.
    pub roles_absents: Vec<Statut>,
    /// Choix de Notion que l'app ne connaît pas.
    pub libelles_inconnus: Vec<String>,
    /// Pourquoi l'envoi réel d'emails est bloqué.
    pub envoi_bloque: Option<String>,
}

/// Teste la clé, puis la base ou la page. N'écrit rien dans Notion.
pub async fn verifier(client: &Client, reglages: &Reglages) -> Res<Verification> {
    let client = client.presse();
    let mut v = Verification { bot: client.moi().await?, ..Default::default() };
    if !reglages.notion.base_id.trim().is_empty() {
        let o = ouvrir(&client, reglages).await?;
        v.message = match (o.structure.mauvais_types.len(), o.structure.manquantes.len()) {
            (0, 0) => "Connexion réussie : la base est accessible et ses colonnes conviennent.".into(),
            (0, n) => format!("Connexion réussie. Il manque {}.", pluriel(n, "colonne")),
            _ => "Connexion réussie, mais une colonne n'a pas le bon type.".into(),
        };
        (v.database_title, v.database_url) = (o.titre, o.url);
        v.roles_absents = o.structure.roles_absents(&reglages.statuts);
        v.libelles_inconnus = o.structure.libelles_inconnus(&reglages.statuts);
        v.envoi_bloque = o.structure.envoi_bloque(&reglages.statuts);
        v.colonnes = o.structure.toutes;
        v.manquantes = o.structure.manquantes;
        v.mauvais_types = o.structure.mauvais_types;
    } else if !reglages.notion.page_parente_id.trim().is_empty() {
        client.page(&identifiant(&reglages.notion.page_parente_id)?).await?;
        v.message = "Connexion réussie : la base sera créée dans cette page à la première synchronisation.".into();
    } else {
        v.message = "Clé valide. Indiquez une base Notion, ou la page où en créer une.".into();
    }
    Ok(v)
}

/// Ajoute à la base les colonnes qui manquent. À n'appeler qu'après l'accord de l'utilisateur (OPT-5).
pub async fn ajouter_colonnes(client: &Client, reglages: &Reglages) -> Res<Vec<&'static str>> {
    let o = ouvrir(client, reglages).await?;
    if !o.structure.manquantes.is_empty() {
        let definitions = colonnes::definitions(&o.structure.manquantes, reglages);
        client.ajouter_colonnes(&o.structure.source, &definitions).await?;
    }
    Ok(o.structure.manquantes)
}

/// Retient que l'utilisateur préfère continuer sans ces colonnes. « ID OSM » ne se refuse pas.
pub fn refuser_colonnes(magasin: &Magasin, noms: &[String]) -> Res<()> {
    magasin.modifier(|r| {
        for c in colonnes::COLONNES.iter().filter(|c| c.nom != colonnes::ID_OSM && noms.iter().any(|n| n == c.nom)) {
            if !r.notion.colonnes_refusees.iter().any(|x| x == c.nom) {
                r.notion.colonnes_refusees.push(c.nom.into());
            }
        }
        Ok(())
    })
}
