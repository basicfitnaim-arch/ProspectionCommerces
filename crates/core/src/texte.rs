//! Comparaison et nettoyage de textes.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Sans accents, en minuscules : « Épicerie » et « epicerie » deviennent égaux.
pub fn plier(texte: &str) -> String {
    let mut sortie = String::with_capacity(texte.len());
    for c in texte.nfd().filter(|c| !is_combining_mark(*c)) {
        match c {
            'œ' | 'Œ' => sortie.push_str("oe"),
            'æ' | 'Æ' => sortie.push_str("ae"),
            '’' | 'ʼ' => sortie.push('\''),
            _ => sortie.extend(c.to_lowercase()),
        }
    }
    sortie
}

/// Clé qui identifie une zone tapée par l'utilisateur : casse et espaces ne comptent pas.
pub fn cle_zone(zone: &str) -> String {
    zone.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Les `n` premiers caractères, sans couper un caractère en deux.
pub fn couper(texte: &str, n: usize) -> String {
    texte.chars().take(n).collect()
}

/// Vrai si le texte contient un caractère de contrôle ou un séparateur de ligne.
pub fn a_un_caractere_de_controle(texte: &str) -> bool {
    texte.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{85}'))
}

/// Mots d'un texte plié, sans ponctuation.
pub fn mots(texte: &str) -> Vec<String> {
    plier(texte).split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(String::from).collect()
}

/// `1 commerce`, `2 commerces`.
pub fn pluriel(nombre: usize, mot: &str) -> String {
    if nombre > 1 { format!("{nombre} {mot}s") } else { format!("{nombre} {mot}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plier_retire_accents_et_casse() {
        assert_eq!(plier("Épicerie du Marché"), "epicerie du marche");
        assert_eq!(plier("L’Œuf"), "l'oeuf");
        assert_eq!(cle_zone("  Saint-Étienne "), "saint-étienne");
        assert!(a_un_caractere_de_controle("a\u{2028}b"));
    }
}
