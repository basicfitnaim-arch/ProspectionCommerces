//! Journal d'erreurs, sans secret ni donnée personnelle.
//!
//! Chaque ligne est masquée avant d'être écrite, puis une seconde fois dans le diagnostic.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

use regex::Regex;

use crate::secrets::Secret;

const TAILLE_MAX: u64 = 1_000_000;
const ANCIENS: usize = 3;
const MASQUE: &str = "•••";

static FORMES: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    [
        // Jetons aux préfixes connus.
        (r"\b(sk-ant-|ntn_|secret_|github_pat_|gh[pousr]_|AIza)[A-Za-z0-9_\-]{6,}", "$1•••"),
        // Autorisation dans un en-tête.
        (r"(?i)\b(bearer|basic)\s+[A-Za-z0-9._~+/=\-]+", "$1 •••"),
        // Identifiants dans une adresse, puis paramètres qui portent une clé.
        (r"(?i)\b([a-z][a-z0-9+.\-]*://)[^/\s@]+@", "$1•••@"),
        (r"(?i)([?&](?:key|token|apikey|api_key|access_token|password)=)[^&\s]+", "$1•••"),
        // `mot de passe : …`, `SMTP_MOT_DE_PASSE=…`, `'password': '…'`. Un mot de passe peut contenir des espaces.
        (r#"(?i)((?:password|passwd|mot[ _]de[ _]passe|token|api[_-]?key)["']?\s*[=:]\s*)("[^"]*"|'[^']*'|[^\r\n,;}]+)"#, "$1•••"),
        // Adresses email.
        (r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}", "•••@•••"),
        // Dossier de l'utilisateur, sous Windows et macOS.
        (r#"(?i)([\\/]users[\\/]+)[^\\/\r\n"']+"#, "$1•••"),
    ]
    .into_iter()
    .map(|(motif, remplacement)| (Regex::new(motif).expect("motif"), remplacement))
    .collect()
});

/// Retire les secrets connus, avec et sans espaces, puis tout ce qui ressemble à un secret, une adresse email
/// ou le nom du dossier de l'utilisateur.
pub fn masquer(texte: &str, secrets: &[Secret]) -> String {
    let mut sortie = texte.to_string();
    for secret in secrets {
        let valeur = secret.reveler();
        let serree: String = valeur.chars().filter(|c| !c.is_whitespace()).collect();
        for forme in [valeur, serree.as_str()] {
            if forme.chars().count() >= 4 {
                sortie = sortie.replace(forme, MASQUE);
            }
        }
    }
    for (motif, remplacement) in FORMES.iter() {
        sortie = motif.replace_all(&sortie, *remplacement).into_owned();
    }
    sortie
}

struct Interieur {
    fichier: Option<File>,
    secrets: Vec<Secret>,
}

/// Fichier tournant : 1 Mo, trois anciens gardés.
pub struct Journal {
    chemin: PathBuf,
    interieur: Mutex<Interieur>,
}

impl Journal {
    pub fn ouvrir(chemin: &Path) -> Self {
        let fichier = OpenOptions::new().create(true).append(true).open(chemin).ok();
        Self { chemin: chemin.into(), interieur: Mutex::new(Interieur { fichier, secrets: Vec::new() }) }
    }

    /// Valeurs à ne jamais écrire. À rappeler quand une clé change.
    pub fn proteger(&self, secrets: Vec<Secret>) {
        self.interieur.lock().unwrap_or_else(PoisonError::into_inner).secrets = secrets;
    }

    /// Ferme le fichier, pour pouvoir l'effacer (DON-3). Plus rien n'est écrit ensuite.
    pub fn fermer(&self) {
        self.interieur.lock().unwrap_or_else(PoisonError::into_inner).fichier = None;
    }

    pub fn info(&self, message: &str) {
        self.ecrire("INFO", message);
    }

    pub fn erreur(&self, message: &str) {
        self.ecrire("ERREUR", message);
    }

    fn ecrire(&self, niveau: &str, message: &str) {
        let mut interieur = self.interieur.lock().unwrap_or_else(PoisonError::into_inner);
        let message = masquer(message, &interieur.secrets).replace(['\r', '\n'], " ");
        let ligne = format!("{} {niveau} {message}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
        let plein = interieur.fichier.as_ref().and_then(|f| f.metadata().ok()).is_some_and(|m| m.len() > TAILLE_MAX);
        if plein {
            interieur.fichier = None;
            self.tourner();
            interieur.fichier = OpenOptions::new().create(true).append(true).open(&self.chemin).ok();
        }
        if let Some(fichier) = &mut interieur.fichier {
            // Un journal impossible à écrire ne doit rien arrêter.
            let _ = fichier.write_all(ligne.as_bytes());
        }
    }

    /// Décale les anciens fichiers. Si un renommage échoue, le journal continue dans le même fichier (B154).
    fn tourner(&self) {
        let ancien = |n: usize| {
            let mut nom = self.chemin.clone().into_os_string();
            nom.push(format!(".{n}"));
            PathBuf::from(nom)
        };
        let attente = ancien(0);
        if std::fs::rename(&self.chemin, &attente).is_err() {
            return;
        }
        for n in (1..ANCIENS).rev() {
            let _ = std::fs::rename(ancien(n), ancien(n + 1));
        }
        let _ = std::fs::rename(attente, ancien(1));
    }

    /// Dernières lignes, masquées.
    pub fn fin(&self, lignes: usize) -> String {
        let secrets = self.interieur.lock().unwrap_or_else(PoisonError::into_inner).secrets.clone();
        let mut octets = Vec::new();
        if let Ok(mut f) = File::open(&self.chemin) {
            let taille = f.metadata().map_or(0, |m| m.len());
            let _ = f.seek(SeekFrom::Start(taille.saturating_sub(64_000)));
            let _ = f.read_to_end(&mut octets);
        }
        let texte = String::from_utf8_lossy(&octets);
        let toutes: Vec<&str> = texte.lines().collect();
        masquer(&toutes[toutes.len().saturating_sub(lignes)..].join("\n"), &secrets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b54_b55_sec5_rien_de_secret_ne_reste() {
        let secret = Secret::nouveau("abcd efgh ijkl mnop");
        let lignes = [
            "SMTP_MOT_DE_PASSE=abcd efgh ijkl mnop",
            "essai abcdefghijklmnop refusé",
            "'password': 'motsecret un'",
            "mot de passe : motsecret deux",
            "Authorization: Bearer motsecret.trois",
            "https://jeton:motsecret@exemple.test/x",
            "https://exemple.test/api?key=motsecret&a=1",
            "github_pat_motsecret123 ghp_motsecret123 sk-ant-motsecret ntn_motsecret",
            "envoi à motsecret@exemple.test",
            r"C:\Users\motsecret\AppData\Roaming et C:/Users/motsecret/x et /Users/motsecret/Library",
        ];
        let sortie = masquer(&lignes.join("\n"), &[secret]);
        for interdit in ["abcd", "mnop", "motsecret"] {
            assert!(!sortie.contains(interdit), "{interdit} dans\n{sortie}");
        }
        assert!(sortie.contains("a=1") && sortie.contains("AppData") && sortie.contains("exemple.test/x"));
        assert_eq!(sortie.lines().count(), lignes.len());
    }

    #[test]
    fn b154_le_journal_tourne_et_continue() {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("app.log");
        let journal = Journal::ouvrir(&chemin);
        let long = "x".repeat(50_000);
        for _ in 0..90 {
            journal.info(&long);
        }
        journal.erreur("dernière ligne\nsur deux");
        assert!(journal.fin(1).ends_with("ERREUR dernière ligne sur deux"));
        for n in 1..=3 {
            assert!(d.path().join(format!("app.log.{n}")).exists(), "app.log.{n}");
        }
        assert!(!d.path().join("app.log.4").exists());
    }

    #[test]
    fn sec2_un_secret_n_atteint_jamais_le_fichier() {
        let d = tempfile::tempdir().unwrap();
        let journal = Journal::ouvrir(&d.path().join("app.log"));
        journal.proteger(vec![Secret::nouveau("valeur-temoin")]);
        journal.erreur("échec avec valeur-temoin");
        assert!(!std::fs::read_to_string(d.path().join("app.log")).unwrap().contains("valeur-temoin"));
    }
}
