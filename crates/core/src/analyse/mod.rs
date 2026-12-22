//! Analyse des sites : état, note et problèmes constatés.
//!
//! [`telecharger`] lit une adresse, [`page`] en tire les faits, [`regles`] les juge. Un site n'est dit cassé
//! qu'après deux essais séparés, et jamais quand la panne peut venir du poste (P4).

pub mod contacts;
pub mod lot;
pub mod page;
pub mod regles;
pub mod telecharger;

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use rusqlite::{OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::base::commerces::{self, Commerce};
use crate::reglages::Reglages;
use crate::reseau::Reseau;
use crate::{Res, osm, potentiel, temps};
use contacts::Contacts;
use telecharger::{Lecteur, LecteurWeb, Telechargement, lire_adresse};

pub use lot::{Bilan, lot, un_seul};

/// Attente entre les deux essais d'un site qui semble cassé (P4).
pub const PAUSE_ENTRE_ESSAIS: Duration = Duration::from_secs(3);

/// Ce que l'app sait du site d'un commerce. Le texte est celui gardé en base et affiché.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EtatSite {
    #[serde(rename = "Site non trouvé (à vérifier)")]
    NonTrouve,
    #[serde(rename = "Cassé")]
    Casse,
    Faible,
    Correct,
    #[default]
    #[serde(rename = "Non vérifiable (à regarder)")]
    NonVerifiable,
}

impl EtatSite {
    pub const TOUS: [Self; 5] = [Self::NonTrouve, Self::Casse, Self::Faible, Self::Correct, Self::NonVerifiable];

    pub fn texte(self) -> &'static str {
        match self {
            Self::NonTrouve => "Site non trouvé (à vérifier)",
            Self::Casse => "Cassé",
            Self::Faible => "Faible",
            Self::Correct => "Correct",
            Self::NonVerifiable => "Non vérifiable (à regarder)",
        }
    }

    pub fn lire(texte: &str) -> Option<Self> {
        Self::TOUS.into_iter().find(|e| e.texte() == texte)
    }
}

/// Un problème constaté. Le code est stable, la phrase est faite pour être dite au commerçant.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Probleme {
    pub code: String,
    pub phrase: String,
    /// Deux ou trois mots, pour la raison du classement.
    pub court: String,
}

/// Résultat de l'analyse d'une adresse.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Resultat {
    /// L'adresse demandée, telle qu'elle est écrite dans la fiche.
    pub adresse: String,
    pub etat: EtatSite,
    /// Sur 100. Vide quand la page n'a pas été notée.
    pub score: Option<i64>,
    pub problems: Vec<Probleme>,
    /// Informations sans reproche, à montrer dans la fiche.
    pub infos: Vec<String>,
    pub url_finale: String,
    pub duree_s: Option<f64>,
    pub contacts: Contacts,
    /// La connexion du poste ne permet pas de conclure : ce que l'app savait du site reste valable.
    pub du_poste: bool,
    /// Le poste n'a plus de connexion du tout.
    pub hors_ligne: bool,
}

/// Télécharge une adresse. Une panne est revérifiée une fois, après une pause (P4).
async fn telecharger_deux_fois<L: Lecteur>(lecteur: &L, adresse: &str, pause: Duration) -> Telechargement {
    let premier = telecharger::telecharger(lecteur, adresse, false).await;
    let Some(url) = lire_adresse(adresse.trim()).filter(|_| regles::est_a_confirmer(&premier)) else {
        return premier;
    };
    tokio::time::sleep(pause).await;
    let second = telecharger::telecharger(lecteur, adresse, true).await;
    if !matches!(&second, Telechargement::Page(p) if p.statut < 400 && regles::est_a_confirmer(&second)) {
        return second;
    }
    // Page par défaut de l'hébergeur à cette adresse : le vrai site est peut-être sur l'autre, avec ou sans `www.`.
    match telecharger::variante(&url) {
        Some(autre) => match telecharger::telecharger(lecteur, autre.as_str(), true).await {
            Telechargement::Page(p) if !regles::est_a_confirmer(&Telechargement::Page(p.clone())) => {
                Telechargement::Page(p)
            }
            _ => second,
        },
        None => second,
    }
}

async fn juger(adresse: &str, recu: Arc<Telechargement>, categorie: &str, aujourdhui: NaiveDate) -> Resultat {
    let (a, c) = (adresse.to_string(), categorie.to_string());
    // Une page de 3 Mo occupe le processeur un moment : elle ne doit pas retenir le reste de l'app.
    let jugement = tokio::task::spawn_blocking(move || regles::juger(&a, &recu, &c, aujourdhui)).await;
    jugement.unwrap_or_else(|_| regles::juger(adresse, &Telechargement::Illisible, categorie, aujourdhui))
}

/// Analyse une adresse par le lecteur donné. `categorie` est le groupe du commerce, par exemple `restaurants`.
pub async fn analyser<L: Lecteur>(
    lecteur: &L,
    adresse: &str,
    categorie: &str,
    aujourdhui: NaiveDate,
    pause: Duration,
) -> Resultat {
    let recu = telecharger_deux_fois(lecteur, adresse, pause).await;
    juger(adresse, Arc::new(recu), categorie, aujourdhui).await
}

/// Analyse une adresse sur le vrai réseau. Rend toujours un résultat, jamais une erreur (B35).
pub async fn analyser_adresse(reseau: &Reseau, reglages: &Reglages, adresse: &str, categorie: &str) -> Resultat {
    let _tour = tour(reseau, reglages, adresse).await;
    let lecteur = LecteurWeb::nouveau(reseau, reglages);
    analyser(&lecteur, adresse, categorie, temps::aujourdhui(), PAUSE_ENTRE_ESSAIS).await
}

/// Tour de parole chez l'hébergeur de cette adresse.
pub(crate) async fn tour(reseau: &Reseau, reglages: &Reglages, adresse: &str) -> Option<crate::reseau::Tour> {
    let hote = osm::hote(adresse)?;
    let pause = Duration::from_secs_f64(reglages.analyse.delai_hote_s.clamp(0.0, 60.0));
    Some(reseau.politesse.tour(&hote, pause).await)
}

/// L'adresse à analyser pour un commerce : son site, sinon sa page de réseau social (B111), sinon rien.
pub fn adresse_a_analyser(c: &Commerce) -> &str {
    if c.website.is_empty() { &c.social } else { &c.website }
}

/// Vrai si l'analyse d'un commerce est à faire ou à refaire. Une enseigne n'est analysée que sur demande (D49).
pub fn est_a_analyser(c: &Commerce, apres_jours: u32) -> bool {
    let ancien = |le: &str| temps::jours_depuis(le).is_none_or(|j| j >= f64::from(apres_jours));
    !c.is_chain
        && !c.gone
        && (c.site_state.is_none_or(|e| matches!(e, EtatSite::Casse | EtatSite::NonVerifiable))
            || c.analyzed_url != adresse_a_analyser(c)
            || (!c.website.is_empty() && c.analyzed_at.as_deref().is_none_or(ancien)))
}

/// Écrit un résultat, puis recalcule la priorité et le potentiel. Rend faux si rien n'a été écrit : le site a changé
/// pendant l'analyse, le commerce n'existe plus, ou la panne vient du poste et l'app savait déjà quelque chose.
pub fn enregistrer(tx: &Transaction<'_>, osm_id: &str, r: &Resultat) -> Res<bool> {
    let connu: Option<(String, bool, String)> = tx
        .prepare_cached(
            "SELECT CASE WHEN website='' THEN social ELSE website END, site_state IS NOT NULL,
                CASE WHEN website='' THEN '' ELSE site_possible END
             FROM businesses WHERE osm_id=?",
        )?
        .query_row([osm_id], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))
        .optional()?;
    let Some((adresse, deja, autre)) = connu else { return Ok(false) };
    if adresse != r.adresse || (r.du_poste && (deja || r.hors_ligne)) {
        return Ok(false);
    }
    let mut r = r.clone();
    if !autre.is_empty() {
        if r.etat == EtatSite::Casse {
            // Un autre site attend la réponse de l'utilisateur : « Cassé » serait peut-être faux.
            r = regles::vers_un_autre_site(&r, &autre);
        } else if r.score.is_some() {
            // L'adresse connue marche de nouveau : il n'y a plus rien à proposer.
            tx.execute("UPDATE businesses SET site_possible='', site_possible_preuve='' WHERE osm_id=?", [osm_id])?;
        }
    }
    tx.prepare_cached(
        "UPDATE businesses SET site_state=?2, score=?3, problems=?4, infos=?5, final_url=?6, analyzed_at=?7,
            analyzed_url=?8, load_seconds=?9 WHERE osm_id=?1",
    )?
    .execute(params![
        osm_id,
        r.etat.texte(),
        r.score,
        serde_json::to_string(&r.problems)?,
        serde_json::to_string(&r.infos)?,
        r.url_finale,
        temps::maintenant(),
        r.adresse,
        r.duree_s,
    ])?;
    potentiel::recalculer(tx, Some(osm_id))?;
    Ok(true)
}

/// Remet l'état d'un commerce sans site en accord avec sa fiche, sans aucune requête (B111). Rend faux, sans rien
/// écrire, s'il a un site : c'est à une analyse de le juger.
pub fn deriver(tx: &Transaction<'_>, osm_id: &str) -> Res<bool> {
    let Some(c) = commerces::lire(tx, osm_id)?.filter(|c| c.website.is_empty()) else { return Ok(false) };
    let recu = if c.social.is_empty() { Telechargement::SansAdresse } else { Telechargement::Social };
    enregistrer(tx, osm_id, &regles::juger(&c.social, &recu, &c.category_group, temps::aujourdhui()))
}

/// Le domaine du site, pour ne pas interroger deux fois en même temps le même hébergeur.
fn domaine(adresse: &str) -> String {
    let hote = lire_adresse(adresse.trim()).as_ref().and_then(Url::host_str).unwrap_or_default().to_string();
    crate::reseau::domaine_enregistrable(&hote)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::base::Base;
    use crate::base::commerces::tests::{ajouter, donnees, relire};
    use crate::base::commerces::{DonneesOsm, changer_site};
    use crate::essais::{Reponse, Serveur};
    use crate::potentiel::Potentiel;

    fn avec_site(base: &Base, id: &str, site: &str) {
        ajouter(base, &DonneesOsm { website: site.into(), phone: "0477000000".into(), ..donnees(id, "A") }, "Lyon");
    }

    fn casse(adresse: &str) -> Resultat {
        let echec = Telechargement::Echec(telecharger::Echec::Connexion);
        regles::juger(adresse, &echec, "", temps::aujourdhui())
    }

    #[tokio::test]
    async fn p4_un_site_n_est_casse_qu_apres_deux_essais_separes_de_3_secondes() {
        // La première visite échoue, la seconde réussit.
        let visites = AtomicUsize::new(0);
        let serveur = Serveur::nouveau(move |q| match (q.hote(), visites.fetch_add(1, Ordering::Relaxed)) {
            ("passager.test", 0) => Reponse::nouvelle(500, "").entete("Content-Type", "text/html"),
            ("passager.test", _) => Reponse::html("<title>Atelier</title><p>Bonjour</p>"),
            _ => Reponse::nouvelle(500, "").entete("Content-Type", "text/html"),
        })
        .await;
        let noms = ["passager.test", "casse.test", "www.casse.test"].map(|n| (n, serveur.adresse));
        let (reseau, reglages) = (Reseau::d_essai(&noms), Reglages::default());
        let debut = std::time::Instant::now();
        let (passager, casse) = tokio::join!(
            analyser_adresse(&reseau, &reglages, "http://passager.test", ""),
            analyser_adresse(&reseau, &reglages, "http://casse.test", ""),
        );
        assert!(debut.elapsed() >= PAUSE_ENTRE_ESSAIS);
        assert_eq!(passager.etat, EtatSite::Faible);
        assert_eq!(
            (casse.etat, casse.score, casse.problems[0].code.as_str()),
            (EtatSite::Casse, Some(0), "erreur_http")
        );
        // Au second essai, l'autre écriture de l'adresse a aussi eu sa chance.
        assert!(serveur.recues().iter().any(|q| q.hote() == "www.casse.test"));
    }

    #[tokio::test]
    async fn la_page_par_defaut_d_une_adresse_n_accuse_pas_le_site_de_l_autre() {
        let serveur = Serveur::nouveau(|q| {
            Reponse::html(if q.hote() == "a.test" { "<h1>It works!</h1>" } else { "<h1>Atelier</h1><p>Bonjour</p>" })
        })
        .await;
        let reseau = Reseau::d_essai(&[("a.test", serveur.adresse), ("www.a.test", serveur.adresse)]);
        let lecteur_reglages = Reglages::default();
        let lecteur = LecteurWeb::nouveau(&reseau, &lecteur_reglages);
        let r = analyser(&lecteur, "http://a.test/", "", temps::aujourdhui(), Duration::ZERO).await;
        assert_eq!((r.etat, r.url_finale.as_str()), (EtatSite::Faible, "http://www.a.test/"));
    }

    #[test]
    fn un_resultat_met_a_jour_le_potentiel() {
        let (_d, base) = Base::d_essai();
        avec_site(&base, "node/1", "http://a.test");
        assert!(base.ecrire(|tx| enregistrer(tx, "node/1", &casse("http://a.test"))).unwrap());
        let c = relire(&base, "node/1");
        assert_eq!((c.site_state, c.score, c.analyzed_url.as_str()), (Some(EtatSite::Casse), Some(0), "http://a.test"));
        assert_eq!((c.potential_auto, c.problems[0].code.as_str()), (Some(Potentiel::Fort), "injoignable"));
        assert!(c.priority > 0 && c.analyzed_at.is_some());
    }

    #[test]
    fn un_site_change_pendant_l_analyse_n_est_pas_touche() {
        let (_d, base) = Base::d_essai();
        avec_site(&base, "node/1", "http://a.test");
        base.ecrire(|tx| changer_site(tx, "node/1", "http://b.test", "manuel")).unwrap();
        assert!(!base.ecrire(|tx| enregistrer(tx, "node/1", &casse("http://a.test"))).unwrap());
        assert!(!base.ecrire(|tx| enregistrer(tx, "node/9", &casse("http://a.test"))).unwrap());
        assert_eq!(relire(&base, "node/1").site_state, None);
    }

    #[test]
    fn b44_une_panne_du_poste_laisse_l_etat_connu() {
        let (_d, base) = Base::d_essai();
        avec_site(&base, "node/1", "http://a.test");
        let panne =
            |hors_ligne| regles::juger("http://a.test", &Telechargement::Poste { hors_ligne }, "", temps::aujourdhui());
        assert!(!base.ecrire(|tx| enregistrer(tx, "node/1", &panne(true))).unwrap());
        assert!(base.ecrire(|tx| enregistrer(tx, "node/1", &panne(false))).unwrap());
        assert_eq!(relire(&base, "node/1").site_state, Some(EtatSite::NonVerifiable));
        base.ecrire(|tx| enregistrer(tx, "node/1", &casse("http://a.test"))).unwrap();
        assert!(!base.ecrire(|tx| enregistrer(tx, "node/1", &panne(false))).unwrap());
        assert_eq!(relire(&base, "node/1").site_state, Some(EtatSite::Casse));
    }

    #[test]
    fn ce_qui_est_a_analyser() {
        let vu = Commerce {
            website: "http://a.test".into(),
            analyzed_url: "http://a.test".into(),
            analyzed_at: Some(temps::maintenant()),
            site_state: Some(EtatSite::Correct),
            ..Commerce::default()
        };
        assert!(!est_a_analyser(&vu, 7));
        assert!(est_a_analyser(&vu, 0));
        for c in [
            Commerce { site_state: None, ..vu.clone() },
            Commerce { site_state: Some(EtatSite::Casse), ..vu.clone() },
            Commerce { site_state: Some(EtatSite::NonVerifiable), ..vu.clone() },
            Commerce { website: "http://b.test".into(), ..vu.clone() },
            Commerce { analyzed_at: Some("2020-01-01T00:00:00+00:00".into()), ..vu.clone() },
        ] {
            assert!(est_a_analyser(&c, 7), "{c:?}");
            assert!(!est_a_analyser(&Commerce { is_chain: true, ..c }, 7), "d49");
        }
        // Sans site, rien ne vieillit : seule une page de réseau social ajoutée change quelque chose (B111).
        let sans = Commerce {
            analyzed_at: Some("2020-01-01T00:00:00+00:00".into()),
            site_state: Some(EtatSite::NonTrouve),
            ..Commerce::default()
        };
        assert!(!est_a_analyser(&sans, 7));
        assert!(est_a_analyser(&Commerce { social: "https://facebook.com/a".into(), ..sans }, 7));
    }
}
