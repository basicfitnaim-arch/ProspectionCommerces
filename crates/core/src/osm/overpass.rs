//! Serveur Overpass personnel, seulement si l'utilisateur en a indiqué un (OSM-12).
//!
//! Son adresse peut contenir une clé : elle n'apparaît dans aucun message.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use reqwest::header::{CONTENT_TYPE, USER_AGENT};
use serde_json::Value;

use crate::base::commerces::DonneesOsm;
use crate::categories::{Etiquettes, Selection};
use crate::reseau::{Reseau, cause, user_agent};
use crate::secrets::Secret;
use crate::taches::Tache;
use crate::{Erreur, Res};

use super::convertir::{convertir, enseignes};
use super::refus;

/// Durée maximale demandée au serveur (D34).
const DELAI_S: u32 = 60;
/// L'aperçu et la recherche qui le suit partagent la même réponse.
const MEMOIRE: Duration = Duration::from_secs(15 * 60);

/// Où chercher.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Portee {
    Surface(i64),
    Cercle { lat: f64, lon: f64, rayon_m: u32 },
}

/// Requête Overpass. Aucun texte de l'utilisateur n'y entre : la zone est en nombres, les filtres d'une liste fermée.
pub fn requete(selection: &Selection, portee: Portee, delai_s: u32) -> String {
    let (entete, zone) = match portee {
        Portee::Surface(id) => (format!("area({id})->.a;\n"), "(area.a)".to_string()),
        Portee::Cercle { lat, lon, rayon_m } => (String::new(), format!("(around:{rayon_m},{lat:.6},{lon:.6})")),
    };
    let lignes: String = selection.filtres_overpass().iter().map(|f| format!("  nwr{f}[\"name\"]{zone};\n")).collect();
    format!("[out:json][timeout:{delai_s}];\n{entete}(\n{lignes});\nout center tags;")
}

/// Dernière réponse, gardée un quart d'heure.
#[derive(Default)]
pub struct Memoire(Mutex<Option<Gardee>>);

/// Demande, moment et réponse.
type Gardee = (String, Instant, Arc<Vec<DonneesOsm>>);

impl Memoire {
    fn lire(&self, cle: &str) -> Option<Arc<Vec<DonneesOsm>>> {
        let garde = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        garde.as_ref().filter(|(c, quand, _)| c == cle && quand.elapsed() < MEMOIRE).map(|(_, _, v)| v.clone())
    }

    pub fn oublier(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// Commerces trouvés par le serveur personnel. Une réponse incomplète est une erreur (B36).
pub async fn chercher(
    reseau: &Reseau,
    contact: &str,
    adresse: &Secret,
    tache: &Tache,
    memoire: &Memoire,
    (selection, portee): (&Selection, Portee),
) -> Res<Arc<Vec<DonneesOsm>>> {
    let texte = requete(selection, portee, DELAI_S);
    let cle = format!("{}\n{texte}", adresse.reveler());
    if let Some(connu) = memoire.lire(&cle) {
        return Ok(connu);
    }
    if let Some(attente) = refus::attente(adresse.reveler()) {
        return Err(trop(attente));
    }
    let mut reponse = envoyer(reseau, contact, adresse, tache, &texte).await?;
    if reponse.status() == StatusCode::TOO_MANY_REQUESTS {
        // Une attente courte est respectée une fois. Au-delà, l'app s'arrête et l'explique (OSM-8).
        let attente = refus::noter(adresse.reveler(), reponse.headers());
        if attente > Duration::from_secs(30) {
            return Err(trop(attente));
        }
        tache.dire("Votre serveur Overpass demande de patienter…");
        tache.dormir(attente).await?;
        reponse = envoyer(reseau, contact, adresse, tache, &texte).await?;
    }
    let elements = match reponse.status() {
        StatusCode::OK => {
            let octets = tache.ou_annuler(reponse.bytes()).await?.map_err(|e| panne(&e))?;
            elements(&octets)?
        }
        StatusCode::BAD_REQUEST => {
            return Err(Erreur::service("Votre serveur Overpass a refusé la requête (erreur 400)."));
        }
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            return Err(trop(refus::noter(adresse.reveler(), reponse.headers())));
        }
        autre => {
            return Err(Erreur::service(format!("Votre serveur Overpass a répondu une erreur {}.", autre.as_u16())));
        }
    };
    let commerces = Arc::new(convertir_tout(&elements));
    *memoire.0.lock().unwrap_or_else(PoisonError::into_inner) = Some((cle, Instant::now(), commerces.clone()));
    Ok(commerces)
}

/// L'app refuse les noms du réseau local, sauf ici : `localhost` est un choix de l'utilisateur.
fn adresse_directe(adresse: &Secret) -> String {
    let lue = url::Url::parse(adresse.reveler()).ok().filter(|u| u.host_str() == Some("localhost"));
    let directe = lue.and_then(|mut u| u.set_host(Some("127.0.0.1")).is_ok().then(|| u.to_string()));
    directe.unwrap_or_else(|| adresse.reveler().to_string())
}

async fn envoyer(
    reseau: &Reseau,
    contact: &str,
    adresse: &Secret,
    tache: &Tache,
    requete: &str,
) -> Res<reqwest::Response> {
    let envoi = reseau
        .services
        .post(adresse_directe(adresse))
        .header(USER_AGENT, user_agent(Some(contact)))
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(url::form_urlencoded::Serializer::new(String::new()).append_pair("data", requete).finish())
        .timeout(Duration::from_secs(u64::from(DELAI_S)))
        .send();
    tache.ou_annuler(envoi).await?.map_err(|e| panne(&e))
}

fn panne(e: &reqwest::Error) -> Erreur {
    Erreur::service(format!("Votre serveur Overpass ne répond pas : {}.", cause(e)))
}

fn trop(attente: Duration) -> Erreur {
    let quand = refus::en_phrase(attente);
    Erreur::service(format!("Votre serveur Overpass refuse les demandes pour le moment. Réessayez {quand}."))
}

/// Objets d'une réponse. Illisible ou incomplète, elle est refusée (B36, D46).
fn elements(octets: &[u8]) -> Res<Vec<Value>> {
    let illisible = || Erreur::service("Votre serveur Overpass a envoyé une réponse illisible.");
    let mut reponse: Value = serde_json::from_slice(octets).map_err(|_| illisible())?;
    if reponse["remark"].as_str().is_some_and(|r| r.contains("runtime error")) {
        return Err(Erreur::service(
            "Votre serveur Overpass n'a renvoyé qu'une partie des commerces. Choisissez une zone plus petite.",
        ));
    }
    match reponse["elements"].take() {
        Value::Array(liste) => Ok(liste),
        _ => Err(illisible()),
    }
}

/// Un objet de la réponse, avec sa position : la sienne, ou son centre.
pub fn convertir_element(e: &Value) -> Option<DonneesOsm> {
    let tags: Etiquettes =
        e["tags"].as_object()?.iter().filter_map(|(c, v)| Some((c.clone(), v.as_str()?.to_string()))).collect();
    let position = [e, &e["center"]].into_iter().find_map(|p| Some((p["lat"].as_f64()?, p["lon"].as_f64()?)));
    convertir(&format!("{}/{}", e["type"].as_str()?, e["id"].as_i64()?), position, &tags)
}

fn convertir_tout(elements: &[Value]) -> Vec<DonneesOsm> {
    let mut vus = std::collections::HashSet::new();
    let mut commerces: Vec<DonneesOsm> =
        elements.iter().filter_map(convertir_element).filter(|c| vus.insert(c.osm_id.clone())).collect();
    let marques = enseignes(&commerces.iter().map(|c| &c.tags).collect::<Vec<_>>());
    for (c, enseigne) in commerces.iter_mut().zip(marques) {
        c.is_chain = enseigne;
    }
    commerces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{Reponse, Serveur};
    use serde_json::json;

    async fn essayer(reponse: Reponse) -> (Serveur, Res<Arc<Vec<DonneesOsm>>>, Memoire) {
        let serveur = Serveur::nouveau(move |_| reponse.clone()).await;
        let memoire = Memoire::default();
        let resultat = appeler(&serveur, &memoire).await;
        (serveur, resultat, memoire)
    }

    async fn appeler(serveur: &Serveur, memoire: &Memoire) -> Res<Arc<Vec<DonneesOsm>>> {
        let adresse = Secret::nouveau(format!("{}/CLE-TEMOIN/interpreter", serveur.url()));
        let selection = Selection::nouvelle::<&str, _>(&[], &["boutiques"]).unwrap();
        let portee = Portee::Cercle { lat: 45.44, lon: 4.38, rayon_m: 500 };
        chercher(&Reseau::d_essai(&[]), "moi@a.test", &adresse, &Tache::d_essai(), memoire, (&selection, portee)).await
    }

    #[tokio::test]
    async fn osm12_serveur_personnel_et_memoire() {
        let element =
            json!({"type": "node", "id": 1, "lat": 45.4, "lon": 4.4, "tags": {"name": "A", "shop": "bakery"}});
        let (serveur, resultat, memoire) =
            essayer(Reponse::json(200, &json!({"elements": [element, element, {"type": "node", "id": 2}]}))).await;
        assert_eq!(resultat.unwrap().len(), 1, "sans doublon ni objet sans nom");
        assert_eq!(appeler(&serveur, &memoire).await.unwrap().len(), 1);
        let recues = serveur.recues();
        assert_eq!(recues.len(), 1, "la recherche réutilise la réponse de l'aperçu");
        assert!(recues[0].texte().starts_with("data=%5Bout%3Ajson%5D"));
        assert_eq!(recues[0].entetes["user-agent"], "ProspectionCommerces/2.0 (contact: moi@a.test)");
        memoire.oublier();
        appeler(&serveur, &memoire).await.unwrap();
        assert_eq!(serveur.recues().len(), 2);
    }

    #[tokio::test]
    async fn b36_d46_une_reponse_incomplete_ou_illisible_est_une_erreur() {
        for (reponse, morceau) in [
            (Reponse::json(200, &json!({"elements": [], "remark": "runtime error: Query timed out"})), "une partie"),
            (Reponse::json(200, &json!({})), "illisible"),
            (Reponse::html("<html>"), "illisible"),
            (Reponse::nouvelle(400, ""), "erreur 400"),
            (Reponse::nouvelle(504, ""), "erreur 504"),
            (Reponse::nouvelle(429, "").entete("Retry-After", "300"), "dans 5 minutes"),
            (Reponse::coupure(), "ne répond pas"),
        ] {
            let (_s, resultat, _m) = essayer(reponse).await;
            let e = resultat.unwrap_err().to_string();
            assert!(e.contains(morceau), "{e}");
            assert!(!e.contains("TEMOIN") && !e.contains("127.0.0.1"), "l'adresse est un secret : {e}");
        }
    }

    #[test]
    fn osm12_un_serveur_sur_ce_poste_est_joignable() {
        let directe = |a: &str| adresse_directe(&Secret::nouveau(a));
        assert_eq!(directe("http://localhost:12345/api/interpreter"), "http://127.0.0.1:12345/api/interpreter");
        assert_eq!(directe("https://a.test/api?cle=1"), "https://a.test/api?cle=1");
    }

    #[tokio::test]
    async fn osm8_une_attente_courte_est_respectee_une_seule_fois() {
        let debut = Instant::now();
        let (serveur, resultat, _m) = essayer(Reponse::nouvelle(429, "").entete("Retry-After", "1")).await;
        assert!(resultat.is_err() && debut.elapsed() >= Duration::from_secs(1));
        assert_eq!(serveur.recues().len(), 2);
    }
}
