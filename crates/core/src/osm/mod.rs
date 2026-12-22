//! OpenStreetMap : lieux, régions, commerces.

pub mod convertir;
#[cfg(any(test, feature = "essais"))]
pub mod essai_pbf;
pub mod geometrie;
pub mod lieux;
pub mod overpass;
pub mod pbf;
pub mod refus;
pub mod regions;

use serde::{Deserialize, Serialize};
use url::Url;

const RESEAUX: [&str; 13] = [
    "facebook.com",
    "fb.com",
    "fb.me",
    "instagram.com",
    "linktr.ee",
    "tiktok.com",
    "x.com",
    "twitter.com",
    "linkedin.com",
    "snapchat.com",
    "pinterest.com",
    "youtube.com",
    "wa.me",
];

/// Hôte d'une adresse, en minuscules. Le schéma est facultatif.
pub fn hote(adresse: &str) -> Option<String> {
    let adresse = adresse.trim();
    let complete = if adresse.contains("://") { adresse.to_string() } else { format!("http://{adresse}") };
    Url::parse(&complete).ok()?.host_str().map(str::to_lowercase)
}

/// Vrai si l'adresse mène à un réseau social. Un tel lien n'est pas un site.
pub fn est_reseau_social(adresse: &str) -> bool {
    hote(adresse)
        .is_some_and(|h| RESEAUX.iter().any(|r| h == *r || h.strip_suffix(r).is_some_and(|d| d.ends_with('.'))))
}

/// Une zone à chercher : un lieu entier, ou un cercle autour d'un lieu.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DefinitionZone {
    /// Le lieu tel que l'utilisateur l'a tapé.
    pub texte: String,
    pub rayon_m: Option<u32>,
}

impl DefinitionZone {
    /// Nom affiché : `Jacquard, Saint-Étienne (500 m)`.
    pub fn nom(&self) -> String {
        match self.rayon_m {
            Some(rayon) => format!("{} ({rayon} m)", self.texte.trim()),
            None => self.texte.trim().to_string(),
        }
    }

    /// Retrouve le lieu et le rayon d'un nom affiché (B43).
    pub fn depuis_nom(nom: &str) -> Self {
        let nom = nom.trim();
        let rayon = nom
            .strip_suffix(" m)")
            .and_then(|debut| debut.rsplit_once(" ("))
            .and_then(|(texte, rayon)| rayon.parse().ok().map(|r| (texte, r)));
        match rayon {
            Some((texte, rayon)) => Self { texte: texte.trim().into(), rayon_m: Some(rayon) },
            None => Self { texte: nom.into(), rayon_m: None },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b43_le_nom_d_une_zone_se_relit() {
        for (nom, texte, rayon) in [
            ("Jacquard, Saint-Étienne (500 m)", "Jacquard, Saint-Étienne", Some(500)),
            ("Lyon", "Lyon", None),
            ("Lyon (centre)", "Lyon (centre)", None),
        ] {
            let zone = DefinitionZone::depuis_nom(nom);
            assert_eq!((zone.texte.as_str(), zone.rayon_m), (texte, rayon));
            assert_eq!(zone.nom(), nom);
        }
    }

    #[test]
    fn reseaux_sociaux() {
        for (adresse, attendu) in [
            ("https://www.facebook.com/a", true),
            ("facebook.com/a", true),
            ("https://fr-fr.facebook.com", true),
            ("https://monfacebook.com", false),
            ("https://x.com/a", true),
            ("https://lynx.com", false),
            ("pas une adresse", false),
        ] {
            assert_eq!(est_reseau_social(adresse), attendu, "{adresse}");
        }
    }
}
