//! Adresses postales : les écrire, les relire, en retirer le numéro.

use std::sync::LazyLock;

use regex::Regex;

/// Numéro en tête : `12`, `12 bis`, `12B`, `10-12`, `10/12`. Un nombre du nom de la rue n'en est pas un (B76).
static NUMERO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(\d+(?:\s?(?:bis|ter|quater)\b|\s?[a-z]\b)?(?:\s?[-/,;]\s?\d+(?:\s?(?:bis|ter|quater)\b|\s?[a-z]\b)?)*)[\s,]+(\D.*|\d+\s*(?:er|e|ème)\b.*)$")
        .expect("motif")
});

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Adresse {
    pub numero: String,
    pub rue: String,
    pub code_postal: String,
    pub ville: String,
}

/// Sépare le numéro et la rue.
pub fn numero_et_rue(texte: &str) -> (String, String) {
    let texte = texte.trim();
    match NUMERO.captures(texte) {
        Some(m) => (m[1].trim().to_string(), m[2].trim().to_string()),
        None => (String::new(), texte.to_string()),
    }
}

impl Adresse {
    /// `12 Rue Jacquard, 42000 Saint-Étienne`. Les parties absentes disparaissent avec leur séparateur.
    pub fn ecrire(&self) -> String {
        let joindre = |a: &str, b: &str| [a, b].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
        let rue = joindre(&self.numero, &self.rue);
        let ville = joindre(&self.code_postal, &self.ville);
        [rue, ville].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b76_les_nombres_du_nom_de_la_rue_restent() {
        for (texte, numero, rue) in [
            ("12 Rue du 11 Novembre", "12", "Rue du 11 Novembre"),
            ("12 bis Rue Jacquard", "12 bis", "Rue Jacquard"),
            ("12B Rue Jacquard", "12B", "Rue Jacquard"),
            ("10-12 Cours Fauriel", "10-12", "Cours Fauriel"),
            ("Rue du 8 Mai 1945", "", "Rue du 8 Mai 1945"),
            ("Place du 14 Juillet", "", "Place du 14 Juillet"),
            ("", "", ""),
        ] {
            assert_eq!(numero_et_rue(texte), (numero.to_string(), rue.to_string()), "{texte}");
        }
    }
}
