//! Adresses par défaut publiées par l'éditeur, dans un fichier signé (OSM-3).
//!
//! Le fichier est lu seulement quand l'utilisateur recherche une mise à jour. Une adresse choisie dans les Réglages
//! reste prioritaire.

use std::time::Duration;

use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;

use crate::reglages::{AdressesPubliees, Reglages};
use crate::reseau::{Reseau, cause};
use crate::{Erreur, Res};

#[derive(Deserialize)]
struct Fichier {
    /// Augmente à chaque publication : un ancien fichier signé ne peut pas revenir.
    numero: u64,
    #[serde(default)]
    services: AdressesPubliees,
}

/// Vérifie la signature, puis lit le fichier. `cle` est la clé publique de l'app, au format de Tauri.
fn verifier(contenu: &[u8], signature: &str, cle: &str) -> Res<Fichier> {
    let refus =
        || Erreur::service("Le fichier des services publié avec l'app n'est pas signé correctement : il est ignoré.");
    let cle = PublicKey::decode(&decoder(cle).ok_or_else(refus)?).map_err(|_| refus())?;
    let signature = Signature::decode(&decoder(signature).ok_or_else(refus)?).map_err(|_| refus())?;
    cle.verify(contenu, &signature, true).map_err(|_| refus())?;
    serde_json::from_slice(contenu).map_err(|_| refus())
}

/// Tauri écrit ses clés et ses signatures en base64 d'un texte minisign.
fn decoder(texte: &str) -> Option<String> {
    use base64::Engine as _;
    let octets = base64::engine::general_purpose::STANDARD.decode(texte.trim()).ok()?;
    String::from_utf8(octets).ok()
}

/// Lit le fichier publié. Rend les nouvelles adresses et leur numéro, ou rien si elles sont déjà connues.
pub async fn lire(reseau: &Reseau, adresse: &str, cle: &str, connu: u64) -> Res<Option<(u64, AdressesPubliees)>> {
    let telecharger = |url: String| async move {
        let reponse = reseau.services.get(url).timeout(Duration::from_secs(15)).send().await;
        let reponse =
            reponse.map_err(|e| Erreur::service(format!("Page des versions injoignable : {}.", cause(&e))))?;
        if !reponse.status().is_success() {
            return Err(Erreur::service(format!("La page des versions a répondu {}.", reponse.status().as_u16())));
        }
        let octets = reponse.bytes().await.map_err(|e| Erreur::service(cause(&e)))?;
        Ok(octets)
    };
    let contenu = telecharger(adresse.to_string()).await?;
    let signature = telecharger(format!("{adresse}.sig")).await?;
    let fichier = verifier(&contenu, &String::from_utf8_lossy(&signature), cle)?;
    if fichier.numero <= connu {
        return Ok(None);
    }
    // Les adresses passent le même contrôle que celles saisies à la main.
    let essai = Reglages {
        services: crate::reglages::Services { publiees: fichier.services.clone(), ..Default::default() },
        ..Default::default()
    };
    essai.verifier()?;
    Ok(Some((fichier.numero, fichier.services)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{Reponse, Serveur};

    // Clé et signature de test, faites avec `tauri signer`. Voir `tests/fixtures/signature/LISEZ-MOI.md`.
    const CLE: &str = include_str!("../../../tests/fixtures/signature/essai.key.pub");
    const SERVICES: &str = include_str!("../../../tests/fixtures/signature/services.json");
    const SIGNATURE: &str = include_str!("../../../tests/fixtures/signature/services.json.sig");

    async fn serveur(contenu: &'static str) -> Serveur {
        Serveur::nouveau(move |r| Reponse::nouvelle(200, if r.chemin.ends_with(".sig") { SIGNATURE } else { contenu }))
            .await
    }

    #[tokio::test]
    async fn osm3_nouvelle_adresse_signee() {
        let s = serveur(SERVICES).await;
        let adresse = format!("{}/services.json", s.url());
        let reseau = Reseau::d_essai(&[]);
        let (numero, services) = lire(&reseau, &adresse, CLE, 0).await.unwrap().unwrap();
        assert_eq!((numero, services.nominatim.as_str()), (3, "https://nominatim.exemple.test"));
        assert!(lire(&reseau, &adresse, CLE, 3).await.unwrap().is_none(), "pas de retour en arrière");
        assert!(s.recues().iter().all(|r| !r.chemin.contains('?')), "ANO-3 : aucun identifiant");
    }

    #[tokio::test]
    async fn un_fichier_modifie_est_refuse() {
        let modifie: &'static str = Box::leak(SERVICES.replace("nominatim.exemple", "pirate.exemple").into_boxed_str());
        let s = serveur(modifie).await;
        assert!(lire(&Reseau::d_essai(&[]), &format!("{}/services.json", s.url()), CLE, 0).await.is_err());
    }
}
