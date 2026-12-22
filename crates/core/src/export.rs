//! Export CSV des commerces filtrés, lisible par Excel.

use rusqlite::Connection;

use crate::Res;
use crate::base::filtres::{Filtres, commerces};
use crate::reglages::Libelles;

const TITRES: [&str; 21] = [
    "Nom",
    "Catégorie",
    "Adresse",
    "Téléphone",
    "Email",
    "Site",
    "État du site",
    "Score",
    "Potentiel",
    "Raison du potentiel",
    "Priorité",
    "Pourquoi",
    "Statut",
    "Relancer le",
    "Rendez-vous",
    "Interlocuteur",
    "Note",
    "Problèmes",
    "Réseau social",
    "Lien OSM",
    "Source",
];

/// Un texte qui commence comme une formule reçoit une apostrophe : Excel l'affiche au lieu de l'exécuter (B72).
fn sans_formule(texte: &str) -> String {
    if texte.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{texte}") } else { texte.to_string() }
}

fn telephone(texte: &str) -> String {
    let reste = texte.strip_prefix('+').unwrap_or(texte);
    let vrai = !reste.is_empty() && reste.chars().all(|c| c.is_ascii_digit() || " .-/()".contains(c));
    if vrai && !texte.starts_with('-') { texte.to_string() } else { sans_formule(texte) }
}

fn cellule(texte: &str) -> String {
    if texte.contains([';', '"', '\r', '\n']) { format!("\"{}\"", texte.replace('"', "\"\"")) } else { texte.into() }
}

/// Texte complet du fichier : marque UTF-8, point-virgule, fins de ligne Windows.
pub fn csv(c: &Connection, filtres: &Filtres, libelles: &Libelles) -> Res<String> {
    let ligne = |cellules: Vec<String>| cellules.iter().map(|t| cellule(t)).collect::<Vec<_>>().join(";") + "\r\n";
    let mut sortie = String::from("\u{feff}");
    sortie += &ligne(TITRES.map(String::from).to_vec());
    for b in commerces(c, filtres)? {
        let problemes = b.problems.iter().map(|p| p.phrase.as_str()).collect::<Vec<_>>().join(" | ");
        let etat = b.site_state.map_or("", |e| e.texte());
        let score = b.score.map(|s| s.to_string()).unwrap_or_default();
        let osm = b.osm_url();
        sortie += &ligne(vec![
            sans_formule(&b.name),
            sans_formule(&b.category),
            sans_formule(&b.address),
            telephone(&b.phone),
            sans_formule(&b.email),
            sans_formule(&b.website),
            etat.into(),
            score,
            b.potentiel().texte().into(),
            sans_formule(&b.potential_reason),
            b.priority.to_string(),
            sans_formule(&b.priority_reason),
            sans_formule(libelles.de(b.status)),
            b.relance.unwrap_or_default(),
            b.rdv_at.unwrap_or_default(),
            sans_formule(&b.contact_name),
            sans_formule(&b.note),
            sans_formule(&problemes),
            sans_formule(&b.social),
            osm,
            "© contributeurs OpenStreetMap (ODbL)".into(),
        ]);
    }
    Ok(sortie)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::Base;
    use crate::base::commerces::DonneesOsm;
    use crate::base::commerces::tests::{ajouter, donnees};

    #[test]
    fn b72_osm9_aucune_formule_et_source_citee() {
        let (_d, base) = Base::d_essai();
        for (i, nom) in ["=HYPERLINK(\"http://x\")", "+A1", "-2", "@SUM(A1)", "Chez \"Paul\"; bar"].iter().enumerate() {
            let phone = if i == 0 { "+33 4 77 00 00 00" } else { "+cmd" };
            ajouter(&base, &DonneesOsm { phone: phone.into(), ..donnees(&format!("node/{i}"), nom) }, "Lyon");
        }
        let texte = base.lire(|c| csv(c, &Filtres::default(), &Libelles::default())).unwrap();
        assert!(texte.starts_with('\u{feff}') && texte.ends_with("\r\n"));
        for attendu in [
            "\"'=HYPERLINK(\"\"http://x\"\")\"",
            "'+A1;",
            "'-2;",
            "'@SUM(A1);",
            "\"Chez \"\"Paul\"\"; bar\";",
            ";+33 4 77 00 00 00;",
            ";'+cmd;",
        ] {
            assert!(texte.contains(attendu), "{attendu}");
        }
        assert_eq!(texte.matches("OpenStreetMap (ODbL)").count(), 5);
    }
}
