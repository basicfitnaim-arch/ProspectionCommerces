//! Ce que seule la fenêtre peut faire : dialogues du système, liens, carte, fermeture.

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use prospection_core::app::App;
use prospection_core::{Erreur, Res, commandes};
use serde_json::{Value, json};
use tauri::http::{Response, StatusCode};
use tauri::ipc::{Invoke, InvokeBody, InvokeError};
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_dialog::DialogExt;

use crate::maj;

/// Vrai quand l'interface a déjà été prévenue de la fermeture.
#[derive(Default)]
pub struct Fermeture(AtomicBool);

/// Reçoit toutes les commandes de l'interface. Rend faux si la commande n'existe pas.
pub fn recevoir(demande: Invoke<Wry>) -> bool {
    let Invoke { message, resolver, .. } = demande;
    let nom = message.command().to_string();
    let parametres = match message.payload() {
        InvokeBody::Json(valeur) => valeur.clone(),
        InvokeBody::Raw(_) => Value::Null,
    };
    let poignee = message.webview_ref().app_handle().clone();
    resolver.respond_async(async move {
        let reponse = match nom.as_str() {
            "ouvrir_lien" => ouvrir_lien(texte(&parametres, "url")),
            "enregistrer_fichier" => enregistrer(&poignee, &parametres).await,
            "quitter" => quitter(&poignee).await,
            // L'utilisateur garde l'app ouverte : la prochaine fermeture demandera de nouveau.
            "rester" => {
                poignee.state::<Fermeture>().0.store(false, Ordering::SeqCst);
                Ok(Value::Null)
            }
            "tout_effacer" => tout_effacer(&poignee, parametres).await,
            "chercher_mise_a_jour" => maj::chercher(&poignee).await,
            "installer_mise_a_jour" => maj::installer(&poignee).await,
            _ => {
                let app = poignee.state::<Arc<App>>().inner().clone();
                let reponse = commandes::executer(&app, &nom, parametres).await;
                if let Err(e @ (Erreur::Interne(_) | Erreur::Service(_))) = &reponse {
                    app.journal.erreur(&format!("{nom} : {e}"));
                }
                reponse
            }
        };
        reponse.map_err(|e| InvokeError(json!(e)))
    });
    true
}

fn texte<'a>(parametres: &'a Value, cle: &str) -> &'a str {
    parametres.get(cle).and_then(Value::as_str).unwrap_or_default()
}

pub fn montrer(poignee: &AppHandle) {
    if let Some(fenetre) = poignee.get_webview_window("main") {
        let _ = fenetre.unminimize();
        let _ = fenetre.set_focus();
    }
}

/// Un lien vient d'une base ouverte à tous (OpenStreetMap) : seules les adresses sans risque sont ouvertes (B70).
fn lien_permis(adresse: &str) -> Option<String> {
    let url = url::Url::parse(adresse).ok()?;
    let permis = match url.scheme() {
        "http" | "https" => url.host_str().is_some(),
        "mailto" | "tel" => true,
        _ => false,
    };
    permis.then(|| url.into())
}

fn ouvrir_lien(adresse: &str) -> Res<Value> {
    let lien = lien_permis(adresse).ok_or_else(|| Erreur::saisie("Ce lien ne peut pas être ouvert."))?;
    tauri_plugin_opener::open_url(lien, None::<&str>)
        .map_err(|e| Erreur::interne(format!("Le lien n'a pas pu être ouvert : {e}")))?;
    Ok(Value::Null)
}

/// Demande où ranger un fichier, puis l'écrit. Rend le chemin, ou rien si l'utilisateur renonce.
async fn enregistrer(poignee: &AppHandle, parametres: &Value) -> Res<Value> {
    let nom = texte(parametres, "nom");
    let extension = PathBuf::from(nom).extension().and_then(|e| e.to_str()).unwrap_or("txt").to_string();
    let (envoi, reception) = tokio::sync::oneshot::channel();
    let dialogue = poignee.dialog().file().set_file_name(nom).add_filter(extension.to_uppercase(), &[&extension]);
    dialogue.save_file(move |choix| {
        let _ = envoi.send(choix);
    });
    let Some(chemin) = reception.await.ok().flatten().and_then(|c| c.into_path().ok()) else {
        return Ok(Value::Null);
    };
    std::fs::write(&chemin, texte(parametres, "contenu"))?;
    Ok(json!(chemin))
}

/// Temps laissé à l'interface pour enregistrer la saisie en cours, quand aucune tâche ne tourne.
const DELAI_SAISIE: Duration = Duration::from_secs(3);

/// Retient la fenêtre et prévient l'interface : elle enregistre la saisie en cours, puis appelle `quitter`. Si une
/// tâche tourne, elle demande d'abord (B13). La seconde demande ferme sans attendre l'interface.
pub fn prevenir_la_fermeture(poignee: &AppHandle) {
    let app = poignee.state::<Arc<App>>();
    let fermeture = &poignee.state::<Fermeture>().0;
    let deja = fermeture.swap(true, Ordering::SeqCst);
    let occupee = app.taches.en_cours().is_some();
    if !deja {
        let _ = poignee.emit("fermeture", app.taches.etat().filter(|_| occupee));
        if occupee {
            return;
        }
    }
    let poignee = poignee.clone();
    tauri::async_runtime::spawn(async move {
        if !deja {
            // L'interface ne répond pas : la fenêtre se ferme quand même. `rester` remet la demande à zéro.
            tokio::time::sleep(DELAI_SAISIE).await;
            if !poignee.state::<Fermeture>().0.load(Ordering::SeqCst) {
                return;
            }
        }
        let _ = quitter(&poignee).await;
    });
}

async fn quitter(poignee: &AppHandle) -> Res<Value> {
    poignee.state::<Arc<App>>().arreter().await;
    poignee.exit(0);
    Ok(Value::Null)
}

/// Après l'effacement, l'app se ferme sans rien réécrire (DON-3).
async fn tout_effacer(poignee: &AppHandle, parametres: Value) -> Res<Value> {
    let app = poignee.state::<Arc<App>>().inner().clone();
    commandes::executer(&app, "tout_effacer", parametres).await?;
    if let Some(fenetre) = poignee.get_webview_window("main") {
        let _ = fenetre.clear_all_browsing_data();
        let _ = fenetre.destroy();
    }
    poignee.exit(0);
    Ok(Value::Null)
}

/// Image du fond de carte : `/{z}/{x}/{y}`.
pub async fn tuile(app: &App, chemin: &str) -> Response<Cow<'static, [u8]>> {
    let nombres: Vec<u32> = chemin.trim_matches('/').split('/').filter_map(|n| n.parse().ok()).collect();
    let modele = app.reglages.lire().services.tuiles().to_string();
    let image = match nombres[..] {
        [z, x, y] => app.tuiles.lire(&app.reseau, &modele, z.try_into().unwrap_or(u8::MAX), x, y).await.ok(),
        _ => None,
    };
    let (statut, corps) = match image {
        Some(image) => (StatusCode::OK, Cow::Owned(image)),
        None => (StatusCode::NOT_FOUND, Cow::Borrowed(&b""[..])),
    };
    let reponse = Response::builder().status(statut).header("Content-Type", "image/png");
    reponse.body(corps).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b70_seuls_les_liens_sans_risque_s_ouvrent() {
        for permis in ["https://exemple.test/a b", "http://exemple.test", "tel:+33400000000", "mailto:a@b.test"] {
            assert!(lien_permis(permis).is_some(), "{permis}");
        }
        for refuse in
            ["javascript:alert(1)", "file:///C:/Windows/notepad.exe", "ms-settings:", "C:\\a.exe", "", "data:,a"]
        {
            assert!(lien_permis(refuse).is_none(), "{refuse}");
        }
    }

    #[tokio::test]
    async fn une_tuile_fausse_ne_casse_rien() {
        let (_d, app) = App::d_essai(&[], prospection_core::app::Adresses::default());
        for chemin in ["/", "/1/2", "/99/0/0", "/2/9/9", "/a/b/c", "/1/2/3/4"] {
            assert_eq!(tuile(&app, chemin).await.status(), StatusCode::NOT_FOUND, "{chemin}");
        }
    }
}
