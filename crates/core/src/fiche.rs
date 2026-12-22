//! Fiche d'appel, offres et constat d'une page (P7, P10).
//!
//! Rien de ce qui est écrit ici ne doit être faux une fois dit au commerçant. Une phrase reprise de l'ancienne
//! app, ou un site pas encore regardé, ne donne donc aucun constat.

use serde::Serialize;

use crate::analyse::EtatSite;
use crate::base::commerces::Commerce;
use crate::potentiel::{SituationSite, situation};
use crate::reglages::Reglages;
use crate::texte::{mots, plier};
use crate::{Erreur, Res, temps};

/// La formule exacte pour une absence de site (P2).
pub const PAS_DE_SITE: &str = "Nous n'avons pas trouvé de site à votre nom.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fiche {
    pub accroche: String,
    /// Vide quand rien de sûr ne peut être dit.
    pub constat: String,
    pub question: String,
    /// Ce que l'utilisateur vend, avec ses mots. Vide s'il n'a rien écrit.
    pub offre: String,
    /// À faire avant d'appeler.
    pub avant: Vec<String>,
}

/// Offre à citer. L'absence de site ne compte que si aucun site possible n'attend une réponse.
pub fn offre<'a>(c: &Commerce, r: &'a Reglages) -> &'a str {
    let etat = match c.site_state {
        _ if c.website.is_empty() => c.site_possible.is_empty().then_some(EtatSite::NonTrouve),
        etat => etat.filter(|e| *e != EtatSite::NonTrouve),
    };
    r.offre(etat)
}

/// Vrai si l'utilisateur travaille sur la présence en ligne. Sinon, parler du site n'aurait pas de sens (ID-7).
pub fn parle_de_site(r: &Reglages) -> bool {
    const SUJETS: [&str; 14] = [
        "site",
        "sites",
        "web",
        "internet",
        "google",
        "ligne",
        "digital",
        "digitale",
        "numerique",
        "seo",
        "referencement",
        "ecommerce",
        "communication",
        "marketing",
    ];
    let o = &r.offres;
    let ecrit = [&r.activite, &o.pas_de_site, &o.casse, &o.faible, &o.correct].map(String::as_str).join(" ");
    let mots = mots(&plier(&ecrit));
    mots.is_empty() || mots.iter().any(|m| SUJETS.contains(&m.as_str()))
}

/// Problèmes que l'app a prouvés elle-même, deux au plus, les plus parlants d'abord.
pub fn constats(c: &Commerce) -> Vec<String> {
    if c.website.is_empty() || !matches!(c.site_state, Some(EtatSite::Casse | EtatSite::Faible)) {
        return Vec::new();
    }
    let mut prouves: Vec<_> = c.problems.iter().filter(|p| !p.code.is_empty()).collect();
    prouves.sort_by_key(|p| rang_a_dire(&p.code));
    prouves.into_iter().take(2).map(|p| phrase_entiere(&p.phrase)).collect()
}

/// Codes dans l'ordre où ils parlent le plus à un commerçant. Les autres suivent, dans l'ordre de l'analyse.
const A_DIRE: [&str; 31] = [
    "domaine_introuvable",
    "plus_de_site",
    "page_blanche",
    "erreur_http",
    "injoignable",
    "delai_depasse",
    "pas_une_page",
    "boucle",
    "tls",
    "adresse_invalide",
    "certificat",
    "https",
    "mobile",
    "flash",
    "restaurant",
    "copyright",
    "telephone",
    "contact",
    "peu_de_texte",
    "adresse_gratuite",
    "cadres",
    // Une seule mesure : à dire après ce qui se voit.
    "tres_lent",
    "lent",
    "mentions",
    "https_sans_redirection",
    "titre",
    "description",
    "description_courte",
    "poids",
    "jquery",
    "lien_mort",
];

fn rang_a_dire(code: &str) -> usize {
    A_DIRE.iter().position(|c| *c == code).unwrap_or(A_DIRE.len())
}

/// Majuscule au début, un seul point à la fin.
fn phrase_entiere(phrase: &str) -> String {
    let phrase = phrase.trim().trim_end_matches('.');
    let mut lettres = phrase.chars();
    match lettres.next() {
        Some(premiere) => format!("{}{}.", premiere.to_uppercase(), lettres.as_str()),
        None => String::new(),
    }
}

pub fn fiche(c: &Commerce, r: &Reglages) -> Fiche {
    let (nom, entreprise) = (r.nom.trim(), r.entreprise.trim());
    let qui = match (nom.is_empty(), entreprise.is_empty()) {
        (false, false) => format!("Bonjour, je suis {nom}, de {entreprise}."),
        (false, true) => format!("Bonjour, je suis {nom}."),
        (true, false) => format!("Bonjour, je vous appelle de la part de {entreprise}."),
        (true, true) => "Bonjour.".into(),
    };
    let accroche = format!("{qui} C'est bien {} ?", c.name);
    let mut avant = Vec::new();
    if !c.contact_name.is_empty() {
        avant.push(format!("Demandez {}.", c.contact_name));
    }
    let web = parle_de_site(r);
    let mut constat = String::new();
    let mut question = "Est-ce que je peux vous dire en deux mots ce que je propose ?";
    match situation(c) {
        SituationSite::Trouve => match c.site_state {
            Some(EtatSite::Casse | EtatSite::Faible) => {
                let phrases = constats(c);
                if phrases.is_empty() {
                    avant.push("Analysez de nouveau son site avant d'en parler.".into());
                } else if web {
                    let debut = if c.site_state == Some(EtatSite::Casse) {
                        "J'ai voulu ouvrir votre site internet."
                    } else {
                        "J'ai regardé votre site internet."
                    };
                    constat = format!("{debut} {}", phrases.join(" "));
                    question = if c.site_state == Some(EtatSite::Casse) {
                        "Est-ce que vous étiez au courant ?"
                    } else {
                        "Est-ce que quelqu'un s'en occupe pour vous ?"
                    };
                }
            }
            Some(EtatSite::Correct) if web => {
                constat = "J'ai regardé votre site internet, il s'ouvre bien.".into();
                question = "Est-ce qu'il vous amène des clients ?";
            }
            Some(EtatSite::NonVerifiable) if !c.site_possible.is_empty() => avant.push(format!(
                "Son adresse connue ne marche plus. Vérifiez si ce site est le sien : {}.",
                c.site_possible
            )),
            Some(EtatSite::NonVerifiable) => {
                avant.push("Ouvrez son site : l'app n'a pas pu le lire.".into());
            }
            _ => avant.push("Son site n'est pas encore analysé.".into()),
        },
        SituationSite::VerifieSansSite if web => {
            constat = PAS_DE_SITE.into();
            question = "Est-ce que c'est un choix de votre part ?";
        }
        SituationSite::VerifieSansSite => {}
        SituationSite::Possible => {
            avant.push(format!("Un site possible est à confirmer : {}.", c.site_possible));
        }
        SituationSite::AVerifier => avant.push("Cherchez son site sur le web avant d'appeler.".into()),
    }
    Fiche { accroche, constat, question: question.into(), offre: offre(c, r).to_string(), avant }
}

/// Le constat remis au commerçant, sur une page (P10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Constat {
    pub commerce: String,
    pub adresse: String,
    /// Date de l'analyse ou de la vérification, `21/12/2026`.
    pub date: String,
    pub site: String,
    pub constats: Vec<String>,
    pub offre: String,
    pub nom: String,
    pub entreprise: String,
    /// Adresse, téléphone, email et site de l'utilisateur, ceux qu'il a remplis.
    pub contacts: Vec<String>,
    pub source: &'static str,
}

/// N'existe que pour un site cassé ou faible regardé par l'app, ou une absence de site vérifiée.
pub fn constat(c: &Commerce, r: &Reglages) -> Res<Constat> {
    let sans_site = situation(c) == SituationSite::VerifieSansSite;
    let phrases = if sans_site { vec![PAS_DE_SITE.to_string()] } else { tous_les_constats(c) };
    if phrases.is_empty() {
        return Err(Erreur::saisie(
            "Pas de constat pour ce commerce : il faut un site cassé ou faible analysé par l'app, ou une absence de site vérifiée.",
        ));
    }
    let date = if sans_site { &c.sans_site_verifie_le } else { &c.analyzed_at };
    let contacts = [&r.adresse, &r.telephone, &r.emails.adresse, &r.site];
    Ok(Constat {
        commerce: c.name.clone(),
        adresse: c.address.clone(),
        date: date.as_deref().and_then(temps::jour_local).map(temps::en_francais).unwrap_or_default(),
        site: c.website.clone(),
        constats: phrases,
        offre: offre(c, r).to_string(),
        nom: r.nom.trim().into(),
        entreprise: r.entreprise.trim().into(),
        contacts: contacts.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect(),
        source: "Coordonnées du commerce : © contributeurs OpenStreetMap",
    })
}

fn tous_les_constats(c: &Commerce) -> Vec<String> {
    if c.website.is_empty() || !matches!(c.site_state, Some(EtatSite::Casse | EtatSite::Faible)) {
        return Vec::new();
    }
    let prouves = c.problems.iter().filter(|p| !p.code.is_empty());
    prouves.map(|p| phrase_entiere(&p.phrase)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyse::Probleme;
    use crate::reglages::Offres;

    fn probleme(code: &str, phrase: &str) -> Probleme {
        Probleme { code: code.into(), phrase: phrase.into(), court: String::new() }
    }

    fn faible() -> Commerce {
        Commerce {
            name: "Le Fournil".into(),
            website: "http://fournil.test".into(),
            site_state: Some(EtatSite::Faible),
            problems: vec![probleme("https", "Le site n'est pas sécurisé (pas de HTTPS)")],
            analyzed_at: Some("2026-12-21T10:00:00+00:00".into()),
            ..Default::default()
        }
    }

    fn agence() -> Reglages {
        Reglages {
            nom: "Camille Durand".into(),
            entreprise: "Atelier Exemple".into(),
            activite: "Création de sites".into(),
            offres: Offres { casse: "Je remets votre site en ligne".into(), ..Default::default() },
            ..Default::default()
        }
    }

    #[test]
    fn p7_trois_lignes_avec_le_nom_de_l_utilisateur() {
        let f = fiche(&faible(), &agence());
        assert_eq!(f.accroche, "Bonjour, je suis Camille Durand, de Atelier Exemple. C'est bien Le Fournil ?");
        assert_eq!(f.constat, "J'ai regardé votre site internet. Le site n'est pas sécurisé (pas de HTTPS).");
        assert_eq!(f.offre, "Création de sites");
        let casse = Commerce { site_state: Some(EtatSite::Casse), ..faible() };
        assert_eq!(fiche(&casse, &agence()).offre, "Je remets votre site en ligne");
        assert!(fiche(&faible(), &Reglages::default()).accroche.starts_with("Bonjour. C'est bien"));
        assert_eq!(fiche(&faible(), &Reglages::default()).offre, "");
    }

    #[test]
    fn b163_b164_la_fiche_suit_les_reglages_et_ne_lit_jamais_le_rayon() {
        let mut reglages = Reglages::default();
        assert!(!fiche(&faible(), &reglages).accroche.contains('['), "aucune consigne à remplacer n'est lue au client");
        reglages.nom = "Camille".into();
        let f = fiche(&faible(), &reglages);
        assert!(f.accroche.starts_with("Bonjour, je suis Camille"), "un nom enregistré sert tout de suite");
        let lu = [f.accroche, f.constat, f.question, f.offre].join(" ");
        assert!(!lu.contains(" m)") && !lu.contains(" km"), "{lu}");
    }

    #[test]
    fn id7_une_autre_activite_ne_parle_pas_de_site() {
        let vitrines = Reglages { activite: "Entretien de vitrines".into(), ..Default::default() };
        for etat in [EtatSite::Casse, EtatSite::Faible, EtatSite::Correct] {
            let c = Commerce { site_state: Some(etat), ..faible() };
            let f = fiche(&c, &vitrines);
            assert!(!format!("{}{}{}{}", f.accroche, f.constat, f.question, f.offre).to_lowercase().contains("site"));
        }
    }

    #[test]
    fn b67_rien_n_est_dit_d_un_site_pas_regarde() {
        let neutre = |c: &Commerce| {
            let f = fiche(c, &agence());
            assert_eq!(f.constat, "", "{:?}", c.site_state);
            assert!(!f.avant.is_empty());
        };
        neutre(&Commerce { site_state: None, problems: vec![], ..faible() });
        neutre(&Commerce { site_state: Some(EtatSite::NonVerifiable), ..faible() });
        neutre(&Commerce { problems: vec![], ..faible() });
        neutre(&Commerce { website: String::new(), site_state: Some(EtatSite::NonTrouve), ..faible() });
        neutre(&Commerce { website: String::new(), site_possible: "https://a.test".into(), ..faible() });
    }

    #[test]
    fn b66_la_phrase_dite_est_celle_du_probleme() {
        let phrase = "Le certificat de sécurité du site est invalide ou expiré";
        let c =
            Commerce { site_state: Some(EtatSite::Casse), problems: vec![probleme("certificat", phrase)], ..faible() };
        assert!(fiche(&c, &agence()).constat.ends_with(&format!("{phrase}.")));
    }

    #[test]
    fn p2_une_absence_de_site_ne_se_dit_que_verifiee() {
        let sans =
            Commerce { website: String::new(), site_state: Some(EtatSite::NonTrouve), problems: vec![], ..faible() };
        assert!(constat(&sans, &agence()).is_err());
        let verifie = Commerce { sans_site_verifie_le: Some(temps::maintenant()), ..sans.clone() };
        assert_eq!(fiche(&verifie, &agence()).constat, PAS_DE_SITE);
        assert_eq!(constat(&verifie, &agence()).unwrap().constats, [PAS_DE_SITE]);
        let vieux = Commerce { sans_site_verifie_le: Some("2026-01-01T00:00:00+00:00".into()), ..sans };
        assert!(constat(&vieux, &agence()).is_err(), "une vérification vaut 180 jours");
    }

    #[test]
    fn p10_ano4_le_constat_ne_cite_pas_l_app() {
        let r = Reglages { telephone: "04 77 00 00 00".into(), ..agence() };
        let page = constat(&faible(), &r).unwrap();
        assert_eq!((page.date.as_str(), page.contacts.as_slice()), ("21/12/2026", &["04 77 00 00 00".to_string()][..]));
        assert!(!serde_json::to_string(&page).unwrap().contains(crate::NOM_APP));
        let correct = Commerce { site_state: Some(EtatSite::Correct), ..faible() };
        assert!(constat(&correct, &r).is_err());
        let muet = Commerce { problems: vec![], ..faible() };
        assert!(constat(&muet, &r).is_err());
    }
}
