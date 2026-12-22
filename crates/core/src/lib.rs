//! Toute la logique de l'app de prospection : base, recherche, analyse, suivi, emails.
//!
//! Aucune dépendance à Tauri ni au bureau : un serveur web peut utiliser cette bibliothèque.

pub mod adresse;
pub mod analyse;
pub mod app;
pub mod base;
pub mod categories;
pub mod chemins;
pub mod commandes;
pub mod deroule;
pub mod emails;
pub mod erreur;
#[cfg(any(test, feature = "essais"))]
pub mod essais;
pub mod export;
pub mod fiche;
pub mod hebdo;
pub mod journal;
pub mod notion;
pub mod osm;
pub mod pagespeed;
pub mod potentiel;
pub mod priorite;
pub mod publie;
pub mod recherche;
pub mod reglages;
pub mod reseau;
pub mod secrets;
pub mod suivi;
pub mod tableau;
pub mod taches;
pub mod temps;
pub mod texte;
pub mod tournee;
pub mod trouver_site;
pub mod tuiles;

pub use erreur::{Erreur, Res};

/// Nom de l'app, dans l'en-tête User-Agent et le trousseau.
pub const NOM_APP: &str = "ProspectionCommerces";
/// Version de l'app, celle du fichier `Cargo.toml` de l'espace de travail.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
