//! Contrôles du texte d'un brouillon. Seul un texte qui affirme que le commerce n'a pas de site bloque l'envoi (P8).

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::analyse::EtatSite;
use crate::base::commerces::Commerce;
use crate::temps;
use crate::texte::plier;

/// Un point à revoir dans un brouillon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Avertissement {
    pub code: String,
    pub texte: String,
    /// L'envoi est refusé tant que le texte n'est pas corrigé.
    pub bloquant: bool,
}

/// Au-delà, un constat risque de ne plus être vrai.
const ANALYSE_ANCIENNE_JOURS: f64 = 30.0;

fn motif(texte: &str) -> Regex {
    Regex::new(texte).expect("motif valable")
}

/// Toutes les façons de dire « vous n'avez pas de site ». Se lit sur un texte sans accents ni majuscules.
/// « Nous n'avons pas trouvé de site » ne correspond pas : « trouvé » n'est pas dans la liste des mots permis.
static SANS_SITE: LazyLock<Regex> = LazyLock::new(|| {
    let entre = r"(?:\W+(?:encore|eu|de|d|du|tout|un|son|votre|propre|vrai|veritable|actuellement|aujourd|hui|a|ce|jour|toujours|petit|simple))*";
    let adverbe = r"(?:(?:toujours|encore|actuellement|malheureusement)\W+)*";
    let site = r"\W+(?:sites?|pages?\W+web|presence\W+(?:en\W+ligne|web|sur\W+(?:internet|le\W+web)))\b";
    motif(&format!(
        r"\bn'(?:avez|a|ont|aviez|avait|y\W+a|existe)\W+{adverbe}(?:pas|aucune?|plus|jamais){entre}{site}|\bne\W+(?:possed|dispos)\w*\W+{adverbe}(?:pas|plus|(?:d')?aucune?){entre}{site}|\baucun\W+site\W+n'existe\b|\b(?:etes|est|restez|reste|travaillez|fonctionnez)\W+{adverbe}sans{site}|\babsence\W+de{site}"
    ))
});

/// Règles sur l'objet et le corps réunis : code, motif, texte affiché.
static REGLES: LazyLock<[(&str, Regex, &str); 6]> = LazyLock::new(|| {
    [
        ("pourcentage", motif(r"\d+\s?%"), "contient un pourcentage (promesse chiffrée ?)"),
        ("prix", motif(r"(?i)\d+\s?(€|euros?)"), "contient un prix"),
        ("desinscription", motif(r"(?i)\bSTOP\b|désinscri"), "contient déjà une mention de désinscription"),
        (
            "spam",
            motif(
                r"(?i)\b(gratuit\w*|offre spéciale|promo\w*|urgent\w*|exceptionnel\w*|garanti\w*|cliquez|100 ?%|meilleur prix|dernière chance|sans frais)\b",
            ),
            "mot souvent filtré comme spam",
        ),
        ("lien", motif(r"(?i)https?://|www\."), "contient un lien (augmente le risque de spam)"),
        ("ponctuation", motif(r"!{2,}|\?{2,}|€{2,}"), "ponctuation répétée"),
    ]
});

static MOTS: LazyLock<Regex> = LazyLock::new(|| motif(r"[A-Za-zÀ-ÿ]{4,}"));
static VARIABLE: LazyLock<Regex> = LazyLock::new(|| motif(r"\{\w+\}"));

/// Vrai si le texte dit que le commerce n'a pas de site.
pub fn affirme_sans_site(texte: &str) -> bool {
    SANS_SITE.is_match(&plier(texte))
}

/// Relit un brouillon.
pub fn controler(objet: &str, corps: &str, commerce: &Commerce) -> Vec<Avertissement> {
    let tout = format!("{objet}\n{corps}");
    let mut liste = Vec::new();
    let mut ajouter = |code: &str, texte: String, bloquant: bool| {
        liste.push(Avertissement { code: code.into(), texte, bloquant });
    };
    if affirme_sans_site(&tout) {
        ajouter(
            "affirme_sans_site",
            "affirme que le commerce n'a pas de site. Écrivez « nous n'avons pas trouvé de site à votre nom »".into(),
            true,
        );
    }
    for (code, motif, texte) in REGLES.iter() {
        if motif.is_match(&tout) {
            ajouter(code, (*texte).into(), false);
        }
    }
    if let Some(variable) = VARIABLE.find(&tout) {
        ajouter("variable", format!("contient encore la variable « {} »", variable.as_str()), false);
    }
    if corps.split_whitespace().count() > 220 {
        ajouter("corps_long", "email long (plus de 220 mots)".into(), false);
    }
    if objet.chars().count() > 70 {
        ajouter("objet_long", "objet long (plus de 70 caractères)".into(), false);
    }
    let crie = |mot: &str| mot.chars().all(char::is_uppercase);
    if objet.contains('!') || MOTS.find_iter(objet).any(|m| crie(m.as_str())) {
        ajouter("objet_majuscules", "objet en majuscules ou avec « ! » (risque de spam)".into(), false);
    }
    let sans_site = commerce.website.is_empty() || commerce.site_state == Some(EtatSite::NonTrouve);
    if sans_site && !plier(corps).contains("pas trouv") {
        ajouter("sans_precision", "ne précise pas « nous n'avons pas trouvé de site »".into(), false);
    }
    if !commerce.problems.is_empty()
        && let Some(jours) = commerce.analyzed_at.as_deref().and_then(temps::jours_depuis)
        && jours > ANALYSE_ANCIENNE_JOURS
    {
        let jours = jours as i64;
        ajouter(
            "analyse_ancienne",
            format!("site analysé il y a {jours} jours : relancez l'analyse avant d'écrire"),
            false,
        );
    }
    liste
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(objet: &str, corps: &str) -> Vec<String> {
        let commerce =
            Commerce { website: "https://a.test".into(), site_state: Some(EtatSite::Faible), ..Default::default() };
        controler(objet, corps, &commerce).into_iter().map(|a| a.code).collect()
    }

    #[test]
    fn p8_affirmer_l_absence_de_site_bloque() {
        for texte in [
            "Vous n'avez pas de site.",
            "vous n’avez aucun site",
            "Vous n'avez pas encore de site internet",
            "Votre commerce n'a pas de site",
            "vous n'avez toujours pas de vrai site",
            "Il n'y a pas de site à votre nom",
            "Vous ne disposez d'aucun site",
            "vous ne possédez pas de site web",
            "Vous êtes encore sans site",
            "L'absence de site vous prive de clients",
            "Vous n'avez pas de présence en ligne",
        ] {
            assert!(affirme_sans_site(texte), "{texte}");
            let avertissements = controler("Objet", texte, &Commerce::default());
            assert!(avertissements.iter().any(|a| a.bloquant), "{texte}");
        }
        for texte in [
            "Nous n'avons pas trouvé de site à votre nom.",
            "On n'a pas trouvé de site à votre nom",
            "Nous n'avons trouvé aucun site à votre nom",
            "Votre site n'a pas de version mobile",
            "Votre site n'affiche pas vos horaires",
            "Vous n'avez pas à refaire tout le site",
        ] {
            assert!(!affirme_sans_site(texte), "{texte}");
        }
    }

    #[test]
    fn regles_de_redaction() {
        let corps_long = "mot ".repeat(221);
        let objet_long = "a".repeat(71);
        for (objet, corps, attendu) in [
            ("Objet", "+30 % de clients", "pourcentage"),
            ("Objet", "pour 300 €", "prix"),
            ("Objet", "Répondez STOP", "desinscription"),
            ("Objet", "Une offre spéciale", "spam"),
            ("Objet", "Voir www.exemple.test", "lien"),
            ("Objet", "Vraiment ??", "ponctuation"),
            ("Objet", &corps_long, "corps_long"),
            (&objet_long, "Texte", "objet_long"),
            ("VOTRE vitrine", "Texte", "objet_majuscules"),
            ("Bonjour !", "Texte", "objet_majuscules"),
            ("Pour {prenom}", "Texte", "variable"),
        ] {
            assert!(codes(objet, corps).contains(&attendu.to_string()), "{attendu}");
        }
        assert!(codes("Un mot sur la FAQ", "Un texte simple et court.").is_empty());
        assert!(codes(&"a".repeat(70), &"mot ".repeat(220)).is_empty());
        let sans_site = controler("Objet", "Bonjour", &Commerce::default());
        assert_eq!((sans_site[0].code.as_str(), sans_site[0].bloquant), ("sans_precision", false));
    }
}
