//! Mises à jour signées, cherchées au démarrage ou sur demande (ANO-3, DIST-5).
//!
//! Rien ne s'installe sans l'accord de l'utilisateur.

use std::sync::Arc;

use prospection_core::app::App;
use prospection_core::{Erreur, Res, commandes};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Dépôt public des versions, « compte/dépôt », posé par GitHub Actions.
const DEPOT: Option<&str> = option_env!("PROSPECTION_DEPOT");

/// Adresse d'un fichier joint à la dernière version publiée.
pub fn fichier_publie(nom: &str) -> Option<String> {
    #[cfg(feature = "essais")]
    if let Ok(adresse) = std::env::var("PROSPECTION_VERSIONS") {
        return Some(format!("{adresse}/{nom}"));
    }
    DEPOT.filter(|d| !d.is_empty()).map(|d| format!("https://github.com/{d}/releases/latest/download/{nom}"))
}

/// Clé qui vérifie les paquets et le fichier des adresses.
pub fn cle_publique(poignee: &AppHandle) -> String {
    #[cfg(feature = "essais")]
    if let Ok(cle) = std::env::var("PROSPECTION_CLE_PUBLIQUE") {
        return cle;
    }
    let reglage = poignee.config().plugins.0.get("updater").and_then(|u| u.get("pubkey"));
    reglage.and_then(Value::as_str).unwrap_or_default().to_string()
}

fn echec(e: &tauri_plugin_updater::Error) -> Erreur {
    use tauri_plugin_updater::Error as E;
    Erreur::service(match e {
        E::Minisign(_) | E::Base64(_) | E::SignatureUtf8(_) => {
            "La signature de cette version est fausse. Rien n'a été installé.".to_string()
        }
        E::ReleaseNotFound => "Aucune version n'est encore publiée.".to_string(),
        E::Reqwest(_) | E::Network(_) => "La page des versions ne répond pas. Réessayez plus tard.".to_string(),
        autre => format!("La mise à jour a échoué : {autre}"),
    })
}

async fn demander(poignee: &AppHandle) -> Res<Option<Update>> {
    let adresse = fichier_publie("latest.json")
        .ok_or_else(|| Erreur::saisie("Cette version de l'app n'a pas d'adresse de mise à jour."))?;
    let adresse = adresse.parse().map_err(|_| Erreur::interne("L'adresse des versions est illisible."))?;
    let chercheur = poignee.updater_builder().pubkey(cle_publique(poignee)).endpoints(vec![adresse]);
    let chercheur = chercheur.and_then(|c| c.build());
    chercheur.map_err(|e| echec(&e))?.check().await.map_err(|e| echec(&e))
}

pub async fn chercher(poignee: &AppHandle) -> Res<Value> {
    let trouvee = demander(poignee).await?;
    let app = poignee.state::<Arc<App>>().inner().clone();
    // Les adresses par défaut ne se lisent qu'à ce moment (OSM-3). Leur absence n'est pas une panne.
    if let Err(e) = commandes::executer(&app, "actualiser_services", Value::Null).await {
        app.journal.erreur(&format!("Adresses par défaut : {e}"));
    }
    Ok(json!({
        "installee": prospection_core::VERSION,
        "disponible": trouvee.as_ref().map(|m| &m.version),
        "nouveautes": trouvee.as_ref().and_then(|m| m.body.as_ref()),
    }))
}

/// Télécharge, vérifie la signature, puis installe. L'installateur relance l'app.
pub async fn installer(poignee: &AppHandle) -> Res<Value> {
    let app = poignee.state::<Arc<App>>().inner().clone();
    // Jamais pendant une recherche ou un envoi (B18).
    app.taches.exiger_libre()?;
    let mise_a_jour = demander(poignee).await?.ok_or_else(|| Erreur::saisie("L'app est déjà à jour."))?;
    let paquet = mise_a_jour.download(|_, _| {}, || {}).await.map_err(|e| echec(&e))?;
    app.taches.exiger_libre()?;
    app.journal.info(&format!("Installation de la version {}", mise_a_jour.version));
    mise_a_jour.install(paquet).map_err(|e| echec(&e))?;
    poignee.restart()
}
