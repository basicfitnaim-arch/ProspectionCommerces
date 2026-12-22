//! Base SQLite locale : ouverture, migrations, sauvegardes, transactions.
//!
//! Tout accès passe par [`Base::lire`] ou [`Base::ecrire`]. Une écriture est une transaction : elle est
//! gardée en entier, ou pas du tout.

pub mod commerces;
pub mod filtres;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior};

use crate::chemins::Chemins;
use crate::{Erreur, Res, temps};

/// Une migration par version, dans l'ordre. On n'en modifie jamais une, on en ajoute.
const MIGRATIONS: &[&str] = &[include_str!("schema_1.sql"), include_str!("schema_2.sql")];

/// Sauvegardes gardées, une par jour (D37).
const SAUVEGARDES: usize = 14;

#[derive(Clone)]
pub struct Base {
    ecriture: Arc<Mutex<Connection>>,
    lecture: Arc<Mutex<Connection>>,
    chemin: Arc<PathBuf>,
}

fn verrou(connexion: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    connexion.lock().unwrap_or_else(PoisonError::into_inner)
}

fn preparer(connexion: &Connection) -> rusqlite::Result<()> {
    connexion.busy_timeout(Duration::from_secs(10))?;
    connexion.pragma_update(None, "journal_mode", "WAL")?;
    connexion.pragma_update(None, "synchronous", "NORMAL")?;
    connexion.pragma_update(None, "cache_size", -32_768)?;
    connexion.pragma_update(None, "mmap_size", 268_435_456_i64)?;
    connexion.set_prepared_statement_cache_capacity(64);
    Ok(())
}

fn migrer(connexion: &mut Connection) -> Res<()> {
    let version: u32 = connexion.query_row("PRAGMA user_version", [], |l| l.get(0))?;
    if version as usize > MIGRATIONS.len() {
        return Err(Erreur::interne(
            "Cette base vient d'une version plus récente de l'app. Installez la dernière version pour l'ouvrir.",
        ));
    }
    for (script, numero) in MIGRATIONS.iter().zip(1_u32..).skip(version as usize) {
        let tx = connexion.transaction()?;
        tx.execute_batch(script)?;
        tx.pragma_update(None, "user_version", numero)?;
        tx.commit()?;
    }
    Ok(())
}

/// Vrai si le fichier est une base SQLite entière.
fn est_saine(chemin: &Path) -> bool {
    let ouvrir = || -> rusqlite::Result<bool> {
        let connexion = Connection::open_with_flags(chemin, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let etat: String = connexion.query_row("PRAGMA quick_check(1)", [], |l| l.get(0))?;
        let tables: i64 = connexion.query_row("SELECT count(*) FROM sqlite_master", [], |l| l.get(0))?;
        Ok(etat == "ok" && tables > 0)
    };
    ouvrir().unwrap_or(false)
}

impl Base {
    pub fn ouvrir(chemin: &Path) -> Res<Self> {
        let mut ecriture = Connection::open(chemin)?;
        preparer(&ecriture)?;
        migrer(&mut ecriture)?;
        let lecture = Connection::open(chemin)?;
        preparer(&lecture)?;
        lecture.pragma_update(None, "query_only", true)?;
        Ok(Self {
            ecriture: Arc::new(Mutex::new(ecriture)),
            lecture: Arc::new(Mutex::new(lecture)),
            chemin: Arc::new(chemin.into()),
        })
    }

    /// Ouvre la base du dossier. Si elle est abîmée, garde le fichier et reprend la dernière
    /// sauvegarde saine (B52). Le texte rendu est à montrer à l'utilisateur.
    pub fn ouvrir_ou_restaurer(chemins: &Chemins) -> Res<(Self, Option<String>)> {
        let chemin = chemins.base();
        let vide = std::fs::metadata(&chemin).is_ok_and(|m| m.len() == 0);
        if !chemin.exists() || (!vide && est_saine(&chemin)) {
            return Ok((Self::ouvrir(&chemin)?, None));
        }
        let suffixe = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let garde = chemin.with_file_name(format!("prospection-abimee-{suffixe}.sqlite3"));
        std::fs::rename(&chemin, &garde)?;
        for reste in ["sqlite3-wal", "sqlite3-shm"] {
            let _ = std::fs::remove_file(chemin.with_extension(reste));
        }
        let suite = match sauvegardes(&chemins.sauvegardes()).into_iter().rev().find(|s| est_saine(s)) {
            Some(saine) => {
                std::fs::copy(&saine, &chemin)?;
                let date = std::fs::metadata(&saine).and_then(|m| m.modified()).map_or_else(
                    |_| "date inconnue".to_string(),
                    |d| chrono::DateTime::<chrono::Local>::from(d).format("%d/%m/%Y à %H:%M").to_string(),
                );
                format!("La dernière sauvegarde saine, du {date}, a été reprise.")
            }
            None => "Aucune sauvegarde saine n'a été trouvée : l'app repart d'une base vide.".to_string(),
        };
        let message = format!("La base était abîmée. {suite} Le fichier abîmé est gardé : {}", garde.display());
        Ok((Self::ouvrir(&chemin)?, Some(message)))
    }

    /// Lit sans bloquer une écriture en cours.
    pub fn lire<T>(&self, requete: impl FnOnce(&Connection) -> Res<T>) -> Res<T> {
        requete(&verrou(&self.lecture))
    }

    /// Écrit dans une transaction. Une erreur annule tout.
    pub fn ecrire<T>(&self, travail: impl FnOnce(&Transaction<'_>) -> Res<T>) -> Res<T> {
        let mut connexion = verrou(&self.ecriture);
        let tx = connexion.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let resultat = travail(&tx)?;
        tx.commit()?;
        Ok(resultat)
    }

    pub fn chemin(&self) -> &Path {
        &self.chemin
    }

    pub fn meta(&self, cle: &str) -> Res<Option<String>> {
        self.lire(|c| Ok(c.query_row("SELECT valeur FROM meta WHERE cle=?", [cle], |l| l.get(0)).optional()?))
    }

    pub fn noter_meta(&self, cle: &str, valeur: &str) -> Res<()> {
        self.ecrire(|tx| {
            tx.execute("INSERT OR REPLACE INTO meta (cle, valeur) VALUES (?,?)", [cle, valeur])?;
            Ok(())
        })
    }

    /// Une sauvegarde par jour, contrôlée avant de remplacer les anciennes (B51).
    pub fn sauvegarder(&self, dossier: &Path) -> Res<Option<PathBuf>> {
        let nom = format!("prospection-{}.sqlite3", temps::aujourdhui().format("%Y%m%d"));
        let cible = dossier.join(nom);
        if est_saine(&cible) {
            return Ok(None);
        }
        std::fs::create_dir_all(dossier)?;
        let provisoire = dossier.join("sauvegarde.nouveau");
        let _ = std::fs::remove_file(&provisoire);
        let copie = verrou(&self.lecture).backup("main", &provisoire, None::<fn(rusqlite::backup::Progress)>);
        if copie.is_err() || !est_saine(&provisoire) {
            let _ = std::fs::remove_file(&provisoire);
            return Err(Erreur::interne("La sauvegarde du jour n'a pas pu être faite. Les précédentes sont gardées."));
        }
        std::fs::rename(&provisoire, &cible)?;
        let toutes = sauvegardes(dossier);
        for ancienne in &toutes[..toutes.len().saturating_sub(SAUVEGARDES)] {
            let _ = std::fs::remove_file(ancienne);
        }
        Ok(Some(cible))
    }

    /// Ferme les fichiers, pour pouvoir les effacer (DON-3).
    pub fn fermer(&self) -> Res<()> {
        *verrou(&self.lecture) = Connection::open_in_memory()?;
        *verrou(&self.ecriture) = Connection::open_in_memory()?;
        Ok(())
    }

    /// Base vide dans un dossier temporaire, pour les tests. Le dossier vit autant que la valeur rendue.
    #[cfg(any(test, feature = "essais"))]
    pub fn d_essai() -> (tempfile::TempDir, Self) {
        let dossier = tempfile::tempdir().expect("dossier temporaire");
        let base = Self::ouvrir(&dossier.path().join("prospection.sqlite3")).expect("base neuve");
        (dossier, base)
    }
}

/// Sauvegardes du dossier, de la plus ancienne à la plus récente.
fn sauvegardes(dossier: &Path) -> Vec<PathBuf> {
    let mut liste: Vec<PathBuf> = std::fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|c| {
            c.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("prospection-") && n.ends_with(".sqlite3") && !n.contains("abimee"))
        })
        .collect();
    liste.sort();
    liste
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chemins() -> (tempfile::TempDir, Chemins) {
        let d = tempfile::tempdir().unwrap();
        let c = Chemins::ouvrir(d.path()).unwrap();
        (d, c)
    }

    fn compte(base: &Base) -> i64 {
        base.lire(|c| Ok(c.query_row("SELECT count(*) FROM meta", [], |l| l.get(0))?)).unwrap()
    }

    #[test]
    fn une_base_neuve_est_vide_et_en_wal() {
        let (_d, base) = Base::d_essai();
        base.lire(|c| {
            let mode: String = c.query_row("PRAGMA journal_mode", [], |l| l.get(0))?;
            assert_eq!(mode, "wal");
            for table in ["businesses", "zones", "searches"] {
                let n: i64 = c.query_row(&format!("SELECT count(*) FROM {table}"), [], |l| l.get(0))?;
                assert_eq!(n, 0);
            }
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn d39_une_erreur_annule_toute_l_ecriture() {
        let (_d, base) = Base::d_essai();
        let resultat: Res<()> = base.ecrire(|tx| {
            tx.execute("INSERT INTO meta VALUES ('a','1')", [])?;
            Err(Erreur::Annule)
        });
        assert!(resultat.is_err());
        assert_eq!(compte(&base), 0);
    }

    #[test]
    fn b52_une_base_illisible_reprend_la_derniere_sauvegarde() {
        for abimer in [&b""[..], &b"ceci n'est pas une base SQLite, juste du texte assez long"[..]] {
            let (_d, c) = chemins();
            let base = Base::ouvrir_ou_restaurer(&c).unwrap().0;
            base.noter_meta("a", "1").unwrap();
            base.sauvegarder(&c.sauvegardes()).unwrap().unwrap();
            base.fermer().unwrap();
            std::fs::write(c.base(), abimer).unwrap();
            let (relue, message) = Base::ouvrir_ou_restaurer(&c).unwrap();
            assert_eq!(compte(&relue), 1);
            assert!(message.unwrap().contains("dernière sauvegarde saine"));
            assert!(
                std::fs::read_dir(&c.donnees)
                    .unwrap()
                    .any(|f| { f.unwrap().file_name().to_string_lossy().starts_with("prospection-abimee-") })
            );
        }
    }

    #[test]
    fn b51_une_copie_ratee_ne_remplace_pas_les_bonnes() {
        let (_d, c) = chemins();
        let base = Base::ouvrir(&c.base()).unwrap();
        base.noter_meta("a", "1").unwrap();
        for jour in 1..=14 {
            std::fs::copy(c.base(), c.sauvegardes().join(format!("prospection-202611{jour:02}.sqlite3"))).unwrap();
        }
        // Un dossier à la place du fichier provisoire : la copie échoue.
        std::fs::create_dir(c.sauvegardes().join("sauvegarde.nouveau")).unwrap();
        assert!(base.sauvegarder(&c.sauvegardes()).is_err());
        assert_eq!(sauvegardes(&c.sauvegardes()).len(), 14);
        std::fs::remove_dir(c.sauvegardes().join("sauvegarde.nouveau")).unwrap();
        // Une seule par jour, et 14 au plus.
        assert!(base.sauvegarder(&c.sauvegardes()).unwrap().is_some());
        assert!(base.sauvegarder(&c.sauvegardes()).unwrap().is_none());
        let restantes = sauvegardes(&c.sauvegardes());
        assert_eq!(restantes.len(), 14);
        assert!(restantes[0].ends_with("prospection-20261102.sqlite3"));
    }

    #[test]
    fn b146_lire_pendant_une_ecriture_ne_bloque_pas() {
        let (_d, base) = Base::d_essai();
        let autre = base.clone();
        base.ecrire(|tx| {
            tx.execute("INSERT INTO meta VALUES ('a','1')", [])?;
            // Un autre fil lit pendant la transaction : il voit l'état d'avant, sans attendre.
            let vu = std::thread::spawn(move || compte(&autre)).join().expect("lecture");
            assert_eq!(vu, 0);
            Ok(())
        })
        .unwrap();
        assert_eq!(compte(&base), 1);
    }
}
