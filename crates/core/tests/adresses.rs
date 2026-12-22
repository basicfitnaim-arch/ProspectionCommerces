//! ANO-1 et ANO-2 : l'app ne connaît que les adresses de cette liste. Une adresse de plus doit être décidée ici.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Services que l'app appelle, chacun à la demande de l'utilisateur.
const APPELES: [&str; 7] = [
    "nominatim.openstreetmap.org",
    "download.geofabrik.de",
    "tile.openstreetmap.org",
    "api.notion.com",
    "api.anthropic.com",
    "www.googleapis.com", // Mesure de vitesse, avec la clé de l'utilisateur.
    "github.com",         // Page des versions, au clic.
];

/// Adresses écrites, reconnues ou ouvertes dans le navigateur, jamais appelées par l'app.
const CITES: [&str; 12] = [
    "www.openstreetmap.org",
    "www.google.com",
    "www.facebook.com",
    "facebook.com",
    "www.instagram.com",
    "instagram.com",
    "x.com",
    "www.notion.so",
    "app.notion.com",
    "tuiles.localhost",
    "ipc.localhost",
    "www.w3.org",
];

fn fichiers(dossier: &Path, sortie: &mut Vec<PathBuf>) {
    for entree in std::fs::read_dir(dossier).into_iter().flatten().flatten() {
        let chemin = entree.path();
        let nom = entree.file_name().to_string_lossy().into_owned();
        if chemin.is_dir() {
            if !matches!(nom.as_str(), "vendor" | "node_modules" | "dist" | "tests") {
                fichiers(&chemin, sortie);
            }
        } else if ["rs", "js", "ts", "svelte", "html"].iter().any(|e| chemin.extension().is_some_and(|x| x == *e))
            && !matches!(nom.as_str(), "tests.rs" | "essais.rs" | "essai_pbf.rs" | "faux.rs" | "simule.ts")
            && !nom.contains(".test.")
        {
            sortie.push(chemin);
        }
    }
}

fn hotes(texte: &str) -> BTreeSet<String> {
    let suites = texte.split("https://").skip(1).chain(texte.split("http://").skip(1));
    suites
        .map(|s| s.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')).collect::<String>())
        .filter(|h| h.contains('.') && !h.ends_with('.'))
        .collect()
}

#[test]
fn ano1_ano2_aucune_adresse_inconnue_dans_le_code() {
    let racine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut liste = Vec::new();
    for dossier in ["crates/core/src", "crates/app/src", "front/src"] {
        let avant = liste.len();
        fichiers(&racine.join(dossier), &mut liste);
        assert!(liste.len() > avant, "aucun fichier lu dans {dossier}");
    }
    assert!(liste.iter().any(|c| c.ends_with("App.svelte")), "l'interface n'est pas contrôlée");
    let (mut inconnues, mut vues) = (Vec::new(), BTreeSet::new());
    for chemin in liste {
        let texte = std::fs::read_to_string(&chemin).unwrap_or_default();
        // Les tests d'un module sont à la fin de son fichier. Les commentaires ne sont pas des appels.
        let code = texte.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
        let code: String = code.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        for hote in hotes(&code) {
            vues.insert(hote.clone());
            let essai = hote.ends_with(".test") || hote.starts_with("127.");
            if !essai && !APPELES.contains(&hote.as_str()) && !CITES.contains(&hote.as_str()) {
                inconnues.push(format!("{} : {hote}", chemin.display()));
            }
        }
    }
    assert!(inconnues.is_empty(), "{inconnues:#?}");
    for appele in APPELES {
        assert!(vues.contains(appele), "{appele} n'est plus appelé : retirez-le de la liste");
    }
}
