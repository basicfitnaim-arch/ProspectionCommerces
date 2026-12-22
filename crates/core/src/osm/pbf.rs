//! Lecture des commerces d'un fichier `.osm.pbf`, bloc par bloc et sur tous les cœurs.
//!
//! Un commerce tracé comme un bâtiment (chemin ou relation) est placé au centre de son rectangle, comme le
//! fait Overpass. Il faut donc relire le fichier pour connaître la position de ses coins.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use osmpbf::{Blob, BlobDecode, BlobReader, Element, PrimitiveBlock, RelMemberType};
use rayon::iter::{ParallelBridge, ParallelIterator};
use rusqlite::{Transaction, params};

use crate::categories::{CLES, Etiquettes, est_un_commerce};
use crate::{Erreur, Res, temps};

use super::convertir::{enseignes, est_utile};
use super::geometrie::Cadre;
use super::regions::Region;

/// Un commerce du fichier.
#[derive(Debug, Clone, PartialEq)]
pub struct Trouve {
    pub osm_id: String,
    pub lat: f64,
    pub lon: f64,
    pub is_chain: bool,
    pub tags: Etiquettes,
}

#[derive(Debug, Default)]
pub struct Lecture {
    pub commerces: Vec<Trouve>,
    /// Date des données, si le fichier la donne.
    pub donnees_du: Option<String>,
}

const NOEUDS: u8 = 1;
const CHEMINS: u8 = 2;

/// Commerce dont la position dépend d'autres objets.
struct ADessiner {
    osm_id: String,
    tags: Etiquettes,
    noeuds: Vec<i64>,
    chemins: Vec<i64>,
}

#[derive(Default)]
struct Recolte {
    commerces: Vec<Trouve>,
    a_dessiner: Vec<ADessiner>,
    /// Sorte d'objets de chaque bloc, pour ne pas rouvrir les autres.
    sortes: Vec<(usize, u8)>,
    donnees_du: Option<String>,
}

struct Compteur<R> {
    lecture: R,
    lus: Arc<AtomicU64>,
}

impl<R: Read> Read for Compteur<R> {
    fn read(&mut self, tampon: &mut [u8]) -> std::io::Result<usize> {
        let n = self.lecture.read(tampon)?;
        self.lus.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

fn abime(e: impl std::fmt::Display) -> Erreur {
    Erreur::service(format!("Le fichier de la région est illisible ({e}). Téléchargez-le à nouveau."))
}

/// Suit une lecture : reçoit la part déjà lue, de 0 à 1, et rend faux pour arrêter.
pub type Suivre<'a> = &'a (dyn Fn(f64) -> bool + Sync);

/// Ouvre les blocs voulus du fichier, en parallèle.
fn parcourir(
    chemin: &Path,
    (debut, part): (f64, f64),
    suivre: Suivre<'_>,
    voulu: impl Fn(usize) -> bool + Sync,
    travail: impl Fn(usize, BlobDecode<'_>) -> Res<()> + Sync,
) -> Res<()> {
    let fichier = File::open(chemin)?;
    let taille = fichier.metadata()?.len().max(1) as f64;
    let lus = Arc::new(AtomicU64::new(0));
    let lecteur = BlobReader::new(BufReader::with_capacity(1 << 20, Compteur { lecture: fichier, lus: lus.clone() }));
    lecteur.enumerate().par_bridge().try_for_each(|(i, blob): (usize, osmpbf::Result<Blob>)| {
        let blob = blob.map_err(abime)?;
        if !suivre(debut + part * lus.load(Ordering::Relaxed) as f64 / taille) {
            return Err(Erreur::Annule);
        }
        if voulu(i) { travail(i, blob.decode().map_err(abime)?) } else { Ok(()) }
    })
}

/// Étiquettes d'un commerce, ou rien si l'objet n'en est pas un. La plupart des objets s'arrêtent au premier test.
fn commerce<'a>(tags: impl Iterator<Item = (&'a str, &'a str)>) -> Option<Etiquettes> {
    let tags: Vec<(&str, &str)> = tags.collect();
    if !tags.iter().any(|(c, _)| CLES.contains(c)) || !tags.iter().any(|(c, v)| *c == "name" && !v.trim().is_empty()) {
        return None;
    }
    let tags: Etiquettes = tags.iter().filter(|(c, _)| est_utile(c)).map(|(c, v)| ((*c).into(), (*v).into())).collect();
    est_un_commerce(&tags).then_some(tags)
}

fn recolter(bloc: &PrimitiveBlock, recolte: &mut Recolte) -> u8 {
    let mut sorte = 0;
    let mut poser = |id: i64, lat: f64, lon: f64, tags: Option<Etiquettes>| {
        if let Some(tags) = tags {
            recolte.commerces.push(Trouve { osm_id: format!("node/{id}"), lat, lon, is_chain: false, tags });
        }
    };
    let mut a_dessiner = Vec::new();
    for objet in bloc.elements() {
        match objet {
            Element::DenseNode(n) => {
                sorte |= NOEUDS;
                poser(n.id(), n.lat(), n.lon(), commerce(n.tags()));
            }
            Element::Node(n) => {
                sorte |= NOEUDS;
                poser(n.id(), n.lat(), n.lon(), commerce(n.tags()));
            }
            Element::Way(w) => {
                sorte |= CHEMINS;
                if let Some(tags) = commerce(w.tags()) {
                    let osm_id = format!("way/{}", w.id());
                    a_dessiner.push(ADessiner { osm_id, tags, noeuds: w.refs().collect(), chemins: Vec::new() });
                }
            }
            Element::Relation(r) => {
                if let Some(tags) = commerce(r.tags()) {
                    let membres = |sorte| r.members().filter(move |m| m.member_type == sorte).map(|m| m.member_id);
                    a_dessiner.push(ADessiner {
                        osm_id: format!("relation/{}", r.id()),
                        tags,
                        noeuds: membres(RelMemberType::Node).collect(),
                        chemins: membres(RelMemberType::Way).collect(),
                    });
                }
            }
        }
    }
    recolte.a_dessiner.append(&mut a_dessiner);
    sorte
}

fn vider<T>(verrou: Mutex<T>) -> T {
    verrou.into_inner().unwrap_or_else(PoisonError::into_inner)
}

/// Lit tous les commerces nommés d'un fichier.
pub fn lire(chemin: &Path, suivre: Suivre<'_>) -> Res<Lecture> {
    let recolte = Mutex::new(Recolte::default());
    parcourir(
        chemin,
        (0.0, 0.6),
        suivre,
        |_| true,
        |i, contenu| {
            let mut locale = Recolte::default();
            match contenu {
                BlobDecode::OsmHeader(entete) => {
                    locale.donnees_du = entete
                        .osmosis_replication_timestamp()
                        .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
                        .map(temps::ecrire);
                }
                BlobDecode::OsmData(bloc) => {
                    let sorte = recolter(&bloc, &mut locale);
                    locale.sortes.push((i, sorte));
                }
                BlobDecode::Unknown(_) => {}
            }
            let mut recolte = recolte.lock().unwrap_or_else(PoisonError::into_inner);
            recolte.commerces.append(&mut locale.commerces);
            recolte.a_dessiner.append(&mut locale.a_dessiner);
            recolte.sortes.append(&mut locale.sortes);
            recolte.donnees_du = locale.donnees_du.or(recolte.donnees_du.take());
            Ok(())
        },
    )?;
    let Recolte { mut commerces, mut a_dessiner, sortes, donnees_du } = vider(recolte);
    let sortes: HashMap<usize, u8> = sortes.into_iter().collect();
    let contient = |i: usize, sorte: u8| sortes.get(&i).is_some_and(|s| s & sorte != 0);
    dessiner_relations(chemin, suivre, &mut a_dessiner, |i| contient(i, CHEMINS))?;
    let positions = positions(chemin, suivre, &a_dessiner, |i| contient(i, NOEUDS))?;
    for objet in a_dessiner {
        let mut cadre = Cadre::VIDE;
        objet.noeuds.iter().filter_map(|n| positions.get(n)).for_each(|(lat, lon)| cadre.etendre(*lat, *lon));
        // Un objet sans aucun coin connu est hors de la région : il est lu avec la région voisine.
        if let Some((lat, lon)) = cadre.centre() {
            commerces.push(Trouve { osm_id: objet.osm_id, lat, lon, is_chain: false, tags: objet.tags });
        }
    }
    commerces.sort_by(|a, b| a.osm_id.cmp(&b.osm_id));
    commerces.dedup_by(|a, b| a.osm_id == b.osm_id);
    let marques = enseignes(&commerces.iter().map(|c| &c.tags).collect::<Vec<_>>());
    for (c, enseigne) in commerces.iter_mut().zip(marques) {
        c.is_chain = enseigne;
    }
    Ok(Lecture { commerces, donnees_du })
}

/// Remplace les chemins membres d'une relation par leurs nœuds.
fn dessiner_relations(
    chemin: &Path,
    suivre: Suivre<'_>,
    objets: &mut [ADessiner],
    voulu: impl Fn(usize) -> bool + Sync,
) -> Res<()> {
    let voulus: HashSet<i64> = objets.iter().flat_map(|o| o.chemins.iter().copied()).collect();
    if voulus.is_empty() {
        return Ok(());
    }
    let trouves: Mutex<HashMap<i64, Vec<i64>>> = Mutex::default();
    parcourir(chemin, (0.6, 0.1), suivre, voulu, |_, contenu| {
        if let BlobDecode::OsmData(bloc) = contenu {
            for chemin in bloc.groups().flat_map(|g| g.ways()).filter(|w| voulus.contains(&w.id())) {
                let noeuds = chemin.refs().collect();
                trouves.lock().unwrap_or_else(PoisonError::into_inner).insert(chemin.id(), noeuds);
            }
        }
        Ok(())
    })?;
    let trouves = vider(trouves);
    for objet in objets {
        objet.noeuds.extend(objet.chemins.iter().filter_map(|c| trouves.get(c)).flatten());
    }
    Ok(())
}

fn positions(
    chemin: &Path,
    suivre: Suivre<'_>,
    objets: &[ADessiner],
    voulu: impl Fn(usize) -> bool + Sync,
) -> Res<HashMap<i64, (f64, f64)>> {
    let voulus: HashSet<i64> = objets.iter().flat_map(|o| o.noeuds.iter().copied()).collect();
    if voulus.is_empty() {
        return Ok(HashMap::new());
    }
    let trouvees: Mutex<HashMap<i64, (f64, f64)>> = Mutex::default();
    parcourir(chemin, (0.7, 0.3), suivre, voulu, |_, contenu| {
        let BlobDecode::OsmData(bloc) = contenu else {
            return Ok(());
        };
        let mut locales = Vec::new();
        for groupe in bloc.groups() {
            let denses = groupe.dense_nodes().filter(|n| voulus.contains(&n.id()));
            locales.extend(denses.map(|n| (n.id(), (n.lat(), n.lon()))));
            let simples = groupe.nodes().filter(|n| voulus.contains(&n.id()));
            locales.extend(simples.map(|n| (n.id(), (n.lat(), n.lon()))));
        }
        trouvees.lock().unwrap_or_else(PoisonError::into_inner).extend(locales);
        Ok(())
    })?;
    Ok(vider(trouvees))
}

/// Remplace les commerces d'une région dans le catalogue. Ceux qui n'y étaient pas sont datés, sauf la première fois.
pub fn enregistrer(tx: &Transaction<'_>, region: &Region, lecture: &Lecture, secours: &str) -> Res<()> {
    let maintenant = temps::maintenant();
    let deja: bool = tx.prepare("SELECT 1 FROM regions WHERE id=?")?.exists([&region.id])?;
    let mut avant: HashMap<String, Option<String>> = HashMap::new();
    if deja {
        let mut requete = tx.prepare("SELECT osm_id, vu_le FROM catalogue WHERE region=?")?;
        let lignes = requete.query_map([&region.id], |l| Ok((l.get(0)?, l.get(1)?)))?;
        avant = lignes.collect::<Result<_, _>>()?;
        tx.execute("DELETE FROM catalogue WHERE region=?", [&region.id])?;
    }
    let mut ajout = tx.prepare(
        "INSERT OR REPLACE INTO catalogue (osm_id, region, lat, lon, is_chain, vu_le, tags) VALUES (?,?,?,?,?,?,?)",
    )?;
    for c in &lecture.commerces {
        let vu_le = match avant.remove(&c.osm_id) {
            Some(date) => date,
            None => deja.then(|| maintenant.clone()),
        };
        let tags = serde_json::to_string(&c.tags)?;
        ajout.execute(params![c.osm_id, region.id, c.lat, c.lon, c.is_chain, vu_le, tags])?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO regions (id, nom, url, telechargee_le, donnees_du, commerces, contour)
         VALUES (?,?,?,?,?,?,?)",
        params![
            region.id,
            region.nom,
            region.url,
            maintenant,
            lecture.donnees_du.as_deref().unwrap_or(secours),
            i64::try_from(lecture.commerces.len()).unwrap_or(i64::MAX),
            serde_json::to_string(&region.contour)?
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osm::essai_pbf::Fabrique;

    fn ecrire(octets: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("essai.osm.pbf");
        std::fs::write(&chemin, octets).unwrap();
        (d, chemin)
    }

    fn complet() -> Vec<u8> {
        let mut f = Fabrique::nouvelle(Vec::new(), 1_790_000_000).unwrap();
        f.noeud(1, 45.44, 4.387, &[("name", "Le Fournil"), ("shop", "bakery"), ("wheelchair", "yes")]).unwrap();
        f.noeud(2, 45.0, 4.0, &[]).unwrap();
        f.noeud(3, 45.2, 4.4, &[]).unwrap();
        f.noeud(4, 45.1, 4.1, &[("shop", "bakery")]).unwrap();
        f.noeud(5, 45.1, 4.1, &[("name", "Mairie"), ("amenity", "townhall")]).unwrap();
        f.noeud(6, 45.1, 4.1, &[("name", "Vide"), ("shop", "vacant")]).unwrap();
        f.noeud(7, 46.0, 5.0, &[("name", "Double"), ("shop", "bakery;pastry")]).unwrap();
        f.couper().unwrap();
        f.chemin(10, &[2, 3, 2], &[("name", "Garage du Pont"), ("shop", "car_repair")]).unwrap();
        f.chemin(11, &[2, 7], &[]).unwrap();
        f.chemin(12, &[99], &[("name", "Hors région"), ("shop", "books")]).unwrap();
        f.couper().unwrap();
        f.relation(20, &[10, 11], &[("name", "Hôtel du Parc"), ("tourism", "hotel")]).unwrap();
        f.finir().unwrap()
    }

    #[test]
    fn osm5_noeuds_chemins_et_relations() {
        let (_d, chemin) = ecrire(&complet());
        let lecture = lire(&chemin, &|_| true).unwrap();
        assert_eq!(lecture.donnees_du.as_deref(), Some("2026-09-21T14:13:20+00:00"));
        let vus: Vec<(&str, f64, f64)> = lecture.commerces.iter().map(|c| (c.osm_id.as_str(), c.lat, c.lon)).collect();
        let proche = |a: f64, b: f64| (a - b).abs() < 1e-7;
        let attendus =
            [("node/1", 45.44, 4.387), ("node/7", 46.0, 5.0), ("relation/20", 45.5, 4.5), ("way/10", 45.1, 4.2)];
        assert_eq!(vus.len(), attendus.len(), "{vus:?}");
        for (vu, attendu) in vus.iter().zip(attendus) {
            assert!(vu.0 == attendu.0 && proche(vu.1, attendu.1) && proche(vu.2, attendu.2), "{vu:?} {attendu:?}");
        }
        assert!(!lecture.commerces[0].tags.contains_key("wheelchair"));
    }

    #[test]
    fn un_fichier_abime_ou_une_annulation_arretent_la_lecture() {
        let entier = complet();
        let (_d, coupe) = ecrire(&entier[..entier.len() - 20]);
        assert!(matches!(lire(&coupe, &|_| true), Err(Erreur::Service(_))));
        let (_d, autre) = ecrire(b"<html>erreur</html>");
        assert!(lire(&autre, &|_| true).is_err());
        let (_d, bon) = ecrire(&entier);
        assert!(matches!(lire(&bon, &|_| false), Err(Erreur::Annule)));
    }
}
