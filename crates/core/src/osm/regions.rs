//! Fichiers régionaux de Geofabrik : choix de la région, téléchargement et liste (OSM-5, OSM-10).
//!
//! L'app garde les commerces dans la table `catalogue`, puis supprime le fichier.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use futures::StreamExt;
use md5::{Digest, Md5};
use reqwest::header::{CONTENT_LENGTH, LAST_MODIFIED, RANGE};
use reqwest::{Method, Response, StatusCode};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;

use crate::base::Base;
use crate::chemins::{Chemins, ecrire_atomique};
use crate::reglages::Reglages;
use crate::reseau::{Reseau, cause};
use crate::taches::Tache;
use crate::{Erreur, Res, temps};

use super::geometrie::{Contour, Forme};
use super::{pbf, refus};

/// Une région de moins de 30 jours n'est pas téléchargée à nouveau par la mise à jour hebdomadaire.
pub const FRAICHEUR_JOURS: f64 = 30.0;
const DUREE_INDEX: Duration = Duration::from_secs(30 * 24 * 3600);
/// Sans aucun octet pendant ce temps, le téléchargement s'arrête et pourra reprendre.
const SILENCE: Duration = Duration::from_secs(30);

/// Une région que Geofabrik propose.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub id: String,
    pub nom: String,
    pub parent: Option<String>,
    pub url: String,
    pub contour: Contour,
}

/// Une région déjà sur le poste.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RegionLocale {
    pub id: String,
    pub nom: String,
    pub telechargee_le: String,
    pub donnees_du: String,
    pub commerces: i64,
    /// Plus de 30 jours : une mise à jour est conseillée.
    pub vieille: bool,
    #[serde(skip)]
    pub contour: Contour,
}

/// Région à télécharger, à montrer à l'utilisateur avant de commencer.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Annonce {
    pub id: String,
    pub nom: String,
    /// Taille du fichier. Vide si le serveur ne la donne pas.
    pub octets: Option<u64>,
    /// Part déjà reçue lors d'un téléchargement interrompu.
    pub deja: u64,
    pub donnees_du: Option<String>,
}

/// `480 Mo`, `1,2 Go`.
pub fn taille_en_phrase(octets: u64) -> String {
    let mo = octets as f64 / 1e6;
    if mo >= 1000.0 {
        format!("{:.1} Go", mo / 1000.0).replace('.', ",")
    } else if mo >= 1.0 {
        format!("{mo:.0} Mo")
    } else {
        "moins de 1 Mo".into()
    }
}

/// Geofabrik écrit les noms sans accents.
fn nom_francais(id: &str, nom: &str) -> String {
    match id {
        "rhone-alpes" => "Rhône-Alpes",
        "ile-de-france" => "Île-de-France",
        "franche-comte" => "Franche-Comté",
        "midi-pyrenees" => "Midi-Pyrénées",
        "provence-alpes-cote-d-azur" => "Provence-Alpes-Côte d’Azur",
        "reunion" => "La Réunion",
        _ => nom,
    }
    .into()
}

/// Lit l'index de Geofabrik. Les régions sans fichier ou sans contour sont ignorées.
pub fn lire_index(octets: &[u8]) -> Res<Vec<Region>> {
    let illisible = || Erreur::service("La liste des régions de Geofabrik est illisible. Réessayez plus tard.");
    let index: Value = serde_json::from_slice(octets).map_err(|_| illisible())?;
    let regions: Vec<Region> = index["features"]
        .as_array()
        .ok_or_else(illisible)?
        .iter()
        .filter_map(|f| {
            let p = &f["properties"];
            let id = p["id"].as_str()?;
            let contour = Contour::lire(&f["geometry"]);
            Some(Region {
                id: id.into(),
                nom: nom_francais(id, p["name"].as_str().unwrap_or(id)),
                parent: p["parent"].as_str().map(String::from),
                url: p["urls"]["pbf"].as_str()?.into(),
                contour,
            })
            .filter(|r| !r.contour.est_vide())
        })
        .collect();
    if regions.is_empty() { Err(illisible()) } else { Ok(regions) }
}

/// Régions qui couvrent ces points, en partant du premier. Parmi des régions de taille voisine, celle qui
/// couvre le plus de points : les grands ensembles, comme les Alpes, ne servent que faute de mieux.
/// Un point qui n'est dans aucune région (la mer) est ignoré.
pub fn choisir<'a>(regions: &'a [Region], points: &[(f64, f64)]) -> Vec<&'a Region> {
    let parents: HashSet<&str> = regions.iter().filter_map(|r| r.parent.as_deref()).collect();
    let cadres: Vec<_> = regions.iter().map(|r| r.contour.cadre()).collect();
    // Les plus petites régions d'abord : celles qui ne sont découpées en aucune autre à cet endroit.
    let candidates = |(lat, lon): (f64, f64)| -> HashSet<usize> {
        let dans: Vec<usize> = (0..regions.len())
            .filter(|i| cadres[*i].contient(lat, lon) && regions[*i].contour.contient(lat, lon))
            .collect();
        dans.iter()
            .copied()
            .filter(|i| {
                !parents.contains(regions[*i].id.as_str())
                    || !dans.iter().any(|j| regions[*j].parent.as_deref() == Some(&regions[*i].id))
            })
            .collect()
    };
    let mut restants: Vec<HashSet<usize>> = points.iter().map(|p| candidates(*p)).filter(|c| !c.is_empty()).collect();
    let mut choisies = Vec::new();
    while let Some(premier) = restants.first() {
        let couverts = |i: usize| restants.iter().filter(|c| c.contains(&i)).count();
        let etendue = |i: usize| regions[i].contour.etendue();
        let petite = premier.iter().map(|i| etendue(*i)).fold(f64::MAX, f64::min);
        let Some(meilleure) = premier
            .iter()
            .copied()
            .filter(|i| etendue(*i) <= petite * 3.0)
            .max_by(|a, b| couverts(*a).cmp(&couverts(*b)).then_with(|| etendue(*b).total_cmp(&etendue(*a))))
        else {
            break;
        };
        restants.retain(|c| !c.contains(&meilleure));
        choisies.push(&regions[meilleure]);
    }
    choisies
}

/// Adresse d'un fichier sur le serveur choisi dans les Réglages : l'index nomme toujours celui de Geofabrik.
fn sur_le_serveur(service: &str, adresse: &str) -> String {
    match url::Url::parse(adresse) {
        Ok(u) => format!("{service}{}", u.path()),
        Err(_) => format!("{service}/{}", adresse.trim_start_matches('/')),
    }
}

async fn demander(reseau: &Reseau, service: &str, methode: Method, adresse: &str, depuis: u64) -> Res<Response> {
    let refuse = |attente| {
        Erreur::service(format!(
            "Geofabrik refuse les demandes pour le moment. Réessayez {}.",
            refus::en_phrase(attente)
        ))
    };
    if let Some(attente) = refus::attente(service) {
        return Err(refuse(attente));
    }
    let mut requete = reseau.services.request(methode, adresse);
    if depuis > 0 {
        requete = requete.header(RANGE, format!("bytes={depuis}-"));
    }
    let reponse = tokio::time::timeout(SILENCE, requete.send())
        .await
        .map_err(|_| Erreur::service("Geofabrik ne répond pas. Réessayez plus tard."))?
        .map_err(|e| Erreur::service(format!("Impossible de joindre Geofabrik : {}.", cause(&e))))?;
    match reponse.status() {
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => Err(refuse(refus::noter(service, reponse.headers()))),
        s if s.is_success() || s == StatusCode::RANGE_NOT_SATISFIABLE => Ok(reponse),
        s => Err(Erreur::service(format!("Geofabrik a répondu une erreur {}. Réessayez plus tard.", s.as_u16()))),
    }
}

/// Régions proposées, gardées 30 jours sur le poste. Sans réseau, l'ancienne liste sert encore.
pub async fn index(chemins: &Chemins, reseau: &Reseau, reglages: &Reglages) -> Res<Vec<Region>> {
    oublier_les_abandons(chemins);
    let fichier = chemins.regions().join("index-v1.json");
    let garde = std::fs::read(&fichier).ok().and_then(|o| lire_index(&o).ok());
    let age = std::fs::metadata(&fichier)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|d| SystemTime::now().duration_since(d).ok());
    if let Some(regions) = &garde
        && age.is_some_and(|a| a < DUREE_INDEX)
    {
        return Ok(regions.clone());
    }
    let service = reglages.services.geofabrik();
    let recu = async {
        let reponse = demander(reseau, service, Method::GET, &format!("{service}/index-v1.json"), 0).await?;
        let octets = tokio::time::timeout(SILENCE * 2, reponse.bytes())
            .await
            .map_err(|_| Erreur::service("Geofabrik ne répond pas. Réessayez plus tard."))?
            .map_err(|e| Erreur::service(format!("Impossible de joindre Geofabrik : {}.", cause(&e))))?;
        let regions = lire_index(&octets)?;
        ecrire_atomique(&fichier, &octets)?;
        Ok(regions)
    }
    .await;
    match (recu, garde) {
        (Err(Erreur::Service(_)), Some(regions)) => Ok(regions),
        (recu, _) => recu,
    }
}

/// Régions présentes sur le poste.
pub fn liste(c: &Connection) -> Res<Vec<RegionLocale>> {
    let mut requete =
        c.prepare_cached("SELECT id, nom, telechargee_le, donnees_du, commerces, contour FROM regions ORDER BY nom")?;
    let lignes = requete.query_map([], |l| {
        let telechargee_le: String = l.get(2)?;
        Ok(RegionLocale {
            id: l.get(0)?,
            nom: l.get(1)?,
            vieille: temps::jours_depuis(&telechargee_le).is_none_or(|j| j >= FRAICHEUR_JOURS),
            telechargee_le,
            donnees_du: l.get(3)?,
            commerces: l.get(4)?,
            contour: serde_json::from_str(&l.get::<_, String>(5)?).unwrap_or_default(),
        })
    })?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

/// Retire une région et ses commerces du catalogue. Les commerces suivis par l'utilisateur restent.
/// Un téléchargement commencé est effacé aussi.
pub fn supprimer(base: &Base, chemins: &Chemins, id: &str) -> Res<()> {
    let partiel = Partiel::de(chemins, id);
    let commence = partiel.recu() > 0;
    partiel.effacer();
    let presente = base.ecrire(|tx| {
        tx.execute("DELETE FROM catalogue WHERE region=?", [id])?;
        Ok(tx.execute("DELETE FROM regions WHERE id=?", [id])? > 0)
    })?;
    if presente || commence { Ok(()) } else { Err(Erreur::Introuvable("Cette région n'est pas sur ce poste.".into())) }
}

/// Efface les téléchargements abandonnés depuis un mois : ils pèsent plusieurs centaines de Mo.
fn oublier_les_abandons(chemins: &Chemins) {
    let ancien = |f: &std::fs::DirEntry| {
        let age = f.metadata().and_then(|m| m.modified()).ok().and_then(|d| d.elapsed().ok());
        f.path().extension().is_some_and(|e| e == "partiel") && age.is_some_and(|a| a > DUREE_INDEX)
    };
    let fichiers = std::fs::read_dir(chemins.regions()).into_iter().flatten().flatten();
    for abandon in fichiers.filter(ancien) {
        let _ = std::fs::remove_file(abandon.path());
        let _ = std::fs::remove_file(abandon.path().with_extension("md5"));
    }
}

/// Régions du poste qui touchent la zone, et points de la zone qu'aucune ne couvre.
pub fn couverture(locales: &[RegionLocale], forme: &Forme) -> (Vec<RegionLocale>, Vec<(f64, f64)>) {
    let points = forme.reperes();
    let utiles: Vec<RegionLocale> =
        locales.iter().filter(|r| points.iter().any(|(a, o)| r.contour.contient(*a, *o))).cloned().collect();
    let manquants = points.into_iter().filter(|(a, o)| !utiles.iter().any(|r| r.contour.contient(*a, *o))).collect();
    (utiles, manquants)
}

/// Fichier en cours de téléchargement et somme de contrôle attendue : elle dit si la reprise est possible.
struct Partiel {
    fichier: PathBuf,
    somme: PathBuf,
}

impl Partiel {
    fn de(chemins: &Chemins, id: &str) -> Self {
        let nom: String = id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let dossier = chemins.regions();
        Self { fichier: dossier.join(format!("{nom}.partiel")), somme: dossier.join(format!("{nom}.md5")) }
    }

    fn recu(&self) -> u64 {
        std::fs::metadata(&self.fichier).map_or(0, |m| m.len())
    }

    fn effacer(&self) {
        let _ = std::fs::remove_file(&self.fichier);
        let _ = std::fs::remove_file(&self.somme);
    }

    /// Prépare la reprise. Une autre somme veut dire un autre fichier : on repart de zéro.
    fn reprendre(&self, somme: &str) -> Res<u64> {
        if std::fs::read_to_string(&self.somme).is_ok_and(|s| s == somme) {
            return Ok(self.recu());
        }
        self.effacer();
        std::fs::write(&self.somme, somme)?;
        Ok(0)
    }
}

/// Taille et date du fichier d'une région, sans le télécharger.
pub async fn annoncer(chemins: &Chemins, reseau: &Reseau, reglages: &Reglages, region: &Region) -> Res<Annonce> {
    let service = reglages.services.geofabrik();
    let reponse = demander(reseau, service, Method::HEAD, &sur_le_serveur(service, &region.url), 0).await?;
    let entete = |nom| reponse.headers().get(nom).and_then(|v| v.to_str().ok());
    let octets = entete(CONTENT_LENGTH).and_then(|t| t.parse().ok()).filter(|n| *n > 0);
    let donnees_du = entete(LAST_MODIFIED).and_then(date_http);
    let deja = Partiel::de(chemins, &region.id).recu();
    Ok(Annonce { id: region.id.clone(), nom: region.nom.clone(), octets, deja, donnees_du })
}

fn date_http(texte: &str) -> Option<String> {
    chrono::DateTime::parse_from_rfc2822(texte).ok().map(|d| temps::ecrire(d.to_utc()))
}

/// Télécharge une région, vérifie le fichier, range ses commerces, puis supprime le fichier.
/// Rend le nombre de commerces. Un arrêt en route garde ce qui est reçu : le prochain essai reprend là.
pub async fn telecharger(
    base: &Base,
    chemins: &Chemins,
    reseau: &Reseau,
    reglages: &Reglages,
    tache: &Tache,
    id: &str,
) -> Res<usize> {
    tache.phase("region");
    let regions = tache.ou_annuler(index(chemins, reseau, reglages)).await??;
    let region = regions
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| Erreur::Introuvable("Cette région n'existe pas chez Geofabrik.".into()))?;
    let partiel = Partiel::de(chemins, id);
    let date = recevoir(reseau, reglages, tache, &region, &partiel).await?;
    tache.phase("lecture");
    tache.noter(format!("Lecture des commerces de la région {}…", region.nom));
    let (fichier, suivi) = (partiel.fichier.clone(), tache.clone());
    let lecture = tokio::task::spawn_blocking(move || {
        pbf::lire(&fichier, &|part| {
            suivi.progres((part * 100.0) as usize, 100);
            !suivi.annulee()
        })
    })
    .await
    .unwrap_or_else(|_| Err(Erreur::service("Le fichier de la région est illisible. Téléchargez-le à nouveau.")));
    let lecture = match lecture {
        // Un fichier dont la somme est juste mais qui ne se lit pas ne servira jamais.
        Err(e @ Erreur::Service(_)) => {
            partiel.effacer();
            return Err(e);
        }
        autre => autre?,
    };
    tache.continuer()?;
    let nombre = lecture.commerces.len();
    base.ecrire(|tx| pbf::enregistrer(tx, &region, &lecture, date.as_deref().unwrap_or_default()))?;
    partiel.effacer();
    tache.noter(format!("Région {} prête : {nombre} commerces.", region.nom));
    Ok(nombre)
}

/// Reçoit le fichier et vérifie sa somme de contrôle. Rend la date donnée par le serveur.
async fn recevoir(
    reseau: &Reseau,
    reglages: &Reglages,
    tache: &Tache,
    region: &Region,
    partiel: &Partiel,
) -> Res<Option<String>> {
    let service = reglages.services.geofabrik();
    let adresse = sur_le_serveur(service, &region.url);
    let somme = tache.ou_annuler(somme_attendue(reseau, service, &adresse)).await??;
    let mut recu = partiel.reprendre(&somme)?;
    let reponse = tache.ou_annuler(demander(reseau, service, Method::GET, &adresse, recu)).await??;
    let date = reponse.headers().get(LAST_MODIFIED).and_then(|v| v.to_str().ok()).and_then(date_http);
    // 416 : tout était déjà là. 200 : le serveur ne sait pas reprendre, il renvoie tout.
    if reponse.status() != StatusCode::RANGE_NOT_SATISFIABLE {
        if reponse.status() != StatusCode::PARTIAL_CONTENT {
            recu = 0;
        }
        let recu_avant = recu;
        // Sans taille annoncée, `total` reste au point de départ.
        let total = recu + reponse.content_length().unwrap_or(0);
        let phrase = |n: u64| {
            let sur = if total > recu_avant { format!(" sur {}", taille_en_phrase(total)) } else { String::new() };
            format!("Téléchargement de {} : {}{sur}", region.nom, taille_en_phrase(n))
        };
        tache.noter(phrase(recu));
        let mut fichier = std::fs::OpenOptions::new()
            .create(true)
            .append(recu > 0)
            .write(true)
            .truncate(recu == 0)
            .open(&partiel.fichier)?;
        let interrompu =
            || Erreur::service("Le téléchargement s'est interrompu. Relancez-le : il reprendra où il s'est arrêté.");
        let mut flux = reponse.bytes_stream();
        let mut dernier = std::time::Instant::now();
        while let Some(morceau) =
            tache.ou_annuler(tokio::time::timeout(SILENCE, flux.next())).await?.map_err(|_| interrompu())?
        {
            let morceau = morceau.map_err(|_| interrompu())?;
            fichier.write_all(&morceau)?;
            recu += morceau.len() as u64;
            if dernier.elapsed() > Duration::from_millis(250) || recu == total {
                dernier = std::time::Instant::now();
                tache.progres(usize::try_from(recu).unwrap_or(usize::MAX), usize::try_from(total).unwrap_or(0));
                tache.dire(phrase(recu));
            }
        }
        fichier.sync_all()?;
        if recu < total {
            return Err(interrompu());
        }
    }
    let chemin = partiel.fichier.clone();
    let calculee = tokio::task::spawn_blocking(move || somme_du_fichier(&chemin))
        .await
        .map_err(|_| Erreur::interne("Le fichier de la région n'a pas pu être vérifié."))??;
    if calculee == somme {
        return Ok(date);
    }
    partiel.effacer();
    Err(Erreur::service("Le fichier reçu est abîmé : il a été supprimé. Relancez le téléchargement."))
}

async fn somme_attendue(reseau: &Reseau, service: &str, adresse: &str) -> Res<String> {
    let reponse = demander(reseau, service, Method::GET, &format!("{adresse}.md5"), 0).await?;
    let texte = reponse.text().await.unwrap_or_default();
    let somme = texte.split_whitespace().next().unwrap_or_default().to_lowercase();
    if somme.len() == 32 && somme.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(somme)
    } else {
        Err(Erreur::service("La somme de contrôle du fichier est illisible. Réessayez plus tard."))
    }
}

fn somme_du_fichier(chemin: &Path) -> Res<String> {
    let mut fichier = std::fs::File::open(chemin)?;
    let mut calcul = Md5::new();
    let mut tampon = vec![0; 1 << 20];
    loop {
        match fichier.read(&mut tampon)? {
            0 => break,
            n => calcul.update(&tampon[..n]),
        }
    }
    Ok(calcul.finalize().iter().map(|o| format!("{o:02x}")).collect())
}

#[cfg(any(test, feature = "essais"))]
pub mod essai {
    //! Faux Geofabrik : un index, un fichier, sa somme, et la reprise par `Range`.

    use super::{Digest, Md5};
    use crate::essais::{Reponse, Requete};

    pub fn somme(octets: &[u8]) -> String {
        Md5::digest(octets).iter().map(|o| format!("{o:02x}")).collect()
    }

    pub fn repondre(requete: &Requete, index: &serde_json::Value, fichier: &[u8]) -> Reponse {
        if requete.chemin == "/index-v1.json" {
            return Reponse::json(200, index);
        }
        if requete.chemin.ends_with(".md5") {
            return Reponse::nouvelle(200, format!("{}  essai.osm.pbf\n", somme(fichier)));
        }
        let debut =
            requete.entetes.get("range").and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse().ok());
        let reponse = match debut {
            Some(debut) if debut >= fichier.len() => Reponse::nouvelle(416, ""),
            Some(debut) => Reponse::nouvelle(206, &fichier[debut..]),
            None => Reponse::nouvelle(200, fichier),
        };
        reponse.entete("Last-Modified", "Sun, 20 Dec 2026 21:21:00 GMT")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{Reponse, Requete, Serveur};
    use crate::osm::essai_pbf::{fichier, index as faux_index};
    use serde_json::json;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    const DATE: i64 = 1_790_000_000;

    fn pbf() -> Vec<u8> {
        fichier(
            DATE,
            &[
                (1, 45.44, 4.387, &[("name", "Le Fournil"), ("shop", "bakery")]),
                (2, 45.45, 4.39, &[("name", "Chez Paul"), ("amenity", "bar")]),
            ],
        )
    }

    fn index_loire() -> Value {
        faux_index("loire", "Loire", [45.0, 46.0, 4.0, 5.0])
    }

    struct Poste {
        _dossier: tempfile::TempDir,
        base: Base,
        chemins: Chemins,
        reseau: Reseau,
        reglages: Reglages,
    }

    fn poste(serveur: &Serveur) -> Poste {
        let dossier = tempfile::tempdir().unwrap();
        let chemins = Chemins::ouvrir(dossier.path()).unwrap();
        let base = Base::ouvrir(&chemins.base()).unwrap();
        let mut reglages = Reglages::default();
        reglages.services.geofabrik = serveur.url();
        Poste { _dossier: dossier, base, chemins, reseau: Reseau::d_essai(&[]), reglages }
    }

    impl Poste {
        async fn telecharger(&self, tache: &Tache) -> Res<usize> {
            telecharger(&self.base, &self.chemins, &self.reseau, &self.reglages, tache, "loire").await
        }

        fn restes(&self) -> Vec<String> {
            let noms = std::fs::read_dir(self.chemins.regions()).unwrap();
            let mut noms: Vec<String> = noms.map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
            noms.sort();
            noms
        }
    }

    #[tokio::test]
    async fn osm10_telechargement_complet_puis_fichier_supprime() {
        let serveur = Serveur::nouveau(|r: &Requete| essai::repondre(r, &index_loire(), &pbf())).await;
        let p = poste(&serveur);
        let regions = index(&p.chemins, &p.reseau, &p.reglages).await.unwrap();
        let annonce = annoncer(&p.chemins, &p.reseau, &p.reglages, &regions[0]).await.unwrap();
        assert_eq!((annonce.octets, annonce.deja), (Some(pbf().len() as u64), 0));
        assert_eq!(annonce.donnees_du.as_deref(), Some("2026-12-20T21:21:00+00:00"));
        assert_eq!(p.telecharger(&Tache::d_essai()).await.unwrap(), 2);
        assert_eq!(p.restes(), ["index-v1.json"], "le fichier est supprimé");
        let locales = p.base.lire(liste).unwrap();
        assert_eq!((locales.len(), locales[0].commerces, locales[0].vieille), (1, 2, false));
        assert_eq!(locales[0].donnees_du, "2026-09-21T14:13:20+00:00");
        // OSM-1, OSM-2 : le serveur choisi reçoit tout, sans contact personnel.
        for r in serveur.recues() {
            assert_eq!(r.entetes["user-agent"], "ProspectionCommerces/2.0");
        }
        supprimer(&p.base, &p.chemins, "loire").unwrap();
        let restants: i64 =
            p.base.lire(|c| Ok(c.query_row("SELECT count(*) FROM catalogue", [], |l| l.get(0))?)).unwrap();
        assert_eq!(restants, 0);
        assert!(supprimer(&p.base, &p.chemins, "loire").is_err());
    }

    #[tokio::test]
    async fn osm10_un_telechargement_coupe_reprend_ou_il_en_etait() {
        let coupe = Arc::new(AtomicBool::new(true));
        let etat = coupe.clone();
        let serveur = Serveur::nouveau(move |r: &Requete| {
            if r.chemin.ends_with(".osm.pbf") && r.methode == "GET" && etat.load(Ordering::SeqCst) {
                // Annonce tout le fichier, n'en envoie qu'une partie.
                return Reponse { statut: 200, tronquer: Some(100), ..Reponse::nouvelle(200, pbf()) };
            }
            essai::repondre(r, &index_loire(), &pbf())
        })
        .await;
        let p = poste(&serveur);
        let e = p.telecharger(&Tache::d_essai()).await.unwrap_err();
        assert!(e.to_string().contains("reprendra"), "{e}");
        assert_eq!(Partiel::de(&p.chemins, "loire").recu(), 100);
        coupe.store(false, Ordering::SeqCst);
        serveur.vider();
        assert_eq!(p.telecharger(&Tache::d_essai()).await.unwrap(), 2);
        let demande = serveur.recues().into_iter().find(|r| r.chemin.ends_with(".osm.pbf")).unwrap();
        assert_eq!(demande.entetes["range"], "bytes=100-");
        // Un téléchargement abandonné ne garde pas sa place : effacé à la demande, ou au bout d'un mois.
        let partiel = p.chemins.regions().join("autre.partiel");
        std::fs::write(&partiel, b"x").unwrap();
        supprimer(&p.base, &p.chemins, "autre").unwrap();
        std::fs::write(&partiel, b"x").unwrap();
        let ancien = SystemTime::now() - DUREE_INDEX * 2;
        std::fs::File::options().write(true).open(&partiel).unwrap().set_modified(ancien).unwrap();
        index(&p.chemins, &p.reseau, &p.reglages).await.unwrap();
        assert_eq!(p.restes(), ["index-v1.json"]);
    }

    #[tokio::test]
    async fn osm10_fichier_abime_refuse_et_annulation_gardee() {
        let serveur = Serveur::nouveau(|r: &Requete| match essai::repondre(r, &index_loire(), &pbf()) {
            rep if r.chemin.ends_with(".osm.pbf") => {
                let mut corps = rep.corps.clone();
                corps[60] ^= 1;
                Reponse { corps, ..rep }
            }
            rep => rep,
        })
        .await;
        let p = poste(&serveur);
        let e = p.telecharger(&Tache::d_essai()).await.unwrap_err();
        assert!(e.to_string().contains("abîmé"), "{e}");
        assert_eq!(p.restes(), ["index-v1.json"]);
        assert!(p.base.lire(liste).unwrap().is_empty());
        let tache = Tache::d_essai();
        tache.annuler();
        assert!(matches!(p.telecharger(&tache).await, Err(Erreur::Annule)));
    }

    #[tokio::test]
    async fn osm8_osm11_refus_et_panne() {
        let serveur = Serveur::nouveau(|_| Reponse::nouvelle(429, "").entete("Retry-After", "600")).await;
        let p = poste(&serveur);
        for _ in 0..3 {
            let e = index(&p.chemins, &p.reseau, &p.reglages).await.unwrap_err();
            assert!(e.to_string().contains("dans 10 minutes"), "{e}");
        }
        assert_eq!(serveur.recues().len(), 1, "pas de relance en boucle");
        // Une ancienne liste sert encore quand Geofabrik ne répond pas.
        let fichier = p.chemins.regions().join("index-v1.json");
        std::fs::write(&fichier, index_loire().to_string()).unwrap();
        let ancien = SystemTime::now() - DUREE_INDEX * 2;
        std::fs::File::options().write(true).open(&fichier).unwrap().set_modified(ancien).unwrap();
        assert_eq!(index(&p.chemins, &p.reseau, &p.reglages).await.unwrap().len(), 1);
    }

    #[test]
    fn la_plus_petite_region_puis_le_moins_de_regions() {
        let region = |id: &str, parent: Option<&str>, [sud, nord, ouest, est]: [f64; 4]| {
            let r = lire_index(faux_index(id, id, [sud, nord, ouest, est]).to_string().as_bytes()).unwrap().remove(0);
            Region { parent: parent.map(String::from), ..r }
        };
        let regions = [
            region("europe", None, [40.0, 50.0, 0.0, 10.0]),
            region("ouest", Some("europe"), [44.0, 46.0, 0.0, 5.1]),
            region("est", Some("europe"), [44.0, 46.0, 5.0, 10.0]),
        ];
        let ids = |points: &[(f64, f64)]| choisir(&regions, points).iter().map(|r| r.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&[(45.0, 2.0), (45.1, 2.1)]), ["ouest"]);
        assert_eq!(ids(&[(45.0, 5.05), (45.0, 5.2)]), ["est"], "la région qui couvre tout");
        assert_eq!(ids(&[(45.0, 4.9), (45.0, 5.2)]), ["ouest", "est"]);
        assert_eq!(ids(&[(41.0, 2.0)]), ["europe"]);
        let mut avec_alpes = regions.to_vec();
        avec_alpes.push(region("alpes", None, [42.0, 48.0, 0.0, 10.0]));
        let choisies = choisir(&avec_alpes, &[(45.0, 4.9), (45.0, 5.2)]);
        assert_eq!(choisies.len(), 2, "pas de grand ensemble à cheval sur les deux");
        assert_eq!(ids(&[(45.0, 2.0), (0.0, 0.0)]), ["ouest"], "un point en mer est ignoré");
        assert!(ids(&[(0.0, 0.0)]).is_empty());
    }

    #[test]
    fn index_illisible() {
        for faux in [&b"<html>"[..], b"{}", br#"{"features":[]}"#] {
            assert!(matches!(lire_index(faux), Err(Erreur::Service(_))));
        }
        let sans_fichier = json!({"features": [{"properties": {"id": "x", "urls": {}}, "geometry": null}]});
        assert!(lire_index(sans_fichier.to_string().as_bytes()).is_err());
        for (octets, texte) in [(480_000_000, "480 Mo"), (1_230_000_000, "1,2 Go"), (5000, "moins de 1 Mo")] {
            assert_eq!(taille_en_phrase(octets), texte);
        }
    }
}
