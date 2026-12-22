//! Images de la carte, demandées avec le nom de l'app et gardées sur le disque (OSM-7).

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use reqwest::header::CACHE_CONTROL;
use tokio::sync::Semaphore;

use crate::reseau::{Reseau, cause};
use crate::{Erreur, Res};

const SEPT_JOURS: Duration = Duration::from_secs(7 * 24 * 3600);
const TRENTE_JOURS: Duration = Duration::from_secs(30 * 24 * 3600);

pub struct Tuiles {
    dossier: PathBuf,
    /// Peu de demandes à la fois : le serveur est offert par des bénévoles.
    places: Semaphore,
}

impl Tuiles {
    pub fn ouvrir(dossier: PathBuf) -> Self {
        // Les images qui n'ont pas servi depuis longtemps sont retirées.
        for fichier in std::fs::read_dir(&dossier).into_iter().flatten().flatten() {
            let age = fichier.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok());
            if age.is_some_and(|a| a > TRENTE_JOURS) {
                let _ = std::fs::remove_file(fichier.path());
            }
        }
        Self { dossier, places: Semaphore::new(4) }
    }

    /// Une image, prise sur le disque si elle est encore bonne. `modele` contient `{z}`, `{x}` et `{y}`.
    pub async fn lire(&self, reseau: &Reseau, modele: &str, z: u8, x: u32, y: u32) -> Res<Vec<u8>> {
        if z > 20 || x >= 1 << z || y >= 1 << z {
            return Err(Erreur::saisie("Cette partie de la carte n'existe pas."));
        }
        // Deux serveurs différents ne partagent pas leurs images.
        let empreinte =
            modele.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, o| (h ^ u64::from(o)).wrapping_mul(0x100_0000_01b3));
        let chemin = self.dossier.join(format!("{empreinte:016x}_{z}_{x}_{y}.png"));
        let ancienne = std::fs::metadata(&chemin).and_then(|m| m.modified()).ok();
        // La date du fichier est celle de son expiration.
        if ancienne.is_some_and(|expire| expire > SystemTime::now()) {
            return Ok(std::fs::read(&chemin)?);
        }
        let _place = self.places.acquire().await.map_err(|_| Erreur::Annule)?;
        let adresse =
            modele.replace("{z}", &z.to_string()).replace("{x}", &x.to_string()).replace("{y}", &y.to_string());
        let reponse = reseau.services.get(adresse).timeout(Duration::from_secs(20)).send().await;
        let echec = match reponse {
            Ok(r) if r.status().is_success() => {
                let duree = r
                    .headers()
                    .get(CACHE_CONTROL)
                    .and_then(|v| {
                        v.to_str().ok()?.split(',').find_map(|p| p.trim().strip_prefix("max-age=")?.parse().ok())
                    })
                    .map_or(SEPT_JOURS, |s| Duration::from_secs(s).clamp(SEPT_JOURS, TRENTE_JOURS));
                match r.bytes().await {
                    Ok(image) => {
                        self.garder(&chemin, &image, duree);
                        return Ok(image.to_vec());
                    }
                    Err(e) => cause(&e),
                }
            }
            Ok(r) => format!("code {}", r.status().as_u16()),
            Err(e) => cause(&e),
        };
        // Hors connexion, une vieille image vaut mieux qu'un trou.
        if ancienne.is_some() {
            return Ok(std::fs::read(&chemin)?);
        }
        Err(Erreur::service(format!("Fond de carte indisponible : {echec}.")))
    }

    fn garder(&self, chemin: &std::path::Path, image: &[u8], duree: Duration) {
        let ecrire = || -> std::io::Result<()> {
            std::fs::create_dir_all(&self.dossier)?;
            std::fs::write(chemin, image)?;
            std::fs::File::options().write(true).open(chemin)?.set_modified(SystemTime::now() + duree)
        };
        // Sans cache, la carte marche quand même.
        let _ = ecrire();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{Reponse, Serveur};

    #[tokio::test]
    async fn osm7_nom_de_l_app_et_cache() {
        let serveur = Serveur::nouveau(|_| Reponse::nouvelle(200, "image").entete("Cache-Control", "max-age=60")).await;
        let modele = format!("{}/{{z}}/{{x}}/{{y}}.png", serveur.url());
        let d = tempfile::tempdir().unwrap();
        let (reseau, tuiles) = (Reseau::d_essai(&[]), Tuiles::ouvrir(d.path().join("tuiles")));
        for _ in 0..3 {
            assert_eq!(tuiles.lire(&reseau, &modele, 3, 1, 2).await.unwrap(), b"image");
        }
        let recues = serveur.recues();
        assert_eq!(recues.len(), 1, "sept jours de cache au moins");
        assert_eq!(recues[0].chemin, "/3/1/2.png");
        assert_eq!(recues[0].entetes["user-agent"], "ProspectionCommerces/2.0");
        assert!(tuiles.lire(&reseau, &modele, 3, 8, 0).await.is_err());
    }

    #[tokio::test]
    async fn une_vieille_image_sert_hors_connexion() {
        let serveur = Serveur::nouveau(|_| Reponse::nouvelle(503, "")).await;
        let modele = format!("{}/{{z}}/{{x}}/{{y}}.png", serveur.url());
        let d = tempfile::tempdir().unwrap();
        let (reseau, tuiles) = (Reseau::d_essai(&[]), Tuiles::ouvrir(d.path().into()));
        assert!(tuiles.lire(&reseau, &modele, 1, 0, 0).await.is_err());
        let serveur_bon = Serveur::nouveau(|_| Reponse::nouvelle(200, "image")).await;
        let modele = format!("{}/{{z}}/{{x}}/{{y}}.png", serveur_bon.url());
        tuiles.lire(&reseau, &modele, 1, 0, 0).await.unwrap();
        let fichier = std::fs::read_dir(d.path()).unwrap().next().unwrap().unwrap().path();
        std::fs::File::options().write(true).open(fichier).unwrap().set_modified(SystemTime::now()).unwrap();
        drop(serveur_bon);
        assert_eq!(tuiles.lire(&reseau, &modele, 1, 0, 0).await.unwrap(), b"image");
    }
}
