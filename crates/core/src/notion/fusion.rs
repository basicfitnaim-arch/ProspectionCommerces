//! Que garder quand l'app et Notion n'ont pas la même valeur (OPT-6).
//!
//! Trois valeurs sont comparées : celle de l'app, celle de Notion, et la dernière lue ou écrite dans Notion.
//! La troisième dit qui a changé.
//!
//! - Rien n'a été saisi dans l'app : Notion l'emporte, sauf si sa case est vide.
//! - Une saisie de l'app attend : elle l'emporte, sauf si seul Notion a changé ce champ.
//! - « Ne pas contacter » l'emporte toujours, d'où qu'il vienne.

use crate::suivi::Statut;

/// Du plus prudent au moins prudent (B22).
fn prudence(statut: Statut) -> u8 {
    match statut {
        Statut::NePasContacter => 6,
        Statut::Client => 5,
        Statut::PasInteresse => 4,
        Statut::Interesse => 3,
        Statut::Relance => 2,
        Statut::Contacte => 1,
        Statut::AContacter => 0,
    }
}

pub fn plus_prudent(a: Statut, b: Statut) -> Statut {
    if prudence(b) > prudence(a) { b } else { a }
}

/// Statut à garder. `notion` est vide si la case l'est, ou si son libellé est inconnu.
pub fn statut(app: Statut, notion: Option<Statut>, dernier: Option<Statut>, saisie: bool) -> Statut {
    let Some(notion) = notion else { return app };
    if [app, notion].contains(&Statut::NePasContacter) {
        return Statut::NePasContacter;
    }
    if !saisie || dernier == Some(app) {
        notion
    } else if dernier == Some(notion) {
        app
    } else {
        // Les deux ont changé : un client ne redevient pas « Contacté » à cause d'un appel sans réponse.
        plus_prudent(app, notion)
    }
}

/// Texte à garder : rappel, potentiel, note. `dernier` est absent si l'app n'a encore rien lu.
pub fn texte(app: &str, notion: &str, dernier: Option<&str>, saisie: bool) -> String {
    let garde = if saisie {
        match dernier {
            Some(d) if d == notion => return app.into(),
            Some(d) if d == app => notion,
            _ => app,
        }
    } else {
        notion
    };
    // Une case vide n'efface rien.
    if garde.is_empty() { [app, notion].concat() } else { garde.into() }
}

/// Note à garder. Si les deux côtés ont écrit, les deux textes restent.
pub fn note(app: &str, notion: &str, dernier: Option<&str>, saisie: bool) -> String {
    let deux = saisie && !app.is_empty() && !notion.is_empty() && dernier != Some(app) && dernier != Some(notion);
    if deux && !app.contains(notion) && !notion.contains(app) {
        return format!("{app}\n{notion}");
    }
    if deux && notion.contains(app) {
        return notion.into();
    }
    texte(app, notion, dernier, saisie)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt6_toutes_les_combinaisons_de_statuts() {
        use Statut::NePasContacter;
        for app in Statut::TOUS {
            for saisie in [false, true] {
                assert_eq!(statut(app, None, Some(app), saisie), app, "une case vide n'efface rien");
            }
            for notion in Statut::TOUS {
                for dernier in [None].into_iter().chain(Statut::TOUS.map(Some)) {
                    for saisie in [false, true] {
                        let garde = statut(app, Some(notion), dernier, saisie);
                        let cas = format!("{app:?} {notion:?} {dernier:?} {saisie}");
                        if app == NePasContacter || notion == NePasContacter {
                            assert_eq!(garde, NePasContacter, "{cas}");
                        } else if !saisie {
                            assert_eq!(garde, notion, "{cas}");
                        } else if dernier == Some(notion) {
                            assert_eq!(garde, app, "B04 : une saisie en attente reste. {cas}");
                        } else {
                            assert!(garde == app || garde == notion, "{cas}");
                        }
                    }
                }
            }
        }
        assert_eq!(
            statut(Statut::Contacte, Some(Statut::Client), Some(Statut::AContacter), true),
            Statut::Client,
            "les deux ont changé"
        );
    }

    #[test]
    fn opt6_b04_textes() {
        for (app, notion, dernier, saisie, attendu) in [
            ("a", "b", None, false, "b"),
            ("a", "", None, false, "a"),
            ("", "b", None, false, "b"),
            ("a", "b", Some("b"), true, "a"),
            ("", "b", Some("b"), true, ""),
            ("a", "b", Some("a"), true, "b"),
            ("a", "b", Some("c"), true, "a"),
            ("a", "b", None, true, "a"),
            ("", "b", None, true, "b"),
            ("a", "", Some("a"), true, "a"),
            ("", "", None, true, ""),
        ] {
            assert_eq!(texte(app, notion, dernier, saisie), attendu, "{app:?} {notion:?} {dernier:?} {saisie}");
        }
    }

    #[test]
    fn b05_deux_notes_ecrites_en_meme_temps_restent() {
        assert_eq!(note("Voir Paul", "Fermé lundi", Some(""), true), "Voir Paul\nFermé lundi");
        assert_eq!(note("Voir Paul", "Voir Paul mardi", None, true), "Voir Paul mardi");
        assert_eq!(note("Voir Paul mardi", "Voir Paul", None, true), "Voir Paul mardi");
        assert_eq!(note("Voir Paul", "Ancienne", Some("Ancienne"), true), "Voir Paul");
        assert_eq!(note("Voir Paul", "Ancienne", Some("Voir Paul"), false), "Ancienne");
    }
}
