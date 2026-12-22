//! Contrôle du paquet et du dépôt (DIST-1 à DIST-4, DIST-7).
//!
//! Un message d'échec donne le fichier et le type de donnée, jamais la valeur trouvée.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::bytes::Regex;

/// Archives ouvertes les unes dans les autres.
const PROFONDEUR: u8 = 3;
/// Au-delà, le contenu d'une archive est suspect.
const TAILLE_MAX: u64 = 500_000_000;

/// Secrets reconnus dans tous les fichiers, binaires compris.
static SECRETS: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
    [
        ("clé API Anthropic", r"sk-ant-[A-Za-z0-9_\-]{20,}"),
        ("token Notion", r"\bntn_[A-Za-z0-9_\-]{20,}"),
        ("token Notion", r"\bsecret_[A-Za-z0-9]{20,}"),
        ("token GitHub", r"github_pat_[A-Za-z0-9_]{20,}"),
        ("token GitHub", r"\bgh[pousr]_[A-Za-z0-9]{20,}"),
        ("clé Google", r"\bAIza[A-Za-z0-9_\-]{30,}"),
        ("clé privée", r"-----BEGIN [A-Z ]*PRIVATE KEY-----\s+[A-Za-z0-9+/=]{20,}"),
        ("clé de signature", r"untrusted comment: rsign encrypted secret key\s+[A-Za-z0-9+/=]{20,}"),
        ("clé de signature", r"dW50cnVzdGVkIGNvbW1lbnQ6IHJzaWduIGVuY3J5cHRlZCBzZWNyZXQga2V5[A-Za-z0-9+/=]{20,}"),
    ]
    .map(|(nom, motif)| (nom, Regex::new(motif).expect("motif")))
    .into()
});

/// Mots de passe, cherchés dans les textes seulement : quatre groupes de quatre lettres existent par hasard
/// dans des binaires.
static MOTS_DE_PASSE: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"(?im)^\s*(?:export\s+)?SMTP_(?:PASSWORD|PASS|MOT_DE_PASSE)\s*=\s*[^\s#][^\r\n]{3,}",
        r#"(?i)(?:pass|mot de passe|smtp)[^\r\n]{0,40}[=:]\s*["'`]?[a-z]{4} [a-z]{4} [a-z]{4} [a-z]{4}\b"#,
    ]
    .map(|motif| Regex::new(motif).expect("motif"))
    .into()
});

/// Marques des fausses clés, tolérées dans les tests du dépôt.
const FAUSSES: [&str; 6] = ["FAUX", "factice", "abcd efgh ijkl mnop", "abcdefghijklmnop", "{MOT_DE_PASSE}", "…"];

/// Fichiers refusés partout, même dans une archive (DIST-3).
fn est_interdit(chemin: &str) -> bool {
    let chemin = chemin.replace('\\', "/").to_lowercase();
    let nom = chemin.rsplit('/').next().unwrap_or_default();
    let dossiers = || chemin.split('/').rev().skip(1);
    (nom.starts_with(".env") && nom != ".env.example")
        || [".sqlite3", ".sqlite", ".db", ".log", ".key", ".pem"].iter().any(|fin| nom.ends_with(fin))
        || ["inventaire.md", "config.json", "identifiants-equipe.txt"].contains(&nom)
        || dossiers().any(|d| ["data", "ebwebview", "user data"].contains(&d))
}

/// Une raison de refuser. N'affiche jamais la valeur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refus {
    pub fichier: String,
    pub raison: String,
}

impl std::fmt::Display for Refus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} : {}", self.fichier, self.raison)
    }
}

/// Valeurs de l'équipe, gardées hors du dépôt.
pub struct Identifiants(Vec<Vec<Vec<u8>>>);

impl Identifiants {
    /// Une valeur par ligne. Les lignes vides et celles qui commencent par `#` sont ignorées.
    /// Une liste vide est une erreur : le contrôle ne servirait à rien.
    pub fn lire(texte: &str) -> Result<Self, String> {
        let valeurs: Vec<String> = texte
            .lines()
            .map(|l| l.trim().to_lowercase())
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .flat_map(|v| {
                // Un identifiant Notion s'écrit avec ou sans tirets.
                let serre = v.replace('-', "");
                if serre == v { vec![v] } else { vec![v, serre] }
            })
            .collect();
        if valeurs.is_empty() {
            return Err("la liste des identifiants de l'équipe est absente ou vide".into());
        }
        if valeurs.iter().any(|v| v.chars().count() < 4) {
            return Err("un identifiant de l'équipe fait moins de 4 caractères".into());
        }
        Ok(Self(
            valeurs
                .iter()
                .map(|v| vec![v.as_bytes().to_vec(), v.encode_utf16().flat_map(u16::to_le_bytes).collect()])
                .collect(),
        ))
    }

    fn dans(&self, minuscules: &[u8]) -> Option<usize> {
        self.0.iter().position(|formes| formes.iter().any(|f| contient(minuscules, f)))
    }
}

fn contient(foin: &[u8], aiguille: &[u8]) -> bool {
    let Some((premier, reste)) = aiguille.split_first() else { return false };
    let mut debut = 0;
    while let Some(i) = foin[debut..].iter().position(|o| o == premier) {
        debut += i + 1;
        if foin[debut..].starts_with(reste) {
            return true;
        }
    }
    false
}

/// Texte UTF-16 ramené à un octet par caractère, pour les deux alignements possibles.
fn en_octets_simples(contenu: &[u8], decalage: usize) -> Vec<u8> {
    let (paires, _) = contenu.get(decalage..).unwrap_or_default().as_chunks::<2>();
    paires.iter().map(|[bas, haut]| if *haut == 0 { *bas } else { b'\n' }).collect()
}

fn est_un_texte(contenu: &[u8]) -> bool {
    !contenu.iter().take(8000).any(|o| *o == 0) && std::str::from_utf8(contenu).is_ok()
}

pub struct Controle {
    identifiants: Identifiants,
    /// Dans un dépôt, les fausses clés des tests portent une marque. Dans un paquet, rien n'est toléré.
    tolere_les_fausses: bool,
}

impl Controle {
    pub fn du_paquet(identifiants: Identifiants) -> Self {
        Self { identifiants, tolere_les_fausses: false }
    }

    pub fn du_depot(identifiants: Identifiants) -> Self {
        Self { identifiants, tolere_les_fausses: true }
    }

    /// Un paquet déballé. `autorises` est la liste exacte de ses fichiers.
    pub fn paquet(&self, dossier: &Path, autorises: &[&str]) -> std::io::Result<Vec<Refus>> {
        let mut refus = Vec::new();
        let fichiers = fichiers(dossier)?;
        if fichiers.is_empty() {
            refus.push(Refus { fichier: dossier.display().to_string(), raison: "aucun fichier à contrôler".into() });
        }
        for chemin in fichiers {
            let nom = relatif(dossier, &chemin);
            if nom.to_lowercase().contains("publier") {
                refus.push(Refus { fichier: nom.clone(), raison: "script de publication".into() });
            }
            if !autorises.contains(&nom.as_str()) {
                refus.push(Refus { fichier: nom.clone(), raison: "fichier non prévu dans le paquet".into() });
            }
            self.examiner(&nom, &std::fs::read(&chemin)?, 0, &mut refus);
        }
        Ok(refus)
    }

    /// Des fichiers d'un dépôt, donnés par leur chemin.
    pub fn depot(&self, racine: &Path, chemins: &[PathBuf]) -> std::io::Result<Vec<Refus>> {
        let mut refus = Vec::new();
        for chemin in chemins {
            let complet = racine.join(chemin);
            // Un fichier retiré du dossier mais pas encore de git.
            if complet.is_file() {
                self.examiner(&chemin.to_string_lossy().replace('\\', "/"), &std::fs::read(complet)?, 0, &mut refus);
            }
        }
        Ok(refus)
    }

    fn examiner(&self, nom: &str, contenu: &[u8], profondeur: u8, refus: &mut Vec<Refus>) {
        let mut refuser = |raison: String| refus.push(Refus { fichier: nom.to_string(), raison });
        if est_interdit(nom) {
            refuser("fichier interdit".into());
        }
        if contenu.starts_with(b"SQLite format 3\0") {
            refuser("base SQLite".into());
        }
        // Les noms de fichiers comptent aussi.
        let mut minuscules = nom.to_lowercase().into_bytes();
        minuscules.push(b'\n');
        minuscules.extend(contenu.to_ascii_lowercase());
        if let Some(rang) = self.identifiants.dans(&minuscules) {
            refuser(format!("identifiant de l'équipe n° {}", rang + 1));
        }
        let vues = [contenu.to_vec(), en_octets_simples(contenu, 0), en_octets_simples(contenu, 1)];
        for (quoi, motif) in SECRETS.iter() {
            let trouve = |vue: &Vec<u8>| motif.find_iter(vue).any(|m| !self.est_fausse(m.as_bytes()));
            if vues.iter().any(trouve) {
                refuser((*quoi).to_string());
            }
        }
        if est_un_texte(contenu) {
            for motif in MOTS_DE_PASSE.iter() {
                if motif.find_iter(contenu).any(|m| !self.est_fausse(m.as_bytes())) {
                    refuser("mot de passe SMTP".into());
                }
            }
        }
        self.ouvrir(nom, contenu, profondeur, refus);
    }

    fn est_fausse(&self, valeur: &[u8]) -> bool {
        self.tolere_les_fausses && FAUSSES.iter().any(|f| contient(valeur, f.as_bytes()))
    }

    /// Regarde dans les archives zip et gzip.
    fn ouvrir(&self, nom: &str, contenu: &[u8], profondeur: u8, refus: &mut Vec<Refus>) {
        let zip = contenu.starts_with(b"PK\x03\x04");
        let gzip = contenu.starts_with(&[0x1f, 0x8b, 0x08]);
        if !zip && !gzip {
            return;
        }
        let refuser = |raison: &str| Refus { fichier: nom.to_string(), raison: raison.into() };
        if profondeur >= PROFONDEUR {
            refus.push(refuser("trop d'archives emboîtées"));
            return;
        }
        if gzip {
            let mut interieur = Vec::new();
            match flate2::read::MultiGzDecoder::new(contenu).take(TAILLE_MAX).read_to_end(&mut interieur) {
                Ok(_) => self.examiner(&format!("{nom}!contenu"), &interieur, profondeur + 1, refus),
                Err(_) => refus.push(refuser("archive illisible")),
            }
            return;
        }
        let Ok(mut archive) = zip::ZipArchive::new(std::io::Cursor::new(contenu)) else {
            refus.push(refuser("archive illisible"));
            return;
        };
        for i in 0..archive.len() {
            let mut interieur = Vec::new();
            let lu = archive.by_index(i).map_err(drop).and_then(|fichier| {
                let chemin = format!("{nom}!{}", String::from_utf8_lossy(fichier.name_raw()));
                fichier.take(TAILLE_MAX).read_to_end(&mut interieur).map(|_| chemin).map_err(drop)
            });
            match lu {
                Ok(chemin) => self.examiner(&chemin, &interieur, profondeur + 1, refus),
                Err(()) => refus.push(refuser("archive illisible")),
            }
        }
    }
}

fn relatif(racine: &Path, chemin: &Path) -> String {
    chemin.strip_prefix(racine).unwrap_or(chemin).to_string_lossy().replace('\\', "/")
}

/// Tous les fichiers d'un dossier, dans l'ordre alphabétique.
fn fichiers(dossier: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut trouves = Vec::new();
    let mut a_voir = vec![dossier.to_path_buf()];
    while let Some(dossier) = a_voir.pop() {
        for entree in std::fs::read_dir(dossier)? {
            let chemin = entree?.path();
            if chemin.is_dir() { a_voir.push(chemin) } else { trouves.push(chemin) }
        }
    }
    trouves.sort();
    Ok(trouves)
}
