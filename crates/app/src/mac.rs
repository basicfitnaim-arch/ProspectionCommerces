//! Barre des menus de macOS, en français.
//!
//! Le « Quitter » de Tauri ferme l'app sans prévenir l'interface : la saisie en cours serait perdue et une tâche coupée
//! sans question (B13). Le nôtre suit le même chemin que la croix de la fenêtre.

use tauri::menu::{AboutMetadata, Menu, MenuEvent, MenuItem, PredefinedMenuItem as Tout, Submenu};
use tauri::{AppHandle, Wry};

use crate::coquille;

const QUITTER: &str = "quitter";
const NOM: &str = "Prospection commerces";

pub fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let trait_ = || Tout::separator(app);
    let a_propos = AboutMetadata {
        name: Some(NOM.into()),
        version: Some(prospection_core::VERSION.into()),
        copyright: app.config().bundle.copyright.clone(),
        ..Default::default()
    };
    let quitter = MenuItem::with_id(app, QUITTER, format!("Quitter {NOM}"), true, Some("CmdOrCtrl+Q"))?;
    let application = Submenu::with_items(
        app,
        NOM,
        true,
        &[
            &Tout::about(app, Some(&format!("À propos de {NOM}")), Some(a_propos))?,
            &trait_()?,
            &Tout::services(app, Some("Services"))?,
            &trait_()?,
            &Tout::hide(app, Some(&format!("Masquer {NOM}")))?,
            &Tout::hide_others(app, Some("Masquer les autres"))?,
            &Tout::show_all(app, Some("Tout afficher"))?,
            &trait_()?,
            &quitter,
        ],
    )?;
    // Sans ce menu, Cmd+C et Cmd+V ne marchent pas dans les champs.
    let edition = Submenu::with_items(
        app,
        "Édition",
        true,
        &[
            &Tout::undo(app, Some("Annuler"))?,
            &Tout::redo(app, Some("Rétablir"))?,
            &trait_()?,
            &Tout::cut(app, Some("Couper"))?,
            &Tout::copy(app, Some("Copier"))?,
            &Tout::paste(app, Some("Coller"))?,
            &Tout::select_all(app, Some("Tout sélectionner"))?,
        ],
    )?;
    let fenetre = Submenu::with_items(
        app,
        "Fenêtre",
        true,
        &[
            &Tout::minimize(app, Some("Placer dans le Dock"))?,
            &Tout::maximize(app, Some("Agrandir"))?,
            &Tout::fullscreen(app, Some("Plein écran"))?,
            &trait_()?,
            &Tout::close_window(app, Some("Fermer"))?,
        ],
    )?;
    Menu::with_items(app, &[&application, &edition, &fenetre])
}

pub fn choisir(app: &AppHandle, choix: MenuEvent) {
    if choix.id() == QUITTER {
        coquille::prevenir_la_fermeture(app);
    }
}
