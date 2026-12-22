//! Faits donnés au rédacteur, et rédaction par le modèle local de l'utilisateur (OPT-2, P7).

use std::sync::LazyLock;

use regex::Regex;
use rusqlite::Connection;
use serde::Serialize;

use crate::analyse::EtatSite;
use crate::base::commerces::{self, Commerce};
use crate::reglages::Reglages;
use crate::texte::couper;
use crate::{Res, temps};

/// L'objet est coupé au-delà.
pub const LONGUEUR_OBJET: usize = 150;
/// Deux constats au plus dans un email (P7).
const CONSTATS: usize = 2;

/// Ce que le rédacteur sait d'un commerce. Rien ne vient du texte brut de son site.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Faits {
    pub nom: String,
    pub categorie: String,
    pub ville: String,
    pub etat_du_site: String,
    pub problemes: Vec<String>,
    /// Offre de l'utilisateur pour cette situation, sinon son activité.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub activite: String,
    /// Jour du dernier email, pour une relance.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dernier_email: Option<String>,
    #[serde(skip)]
    etat: Option<EtatSite>,
    #[serde(skip)]
    reseau_social: bool,
}

/// Une ligne, sans espaces en double.
fn ligne(texte: &str, longueur: usize) -> String {
    couper(&texte.split_whitespace().collect::<Vec<_>>().join(" "), longueur)
}

/// Ajoute la majuscule et le point qui manquent.
fn phrase(texte: &str) -> String {
    let texte = ligne(texte, 300);
    let mut lettres = texte.chars();
    let Some(premiere) = lettres.next() else {
        return String::new();
    };
    let mut sortie: String = premiere.to_uppercase().chain(lettres).collect();
    if !sortie.ends_with(['.', '!', '?', '…']) {
        sortie.push('.');
    }
    sortie
}

impl Faits {
    pub fn lire(c: &Connection, commerce: &Commerce, r: &Reglages, dernier_email: Option<String>) -> Res<Self> {
        let ville = match commerce.city.trim() {
            "" => commerces::zones_de(c, &commerce.osm_id)?.into_iter().next().unwrap_or_default(),
            ville => ville.into(),
        };
        let etat = match commerce.site_state {
            _ if commerce.website.is_empty() => Some(EtatSite::NonTrouve),
            Some(EtatSite::NonTrouve) => Some(EtatSite::NonTrouve),
            etat => etat,
        };
        let problemes = match etat {
            Some(EtatSite::Casse | EtatSite::Faible | EtatSite::Correct) => {
                let surs = commerce.problems.iter().filter(|p| !p.phrase.trim().is_empty());
                surs.take(6).map(|p| phrase(&p.phrase)).collect()
            }
            _ => Vec::new(),
        };
        Ok(Self {
            nom: ligne(&commerce.name, 120),
            categorie: ligne(&commerce.category, 80),
            ville: ligne(&ville, 80),
            etat_du_site: etat.map_or("Non analysé", EtatSite::texte).into(),
            problemes,
            activite: phrase(r.offre(etat)),
            dernier_email: dernier_email.as_deref().and_then(temps::jour_local).map(temps::en_francais),
            etat,
            reseau_social: !commerce.social.is_empty() || !commerce.website.is_empty(),
        })
    }

    /// Une à trois phrases vraies sur le site du commerce, ou rien.
    pub fn constat(&self) -> String {
        let mut phrases = Vec::new();
        if let Some(jour) = &self.dernier_email {
            phrases.push(format!("Je vous ai déjà écrit le {jour}."));
        }
        match self.etat {
            Some(EtatSite::NonTrouve) if self.reseau_social => {
                phrases.push("Je n'ai pas trouvé de site à votre nom, seulement une page sur un réseau social.".into());
            }
            Some(EtatSite::NonTrouve) => phrases.push("Je n'ai pas trouvé de site à votre nom.".into()),
            _ if !self.problemes.is_empty() => {
                phrases.push("J'ai consulté votre site.".into());
                phrases.extend(self.problemes.iter().take(CONSTATS).cloned());
            }
            _ => {}
        }
        phrases.join(" ")
    }
}

static VARIABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{(\w+)\}").expect("motif valable"));
/// « , à {ville} » disparaît en entier quand la ville est inconnue.
static VILLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i),?\s+à\s+\{ville\}").expect("motif valable"));
static LIGNES_VIDES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]*\n\s*\n\s*").expect("motif valable"));
static ESPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]+").expect("motif valable"));

/// Remplace les variables en une seule passe : un nom de commerce qui contient `{ville}` reste tel quel.
fn remplir(modele: &str, faits: &Faits) -> String {
    let modele = if faits.ville.is_empty() { VILLE.replace_all(modele, "") } else { modele.into() };
    let rempli = VARIABLE.replace_all(&modele, |m: &regex::Captures<'_>| match &m[1] {
        "nom" => faits.nom.clone(),
        "categorie" => faits.categorie.to_lowercase(),
        "ville" => faits.ville.clone(),
        "constat" => faits.constat(),
        "activite" => faits.activite.clone(),
        // Une variable mal écrite reste visible : le contrôle du texte la signale.
        _ => m[0].to_string(),
    });
    let rempli = ESPACES.replace_all(&rempli, " ");
    LIGNES_VIDES.replace_all(rempli.trim(), "\n\n").into_owned()
}

/// Objet et corps tirés du modèle de l'utilisateur.
pub fn selon_le_modele(r: &Reglages, faits: &Faits) -> (String, String) {
    let objet = ligne(&remplir(&r.emails.modele_objet, faits), LONGUEUR_OBJET);
    (objet, remplir(&r.emails.modele_corps, faits))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyse::Probleme;
    use crate::base::Base;
    use crate::emails::controles::controler;
    use crate::reglages::Offres;

    fn faits(commerce: &Commerce, r: &Reglages) -> Faits {
        let (_d, base) = Base::d_essai();
        base.lire(|c| Faits::lire(c, commerce, r, None)).unwrap()
    }

    fn probleme(code: &str, phrase: &str) -> Probleme {
        Probleme { code: code.into(), phrase: phrase.into(), court: String::new() }
    }

    fn commerce() -> Commerce {
        Commerce {
            osm_id: "node/1".into(),
            name: "Le Fournil".into(),
            category: "Boulangerie".into(),
            city: "Lyon".into(),
            ..Default::default()
        }
    }

    fn reglages() -> Reglages {
        Reglages { activite: "entretien de vitrines".into(), ..Default::default() }
    }

    #[test]
    fn opt2_modele_local_complet_et_sans_alerte() {
        let sans_site = commerce();
        let (objet, corps) = selon_le_modele(&reglages(), &faits(&sans_site, &reglages()));
        assert_eq!(objet, "Le Fournil : une question sur votre présence en ligne");
        assert!(
            corps.contains("au sujet de Le Fournil, à Lyon. Je n'ai pas trouvé de site à votre nom.\n\n"),
            "{corps}"
        );
        assert!(corps.contains("\n\nEntretien de vitrines.\n\n"));
        assert!(!corps.contains('{'));
        assert_eq!(controler(&objet, &corps, &sans_site), []);

        let faible = Commerce {
            website: "https://fournil.test".into(),
            site_state: Some(EtatSite::Faible),
            problems: vec![
                probleme("https", "Le site n'est pas sécurisé (pas de HTTPS)"),
                probleme("mobile", "Le site s'affiche mal sur un téléphone."),
                probleme("titre", "La page n'a pas de titre."),
            ],
            ..commerce()
        };
        let (_, corps) = selon_le_modele(&reglages(), &faits(&faible, &reglages()));
        assert!(corps.contains(
            "J'ai consulté votre site. Le site n'est pas sécurisé (pas de HTTPS). Le site s'affiche mal sur un téléphone."
        ));
        assert!(!corps.contains("titre"));
    }

    #[test]
    fn id7_aucun_site_web_propose_sans_que_l_utilisateur_l_ait_ecrit() {
        let r = reglages();
        let mut texte = format!("{} {}", r.emails.modele_objet, super::super::claude::INVITE).to_lowercase();
        assert!(!texte.contains("3d") && !texte.contains("crée des sites"));
        let (objet, corps) = selon_le_modele(&Reglages::default(), &faits(&commerce(), &Reglages::default()));
        texte = format!("{objet} {corps}");
        assert!(!texte.contains("\n\n\n"), "le paragraphe vide de l'activité disparaît");
        assert!(!texte.contains("créer"));
    }

    #[test]
    fn p7_offre_selon_la_situation() {
        let r = Reglages {
            offres: Offres { casse: "Je répare les sites en panne".into(), ..Default::default() },
            ..reglages()
        };
        assert_eq!(r.offre(Some(EtatSite::Casse)), "Je répare les sites en panne");
        assert_eq!(r.offre(Some(EtatSite::Faible)), "entretien de vitrines");
        assert_eq!(Reglages::default().offre(Some(EtatSite::Faible)), "");
    }

    #[test]
    fn un_nom_ne_remplace_pas_une_variable_et_la_ville_peut_manquer() {
        let piege = Commerce { name: "Chez {ville}\n{constat}".into(), city: String::new(), ..commerce() };
        let (objet, corps) = selon_le_modele(&reglages(), &faits(&piege, &reglages()));
        assert!(objet.starts_with("Chez {ville} {constat} : "));
        assert!(corps.contains("au sujet de Chez {ville} {constat}. Je n'ai"), "{corps}");
        assert!(controler(&objet, &corps, &piege).iter().any(|a| a.code == "variable"));
    }
}
