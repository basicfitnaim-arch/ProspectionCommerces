//! Emplacements des fichiers de l'app, tous dans un seul dossier de l'utilisateur.

use std::path::{Path, PathBuf};

use crate::Res;

#[derive(Debug, Clone)]
pub struct Chemins {
    pub donnees: PathBuf,
}

impl Chemins {
    /// Prépare le dossier de données.
    pub fn ouvrir(donnees: impl Into<PathBuf>) -> Res<Self> {
        let chemins = Self { donnees: donnees.into() };
        for dossier in [chemins.donnees.clone(), chemins.sauvegardes(), chemins.regions(), chemins.tuiles()] {
            std::fs::create_dir_all(dossier)?;
        }
        Ok(chemins)
    }

    pub fn base(&self) -> PathBuf {
        self.donnees.join("prospection.sqlite3")
    }
    pub fn reglages(&self) -> PathBuf {
        self.donnees.join("reglages.json")
    }
    pub fn journal(&self) -> PathBuf {
        self.donnees.join("journal.log")
    }
    pub fn sauvegardes(&self) -> PathBuf {
        self.donnees.join("sauvegardes")
    }
    pub fn regions(&self) -> PathBuf {
        self.donnees.join("regions")
    }
    pub fn tuiles(&self) -> PathBuf {
        self.donnees.join("tuiles")
    }
}

/// Écrit un fichier d'un coup : l'ancien contenu reste intact si l'écriture échoue.
pub fn ecrire_atomique(chemin: &Path, contenu: &[u8]) -> Res<()> {
    use std::io::Write;
    let provisoire = chemin.with_extension("nouveau");
    let ecrire = || -> std::io::Result<()> {
        let mut fichier = std::fs::File::create(&provisoire)?;
        fichier.write_all(contenu)?;
        fichier.sync_all()?;
        drop(fichier);
        std::fs::rename(&provisoire, chemin)
    };
    ecrire().map_err(|e| {
        let _ = std::fs::remove_file(&provisoire);
        e.into()
    })
}
