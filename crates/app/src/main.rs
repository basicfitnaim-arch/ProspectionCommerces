//! Fenêtre de l'app. Toute la logique est dans `prospection-core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use prospection_core::app::{Adresses, App, Exterieur};
use prospection_core::{NOM_APP, Res, commandes};
use tauri::{Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

mod coquille;
#[cfg(target_os = "macos")]
mod mac;
mod maj;

fn main() {
    #[cfg_attr(not(feature = "essais"), allow(unused_mut))]
    let mut contexte = tauri::generate_context!();
    #[cfg(feature = "essais")]
    placer(contexte.config_mut());
    let fabrique = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let fabrique = fabrique.menu(mac::menu).on_menu_event(mac::choisir);
    let app = fabrique
        // Une seconde ouverture montre la fenêtre déjà ouverte.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| coquille::montrer(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(coquille::recevoir)
        .register_asynchronous_uri_scheme_protocol("tuiles", |contexte, demande, reponse| {
            let app = contexte.app_handle().state::<Arc<App>>().inner().clone();
            tauri::async_runtime::spawn(async move {
                reponse.respond(coquille::tuile(&app, demande.uri().path()).await);
            });
        })
        .setup(|tauri| {
            match ouvrir(tauri.handle()) {
                Ok(app) => demarrer(tauri.handle(), app),
                Err(e) => {
                    let texte = format!("L'app ne peut pas ouvrir ses données.\n\n{e}");
                    tauri.dialog().message(texte).title(NOM_APP).kind(MessageDialogKind::Error).blocking_show();
                    std::process::exit(1);
                }
            }
            Ok(())
        })
        .on_window_event(|fenetre, evenement| {
            if let WindowEvent::CloseRequested { api, .. } = evenement {
                api.prevent_close();
                coquille::prevenir_la_fermeture(fenetre.app_handle());
            }
        })
        .build(contexte);
    match app {
        Ok(app) => app.run(|poignee, evenement| {
            if let RunEvent::Exit = evenement {
                poignee.state::<Arc<App>>().journal.info("Fermeture");
            }
        }),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

/// Dossier des données : celui de l'utilisateur (DON-1), ou `PROSPECTION_DONNEES` pour essayer sans y toucher.
fn dossier(poignee: &tauri::AppHandle) -> Res<PathBuf> {
    if let Some(choisi) = std::env::var_os("PROSPECTION_DONNEES").filter(|d| !d.is_empty()) {
        return Ok(choisi.into());
    }
    // Le dossier que le désinstallateur propose d'effacer.
    poignee.path().app_data_dir().map_err(|e| prospection_core::Erreur::interne(e.to_string()))
}

#[cfg(not(feature = "essais"))]
fn ouvrir(poignee: &tauri::AppHandle) -> Res<Arc<App>> {
    let adresses = Adresses {
        services: maj::fichier_publie("services.json").unwrap_or_default(),
        cle_publique: maj::cle_publique(poignee),
        ..Adresses::default()
    };
    let dehors = Exterieur {
        trousseau: Arc::new(prospection_core::secrets::TrousseauSysteme::default()),
        reseau: prospection_core::reseau::Reseau::nouveau()?,
        courrier: Default::default(),
        adresses,
    };
    App::ouvrir(&dossier(poignee)?, dehors)
}

/// Version d'essai : aucune clé dans le trousseau du poste, aucun accès à Internet.
///
/// `PROSPECTION_ESSAI` est l'adresse du serveur simulé. `PROSPECTION_NOMS` liste les noms qui y mènent.
#[cfg(feature = "essais")]
fn ouvrir(poignee: &tauri::AppHandle) -> Res<Arc<App>> {
    let base = std::env::var("PROSPECTION_ESSAI").unwrap_or_else(|_| "http://127.0.0.1:9".into());
    let serveur = base.trim_start_matches("http://").parse().unwrap_or_else(|_| ([127, 0, 0, 1], 9).into());
    let noms = std::env::var("PROSPECTION_NOMS").unwrap_or_default();
    let noms: Vec<_> = noms.split(',').filter(|n| !n.is_empty()).map(|n| (n, serveur)).collect();
    let adresses = Adresses {
        notion: std::env::var("PROSPECTION_NOTION").unwrap_or_else(|_| format!("{base}/notion")),
        anthropic: format!("{base}/anthropic"),
        pagespeed: format!("{base}/pagespeed"),
        services: maj::fichier_publie("services.json").unwrap_or_default(),
        cle_publique: maj::cle_publique(poignee),
    };
    let mut dehors = Exterieur::d_essai(&noms, adresses);
    if let Some(courrier) = courrier_d_essai() {
        dehors.courrier = courrier;
    }
    App::ouvrir(&dossier(poignee)?, dehors)
}

/// `PROSPECTION_FENETRE` : coin de la fenêtre d'essai, `x,y`. Elle s'ouvre là sans prendre la main sur l'app en cours.
#[cfg(feature = "essais")]
fn placer(config: &mut tauri::Config) {
    let coin = std::env::var("PROSPECTION_FENETRE").unwrap_or_default();
    let Some((x, y)) = coin.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) else { return };
    for fenetre in &mut config.app.windows {
        (fenetre.x, fenetre.y) = (Some(x), Some(y));
        fenetre.center = false;
        fenetre.focus = false;
    }
}

/// `PROSPECTION_SMTP` : nom du serveur d'envoi simulé, son adresse et son certificat en hexadécimal, séparés par `=`.
#[cfg(feature = "essais")]
fn courrier_d_essai() -> Option<prospection_core::emails::smtp::Courrier> {
    let decrit = std::env::var("PROSPECTION_SMTP").ok()?;
    let mut parties = decrit.splitn(3, '=');
    let (nom, adresse, racine) = (parties.next()?, parties.next()?.parse().ok()?, parties.next()?);
    let racine = (0..racine.len()).step_by(2).filter_map(|i| u8::from_str_radix(racine.get(i..i + 2)?, 16).ok());
    let delai = Duration::from_secs(5);
    Some(prospection_core::emails::smtp::Courrier::d_essai(&[(nom, adresse)], racine.collect(), delai))
}

fn demarrer(poignee: &tauri::AppHandle, app: Arc<App>) {
    poignee.manage(app.clone());
    poignee.manage(coquille::Fermeture::default());

    // L'avancement des tâches arrive tout seul à l'interface, dix fois par seconde au plus.
    let (vers, suivie) = (poignee.clone(), app.clone());
    tauri::async_runtime::spawn(async move {
        let mut changements = suivie.taches.changements();
        while changements.changed().await.is_ok() {
            let _ = vers.emit("tache", suivie.taches.etat());
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });

    // La sauvegarde du jour attend que la fenêtre soit prête.
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let sauvegarde = app.clone();
        let _ = tokio::task::spawn_blocking(move || sauvegarde.sauvegarder()).await;
        commandes::surveiller(&app).await;
    });
}
