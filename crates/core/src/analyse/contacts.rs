//! Téléphones et emails affichés sur un site. Ils sont montrés dans la fiche, jamais enregistrés à la place de
//! ceux d'OpenStreetMap ou de l'utilisateur.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::analyse::page::Faits;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contacts {
    pub telephones: Vec<String>,
    pub emails: Vec<String>,
}

impl Contacts {
    pub(crate) fn en_phrases(&self) -> Vec<String> {
        let phrase = |quoi: &str, liste: &[String]| {
            (!liste.is_empty()).then(|| format!("{quoi} sur le site : {}.", liste.join(", ")))
        };
        [phrase("Téléphone affiché", &self.telephones), phrase("Email affiché", &self.emails)]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// Chiffres d'un numéro français, écrits `04 77 00 00 00`. Rien si ce n'en est pas un.
fn telephone(brut: &str) -> Option<String> {
    let chiffres: String = brut.chars().filter(char::is_ascii_digit).collect();
    let national = match chiffres.strip_prefix("0033").or_else(|| chiffres.strip_prefix("33")) {
        Some(reste) if reste.trim_start_matches('0').len() == 9 => format!("0{}", reste.trim_start_matches('0')),
        _ => chiffres,
    };
    let valable = national.len() == 10 && national.starts_with('0') && !national.starts_with("00");
    valable.then(|| {
        let paires: Vec<&str> = (0..5).map(|i| &national[2 * i..2 * i + 2]).collect();
        paires.join(" ")
    })
}

/// Trois de chaque au plus, dans l'ordre de la page. Les liens passent avant le texte.
pub(crate) fn trouver(f: &Faits) -> Contacts {
    static NUMERO: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:\+33|0033|\b0)\s?(?:\(0\)\s?)?[1-9](?:[\s.\-/]?\d{2}){4}\b").expect("motif"));
    static EMAIL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[a-z0-9._%+-]+@[a-z0-9-]+(?:\.[a-z0-9-]+)*\.[a-z]{2,10}\b").expect("motif"));
    const EXEMPLES: [&str; 8] =
        ["example.", "exemple.", "domain.", "domaine.", "wixpress.com", "sentry", "@2x", "votre"];
    let mut contacts = Contacts::default();
    let mut ajouter = |liste: fn(&mut Contacts) -> &mut Vec<String>, valeur: String| {
        let liste = liste(&mut contacts);
        if liste.len() < 3 && !liste.contains(&valeur) {
            liste.push(valeur);
        }
    };
    let liens = |schema: &'static str| {
        f.liens.iter().filter_map(move |l| {
            let adresse = l.href.to_lowercase();
            adresse.strip_prefix(schema).map(|a| a.split('?').next().unwrap_or_default().trim().to_string())
        })
    };
    let numeros = NUMERO.find_iter(&f.texte).map(|m| m.as_str().to_string());
    for numero in liens("tel:").chain(numeros).filter_map(|n| telephone(&n)) {
        ajouter(|c| &mut c.telephones, numero);
    }
    let emails = EMAIL.find_iter(&f.texte_min).map(|m| m.as_str().to_string());
    let valable = |e: &String| {
        EMAIL.find(e).is_some_and(|m| m.as_str() == e)
            && !EXEMPLES.iter().any(|x| e.contains(x))
            && ![".png", ".jpg", ".webp", ".svg"].iter().any(|x| e.ends_with(x))
    };
    for email in liens("mailto:").chain(emails).filter(valable) {
        ajouter(|c| &mut c.emails, email);
    }
    contacts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contacts_affiches_sur_la_page() {
        let f = Faits::lire(
            "<a href='mailto:Bonjour@Atelier.test?subject=x'>Écrire</a><a href='tel:+33 (0)4.77.11.22.33'>Appeler</a>
             <p>Tél. 04 77 11 22 33 ou 06-01-02-03-04, SIRET 12345678901234, 42000. info@example.com logo@2x.png</p>",
        );
        let c = trouver(&f);
        assert_eq!(c.telephones, ["04 77 11 22 33", "06 01 02 03 04"]);
        assert_eq!(c.emails, ["bonjour@atelier.test"]);
        assert_eq!(c.en_phrases()[1], "Email affiché sur le site : bonjour@atelier.test.");
        assert!(trouver(&Faits::lire("<p>rien</p>")).en_phrases().is_empty());
    }
}
