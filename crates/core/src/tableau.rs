//! Tableau de bord, calculé sur le suivi local. Il commence par les rendez-vous (P14).

use std::collections::BTreeMap;

use chrono::{Duration, NaiveDate};
use rusqlite::{Connection, params};
use serde::Serialize;

use crate::base::commerces::compter_par;
use crate::base::filtres::NON_ANALYSE;
use crate::{Res, temps};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Contacts {
    pub rendez_vous: i64,
    pub appels: i64,
    pub visites: i64,
    pub emails: i64,
    /// « Un rendez-vous pour N contacts ». Nul sans rendez-vous.
    pub contacts_par_rdv: Option<i64>,
}

impl Contacts {
    fn total(&self) -> i64 {
        self.appels + self.visites + self.emails
    }
}

#[derive(Debug, Serialize)]
pub struct ParPersonne {
    pub nom: String,
    pub fiches: i64,
    pub contactees: i64,
    pub interesses: i64,
    pub clients: i64,
}

#[derive(Debug, Serialize)]
pub struct ParCategorie {
    pub nom: String,
    /// Commerces présents, hors enseignes.
    pub commerces: i64,
    /// Parmi eux, ceux dont aucun site n'est connu.
    pub sans_site: i64,
    /// Commerces déjà contactés.
    pub fiches: i64,
    pub interesses: i64,
    pub clients: i64,
}

#[derive(Debug, Serialize)]
pub struct RendezVous {
    pub osm_id: String,
    pub name: String,
    pub rdv_at: String,
}

#[derive(Debug, Serialize)]
pub struct Tableau {
    /// Nombre de jours de la période. 0 : depuis le début.
    pub jours: u32,
    pub periode: Contacts,
    /// Mêmes comptes sur les `jours` d'avant. Nul sans aucun contact, ou depuis le début.
    pub precedente: Option<Contacts>,
    pub prochains: Vec<RendezVous>,
    /// Rappels dus aujourd'hui ou avant.
    pub relances: i64,
    /// Parmi eux, ceux qui étaient dus avant aujourd'hui.
    pub relances_en_retard: i64,
    /// Commerces suivis, par rôle de statut.
    pub statuses: BTreeMap<String, i64>,
    pub states: BTreeMap<String, i64>,
    pub potentials: BTreeMap<String, i64>,
    pub categories: Vec<ParCategorie>,
    pub assigned: Vec<ParPersonne>,
    pub in_notion: i64,
    pub last_sync: Option<String>,
}

const SUIVIS: &str = "businesses b JOIN followups f ON f.osm_id=b.osm_id";
const ACTIFS: &str = "b.gone=0 AND b.is_chain=0";

/// Rappels dus aujourd'hui ou avant, sans les commerces fermés à la vente (B147).
pub fn relances(c: &Connection) -> Res<i64> {
    relances_dues(c, temps::aujourdhui())
}

fn relances_dues(c: &Connection, au_plus_tard: NaiveDate) -> Res<i64> {
    let sql = format!(
        "SELECT count(*) FROM {SUIVIS} WHERE b.gone=0 AND f.relance<>'' AND f.relance<=?
         AND f.status NOT IN ('client','pas_interesse','ne_pas_contacter')"
    );
    Ok(c.prepare_cached(&sql)?.query_row([au_plus_tard.to_string()], |l| l.get(0))?)
}

/// Contacts notés de `depuis` (compris) à `avant` (non compris). Vide : sans borne.
fn contacts(c: &Connection, depuis: &str, avant: &str) -> Res<Contacts> {
    let mut comptes = c.query_row(
        "SELECT count(*) FILTER (WHERE resultat='rendez_vous'), count(*) FILTER (WHERE canal='appel'),
                count(*) FILTER (WHERE canal='visite'), count(*) FILTER (WHERE canal='email')
         FROM interactions WHERE annulee_le IS NULL AND at>=?1 AND (?2='' OR at<?2)",
        [depuis, avant],
        |l| {
            Ok(Contacts {
                rendez_vous: l.get(0)?,
                appels: l.get(1)?,
                visites: l.get(2)?,
                emails: l.get(3)?,
                contacts_par_rdv: None,
            })
        },
    )?;
    let rdv = comptes.rendez_vous;
    comptes.contacts_par_rdv = (rdv > 0).then(|| (comptes.total() + rdv / 2) / rdv);
    Ok(comptes)
}

pub fn calculer(c: &Connection, jours: u32) -> Res<Tableau> {
    let jour = temps::aujourdhui();
    let il_y_a = |n: u32| temps::debut_du_jour(jour + Duration::days(1) - Duration::days(i64::from(n)));
    let (periode, precedente) = if jours == 0 {
        (contacts(c, "", "")?, None)
    } else {
        let depuis = il_y_a(jours);
        let avant = contacts(c, &il_y_a(jours.saturating_mul(2)), &depuis)?;
        (contacts(c, &depuis, "")?, (avant.total() > 0).then_some(avant))
    };
    let aujourdhui = jour.to_string();
    let prochains = c
        .prepare(&format!(
            "SELECT b.osm_id, b.name, f.rdv_at FROM {SUIVIS}
             WHERE f.rdv_at>=? AND f.status NOT IN ('pas_interesse','ne_pas_contacter') ORDER BY f.rdv_at LIMIT 10"
        ))?
        .query_map([&aujourdhui], |l| Ok(RendezVous { osm_id: l.get(0)?, name: l.get(1)?, rdv_at: l.get(2)? }))?
        .collect::<Result<_, _>>()?;
    let categories = c
        .prepare(&format!(
            "SELECT b.category, count(*) FILTER (WHERE {ACTIFS}) AS commerces,
                    count(*) FILTER (WHERE {ACTIFS} AND b.website=''),
                    count(*) FILTER (WHERE f.status<>'a_contacter') AS fiches,
                    count(*) FILTER (WHERE f.status='interesse'), count(*) FILTER (WHERE f.status='client')
             FROM businesses b LEFT JOIN followups f ON f.osm_id=b.osm_id
             GROUP BY 1 HAVING commerces>0 OR fiches>0 ORDER BY fiches DESC, commerces DESC, 1 LIMIT 12"
        ))?
        .query_map([], |l| {
            Ok(ParCategorie {
                nom: l.get(0)?,
                commerces: l.get(1)?,
                sans_site: l.get(2)?,
                fiches: l.get(3)?,
                interesses: l.get(4)?,
                clients: l.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let assigned = c
        .prepare(
            "SELECT assigned, count(*), count(*) FILTER (WHERE status<>'a_contacter'),
                    count(*) FILTER (WHERE status='interesse'), count(*) FILTER (WHERE status='client')
             FROM followups WHERE assigned<>'' GROUP BY 1 ORDER BY 2 DESC, 1",
        )?
        .query_map(params![], |l| {
            Ok(ParPersonne {
                nom: l.get(0)?,
                fiches: l.get(1)?,
                contactees: l.get(2)?,
                interesses: l.get(3)?,
                clients: l.get(4)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    // Un commerce jamais touché est à contacter, comme dans Résultats. Un client disparu d'OpenStreetMap reste un client.
    let statuses =
        compter_par(c, "COALESCE(f.status,'a_contacter')", "b.gone=0 AND b.is_chain=0 OR f.status<>'a_contacter'")?;
    let mut states = compter_par(c, "COALESCE(b.site_state,'')", ACTIFS)?;
    if let Some(n) = states.remove("") {
        states.insert(NON_ANALYSE.into(), n);
    }
    Ok(Tableau {
        jours,
        periode,
        precedente,
        prochains,
        relances: relances(c)?,
        relances_en_retard: relances_dues(c, jour - Duration::days(1))?,
        statuses,
        states,
        potentials: compter_par(c, "COALESCE(f.potential, b.potential_auto)", ACTIFS)?,
        categories,
        assigned,
        in_notion: c.query_row("SELECT count(*) FROM notion_links", [], |l| l.get(0))?,
        last_sync: c.query_row("SELECT max(synced_at) FROM notion_links", [], |l| l.get(0))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::Base;
    use crate::base::commerces::tests::{ajouter, donnees};
    use crate::suivi::{Canal, Changements, NouveauResultat, Resultat, annuler, modifier, noter};

    #[test]
    fn p14_les_rendez_vous_d_abord() {
        let (_d, base) = Base::d_essai();
        for i in 0..4 {
            ajouter(&base, &donnees(&format!("node/{i}"), &format!("Commerce {i}")), "Lyon");
        }
        let demain = (temps::aujourdhui() + Duration::days(1)).to_string();
        let un = |i: usize, canal, resultat| NouveauResultat {
            osm_id: format!("node/{i}"),
            canal,
            resultat,
            note: String::new(),
            relance: Some(temps::aujourdhui().to_string()),
            rdv_at: Some(format!("{demain}T10:00")),
        };
        base.ecrire(|tx| {
            noter(tx, &un(0, Canal::Appel, Resultat::PasDeReponse))?;
            noter(tx, &un(0, Canal::Appel, Resultat::RendezVous))?;
            noter(tx, &un(1, Canal::Visite, Resultat::ARappeler))?;
            noter(tx, &un(2, Canal::Email, Resultat::EmailEnvoye))?;
            let erreur = noter(tx, &un(3, Canal::Appel, Resultat::RendezVous))?;
            annuler(tx, erreur)
        })
        .unwrap();
        let t = base.lire(|c| calculer(c, 30)).unwrap();
        let attendu = Contacts { rendez_vous: 1, appels: 2, visites: 1, emails: 1, contacts_par_rdv: Some(4) };
        assert_eq!(t.periode, attendu, "un résultat annulé ne compte pas");
        assert_eq!((t.relances, t.prochains.len(), t.prochains[0].name.as_str()), (2, 1, "Commerce 0"));
        assert_eq!(t.states[NON_ANALYSE], 4);
    }

    #[test]
    fn le_tableau_compare_a_la_periode_d_avant() {
        let (_d, base) = Base::d_essai();
        ajouter(&base, &donnees("node/1", "Avec suivi"), "Lyon");
        ajouter(&base, &donnees("node/2", "Sans suivi"), "Lyon");
        let hier = (temps::aujourdhui() - Duration::days(1)).to_string();
        let appel = NouveauResultat {
            osm_id: "node/1".into(),
            canal: Canal::Appel,
            resultat: Resultat::Interesse,
            note: String::new(),
            relance: None,
            rdv_at: None,
        };
        base.ecrire(|tx| {
            noter(tx, &appel)?;
            let ch = Changements { relance: Some(hier), assigned: Some("Camille".into()), ..Default::default() };
            modifier(tx, "node/1", &ch)?;
            tx.execute("UPDATE businesses SET website='https://a.test' WHERE osm_id='node/1'", [])?;
            Ok(())
        })
        .unwrap();
        let t = base.lire(|c| calculer(c, 7)).unwrap();
        assert_eq!((t.periode.appels, t.precedente), (1, None));
        assert_eq!((t.relances, t.relances_en_retard, t.assigned[0].interesses), (1, 1, 1));
        assert_eq!((t.statuses["a_contacter"], t.statuses["interesse"]), (1, 1), "jamais touché : à contacter");
        let k = &t.categories[0];
        assert_eq!((k.commerces, k.sans_site, k.fiches, k.interesses), (2, 1, 1, 1));

        let il_y_a = temps::debut_du_jour(temps::aujourdhui() - Duration::days(8));
        base.ecrire(|tx| Ok(tx.execute("UPDATE interactions SET at=?", [il_y_a])?)).unwrap();
        let t = base.lire(|c| calculer(c, 7)).unwrap();
        assert_eq!((t.periode.appels, t.precedente.map(|p| p.appels)), (0, Some(1)));
        assert_eq!(base.lire(|c| calculer(c, 0)).unwrap().precedente, None, "rien avant le début");
    }

    #[test]
    fn b147_un_commerce_ferme_n_est_pas_a_relancer() {
        let (_d, base) = Base::d_essai();
        ajouter(&base, &donnees("node/1", "Client"), "Lyon");
        let ch = Changements {
            status: Some(crate::suivi::Statut::Client),
            relance: Some(temps::aujourdhui().to_string()),
            ..Default::default()
        };
        base.ecrire(|tx| modifier(tx, "node/1", &ch)).unwrap();
        assert_eq!(base.lire(|c| calculer(c, 7)).unwrap().relances, 0);
    }
}
