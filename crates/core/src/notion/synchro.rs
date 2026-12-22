//! Synchronisation : lire Notion, garder ce qui a été saisi, puis écrire ce qui a changé dans l'app.

use std::collections::{BTreeMap, HashMap, HashSet};

use futures::StreamExt;
use md5::{Digest, Md5};
use rusqlite::{OptionalExtension, Transaction, params};
use serde::Serialize;
use serde_json::Value;

use super::client::{Client, Echec};
use super::colonnes::{
    ASSIGNE, COLONNES, EMAIL_ENVOYE, Genre, ID_OSM, NOTE, POTENTIEL, RELANCE, STATUT, Structure, Valeur, genre, role,
};
use super::fusion;
use crate::analyse::EtatSite;
use crate::base::Base;
use crate::base::commerces::{self, Commerce};
use crate::base::filtres::{self, Filtres};
use crate::potentiel::{self, Potentiel};
use crate::reglages::{Libelles, Magasin, adresse_plausible};
use crate::suivi::{Statut, exclure};
use crate::taches::Tache;
use crate::texte::{plier, pluriel};
use crate::{Erreur, Res, temps};

/// Écritures en cours en même temps. Le rythme reste celui du client.
const EN_PARALLELE: usize = 3;
/// Fiches vérifiées ensemble avant et après leur création.
pub(super) const LOT: usize = 50;
const ECHECS_DE_SUITE: usize = 3;

const TELEPHONE: &str = "Téléphone";
const EMAIL: &str = "Email";
const SITE: &str = "Site";
const ANALYSE: &str = "Dernière analyse";
/// Colonnes laissées telles quelles si Notion a une analyse plus récente (B20).
const DE_L_ANALYSE: [&str; 6] = ["État du site", "Score", "Priorité", "Raison priorité", "Problèmes", ANALYSE];
/// Une valeur vide de l'app n'efface pas ces colonnes (B07).
const JAMAIS_VIDEES: [&str; 4] = [TELEPHONE, EMAIL, "Adresse", SITE];
/// Colonnes que l'équipe remplit aussi : la dernière valeur lue est gardée, pour savoir qui l'a changée.
const SUIVIES: [&str; 7] = [STATUT, RELANCE, POTENTIEL, NOTE, ASSIGNE, TELEPHONE, EMAIL];

/// Clé de `meta` : quand Notion a été lu en entier pour la dernière fois, même si rien n'a changé (B148).
pub const LU_LE: &str = "notion_lu_le";

/// Ce que l'utilisateur envoie.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Commerces dont la fiche est créée ou mise à jour. Une saisie en attente part dans tous les cas.
    pub filtres: Filtres,
    /// Recréer les fiches supprimées dans Notion, avec leur dernier statut.
    pub recreer: bool,
}

/// Un commerce qui a plusieurs fiches dans Notion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Doublon {
    pub osm_id: String,
    pub name: String,
    pub urls: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Bilan {
    pub created: usize,
    pub updated: usize,
    pub unchanged: usize,
    /// Disparus d'OpenStreetMap : aucune fiche n'est créée.
    pub excluded: usize,
    pub errors: Vec<String>,
    pub duplicates_existing: usize,
    pub doublons: Vec<Doublon>,
    /// Commerces dont la fiche a été supprimée dans Notion. Rien n'est recréé sans accord.
    pub supprimees: Vec<String>,
    /// Leurs identifiants, pour ne recréer que ces fiches.
    pub supprimees_ids: Vec<String>,
    /// Ce que l'utilisateur doit savoir.
    pub avertissements: Vec<String>,
    /// Commerces qui ont une fiche dans Notion après la synchro.
    pub total_notion: usize,
}

fn fiches(n: usize, mot: &str) -> String {
    let mot = match mot {
        "mise à jour" if n > 1 => "mises à jour".to_string(),
        _ if n > 1 => format!("{mot}s"),
        _ => mot.to_string(),
    };
    format!("{} {mot}", pluriel(n, "fiche"))
}

impl Bilan {
    /// Une phrase, qui ne cache pas les échecs (B90).
    pub fn phrase(&self) -> String {
        let mut p = format!(
            "{}, {}, {}.",
            fiches(self.created, "créée"),
            fiches(self.updated, "mise à jour"),
            fiches(self.unchanged, "inchangée")
        );
        if !self.errors.is_empty() {
            p.push_str(&format!(" {} en échec, voir le détail.", pluriel(self.errors.len(), "commerce")));
        }
        if !self.supprimees.is_empty() {
            p.push_str(&format!(" {} dans Notion, non recréées.", fiches(self.supprimees.len(), "supprimée")));
        }
        if !self.doublons.is_empty() {
            p.push_str(&format!(" {} en double dans Notion.", pluriel(self.doublons.len(), "commerce")));
        }
        p
    }

    fn avertir(&mut self, phrase: String) {
        if !self.avertissements.contains(&phrase) {
            self.avertissements.push(phrase);
        }
    }
}

struct Fiche {
    id: String,
    url: String,
    creee: String,
    osm_id: String,
    valeurs: BTreeMap<&'static str, Valeur>,
}

impl Fiche {
    fn valeur(&self, nom: &str) -> &str {
        self.valeurs.get(nom).and_then(Valeur::lue).unwrap_or_default()
    }

    /// La plus ancienne fiche d'un commerce est la bonne. Tous les postes choisissent la même (B21).
    fn rang(&self) -> (&str, &str) {
        (&self.creee, &self.id)
    }
}

#[derive(Default)]
struct Lien {
    page_id: String,
    hash: String,
    lu: BTreeMap<String, String>,
}

/// Suivi au moment de préparer l'envoi : une saisie faite depuis garde sa marque (B91).
#[derive(Clone, PartialEq)]
struct Etat {
    statut: Statut,
    rappel: Option<String>,
    note: String,
    potentiel: Option<&'static str>,
    email: Option<String>,
}

impl Etat {
    fn de(c: &Commerce) -> Self {
        Self {
            statut: c.status,
            rappel: c.relance.clone(),
            note: c.note.clone(),
            potentiel: c.potential_manuel.map(Potentiel::texte),
            email: c.email_sent_at.clone(),
        }
    }
}

/// Une écriture à faire dans Notion.
struct Envoi {
    osm_id: String,
    nom: String,
    /// Vide : fiche à créer.
    page: Option<String>,
    valeurs: BTreeMap<&'static str, Valeur>,
    /// Empreinte des colonnes de l'app, si elles font partie de l'envoi.
    hash: Option<String>,
    /// Absent si une partie de la saisie ne peut pas partir : elle reste en attente.
    etat: Option<Etat>,
}

/// Ce que `rapprocher` doit savoir d'un commerce.
struct Situation<'a> {
    lien: Option<&'a Lien>,
    /// Fait partie des commerces à envoyer.
    choisi: bool,
    /// Une saisie de l'app attend de partir.
    saisie: bool,
}

/// Avancement, et nombre d'échecs de suite.
struct Suivi<'a> {
    tache: &'a Tache,
    fait: usize,
    total: usize,
    echecs: usize,
}

struct Synchro<'a> {
    base: &'a Base,
    client: &'a Client,
    structure: Structure,
    libelles: Libelles,
    recreer: bool,
}

/// Synchronise l'app et Notion.
///
/// L'annulation arrête tout en moins d'une seconde. Chaque écriture est enregistrée aussitôt : une synchro
/// arrêtée reprend où elle en était. Le bilan est publié dans la tâche même en cas d'arrêt.
pub async fn synchroniser(
    base: &Base,
    magasin: &Magasin,
    client: &Client,
    tache: &Tache,
    options: &Options,
) -> Res<Bilan> {
    let mut bilan = Bilan::default();
    let travail = derouler(base, magasin, client, tache, options, &mut bilan);
    let resultat = tache.ou_annuler(travail).await.and_then(|r| r);
    bilan.duplicates_existing = bilan.doublons.len();
    for texte in bilan.errors.iter().chain(&bilan.avertissements) {
        tache.noter(texte);
    }
    if let Value::Object(champs) = serde_json::to_value(&bilan)? {
        for (cle, valeur) in champs {
            tache.resultat(&cle, valeur);
        }
    }
    resultat?;
    tache.noter(bilan.phrase());
    Ok(bilan)
}

async fn derouler(
    base: &Base,
    magasin: &Magasin,
    client: &Client,
    tache: &Tache,
    options: &Options,
    bilan: &mut Bilan,
) -> Res<()> {
    let reglages = magasin.lire();
    tache.phase("Lecture de Notion");
    tache.noter("Connexion à Notion…");
    let ouverte = if !reglages.notion.base_id.trim().is_empty() {
        super::ouvrir(client, &reglages).await?
    } else if !reglages.notion.page_parente_id.trim().is_empty() {
        tache.noter("Création de la base dans Notion…");
        super::creer(client, magasin).await?
    } else {
        return Err(Erreur::Accord {
            code: "notion_a_configurer".into(),
            message: "Indiquez dans les Réglages votre base Notion, ou la page où en créer une.".into(),
        });
    };
    ouverte.structure.exiger()?;
    let s =
        Synchro { base, client, structure: ouverte.structure, libelles: reglages.statuts, recreer: options.recreer };
    let lues = s.lire_fiches(None, &|n| tache.dire(format!("Lecture de Notion : {}…", pluriel(n, "fiche")))).await?;
    tache.noter(format!("{} dans Notion.", pluriel(lues.len(), "fiche")));
    bilan.total_notion =
        lues.iter().map(|f| f.osm_id.as_str()).filter(|id| !id.is_empty()).collect::<HashSet<_>>().len();

    let (envois, choisis) = base.ecrire(|tx| {
        noter_la_lecture(tx, &ouverte.base_id, &lues)?;
        let ordre = filtres::identifiants(tx, &options.filtres)?;
        let mut tous: BTreeMap<String, Commerce> =
            commerces::tous(tx)?.into_iter().map(|c| (c.osm_id.clone(), c)).collect();
        // D'abord les commerces choisis, dans l'ordre du tableau.
        let mut liste: Vec<Commerce> = ordre.iter().filter_map(|id| tous.remove(id)).collect();
        liste.extend(tous.into_values());
        let choisis: HashSet<String> = ordre.into_iter().collect();
        Ok((s.preparer(tx, &liste, &lues, &choisis, bilan)?, choisis))
    })?;
    if choisis.is_empty() {
        tache.noter("Aucun commerce à envoyer.");
    }
    s.avertir(&lues, bilan);

    tache.phase("Envoi vers Notion");
    let (creations, modifications): (Vec<Envoi>, Vec<Envoi>) = envois.into_iter().partition(|e| e.page.is_none());
    let mut suivi = Suivi { tache, fait: 0, total: creations.len() + modifications.len(), echecs: 0 };
    s.modifier(modifications, bilan, &mut suivi).await?;
    s.creer_par_lots(creations, &choisis, bilan, &mut suivi).await
}

impl Synchro<'_> {
    async fn lire_fiches(
        &self,
        filtre: Option<&Value>,
        avancement: &(dyn Fn(usize) + Sync),
    ) -> Result<Vec<Fiche>, Echec> {
        let brutes = self.client.fiches(&self.structure.source, filtre, avancement).await?;
        Ok(brutes.iter().map(|f| self.fiche(f)).collect())
    }

    fn fiche(&self, brute: &Value) -> Fiche {
        let valeurs: BTreeMap<_, _> = COLONNES.iter().map(|c| (c.nom, self.structure.valeur(brute, c.nom))).collect();
        let champ = |nom: &str| brute[nom].as_str().unwrap_or_default().to_string();
        let osm_id = valeurs[ID_OSM].lue().unwrap_or_default().trim().to_string();
        Fiche { id: champ("id"), url: champ("url"), creee: champ("created_time"), osm_id, valeurs }
    }

    /// Reprend dans l'app ce que Notion a de nouveau, et prépare ce qu'il faut y écrire.
    fn preparer(
        &self,
        tx: &Transaction<'_>,
        liste: &[Commerce],
        lues: &[Fiche],
        choisis: &HashSet<String>,
        bilan: &mut Bilan,
    ) -> Res<Vec<Envoi>> {
        let liens = lire_liens(tx)?;
        let saisies: HashSet<String> = {
            let mut r = tx.prepare_cached("SELECT osm_id FROM followups WHERE dirty=1")?;
            r.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?
        };
        let connus: HashSet<&str> = liste.iter().map(|c| c.osm_id.as_str()).collect();
        let par_page: HashMap<&str, &Fiche> = lues.iter().map(|f| (f.id.as_str(), f)).collect();
        let mut par_id: HashMap<&str, Vec<&Fiche>> = HashMap::new();
        // Fiches créées à la main, ou commerce dont l'identifiant OpenStreetMap a changé.
        let mut par_nom: HashMap<(String, String), &Fiche> = HashMap::new();
        for f in lues {
            if !f.osm_id.is_empty() {
                par_id.entry(&f.osm_id).or_default().push(f);
            }
            let adresse = f.valeur("Adresse");
            if !adresse.is_empty() && !connus.contains(f.osm_id.as_str()) {
                par_nom.entry((plier(f.valeur("Nom").trim()), plier(adresse.trim()))).or_insert(f);
            }
        }
        let mut envois = Vec::new();
        let mut refus_invisibles = 0;
        for c in liste {
            let cas = Situation {
                lien: liens.get(&c.osm_id),
                choisi: choisis.contains(&c.osm_id),
                saisie: saisies.contains(&c.osm_id),
            };
            let mut siennes = par_id.remove(c.osm_id.as_str()).unwrap_or_default();
            if siennes.is_empty() {
                let liee = cas.lien.and_then(|l| par_page.get(l.page_id.as_str()).copied());
                siennes.extend(liee.filter(|f| !connus.contains(f.osm_id.as_str())));
            }
            if siennes.is_empty() && !par_nom.is_empty() && !c.address.is_empty() {
                siennes.extend(par_nom.remove(&(plier(c.name.trim()), plier(c.address.trim()))));
            }
            siennes.sort_by(|a, b| a.rang().cmp(&b.rang()));
            if siennes.is_empty() {
                match cas.lien {
                    None if !cas.choisi && c.status == Statut::NePasContacter && !c.gone => refus_invisibles += 1,
                    _ if !cas.choisi => {}
                    Some(_) if !self.recreer => {
                        bilan.supprimees.push(c.name.clone());
                        bilan.supprimees_ids.push(c.osm_id.clone());
                    }
                    None if c.gone => bilan.excluded += 1,
                    _ => envois.push(self.creation(c, bilan)),
                }
                continue;
            }
            if siennes.len() > 1 {
                bilan.doublons.push(Doublon {
                    osm_id: c.osm_id.clone(),
                    name: c.name.clone(),
                    urls: siennes.iter().map(|f| f.url.clone()).collect(),
                });
            }
            match self.rapprocher(tx, c, &siennes, &cas, bilan)? {
                Some(envoi) => envois.push(envoi),
                None if cas.choisi => bilan.unchanged += 1,
                None => {}
            }
        }
        if refus_invisibles > 0 {
            bilan.avertir(format!(
                "{} « {} » n'{} pas de fiche dans Notion : votre équipe ne voit pas ce refus. Incluez ces commerces dans l'envoi.",
                pluriel(refus_invisibles, "commerce"),
                self.libelles.de(Statut::NePasContacter),
                if refus_invisibles > 1 { "ont" } else { "a" }
            ));
        }
        Ok(envois)
    }

    /// Fusionne le suivi d'un commerce et de sa fiche. Rend ce qu'il reste à écrire dans Notion.
    fn rapprocher(
        &self,
        tx: &Transaction<'_>,
        c: &Commerce,
        fiches: &[&Fiche],
        cas: &Situation<'_>,
        bilan: &mut Bilan,
    ) -> Res<Option<Envoi>> {
        let (fiche, saisie) = (fiches[0], cas.saisie);
        let lien = cas.lien.filter(|l| l.page_id == fiche.id);
        let dernier = |nom: &str| lien.and_then(|l| l.lu.get(nom)).map(String::as_str);
        let rappel_lu = temps::jour_local(fiche.valeur(RELANCE)).map(|j| j.to_string()).unwrap_or_default();
        let potentiel_lu = Potentiel::lire(fiche.valeur(POTENTIEL)).map(Potentiel::texte).unwrap_or_default();

        // 1. Le suivi à garder.
        let avant = Etat::de(c);
        let statut = self.statut_a_garder(c, fiches, dernier(STATUT), saisie, bilan);
        let mut rappel =
            fusion::texte(avant.rappel.as_deref().unwrap_or_default(), &rappel_lu, dernier(RELANCE), saisie);
        if matches!(statut, Statut::PasInteresse | Statut::NePasContacter) {
            rappel.clear();
        }
        let choix = fusion::texte(avant.potentiel.unwrap_or_default(), potentiel_lu, dernier(POTENTIEL), saisie);
        let assigne = fusion::texte(&c.assigned, fiche.valeur(ASSIGNE), dernier(ASSIGNE), saisie);
        // Une note trop longue est coupée dans Notion : la version de l'app reste entière.
        let coupee = self.structure.ajuster(NOTE, Valeur::texte(&c.note)).unwrap_or_default();
        let entiere = |lue| if !c.note.is_empty() && coupee.lue() == Some(lue) { c.note.as_str() } else { lue };
        let (note_lue, dernier_note) = (entiere(fiche.valeur(NOTE)), dernier(NOTE).map(entiere));
        let emails = fiches.iter().map(|f| f.valeur(EMAIL_ENVOYE)).chain(avant.email.as_deref());
        let etat = Etat {
            statut,
            rappel: Some(rappel).filter(|r| !r.is_empty()),
            note: fusion::note(&c.note, note_lue, dernier_note, saisie),
            potentiel: Potentiel::lire(&choix).map(Potentiel::texte),
            email: plus_recente(emails).map(String::from),
        };
        if etat != avant || assigne != c.assigned {
            ecrire_suivi(tx, &c.osm_id, &etat, &assigne)?;
        }
        let relu = if self.reprendre_contact(tx, c, fiche, &dernier)? {
            Some(commerces::exiger(tx, &c.osm_id)?)
        } else {
            None
        };
        if statut == Statut::NePasContacter && (relu.is_some() || avant.statut != statut) {
            exclure(tx, &relu.as_ref().unwrap_or(c).email, "Ne pas contacter")?;
        }
        let c = relu.as_ref().unwrap_or(c);

        // 2. Ce que l'équipe remplit aussi : une saisie de l'app, ou une valeur que Notion n'a jamais eue.
        let mut valeurs: BTreeMap<&'static str, Valeur> = BTreeMap::new();
        let mut tout_part = true;
        if self.structure.colonne(STATUT).is_some() {
            let lu = fiche.valeur(STATUT);
            let nouveau = lu.is_empty() && statut != Statut::AContacter;
            if self.role(lu) != Some(statut) && (saisie || nouveau || statut == Statut::NePasContacter) {
                let libelle = self.structure.libelle(statut, &self.libelles);
                // Un choix que l'app ne connaît pas n'est remplacé que par un refus.
                let a_l_equipe = !lu.is_empty() && self.role(lu).is_none() && statut != Statut::NePasContacter;
                if libelle.is_none() {
                    self.noter_statut_absent(statut, bilan);
                }
                match libelle.filter(|_| !a_l_equipe) {
                    Some(libelle) => _ = valeurs.insert(STATUT, Valeur::Texte(libelle)),
                    None => tout_part = false,
                }
            }
        }
        for (nom, garde, lu) in [
            (RELANCE, etat.rappel.as_deref().unwrap_or_default(), rappel_lu.as_str()),
            (POTENTIEL, etat.potentiel.unwrap_or_default(), potentiel_lu),
            (NOTE, &etat.note, fiche.valeur(NOTE)),
        ] {
            let brut = fiche.valeur(nom);
            // Un choix ajouté à la main dans Notion reste, tant que l'app n'en a pas saisi un autre (B173).
            if lu.is_empty() && !brut.is_empty() && dernier(nom) == Some(garde) {
                continue;
            }
            let jamais_eue = !garde.is_empty() && brut.is_empty() && dernier(nom).is_none_or(str::is_empty);
            let v = self.structure.ajuster(nom, Valeur::texte(garde));
            if let Some(v) = v.filter(|v| v.lue().unwrap_or_default() != lu && (saisie || jamais_eue)) {
                valeurs.insert(nom, v);
            }
        }
        let email = Valeur::option(etat.email.as_deref());
        if self.structure.colonne(EMAIL_ENVOYE).is_some() && !email.egale(&fiche.valeurs[EMAIL_ENVOYE], Genre::Date) {
            valeurs.insert(EMAIL_ENVOYE, email);
        }

        // 3. Les colonnes de l'app, si elles ont changé depuis le dernier envoi.
        let mut hash = None;
        if cas.choisi {
            let app = self.valeurs_app(c);
            let empreinte = empreinte(&app);
            if lien.is_none_or(|l| l.hash != empreinte) {
                valeurs.extend(a_ecrire(app, fiche));
            }
            hash = Some(empreinte);
        } else if fiche.osm_id != c.osm_id {
            valeurs.insert(ID_OSM, Valeur::texte(&c.osm_id));
        }

        let mut lu: BTreeMap<&str, &str> = SUIVIES.iter().map(|nom| (*nom, fiche.valeur(nom))).collect();
        lu.insert(RELANCE, &rappel_lu);
        let inconnu = potentiel_lu.is_empty() && !fiche.valeur(POTENTIEL).is_empty();
        lu.insert(POTENTIEL, if inconnu { etat.potentiel.unwrap_or_default() } else { potentiel_lu });
        lier(tx, &c.osm_id, &fiche.id, &lu)?;
        let envoi = Envoi {
            osm_id: c.osm_id.clone(),
            nom: c.name.clone(),
            page: Some(fiche.id.clone()),
            valeurs,
            hash,
            etat: tout_part.then_some(etat),
        };
        if envoi.valeurs.is_empty() {
            conclure(tx, &envoi, &fiche.id)?;
            return Ok(None);
        }
        Ok(Some(envoi))
    }

    fn role(&self, libelle: &str) -> Option<Statut> {
        role(libelle, &self.libelles)
    }

    fn statut_a_garder(
        &self,
        c: &Commerce,
        fiches: &[&Fiche],
        dernier: Option<&str>,
        saisie: bool,
        bilan: &mut Bilan,
    ) -> Statut {
        // Plusieurs fiches : le statut le plus prudent compte (B22).
        let notion = fiches.iter().filter_map(|f| self.role(f.valeur(STATUT))).reduce(fusion::plus_prudent);
        let dernier = dernier.and_then(|l| self.role(l));
        let statut = fusion::statut(c.status, notion, dernier, saisie);
        if saisie && statut != c.status && dernier == Some(Statut::NePasContacter) {
            bilan.avertir(format!(
                "{} reste « {} » : Notion le demande encore. Changez aussi son statut dans Notion.",
                c.name,
                self.libelles.de(statut)
            ));
        }
        statut
    }

    /// Reprend un téléphone, un email ou un site complété à la main dans Notion (B07). Rend vrai si l'app a changé.
    fn reprendre_contact<'l>(
        &self,
        tx: &Transaction<'_>,
        c: &Commerce,
        fiche: &Fiche,
        dernier: &impl Fn(&str) -> Option<&'l str>,
    ) -> Res<bool> {
        let mut change = false;
        for (nom, app, colonne) in [(TELEPHONE, &c.phone, "phone"), (EMAIL, &c.email, "email")] {
            let lu = fiche.valeur(nom).trim();
            let ajuste = self.structure.ajuster(nom, Valeur::texte(app)).unwrap_or_default();
            // Notion n'a pas bougé depuis la dernière lecture : la valeur de l'app est plus récente.
            let ancienne = !app.is_empty() && dernier(nom) == Some(lu);
            if lu.is_empty() || ajuste.lue() == Some(lu) || ancienne || (nom == EMAIL && !adresse_plausible(lu)) {
                continue;
            }
            tx.execute(
                &format!("UPDATE businesses SET {colonne}=?1, {colonne}_manuel=?1 WHERE osm_id=?2"),
                [lu, &c.osm_id],
            )?;
            change = true;
        }
        // Un site noté dans Notion est à confirmer avant de dire au commerçant qu'il n'en a pas.
        let site = fiche.valeur(SITE).trim();
        let nouveau = !site.is_empty() && !c.sites_rejetes.iter().any(|s| s == site);
        if nouveau && c.website.is_empty() && c.site_possible.is_empty() {
            tx.execute(
                "UPDATE businesses SET site_possible=?, site_possible_preuve='Indiqué dans Notion' WHERE osm_id=?",
                [site, &c.osm_id],
            )?;
            change = true;
        }
        if change {
            potentiel::recalculer(tx, Some(&c.osm_id))?;
        }
        Ok(change)
    }

    /// Colonnes remplies par l'app, aux limites de Notion.
    fn valeurs_app(&self, c: &Commerce) -> BTreeMap<&'static str, Valeur> {
        let etat = c.site_state.or(c.website.is_empty().then_some(EtatSite::NonTrouve));
        let problemes: Vec<String> = c.problems.iter().map(|p| format!("• {}", p.phrase)).collect();
        [
            ("Nom", Valeur::texte(&c.name)),
            (ID_OSM, Valeur::texte(&c.osm_id)),
            ("Catégorie", Valeur::texte(&c.category)),
            ("Adresse", Valeur::texte(&c.address)),
            (TELEPHONE, Valeur::texte(&c.phone)),
            (EMAIL, Valeur::texte(&c.email)),
            (SITE, Valeur::texte(&c.website)),
            ("État du site", Valeur::option(etat.map(EtatSite::texte))),
            ("Score", Valeur::nombre(c.score)),
            ("Priorité", Valeur::nombre(Some(c.priority))),
            ("Raison priorité", Valeur::texte(&c.priority_reason)),
            ("Problèmes", Valeur::texte(&problemes.join("\n"))),
            ("Lien OSM", Valeur::texte(&c.osm_url())),
            (ANALYSE, Valeur::option(c.analyzed_at.as_deref())),
        ]
        .into_iter()
        .filter_map(|(nom, v)| Some((nom, self.structure.ajuster(nom, v)?)))
        .collect()
    }

    /// Fiche à créer, avec tout ce que l'app sait déjà : statut, rappel, note, date du dernier email (B05, B06, B24).
    fn creation(&self, c: &Commerce, bilan: &mut Bilan) -> Envoi {
        let mut valeurs = self.valeurs_app(c);
        let hash = Some(empreinte(&valeurs));
        let etat = Etat::de(c);
        let libelle = self.structure.libelle(c.status, &self.libelles);
        for (nom, v) in [
            (STATUT, Valeur::option(libelle.as_deref())),
            (RELANCE, Valeur::option(etat.rappel.as_deref())),
            (POTENTIEL, Valeur::option(etat.potentiel)),
            (NOTE, Valeur::texte(&etat.note)),
            (EMAIL_ENVOYE, Valeur::option(etat.email.as_deref())),
        ] {
            valeurs.extend(self.structure.ajuster(nom, v).map(|v| (nom, v)));
        }
        valeurs.retain(|_, v| !v.est_vide());
        let tout_part = libelle.is_some() || self.structure.colonne(STATUT).is_none();
        if !tout_part {
            self.noter_statut_absent(c.status, bilan);
        }
        Envoi {
            osm_id: c.osm_id.clone(),
            nom: c.name.clone(),
            page: None,
            valeurs,
            hash,
            etat: tout_part.then_some(etat),
        }
    }

    fn noter_statut_absent(&self, statut: Statut, bilan: &mut Bilan) {
        bilan.avertir(format!(
            "Le statut « {} » n'est pas un choix de votre base Notion : il n'y est pas écrit.",
            self.libelles.de(statut)
        ));
    }

    /// Signale les libellés que l'app et Notion n'ont pas en commun.
    fn avertir(&self, lues: &[Fiche], bilan: &mut Bilan) {
        let mut inconnus: Vec<&str> = lues.iter().map(|f| f.valeur(STATUT)).filter(|l| !l.is_empty()).collect();
        inconnus.sort_unstable();
        inconnus.dedup();
        inconnus.retain(|l| self.role(l).is_none());
        if !inconnus.is_empty() {
            let noms: Vec<String> = inconnus.iter().map(|l| format!("« {l} »")).collect();
            bilan.avertir(format!(
                "Statuts de Notion que l'app ne connaît pas : {}. Donnez ces libellés aux statuts dans les Réglages.",
                noms.join(", ")
            ));
        }
        if let Some(blocage) = self.structure.envoi_bloque(&self.libelles) {
            bilan.avertir(blocage);
        }
    }

    /// Modifie des fiches existantes.
    async fn modifier(&self, envois: Vec<Envoi>, bilan: &mut Bilan, suivi: &mut Suivi<'_>) -> Res<()> {
        let mut flux = futures::stream::iter(envois)
            .map(|e| async move {
                let proprietes = self.structure.proprietes(&e.valeurs);
                let page = e.page.clone().unwrap_or_default();
                let r = self.client.modifier_fiche(&page, &proprietes).await;
                (e, r.map(|_| page))
            })
            .buffer_unordered(EN_PARALLELE);
        while let Some((e, r)) = flux.next().await {
            if self.compter(&e, r, bilan, suivi)? {
                bilan.updated += 1;
            }
        }
        Ok(())
    }

    /// Crée les fiches par lots, en vérifiant avant et après qu'un autre poste n'a pas créé les mêmes (B21).
    async fn creer_par_lots(
        &self,
        mut creations: Vec<Envoi>,
        choisis: &HashSet<String>,
        bilan: &mut Bilan,
        suivi: &mut Suivi<'_>,
    ) -> Res<()> {
        while !creations.is_empty() {
            let reste = creations.split_off(creations.len().min(LOT));
            let mut lot = std::mem::replace(&mut creations, reste);
            let ids: Vec<String> = lot.iter().map(|e| e.osm_id.clone()).collect();
            let filtre = self.structure.filtre_ids(&ids);
            let deja = self.lire_fiches(filtre.as_ref(), &|_| ()).await?;
            if !deja.is_empty() {
                let trouves: HashSet<&str> = deja.iter().map(|f| f.osm_id.as_str()).collect();
                lot.retain(|e| !trouves.contains(e.osm_id.as_str()));
                suivi.fait += ids.len() - lot.len();
                let envois = self.base.ecrire(|tx| {
                    let mut liste = Vec::new();
                    for id in &trouves {
                        liste.extend(commerces::lire(tx, id)?);
                    }
                    self.preparer(tx, &liste, &deja, choisis, bilan)
                })?;
                suivi.total += envois.len();
                self.modifier(envois, bilan, suivi).await?;
            }
            let creees = self.creer_un_lot(lot, bilan, suivi).await?;
            if !creees.is_empty() {
                self.retirer_les_doublons(filtre.as_ref(), &creees, bilan).await?;
            }
        }
        Ok(())
    }

    /// Rend les fiches créées : commerce et identifiant de sa fiche.
    async fn creer_un_lot(
        &self,
        lot: Vec<Envoi>,
        bilan: &mut Bilan,
        suivi: &mut Suivi<'_>,
    ) -> Res<Vec<(String, String)>> {
        let mut creees = Vec::new();
        let mut flux = futures::stream::iter(lot)
            .map(|e| async move {
                let r = self.creer_une_fiche(&e).await;
                (e, r)
            })
            .buffer_unordered(EN_PARALLELE);
        while let Some((e, r)) = flux.next().await {
            let page = r.as_ref().ok().cloned();
            if self.compter(&e, r, bilan, suivi)? {
                bilan.created += 1;
                bilan.total_notion += 1;
                creees.extend(page.map(|p| (e.osm_id, p)));
            }
        }
        Ok(creees)
    }

    /// Crée une fiche. Si la réponse se perd, la cherche avant de recommencer (B25).
    async fn creer_une_fiche(&self, e: &Envoi) -> Result<String, Echec> {
        let proprietes = self.structure.proprietes(&e.valeurs);
        let filtre = self.structure.filtre_ids(std::slice::from_ref(&e.osm_id));
        let mut essai = 0;
        loop {
            match self.client.creer_fiche(&self.structure.source, &proprietes).await {
                Ok(page) => return Ok(page["id"].as_str().unwrap_or_default().to_string()),
                Err(echec) if echec.incertain && essai < 2 => {
                    self.client.patienter(essai).await;
                    let trouvees = self.lire_fiches(filtre.as_ref(), &|_| ()).await?;
                    if let Some(f) = trouvees.iter().min_by(|a, b| a.rang().cmp(&b.rang())) {
                        return Ok(f.id.clone());
                    }
                    essai += 1;
                }
                Err(echec) => return Err(echec),
            }
        }
    }

    /// Deux postes ont créé la même fiche : chacun garde la plus ancienne, et retire la sienne si ce n'est pas elle.
    async fn retirer_les_doublons(
        &self,
        filtre: Option<&Value>,
        creees: &[(String, String)],
        bilan: &mut Bilan,
    ) -> Res<()> {
        let relues = self.lire_fiches(filtre, &|_| ()).await?;
        for (osm_id, page) in creees {
            let premiere = relues.iter().filter(|f| f.osm_id == *osm_id).min_by(|a, b| a.rang().cmp(&b.rang()));
            let Some(premiere) = premiere.filter(|f| f.id != *page) else { continue };
            self.client.mettre_a_la_corbeille(page).await?;
            self.base.ecrire(|tx| {
                tx.execute(
                    "UPDATE notion_links SET page_id=?, hash='', lu='{}' WHERE osm_id=?",
                    [&premiere.id, osm_id],
                )?;
                // Rien ne prouve que l'autre fiche contient la même saisie : elle repart à la prochaine synchro.
                tx.execute("UPDATE followups SET dirty=1 WHERE osm_id=?", [osm_id])?;
                Ok(())
            })?;
            bilan.created = bilan.created.saturating_sub(1);
            bilan.total_notion = bilan.total_notion.saturating_sub(1);
            bilan.unchanged += 1;
        }
        Ok(())
    }

    /// Enregistre le résultat d'une écriture. Rend vrai si elle a réussi, une erreur s'il faut tout arrêter (B89).
    fn compter(&self, e: &Envoi, r: Result<String, Echec>, bilan: &mut Bilan, suivi: &mut Suivi<'_>) -> Res<bool> {
        suivi.fait += 1;
        suivi.tache.progres(suivi.fait, suivi.total.max(suivi.fait));
        suivi.tache.dire(&e.nom);
        let echec = match r {
            Ok(page) => {
                suivi.echecs = 0;
                self.base.ecrire(|tx| conclure(tx, e, &page))?;
                return Ok(true);
            }
            Err(echec) => echec,
        };
        // Une fiche disparue ou une valeur refusée ne concerne que ce commerce.
        let isole = echec.statut == 400 || (echec.statut == 404 && e.page.is_some());
        suivi.echecs = if isole { 0 } else { suivi.echecs + 1 };
        bilan.errors.push(if echec.statut == 404 && e.page.is_some() {
            format!("{} : sa fiche n'est plus dans Notion.", e.nom)
        } else {
            format!("{} : {echec}", e.nom)
        });
        if echec.est_definitif() || suivi.echecs >= ECHECS_DE_SUITE {
            // La même phrase ne sert à rien une fois par commerce : elle devient l'erreur de la tâche.
            bilan.errors.truncate(bilan.errors.len().saturating_sub(suivi.echecs));
            return Err(Erreur::Service(format!(
                "{echec} Synchronisation arrêtée : {}, {}.",
                fiches(bilan.created, "créée"),
                fiches(bilan.updated, "mise à jour")
            )));
        }
        Ok(false)
    }
}

/// Note la date de lecture, et oublie les liens d'une autre base : les fiches seront retrouvées ou créées.
fn noter_la_lecture(tx: &Transaction<'_>, base_id: &str, lues: &[Fiche]) -> Res<()> {
    let connue: Option<String> =
        tx.query_row("SELECT valeur FROM meta WHERE cle='notion_base'", [], |l| l.get(0)).optional()?;
    let autre_base = match connue {
        Some(connue) => connue != base_id,
        None => {
            // Base importée : si aucun de ses liens n'existe ici, ils viennent d'une autre base.
            let liens = lire_liens(tx)?;
            let pages: HashSet<&str> = lues.iter().map(|f| f.id.as_str()).collect();
            !liens.is_empty() && !liens.values().any(|l| pages.contains(l.page_id.as_str()))
        }
    };
    if autre_base {
        tx.execute("DELETE FROM notion_links", [])?;
    }
    tx.execute("INSERT OR REPLACE INTO meta (cle, valeur) VALUES ('notion_base', ?)", [base_id])?;
    tx.execute("INSERT OR REPLACE INTO meta (cle, valeur) VALUES (?, ?)", [LU_LE, &temps::maintenant()])?;
    Ok(())
}

/// La plus récente de plusieurs dates, comparées comme des instants.
fn plus_recente<'a>(dates: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    dates.filter_map(|d| Some((temps::lire(d)?, d))).max_by_key(|(instant, _)| *instant).map(|(_, texte)| texte)
}

/// Colonnes de l'app à écrire dans une fiche existante : celles qui diffèrent, sans rien effacer d'utile.
fn a_ecrire(app: BTreeMap<&'static str, Valeur>, fiche: &Fiche) -> BTreeMap<&'static str, Valeur> {
    let analyse = |v: Option<&Valeur>| v.and_then(Valeur::lue).and_then(temps::lire);
    // Un autre poste a analysé le site plus récemment : ses résultats restent (B20).
    let depassee = analyse(fiche.valeurs.get(ANALYSE)) > analyse(app.get(ANALYSE));
    app.into_iter()
        .filter(|(nom, v)| {
            !(v.egale(&fiche.valeurs[nom], genre(nom))
                || (v.est_vide() && JAMAIS_VIDEES.contains(nom))
                || (depassee && DE_L_ANALYSE.contains(nom)))
        })
        .collect()
}

fn lien(l: &rusqlite::Row<'_>) -> rusqlite::Result<Lien> {
    let lu: String = l.get("lu")?;
    Ok(Lien { page_id: l.get("page_id")?, hash: l.get("hash")?, lu: serde_json::from_str(&lu).unwrap_or_default() })
}

fn lire_liens(tx: &Transaction<'_>) -> Res<HashMap<String, Lien>> {
    let mut requete = tx.prepare_cached("SELECT osm_id, page_id, hash, lu FROM notion_links")?;
    let lignes = requete.query_map([], |l| Ok((l.get("osm_id")?, lien(l)?)))?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

/// Relie un commerce à sa fiche et retient ce qui vient d'y être lu. Vaut pour tous les commerces lus (B19).
fn lier(tx: &Transaction<'_>, osm_id: &str, page: &str, lu: &BTreeMap<&str, &str>) -> Res<()> {
    tx.prepare_cached(
        "INSERT INTO notion_links (osm_id, page_id, lu) VALUES (?1,?2,?3)
         ON CONFLICT(osm_id) DO UPDATE SET hash=CASE WHEN page_id=excluded.page_id THEN hash ELSE '' END,
            page_id=excluded.page_id, lu=excluded.lu",
    )?
    .execute([osm_id, page, &serde_json::to_string(lu)?])?;
    Ok(())
}

/// Après une écriture réussie : retient la fiche, ce qu'elle contient, et lève la marque de saisie.
fn conclure(tx: &Transaction<'_>, e: &Envoi, page: &str) -> Res<()> {
    let ancien = tx
        .prepare_cached("SELECT page_id, hash, lu FROM notion_links WHERE osm_id=?")?
        .query_row([&e.osm_id], lien)
        .optional()?;
    let mut lu = ancien.filter(|l| l.page_id == page).map(|l| l.lu).unwrap_or_default();
    for nom in SUIVIES {
        match e.valeurs.get(nom) {
            Some(v) => _ = lu.insert(nom.into(), v.lue().unwrap_or_default().into()),
            None if e.page.is_none() => _ = lu.entry(nom.into()).or_default(),
            None => {}
        }
    }
    tx.prepare_cached(
        "INSERT INTO notion_links (osm_id, page_id, hash, synced_at, lu) VALUES (?1,?2,COALESCE(?3,''),?4,?5)
         ON CONFLICT(osm_id) DO UPDATE SET page_id=excluded.page_id, hash=COALESCE(?3, hash),
            synced_at=excluded.synced_at, lu=excluded.lu",
    )?
    .execute(params![e.osm_id, page, e.hash, temps::maintenant(), serde_json::to_string(&lu)?])?;
    if let Some(etat) = &e.etat {
        tx.prepare_cached(
            "UPDATE followups SET dirty=0 WHERE osm_id=? AND dirty=1 AND status=? AND relance IS ? AND note=?
                AND potential IS ? AND email_sent_at IS ?",
        )?
        .execute(params![e.osm_id, etat.statut.cle(), etat.rappel, etat.note, etat.potentiel, etat.email])?;
    }
    Ok(())
}

/// Enregistre un suivi venu de Notion. Ne touche pas à la marque de saisie.
fn ecrire_suivi(tx: &Transaction<'_>, osm_id: &str, e: &Etat, assigne: &str) -> Res<()> {
    tx.prepare_cached(
        "INSERT INTO followups (osm_id, status, relance, note, potential, email_sent_at, assigned, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
         ON CONFLICT(osm_id) DO UPDATE SET status=excluded.status, relance=excluded.relance, note=excluded.note,
            potential=excluded.potential, email_sent_at=excluded.email_sent_at, assigned=excluded.assigned,
            updated_at=excluded.updated_at",
    )?
    .execute(params![
        osm_id,
        e.statut.cle(),
        e.rappel,
        e.note,
        e.potentiel,
        e.email,
        assigne,
        temps::maintenant()
    ])?;
    Ok(())
}

/// Empreinte des colonnes de l'app : une fiche dont rien n'a changé n'est pas réécrite.
fn empreinte(valeurs: &BTreeMap<&'static str, Valeur>) -> String {
    let mut somme = Md5::new();
    for (nom, v) in valeurs {
        let texte = match v {
            Valeur::Vide => String::new(),
            Valeur::Texte(t) => t.clone(),
            Valeur::Nombre(n) => n.to_string(),
        };
        somme.update(format!("{nom}\u{1f}{texte}\u{1e}"));
    }
    somme.finalize().iter().map(|o| format!("{o:02x}")).collect()
}
