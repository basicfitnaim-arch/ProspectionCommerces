//! État général, tâches, diagnostic et effacement.

use std::sync::Arc;

use chrono::Local;
use serde::{Deserialize, Serialize};

use super::Rien;
use crate::app::App;
use crate::recherche::Criteres;
use crate::reglages::{Assistant, Libelles, Reglages};
use crate::secrets::{Cle, Etat};
use crate::taches::Instantane;
use crate::{Erreur, NOM_APP, Res, VERSION, hebdo as semaine, journal, publie, temps};

/// Ce dont l'interface a besoin au chargement.
#[derive(Serialize)]
pub(super) struct EtatGeneral {
    version: &'static str,
    /// Commerces en base, disparus compris.
    count: i64,
    /// Sites à analyser, et leur nombre par zone.
    pending: i64,
    pending_by_zone: Vec<(String, i64)>,
    /// Zone de la dernière recherche terminée.
    last_zone: Option<String>,
    searches: Vec<Recherche>,
    job: Option<Instantane>,
    notion_pret: bool,
    claude_pret: bool,
    a_plusieurs: bool,
    ville: String,
    statuts: Libelles,
    assistant: Assistant,
    relances: i64,
    brouillons: i64,
    /// Envois coupés avant la réponse du serveur : à vérifier à la main (B30).
    envois_incertains: i64,
}

#[derive(Serialize)]
struct Recherche {
    id: i64,
    zone: String,
    started_at: String,
    finished_at: Option<String>,
    status: String,
    found: Option<i64>,
    new: Option<i64>,
    gone: Option<i64>,
    message: String,
    /// De quoi la relancer.
    criteres: Option<Criteres>,
}

fn criteres_gardes(texte: &str) -> Option<Criteres> {
    serde_json::from_str::<Criteres>(texte).ok().filter(|c| !c.zone.is_empty())
}

fn recherches(c: &rusqlite::Connection, nombre: u32) -> Res<Vec<Recherche>> {
    let mut requete = c.prepare_cached(
        "SELECT id, zone, started_at, finished_at, status, found, new, gone, message, criteres FROM searches
         ORDER BY started_at DESC, id DESC LIMIT ?",
    )?;
    let lignes = requete.query_map([nombre], |l| {
        Ok(Recherche {
            id: l.get(0)?,
            zone: l.get(1)?,
            started_at: l.get(2)?,
            finished_at: l.get(3)?,
            status: l.get(4)?,
            found: l.get(5)?,
            new: l.get(6)?,
            gone: l.get(7)?,
            message: l.get(8)?,
            criteres: criteres_gardes(&l.get::<_, String>(9)?),
        })
    })?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

/// Condition d'un site à analyser : jamais regardé, ou changé depuis (D49 : pas les enseignes).
pub(super) const A_ANALYSER: &str = "b.website<>'' AND b.gone=0 AND b.is_chain=0 AND b.analyzed_url<>b.website";

fn notion_pret(app: &App, r: &Reglages) -> bool {
    app.secrets.present(Cle::Notion) && !(r.notion.base_id.is_empty() && r.notion.page_parente_id.is_empty())
}

pub(super) async fn etat(app: &Arc<App>, _: Rien) -> Res<EtatGeneral> {
    let r = app.reglages.lire();
    app.base.lire(|c| {
        let nombre = |sql: &str| -> Res<i64> { Ok(c.prepare_cached(sql)?.query_row([], |l| l.get(0))?) };
        let mut par_zone = c.prepare_cached(&format!(
            "SELECT z.nom, count(*) FROM businesses b JOIN business_zones l ON l.osm_id=b.osm_id
             JOIN zones z ON z.cle=l.zone WHERE {A_ANALYSER} GROUP BY z.cle ORDER BY 2 DESC, 1"
        ))?;
        let pending_by_zone = par_zone.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
        let mut derniere = c.prepare_cached(
            "SELECT s.zone FROM searches s WHERE s.status='terminée' AND s.found>0 ORDER BY s.started_at DESC LIMIT 1",
        )?;
        let last_zone = derniere.query_map([], |l| l.get(0))?.next().transpose()?;
        Ok(EtatGeneral {
            version: VERSION,
            count: nombre("SELECT count(*) FROM businesses")?,
            pending: nombre(&format!("SELECT count(*) FROM businesses b WHERE {A_ANALYSER}"))?,
            pending_by_zone,
            last_zone,
            searches: recherches(c, 5)?,
            job: app.taches.etat(),
            notion_pret: notion_pret(app, &r),
            claude_pret: app.secrets.present(Cle::Anthropic),
            a_plusieurs: r.a_plusieurs,
            ville: r.ville.clone(),
            statuts: r.statuts.clone(),
            assistant: r.assistant.clone(),
            relances: crate::tableau::relances(c)?,
            brouillons: nombre("SELECT count(*) FROM email_drafts WHERE status='brouillon'")?,
            envois_incertains: nombre("SELECT count(*) FROM email_drafts WHERE status='incertain'")?,
        })
    })
}

pub(super) async fn tache(app: &Arc<App>, _: Rien) -> Res<Option<Instantane>> {
    Ok(app.taches.etat())
}

pub(super) async fn annuler_tache(app: &Arc<App>, _: Rien) -> Res<Option<Instantane>> {
    app.taches.annuler();
    Ok(app.taches.etat())
}

pub(super) async fn avertissements(app: &Arc<App>, _: Rien) -> Res<Vec<String>> {
    Ok(app.prendre_avertissements())
}

/// Texte à lire ou à copier. Il reste sur l'ordinateur (ANO-5), et rien n'est demandé au réseau.
pub(super) async fn diagnostic(app: &Arc<App>, _: Rien) -> Res<String> {
    let r = app.reglages.lire();
    let taille = std::fs::metadata(app.base.chemin()).map_or(0, |m| m.len());
    let mut lignes = vec![
        format!("{NOM_APP} {VERSION}"),
        format!("Système : {} {}", std::env::consts::OS, std::env::consts::ARCH),
        format!("Dossier : {}", app.chemins.donnees.display()),
    ];
    app.base.lire(|c| {
        let nombre = |sql: &str| -> Res<i64> { Ok(c.query_row(sql, [], |l| l.get(0))?) };
        lignes.push(format!(
            "Base : {} Mo, {} commerces, {} avec un site, {} à analyser",
            taille / 1_000_000,
            nombre("SELECT count(*) FROM businesses")?,
            nombre("SELECT count(*) FROM businesses WHERE website<>''")?,
            nombre(&format!("SELECT count(*) FROM businesses b WHERE {A_ANALYSER}"))?,
        ));
        let mut regions = c.prepare("SELECT nom, telechargee_le, commerces FROM regions ORDER BY nom")?;
        for region in regions.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))? {
            let (nom, date, commerces): (String, String, i64) = region?;
            lignes.push(format!("Région : {nom}, lue le {date}, {commerces} commerces"));
        }
        for s in recherches(c, 5)? {
            let trouves = s.found.map_or("nombre inconnu".into(), |n| format!("{n} commerces"));
            lignes.push(format!("Recherche : {}, {}, {}, {trouves}", s.started_at, s.zone, s.status));
        }
        Ok(())
    })?;
    for cle in Cle::TOUTES {
        let etat = match app.secrets.etat(cle) {
            Etat::Absent => "absent",
            Etat::Enregistre => "enregistré",
            Etat::EnMemoire => "en mémoire seulement",
        };
        lignes.push(format!("{} : {etat}", cle.nom()));
    }
    lignes.push(format!("Mise à jour hebdomadaire : {}", semaine::etat(&r.hebdo, Local::now())));
    let journal_fin = app.journal.fin(80);
    lignes.push("--- Journal (dernières lignes) ---".into());
    lignes.push(if journal_fin.is_empty() { "(vide)".into() } else { journal_fin });
    Ok(journal::masquer(&lignes.join("\n"), &app.secrets.valeurs()))
}

/// Une ligne de la page « Qui reçoit quoi » (ANO-6).
#[derive(Serialize)]
pub(super) struct Destinataire {
    qui: &'static str,
    quand: &'static str,
    quoi: &'static str,
    /// Vrai si l'app le contacte avec les réglages actuels.
    actif: bool,
}

pub(super) async fn qui_recoit_quoi(app: &Arc<App>, _: Rien) -> Res<Vec<Destinataire>> {
    let r = app.reglages.lire();
    let ligne = |qui, quand, quoi, actif| Destinataire { qui, quand, quoi, actif };
    Ok(vec![
        ligne("Nominatim (OpenStreetMap)", "Vous cherchez un nouveau lieu", "Le lieu et votre contact", true),
        ligne("Fond de carte (OpenStreetMap)", "Vous affichez la carte", "La partie de la carte affichée", true),
        ligne("Geofabrik", "Vous téléchargez une région", "La région", true),
        ligne("Sites des commerces", "L'app analyse un site", "Le nom et la version de l'app", true),
        ligne(
            "Sites essayés",
            "L'app cherche le site d'un commerce qui n'en a pas",
            "Le nom et la version de l'app",
            r.analyse.chercher_sites,
        ),
        ligne("Notion", "Vous synchronisez", "Vos commerces et leur suivi, dans votre compte", notion_pret(app, &r)),
        ligne(
            "Anthropic (Claude)",
            "Vous préparez des emails",
            "Le nom du commerce, sa catégorie, sa ville et les constats",
            app.secrets.present(Cle::Anthropic),
        ),
        ligne("Votre serveur d'emails", "Vous envoyez", "Les emails", app.secrets.present(Cle::Smtp)),
        ligne("Votre serveur Overpass", "Vous cherchez des commerces", "La zone", app.secrets.present(Cle::Overpass)),
        ligne(
            "Google PageSpeed",
            "Vous mesurez la vitesse d'un site",
            "L'adresse du site",
            app.secrets.present(Cle::PageSpeed),
        ),
        ligne(
            "Page des versions (GitHub)",
            "L'app démarre, ou vous cherchez une mise à jour",
            "Rien de plus que votre demande",
            true,
        ),
    ])
}

#[derive(Deserialize)]
pub(super) struct Confirmation {
    confirmation: String,
}

pub(super) async fn tout_effacer(app: &Arc<App>, a: Confirmation) -> Res<()> {
    if a.confirmation != "EFFACER" {
        return Err(Erreur::saisie("Tapez EFFACER pour tout supprimer."));
    }
    app.tout_effacer()
}

#[derive(Serialize)]
pub(super) struct Hebdomadaire {
    #[serde(flatten)]
    reglage: crate::reglages::Hebdo,
    etat: String,
    due: bool,
    /// Zones déjà cherchées, à proposer.
    zones_connues: Vec<String>,
}

pub(super) async fn hebdo(app: &Arc<App>, _: Rien) -> Res<Hebdomadaire> {
    let reglage = app.reglages.lire().hebdo;
    let maintenant = Local::now();
    let zones_connues = app.base.lire(|c| {
        let mut requete = c.prepare("SELECT nom FROM zones ORDER BY cherchee_le DESC, nom")?;
        let noms = requete.query_map([], |l| l.get(0))?;
        Ok(noms.collect::<Result<_, _>>()?)
    })?;
    Ok(Hebdomadaire {
        etat: semaine::etat(&reglage, maintenant),
        due: semaine::est_due(&reglage, maintenant),
        reglage,
        zones_connues,
    })
}

/// Lit les adresses par défaut publiées par l'éditeur. Appelée seulement avec la recherche de mises à jour.
pub(super) async fn actualiser_services(app: &Arc<App>, _: Rien) -> Res<bool> {
    if app.adresses.services.is_empty() || app.adresses.cle_publique.is_empty() {
        return Ok(false);
    }
    let connu = app.base.meta("services_numero")?.and_then(|n| n.parse().ok()).unwrap_or(0);
    let Some((numero, services)) =
        publie::lire(&app.reseau, &app.adresses.services, &app.adresses.cle_publique, connu).await?
    else {
        return Ok(false);
    };
    app.reglages.modifier(|r| {
        r.services.publiees = services;
        Ok(())
    })?;
    app.base.noter_meta("services_numero", &numero.to_string())?;
    app.journal.info(&format!("Adresses par défaut n° {numero} reçues le {}", temps::aujourdhui()));
    Ok(true)
}

#[cfg(test)]
mod tests {
    use crate::app::{Adresses, App};
    use crate::commandes::executer;
    use serde_json::{Value, json};

    #[tokio::test]
    async fn l_historique_rend_les_criteres() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        app.base
            .ecrire(|tx| {
                tx.execute_batch(
                    r#"INSERT INTO searches (zone, started_at, status) VALUES ('Lille', '2026-01-01', 'terminée');
                       INSERT INTO searches (zone, criteres, started_at, status)
                       VALUES ('Lyon', '{"zone":"Lyon","require_phone":true}', '2026-01-02', 'terminée');"#,
                )?;
                Ok(())
            })
            .unwrap();
        let etat = executer(&app, "etat", Value::Null).await.unwrap();
        let criteres = &etat["searches"][0]["criteres"];
        assert_eq!((&criteres["zone"], &criteres["require_phone"]), (&json!("Lyon"), &json!(true)));
        assert_eq!(etat["searches"][1]["criteres"], Value::Null, "recherche sans critères");
    }

    #[tokio::test]
    async fn sec5_diagnostic_masque() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        app.journal.erreur("échec pour contact@exemple.test avec ghp_FAUXabcdefghij1234567890");
        let texte = executer(&app, "diagnostic", Value::Null).await.unwrap().as_str().unwrap().to_string();
        assert!(!texte.contains("contact@exemple.test") && !texte.contains("abcdefghij"));
        if let Ok(nom) = std::env::var("USERNAME") {
            assert!(!texte.contains(&format!("\\{nom}\\")), "nom du dossier utilisateur");
        }
    }

    #[tokio::test]
    async fn don3_effacer_demande_un_mot() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        assert!(executer(&app, "tout_effacer", json!({"confirmation": "oui"})).await.is_err());
        executer(&app, "tout_effacer", json!({"confirmation": "EFFACER"})).await.unwrap();
    }
}
