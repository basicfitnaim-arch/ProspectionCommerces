//! Choix des destinataires : à qui écrire, qui écarter et pourquoi (P2, P8, ID-4).
//!
//! Les mêmes règles servent à l'estimation, à la préparation, à la confirmation et juste avant chaque envoi.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use chrono::{DateTime, Local, Utc};
use regex::Regex;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::fiches::Fiche;
use crate::base::commerces::Commerce;
use crate::base::filtres::{self, Filtres, Sens, Tri};
use crate::potentiel::{Potentiel, SituationSite, situation};
use crate::reglages::Libelles;
use crate::suivi::{self, Statut};
use crate::{Erreur, Res, temps};

/// Au-delà, personne ne relit vraiment les brouillons.
pub const MAX_PAR_LOT: usize = 200;
/// Délai avant de réécrire au même commerce ou à la même adresse (MAIL-6).
pub const JOURS_ENTRE_EMAILS: f64 = 30.0;

static ADRESSE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z0-9!#$%&'*+=?^_`{|}~-]+(?:\.[a-z0-9!#$%&'*+=?^_`{|}~-]+)*$").expect("motif valable")
});

/// Première adresse valable d'un texte d'OpenStreetMap, quel que soit le séparateur (B96).
pub fn adresse_email(texte: &str) -> Option<String> {
    let separe = |c: char| c.is_whitespace() || c.is_control() || ";,/|<>()\"".contains(c);
    texte.to_lowercase().split(separe).find_map(|morceau| {
        let morceau = morceau.strip_prefix("mailto:").unwrap_or(morceau).trim_matches(['.', ':']);
        let (nom, domaine) = morceau.split_once('@')?;
        // Un domaine accentué est écrit en ASCII, comme les serveurs l'attendent.
        let url::Host::Domain(domaine) = url::Host::parse(domaine).ok()? else {
            return None;
        };
        let fin = domaine.rsplit_once('.')?.1;
        let correct = ADRESSE.is_match(nom)
            && nom.len() <= 64
            && domaine
                .split('.')
                .all(|p| !p.is_empty() && !p.starts_with('-') && !p.ends_with('-') && !p.contains('_'))
            && fin.len() >= 2
            && fin.chars().any(|c| c.is_ascii_alphabetic());
        correct.then(|| format!("{nom}@{domaine}"))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Potentiel « Fort » (P8).
    Default,
    /// Priorité au-dessus d'un seuil.
    Priority,
    /// Les filtres du tableau.
    Filters,
}

/// Ce que l'utilisateur demande de préparer.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Selection {
    pub mode: Option<Mode>,
    pub filters: Option<Filtres>,
    pub pmin: Option<i64>,
    /// Nombre d'emails voulu. Absent ou 0 : tous.
    pub limit: Option<usize>,
    /// Relancer des commerces déjà contactés, 30 jours au moins après le dernier email.
    pub relance: bool,
}

impl Selection {
    /// Sans filtre reçu, la sélection par défaut s'applique, jamais toute la base (B68).
    fn filtres(&self) -> Filtres {
        let mut f = match (self.mode, &self.filters) {
            (Some(Mode::Filters) | None, Some(filtres)) => filtres.clone(),
            (Some(Mode::Priority), _) => {
                Filtres { pmin: Some(self.pmin.unwrap_or(90).clamp(0, 100)), ..Default::default() }
            }
            _ if self.relance => {
                let statuts = [Statut::Contacte, Statut::Relance].map(|s| s.cle().to_string());
                Filtres { statuses: statuts.into(), ..Default::default() }
            }
            _ => Filtres { potentials: vec![Potentiel::Fort.texte().into()], ..Default::default() },
        };
        (f.email, f.sort, f.dir) = (true, Tri::Priority, Sens::Desc);
        f
    }
}

/// Pourquoi un commerce ne reçoit pas d'email.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Refus {
    /// Code stable, pour regrouper les raisons.
    pub code: &'static str,
    pub reason: String,
}

impl Refus {
    pub fn nouveau(code: &'static str, reason: impl Into<String>) -> Self {
        Self { code, reason: reason.into() }
    }

    /// Raison commune à plusieurs commerces, pour l'estimation.
    pub fn libelle(code: &str) -> &'static str {
        match code {
            "statut" => "déjà contactés ou à ne pas contacter",
            "chaine" => "enseignes nationales",
            "disparu" => "disparus d'OpenStreetMap",
            "adresse" => "adresse email invalide",
            "exclusion" => "adresse à ne plus contacter",
            "recent" => "email envoyé il y a moins de 30 jours",
            "doublon" => "même adresse qu'un autre commerce",
            "site" => "site à vérifier avant d'écrire",
            "texte" => "texte à corriger",
            "redaction" => "site changé depuis la rédaction",
            "notion" => "fiche Notion illisible",
            "plafond" => "limite du jour atteinte",
            _ => "autre raison",
        }
    }
}

/// Derniers emails réels, par commerce et par adresse.
pub struct Derniers {
    commerces: HashMap<String, DateTime<Utc>>,
    adresses: HashMap<String, DateTime<Utc>>,
}

fn plus_recent(carte: &mut HashMap<String, DateTime<Utc>>, cle: String, date: DateTime<Utc>) {
    let garde = carte.entry(cle).or_insert(date);
    *garde = (*garde).max(date);
}

impl Derniers {
    /// Un email au résultat inconnu compte comme envoyé : il est peut-être arrivé.
    pub fn lire(c: &Connection) -> Res<Self> {
        let mut requete = c.prepare_cached(
            "SELECT f.osm_id, COALESCE(b.email,''), f.email_sent_at
               FROM followups f LEFT JOIN businesses b ON b.osm_id=f.osm_id WHERE f.email_sent_at IS NOT NULL
             UNION ALL
             SELECT osm_id, COALESCE(NULLIF(sent_to,''), to_email), sent_at FROM email_drafts
              WHERE test_mode=0 AND sent_at IS NOT NULL AND status IN ('envoyé','incertain','en cours')",
        )?;
        let mut lus = Self { commerces: HashMap::new(), adresses: HashMap::new() };
        let mut lignes = requete.query([])?;
        while let Some(l) = lignes.next()? {
            // Une date illisible est ignorée.
            let Some(date) = temps::lire(&l.get::<_, String>(2)?) else { continue };
            plus_recent(&mut lus.commerces, l.get(0)?, date);
            if let Some(adresse) = adresse_email(&l.get::<_, String>(1)?) {
                plus_recent(&mut lus.adresses, adresse, date);
            }
        }
        Ok(lus)
    }

    /// Dernier email réel à ce commerce.
    pub fn au_commerce(&self, osm_id: &str) -> Option<DateTime<Utc>> {
        self.commerces.get(osm_id).copied()
    }
}

/// Ce qui ne change pas d'un commerce à l'autre pendant un contrôle.
pub struct Regles<'a> {
    pub libelles: &'a Libelles,
    pub relance: bool,
    pub derniers: Derniers,
}

fn recent(date: DateTime<Utc>) -> bool {
    (Utc::now() - date).num_seconds() as f64 / 86_400.0 < JOURS_ENTRE_EMAILS
}

fn date_courte(date: DateTime<Utc>) -> String {
    temps::en_francais(date.with_timezone(&Local).date_naive())
}

impl<'a> Regles<'a> {
    pub fn lire(c: &Connection, libelles: &'a Libelles, relance: bool) -> Res<Self> {
        Ok(Self { libelles, relance, derniers: Derniers::lire(c)? })
    }

    /// Seul « À contacter » reçoit un premier email (B12). Une relance suppose un premier email envoyé par l'app.
    fn statut_permis(&self, statut: Statut, deja_ecrit: bool) -> bool {
        match statut {
            Statut::AContacter => true,
            Statut::Contacte | Statut::Relance => self.relance && deja_ecrit,
            Statut::Interesse | Statut::Client | Statut::PasInteresse | Statut::NePasContacter => false,
        }
    }

    /// L'adresse où écrire, ou la première raison de ne pas écrire.
    pub fn examiner(&self, c: &Connection, commerce: &Commerce, fiche: Option<&Fiche>) -> Res<Result<String, Refus>> {
        let refuser = |code, raison: String| Ok(Err(Refus::nouveau(code, raison)));
        let dans_notion = fiche.and_then(|f| f.email_envoye_le.as_deref()).and_then(temps::lire);
        let dernier = self.derniers.au_commerce(&commerce.osm_id).max(dans_notion);
        if !self.statut_permis(commerce.status, dernier.is_some()) {
            return refuser("statut", format!("Statut : {}", self.libelles.de(commerce.status)));
        }
        if let Some(statut) = fiche.map(|f| f.statut).filter(|s| !self.statut_permis(*s, dernier.is_some())) {
            return refuser("statut", format!("Statut Notion : {}", self.libelles.de(statut)));
        }
        if commerce.is_chain {
            return refuser("chaine", "Enseigne nationale : le site est géré par le siège".into());
        }
        if commerce.gone {
            return refuser("disparu", "N'apparaît plus dans OpenStreetMap".into());
        }
        let Some(adresse) = adresse_email(&commerce.email) else {
            let raison =
                if commerce.email.trim().is_empty() { "pas d'adresse email" } else { "adresse email invalide" };
            return refuser("adresse", raison.into());
        };
        if suivi::est_exclue(c, &adresse)? {
            return refuser("exclusion", "adresse dans votre liste à ne plus contacter".into());
        }
        if let Some(date) = dernier.filter(|d| recent(*d)) {
            return refuser("recent", format!("déjà un email le {} (moins de 30 jours)", date_courte(date)));
        }
        if let Some(date) = self.derniers.adresses.get(&adresse).copied().filter(|d| recent(*d)) {
            let raison = format!("déjà un email à cette adresse le {} (moins de 30 jours)", date_courte(date));
            return refuser("recent", raison);
        }
        if matches!(situation(commerce), SituationSite::AVerifier | SituationSite::Possible) {
            return refuser("site", "Site à vérifier avant d'écrire".into());
        }
        Ok(Ok(adresse))
    }
}

/// Un commerce retenu, avec l'adresse où écrire.
#[derive(Debug, Clone)]
pub struct Destinataire {
    pub commerce: Commerce,
    pub adresse: String,
}

/// Un commerce écarté.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ecarte {
    pub osm_id: String,
    pub name: String,
    #[serde(flatten)]
    pub refus: Refus,
}

#[derive(Debug, Default)]
pub struct Choix {
    pub retenus: Vec<Destinataire>,
    pub ecartes: Vec<Ecarte>,
}

/// Applique la sélection puis toutes les exclusions, et seulement ensuite la limite demandée (B31).
pub fn choisir(c: &Connection, libelles: &Libelles, selection: &Selection) -> Res<Choix> {
    let regles = Regles::lire(c, libelles, selection.relance)?;
    let mut choix = Choix::default();
    let mut adresses = HashSet::new();
    for commerce in filtres::commerces(c, &selection.filtres())? {
        let refus = match regles.examiner(c, &commerce, None)? {
            Ok(adresse) if adresses.insert(adresse.clone()) => {
                choix.retenus.push(Destinataire { commerce, adresse });
                continue;
            }
            Ok(_) => Refus::nouveau("doublon", "même adresse qu'un autre commerce de la sélection"),
            Err(refus) => refus,
        };
        choix.ecartes.push(Ecarte { osm_id: commerce.osm_id, name: commerce.name, refus });
    }
    if let Some(limite) = selection.limit.filter(|l| *l > 0) {
        choix.retenus.truncate(limite);
    }
    Ok(choix)
}

/// Comme [`choisir`], avec les refus affichés quand il n'y a rien à préparer, ou trop.
pub fn exiger(c: &Connection, libelles: &Libelles, selection: &Selection) -> Res<Vec<Destinataire>> {
    let choix = choisir(c, libelles, selection)?;
    match choix.retenus.len() {
        0 if choix.ecartes.is_empty() => {
            Err(Erreur::saisie("Aucun commerce avec un email ne correspond à cette sélection."))
        }
        0 => {
            let mut raisons: Vec<&str> = Vec::new();
            for ecarte in &choix.ecartes {
                let libelle = Refus::libelle(ecarte.refus.code);
                if !raisons.contains(&libelle) {
                    raisons.push(libelle);
                }
            }
            let raisons = raisons.join(", ");
            Err(Erreur::Saisie(format!("Aucun email à préparer. Commerces écartés : {raisons}.")))
        }
        n if n > MAX_PAR_LOT => Err(Erreur::Saisie(format!(
            "{n} commerces : préparez au plus {MAX_PAR_LOT} emails à la fois (affinez les filtres)."
        ))),
        _ => Ok(choix.retenus),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b96_une_seule_adresse_valable_quel_que_soit_le_separateur() {
        for texte in [
            "contact@fournil.test",
            " Contact@Fournil.test ; autre@fournil.test",
            "contact@fournil.test,autre@fournil.test",
            "contact@fournil.test / autre@fournil.test",
            "contact@fournil.test ou autre@fournil.test",
            "contact@fournil.test\nautre@fournil.test",
            "mailto:contact@fournil.test",
            "Le Fournil <contact@fournil.test>",
            "sur place ; contact@fournil.test.",
        ] {
            assert_eq!(adresse_email(texte).as_deref(), Some("contact@fournil.test"), "{texte:?}");
        }
        for texte in [
            "",
            "contact",
            "contact@fournil",
            "contact @ fournil.test",
            "@fournil.test",
            "a..b@fournil.test",
            "a@b@fournil.test",
            "a@-fournil.test",
            "a@127.0.0.1",
            "é@fournil.test",
            "a@fournil.1",
        ] {
            assert_eq!(adresse_email(texte), None, "{texte:?}");
        }
        assert_eq!(adresse_email("a@café.test").as_deref(), Some("a@xn--caf-dma.test"));
        assert_eq!(adresse_email("jean.dupont+pro@a-b.test").as_deref(), Some("jean.dupont+pro@a-b.test"));
    }

    #[test]
    fn b68_sans_filtre_la_selection_par_defaut_s_applique() {
        for selection in [Selection::default(), Selection { mode: Some(Mode::Filters), ..Default::default() }] {
            let f = selection.filtres();
            assert_eq!(f.potentials, ["Fort"]);
            assert!(f.email && f.hide_chains && f.hide_dnc);
        }
    }
}
