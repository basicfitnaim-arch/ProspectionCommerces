//! DIST-4 : des paquets piégés avec de fausses valeurs. Chacun doit être refusé, et le paquet propre accepté.

use std::io::Write;
use std::path::Path;

use prospection_controle::{Controle, Identifiants, Refus};

const EXE: &str = "App.exe";

/// Fabriquée ici, pour qu'aucune forme de clé ne soit écrite dans le dépôt.
fn cle(prefixe: &str) -> String {
    format!("{prefixe}{}", "aB3dE5gH7j".repeat(4))
}

fn liste() -> Identifiants {
    Identifiants::lire("# équipe\nMaisonTest\nid-1234-abcd-5678\n").unwrap()
}

fn examiner(remplir: impl FnOnce(&Path)) -> Vec<Refus> {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join(EXE), b"MZ\x90\0binaire propre\0").unwrap();
    remplir(d.path());
    Controle::du_paquet(liste()).paquet(d.path(), &[EXE, "lisez.txt", "aide.zip", "donnees.gz"]).unwrap()
}

fn refuse(quoi: &str, remplir: impl FnOnce(&Path)) {
    let refus = examiner(remplir);
    assert!(refus.iter().any(|r| r.raison.contains(quoi)), "{quoi} : {refus:?}");
}

fn zip(nom: &str, contenu: &[u8]) -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    archive.start_file(nom, zip::write::SimpleFileOptions::default()).unwrap();
    archive.write_all(contenu).unwrap();
    archive.finish().unwrap().into_inner()
}

fn utf16(texte: &str) -> Vec<u8> {
    texte.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

#[test]
fn dist4_un_paquet_propre_passe() {
    let refus = examiner(|d| {
        std::fs::write(d.join("lisez.txt"), "Saint-Étienne et Lyon. Dans deux mois avec vous. sk-ant-court").unwrap();
        std::fs::write(d.join("aide.zip"), zip("aide/page.html", b"<p>Bonjour</p>")).unwrap();
    });
    assert_eq!(refus, []);
}

#[test]
fn dist4_une_cle_de_chaque_type() {
    let cas = [
        ("clé API Anthropic", cle("sk-ant-")),
        ("token Notion", cle("ntn_")),
        ("token Notion", cle("secret_")),
        ("token GitHub", cle("github_pat_")),
        ("token GitHub", cle("ghp_")),
        ("clé Google", cle("AIza")),
        ("clé privée", format!("-----BEGIN RSA {}-----\n{}", "PRIVATE KEY", cle(""))),
        ("mot de passe SMTP", format!("SMTP_{}=abcd efgh ijkl mnop", "PASSWORD")),
        ("mot de passe SMTP", format!("mot de passe {} abcd efgh ijkl mnop", ":")),
    ];
    for (quoi, valeur) in cas {
        refuse(quoi, |d| std::fs::write(d.join("lisez.txt"), format!("avant\n{valeur}\naprès")).unwrap());
    }
    // Dans un binaire, en UTF-8 puis en UTF-16, avec les deux alignements.
    for prefixe in [&b"MZ\0\x01"[..], b"MZ\0\x01\x02"] {
        refuse("token Notion", |d| {
            std::fs::write(d.join(EXE), [prefixe, b"\0", cle("ntn_").as_bytes(), b"\0"].concat()).unwrap();
        });
        refuse("token Notion", |d| {
            std::fs::write(d.join(EXE), [prefixe, &utf16(&cle("ntn_")), b"\0\0"].concat()).unwrap();
        });
    }
}

#[test]
fn dist4_un_identifiant_de_l_equipe() {
    refuse("identifiant de l'équipe", |d| std::fs::write(d.join(EXE), b"MZ\0\xffmaisonTEST\0").unwrap());
    refuse("identifiant de l'équipe", |d| {
        std::fs::write(d.join(EXE), [b"MZ\0", &utf16("MaisonTest")[..]].concat()).unwrap();
    });
    // Avec ou sans tirets.
    refuse("identifiant de l'équipe", |d| std::fs::write(d.join("lisez.txt"), "x id1234abcd5678 y").unwrap());
    // Dans une archive, puis dans une archive à l'intérieur d'une archive.
    refuse("identifiant de l'équipe", |d| {
        std::fs::write(d.join("aide.zip"), zip("a.txt", b"par MaisonTest")).unwrap();
    });
    refuse("identifiant de l'équipe", |d| {
        std::fs::write(d.join("aide.zip"), zip("b.zip", &zip("a.txt", b"par MaisonTest"))).unwrap();
    });
    refuse("identifiant de l'équipe", |d| {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(b"par MaisonTest").unwrap();
        std::fs::write(d.join("donnees.gz"), gz.finish().unwrap()).unwrap();
    });
}

#[test]
fn dist3_fichiers_interdits_et_imprevus() {
    refuse("fichier interdit", |d| std::fs::write(d.join(".env"), "").unwrap());
    refuse("fichier interdit", |d| std::fs::write(d.join("journal.log"), "").unwrap());
    refuse("fichier interdit", |d| {
        std::fs::create_dir(d.join("data")).unwrap();
        std::fs::write(d.join("data").join("x.txt"), "").unwrap();
    });
    refuse("fichier interdit", |d| std::fs::write(d.join("aide.zip"), zip("vieux/.env", b"")).unwrap());
    refuse("script de publication", |d| std::fs::write(d.join("publier.ps1"), "").unwrap());
    refuse("base SQLite", |d| std::fs::write(d.join("lisez.txt"), b"SQLite format 3\0suite").unwrap());
    refuse("fichier non prévu", |d| std::fs::write(d.join("surprise.txt"), "bonjour").unwrap());
    refuse("archive illisible", |d| std::fs::write(d.join("aide.zip"), b"PK\x03\x04abc").unwrap());
}

#[test]
fn dist2_sans_liste_d_identifiants_le_controle_echoue() {
    for vide in ["", "\n \n", "# rien\n"] {
        assert!(Identifiants::lire(vide).is_err());
    }
}

#[test]
fn dist2_le_message_ne_montre_jamais_la_valeur() {
    let valeur = cle("ntn_");
    let refus = examiner(|d| std::fs::write(d.join("lisez.txt"), format!("{valeur} MaisonTest")).unwrap());
    let message: String = refus.iter().map(ToString::to_string).collect();
    assert!(!message.contains(&valeur) && !message.to_lowercase().contains("maisontest"), "{message}");
}

#[test]
fn un_dossier_vide_n_est_pas_un_paquet_propre() {
    let d = tempfile::tempdir().unwrap();
    assert!(!Controle::du_paquet(liste()).paquet(d.path(), &[EXE]).unwrap().is_empty());
}
