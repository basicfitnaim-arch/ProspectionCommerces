//! Priorité de 0 à 100. Elle n'est plus affichée : elle départage les commerces de même potentiel (P5).

use std::sync::LazyLock;

use regex::Regex;

use crate::analyse::EtatSite;
use crate::base::commerces::Commerce;

const VITRINES: [&str; 6] = ["boutiques", "restaurants", "beaute", "artisans", "loisirs", "hebergement"];

/// Note et raison sur une ligne. Ne lit ni le réseau, ni la base, ni la date.
pub fn calculer(c: &Commerce) -> (i64, String) {
    if c.gone {
        return (0, "N'apparaît plus dans OpenStreetMap (fermé ou déplacé ?)".into());
    }
    if c.is_chain {
        let marque = if c.brand.is_empty() { "chaîne" } else { &c.brand };
        return (2, format!("Enseigne nationale ({marque}) : le site est géré par le siège"));
    }
    let (base, debut) = selon_l_etat(c);
    let (contact, suite) = if !c.phone.is_empty() {
        (10, "téléphone dispo")
    } else if !c.email.is_empty() {
        (3, "email seulement")
    } else {
        (-15, "pas de téléphone ni email (passer en boutique)")
    };
    let vitrine = c.site_state != Some(EtatSite::Correct) && VITRINES.contains(&c.category_group.as_str());
    let total = base + contact + if vitrine { 5 } else { 0 };
    (total.clamp(0, 100), format!("{debut} · {suite}"))
}

fn selon_l_etat(c: &Commerce) -> (i64, String) {
    let courts = |n: usize| c.problems.iter().take(n).map(|p| p.court.as_str()).collect::<Vec<_>>().join(", ");
    match c.site_state {
        Some(EtatSite::Casse) if c.problems.is_empty() => (85, "Site cassé".into()),
        Some(EtatSite::Casse) => (85, format!("Site cassé ({})", courts(1))),
        Some(EtatSite::NonVerifiable) => (30, "Site non vérifiable automatiquement (à regarder à la main)".into()),
        Some(EtatSite::Faible) => {
            let score = c.score.unwrap_or(50);
            let base = (50.0 + (70 - score).max(0) as f64 * 0.6).round() as i64;
            let suite = if c.problems.is_empty() { String::new() } else { format!(" : {}", courts(2)) };
            (base, format!("Site faible ({score}/100){suite}"))
        }
        Some(EtatSite::Correct) => {
            let score = c.score.unwrap_or(100);
            (((100 - score) as f64 * 0.4).round() as i64, format!("Site correct ({score}/100)"))
        }
        None if !c.website.is_empty() => (30, "Site pas encore analysé".into()),
        // Avec une adresse, l'état « non trouvé » veut dire que le site redirige vers un réseau social (B142).
        Some(EtatSite::NonTrouve) | None if !c.social.is_empty() || !c.website.is_empty() => {
            (75, "Pas de site, seulement une page sur les réseaux sociaux".into())
        }
        Some(EtatSite::NonTrouve) | None => (70, "Aucun site trouvé dans OSM (à vérifier)".into()),
    }
}

/// Libellé court d'une phrase d'analyse.
pub fn libelle_court(phrase: &str) -> String {
    static ANNEE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"« © (\d{4}) »").expect("motif"));
    static ERREUR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"erreur \((\d{3})").expect("motif"));
    const DEBUTS: [(&str, &str); 7] = [
        ("Aucun lien vers les mentions légales", "pas de mentions légales"),
        ("Pas de page ni de formulaire de contact", "pas de contact"),
        ("Ni carte ni réservation en ligne", "ni carte ni réservation"),
        ("La page d'accueil est très lourde", "page très lourde"),
        ("L'adresse ne mène pas à une page web", "pas une page web"),
        ("L'adresse du site indiquée est invalide", "adresse invalide"),
        ("Le lien du site indiqué dans les annuaires", "lien périmé dans OSM"),
    ];
    const MORCEAUX: [(&str, &str); 23] = [
        ("pas sécurisé", "pas de HTTPS"),
        ("certificat", "certificat invalide"),
        ("adapté aux téléphones", "pas adapté au mobile"),
        ("Flash", "utilise Flash"),
        ("cadres", "technique obsolète"),
        ("adresse gratuite", "adresse gratuite"),
        ("très lent", "très lent"),
        ("est lent", "lent"),
        ("presque pas de texte", "presque vide"),
        ("pas de titre", "pas de titre"),
        ("description", "pas de description"),
        ("cliquable", "pas de tél. cliquable"),
        ("jQuery", "technique ancienne"),
        ("Facebook", "page Facebook au lieu d'un site"),
        ("Instagram", "page Instagram au lieu d'un site"),
        ("erreur", "erreur"),
        ("n'existe plus", "domaine expiré"),
        ("ne répond pas", "ne répond pas"),
        ("injoignable", "injoignable"),
        ("en construction", "pas en ligne"),
        ("boucle", "redirections infinies"),
        ("autre domaine", "redirige ailleurs"),
        ("Aucun site indiqué", "aucun site"),
    ];
    if let Some((_, court)) = DEBUTS.iter().find(|(debut, _)| phrase.starts_with(debut)) {
        return (*court).into();
    }
    if let Some(m) = ANNEE.captures(phrase) {
        return format!("copyright de {}", &m[1]);
    }
    if let Some(m) = ERREUR.captures(phrase) {
        return format!("erreur {}", &m[1]);
    }
    match MORCEAUX.iter().find(|(morceau, _)| phrase.contains(morceau)) {
        Some((_, court)) => (*court).into(),
        None => phrase.chars().take(40).collect(),
    }
}
