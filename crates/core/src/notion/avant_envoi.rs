//! Notion vu par l'envoi d'emails : relit le statut et la date du dernier email, et réserve un commerce.

use std::collections::{HashMap, HashSet};

use futures::future::BoxFuture;
use rusqlite::{OptionalExtension, params};
use serde_json::Value;

use super::client::{Client, Echec};
use super::colonnes::{EMAIL_ENVOYE, ID_OSM, STATUT, Structure, Valeur, role};
use super::fusion::{self, plus_prudent};
use super::synchro::LOT;
use crate::base::{Base, commerces};
use crate::emails::fiches::{Fiche, Fiches, Lues};
use crate::reglages::{Libelles, Reglages};
use crate::suivi::{Statut, exclure};
use crate::{Res, temps};

/// S'ouvre une fois par lot, puis se consulte avant chaque email (B11).
pub struct Controle {
    base: Base,
    client: Client,
    libelles: Libelles,
    /// Colonnes de la base Notion, ou la raison pour laquelle elle n'a pas pu être lue.
    structure: Result<Structure, String>,
}

/// Ce que Notion dit d'un commerce, toutes ses fiches réunies.
#[derive(Default)]
struct Lu {
    statut: Option<Statut>,
    inconnu: Option<String>,
    email: Option<String>,
    page: String,
}

impl Lu {
    fn fiche(self) -> Result<Fiche, String> {
        match (self.statut, self.inconnu) {
            // Un seul libellé inconnu suffit : il peut vouloir dire « ne plus contacter ».
            (_, Some(libelle)) => {
                Err(format!("l'app ne connaît pas « {libelle} ». Associez-le dans Réglages, Notion."))
            }
            (None, None) => Err("la case est vide dans Notion.".into()),
            (Some(statut), None) => Ok(Fiche { statut, email_envoye_le: self.email }),
        }
    }
}

impl Controle {
    /// Lit les colonnes de la base. Un échec se voit à la première lecture : rien ne part alors (OPT-7).
    pub async fn ouvrir(base: &Base, client: &Client, reglages: &Reglages) -> Self {
        let client = client.presse();
        let structure = match super::ouvrir(&client, reglages).await {
            Ok(o) if o.structure.colonne(ID_OSM).is_none() => Err("la colonne « ID OSM » manque.".into()),
            Ok(o) => Ok(o.structure),
            Err(e) => Err(e.to_string()),
        };
        Self { base: base.clone(), client, libelles: reglages.statuts.clone(), structure }
    }

    fn liens(&self, ids: &[String]) -> Res<HashMap<String, String>> {
        self.base.lire(|c| {
            let mut r = c.prepare_cached("SELECT page_id FROM notion_links WHERE osm_id=?")?;
            let mut liens = HashMap::new();
            for id in ids {
                let page: Option<String> = r.query_row([id], |l| l.get(0)).optional()?;
                liens.extend(page.map(|p| (id.clone(), p)));
            }
            Ok(liens)
        })
    }

    async fn chercher(&self, ids: &[String]) -> Result<Lues, String> {
        let structure = self.structure.as_ref().map_err(Clone::clone)?;
        let mut lues = Lues::new();
        for lot in ids.chunks(LOT) {
            let liens = self.liens(lot).map_err(|e| e.to_string())?;
            let lus = self.lire(structure, lot, &liens).await.map_err(|e| e.to_string())?;
            self.retenir(&lus).map_err(|e| e.to_string())?;
            lues.extend(lus.into_iter().map(|(id, lu)| (id, lu.fiche())));
        }
        Ok(lues)
    }

    /// Statut et date d'email de chaque commerce qui a une fiche.
    async fn lire(
        &self,
        structure: &Structure,
        lot: &[String],
        liens: &HashMap<String, String>,
    ) -> Result<HashMap<String, Lu>, Echec> {
        let filtre = structure.filtre_ids(lot);
        let demandes: HashSet<&str> = lot.iter().map(String::as_str).collect();
        let mut lus: HashMap<String, Lu> = HashMap::new();
        for fiche in &self.client.fiches(&structure.source, filtre.as_ref(), &|_| ()).await? {
            let id = structure.valeur(fiche, ID_OSM).lue().unwrap_or_default().trim().to_string();
            if demandes.contains(id.as_str()) {
                self.ajouter(structure, fiche, lus.entry(id).or_default());
            }
        }
        // Commerce lié à une fiche qui porte un autre « ID OSM » : l'identifiant a changé dans OpenStreetMap.
        for (id, page) in liens {
            if lus.contains_key(id) {
                continue;
            }
            match self.client.page(page).await {
                Ok(fiche) if fiche["in_trash"] != true => {
                    self.ajouter(structure, &fiche, lus.entry(id.clone()).or_default());
                }
                // Fiche supprimée : il reste le suivi de l'app.
                Ok(_) => {}
                Err(e) if e.statut == 404 => {}
                Err(e) => return Err(e),
            }
        }
        Ok(lus)
    }

    fn ajouter(&self, structure: &Structure, fiche: &Value, lu: &mut Lu) {
        if let Some(libelle) = structure.valeur(fiche, STATUT).lue() {
            match role(libelle, &self.libelles) {
                Some(statut) => lu.statut = Some(lu.statut.map_or(statut, |s| plus_prudent(s, statut))),
                None => lu.inconnu = Some(libelle.to_string()),
            }
        }
        if let Some(date) = structure.valeur(fiche, EMAIL_ENVOYE).lue()
            && lu.email.as_deref().and_then(temps::lire) < temps::lire(date)
        {
            lu.email = Some(date.to_string());
        }
        if lu.page.is_empty() {
            lu.page = fiche["id"].as_str().unwrap_or_default().to_string();
        }
    }

    /// Met le suivi de l'app à jour avec ce qui vient d'être lu.
    fn retenir(&self, lus: &HashMap<String, Lu>) -> Res<()> {
        self.base.ecrire(|tx| {
            for (id, lu) in lus {
                let Some(c) = commerces::lire(tx, id)? else { continue };
                let saisie: bool = tx
                    .prepare_cached("SELECT dirty FROM followups WHERE osm_id=?")?
                    .query_row([id], |l| l.get(0))
                    .optional()?
                    .unwrap_or(false);
                let statut = fusion::statut(c.status, lu.statut, None, saisie);
                let envoye = c.email_sent_at.as_deref().and_then(temps::lire);
                let email = lu.email.clone().filter(|d| temps::lire(d) > envoye);
                if statut != c.status || email.is_some() {
                    tx.prepare_cached(
                        "INSERT INTO followups (osm_id, status, email_sent_at, updated_at) VALUES (?1,?2,?3,?4)
                         ON CONFLICT(osm_id) DO UPDATE SET status=excluded.status,
                            email_sent_at=COALESCE(excluded.email_sent_at, email_sent_at),
                            updated_at=excluded.updated_at",
                    )?
                    .execute(params![id, statut.cle(), email, temps::maintenant()])?;
                }
                if statut == Statut::NePasContacter && c.status != statut {
                    exclure(tx, &c.email, "Ne pas contacter")?;
                }
                tx.prepare_cached("INSERT OR IGNORE INTO notion_links (osm_id, page_id) VALUES (?,?)")?
                    .execute([id, &lu.page])?;
            }
            Ok(())
        })
    }

    /// Un commerce sans fiche, ou une base sans cette colonne : la prochaine synchro écrira la date.
    async fn dater(&self, osm_id: &str, date: Option<&str>) -> Result<(), String> {
        let structure = self.structure.as_ref().map_err(Clone::clone)?;
        let page = self.liens(&[osm_id.to_string()]).map_err(|e| e.to_string())?.remove(osm_id);
        let (Some(page), true) = (page, structure.colonne(EMAIL_ENVOYE).is_some()) else {
            return Ok(());
        };
        let proprietes = structure.proprietes([(&EMAIL_ENVOYE, &Valeur::option(date))]);
        self.client.modifier_fiche(&page, &proprietes).await.map(|_| ()).map_err(|e| e.to_string())
    }
}

impl Fiches for Controle {
    fn relire<'a>(&'a self, osm_ids: &'a [String]) -> BoxFuture<'a, Result<Lues, String>> {
        Box::pin(self.chercher(osm_ids))
    }

    fn reserver<'a>(&'a self, osm_id: &'a str, date: &'a str) -> BoxFuture<'a, Result<(), String>> {
        Box::pin(self.dater(osm_id, Some(date)))
    }

    fn liberer<'a>(&'a self, osm_id: &'a str, avant: Option<&'a str>) -> BoxFuture<'a, Result<(), String>> {
        Box::pin(self.dater(osm_id, avant))
    }

    fn blocage(&self) -> Option<String> {
        self.structure.as_ref().ok()?.envoi_bloque(&self.libelles)
    }
}
