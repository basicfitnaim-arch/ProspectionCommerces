//! `controle paquet <dossier>`, `controle paquet-mac <dossier>` ou `controle depot`.
//!
//! La liste des identifiants de l'équipe vient de la variable `IDENTIFIANTS_EQUIPE`, sinon du fichier
//! `identifiants-equipe.txt`, qui n'est jamais dans le dépôt.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use prospection_controle::{Controle, Identifiants};

const AUTORISES: &str = include_str!("../fichiers-autorises.txt");
const AUTORISES_MAC: &str = include_str!("../fichiers-autorises-mac.txt");

fn identifiants() -> Result<Identifiants, String> {
    let texte = std::env::var("IDENTIFIANTS_EQUIPE").ok().filter(|t| !t.trim().is_empty());
    Identifiants::lire(&texte.or_else(|| std::fs::read_to_string("identifiants-equipe.txt").ok()).unwrap_or_default())
}

/// Fichiers suivis par git et fichiers nouveaux qui ne sont pas ignorés.
fn fichiers_de_git() -> Result<Vec<PathBuf>, String> {
    let sortie = Command::new("git")
        .args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"])
        .output()
        .map_err(|e| format!("git ne répond pas : {e}"))?;
    if !sortie.status.success() {
        return Err("ce dossier n'est pas un dépôt git".into());
    }
    let noms = String::from_utf8_lossy(&sortie.stdout);
    Ok(noms.split('\0').filter(|n| !n.is_empty()).map(PathBuf::from).collect())
}

fn travailler() -> Result<bool, String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let lecture = |e: std::io::Error| format!("lecture impossible : {e}");
    let refus = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [genre @ ("paquet" | "paquet-mac"), dossier] => {
            let liste = if genre == "paquet" { AUTORISES } else { AUTORISES_MAC };
            let autorises: Vec<&str> =
                liste.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
            Controle::du_paquet(identifiants()?).paquet(Path::new(dossier), &autorises).map_err(lecture)?
        }
        ["depot"] => Controle::du_depot(identifiants()?).depot(Path::new("."), &fichiers_de_git()?).map_err(lecture)?,
        _ => return Err("usage : controle paquet <dossier> | controle paquet-mac <dossier> | controle depot".into()),
    };
    for r in &refus {
        eprintln!("REFUSÉ  {r}");
    }
    Ok(refus.is_empty())
}

fn main() -> ExitCode {
    match travailler() {
        Ok(true) => {
            println!("Contrôle réussi : aucun secret, aucun identifiant de l'équipe, aucun fichier imprévu.");
            ExitCode::SUCCESS
        }
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("Contrôle impossible : {message}.");
            ExitCode::from(2)
        }
    }
}
