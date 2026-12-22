//! Recherche d'un lieu avec Nominatim.
//!
//! Une requête par seconde au plus, toujours après une action de l'utilisateur, avec un cache en base (OSM-4).

use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::USER_AGENT;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::base::Base;
use crate::reglages::Reglages;
use crate::reseau::{Reseau, cause, user_agent};
use crate::{Erreur, Res, temps};

use super::geometrie::Contour;
use super::{hote, refus};

/// Pause entre deux requêtes. Nominatim en accepte une par seconde.
const PAUSE: Duration = Duration::from_millis(1100);
const DELAI: Duration = Duration::from_secs(20);
/// Un lieu gardé est redemandé après six mois (D27).
const DUREE_CACHE_JOURS: f64 = 183.0;
/// Rang d'une commune. En dessous de 13 : département, région ou pays.
const RANG_COMMUNE: i64 = 16;
const RANG_TROP_GRAND: i64 = 13;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    /// Un lieu délimité : commune, quartier.
    Area,
    /// Un point : adresse, code postal, quartier sans limites.
    #[default]
    Around,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Niveau {
    TropGrand,
    Ville,
    #[default]
    Petit,
}

/// Un lieu trouvé.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lieu {
    pub kind: Genre,
    /// Numéro de la surface pour Overpass.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area_id: Option<i64>,
    pub level: Niveau,
    pub label: String,
    pub lat: f64,
    pub lon: f64,
    pub rank: i64,
    #[serde(rename = "type")]
    pub sorte: String,
    /// Sud, nord, ouest, est.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bbox: Option<[f64; 4]>,
    #[serde(skip_serializing_if = "Contour::est_vide")]
    pub contour: Contour,
}

impl Lieu {
    /// Vrai pour un lieu délimité dont Nominatim ne donne pas les limites (D32).
    pub fn sans_limites(&self) -> bool {
        self.kind == Genre::Area && self.contour.est_vide()
    }

    /// Le même lieu sans son contour, plus léger pour une liste de choix.
    #[must_use]
    pub fn sans_contour(&self) -> Self {
        Self { contour: Contour::default(), ..self.clone() }
    }

    fn avec_niveau(mut self) -> Self {
        self.level = match self.kind {
            Genre::Area if self.rank < RANG_TROP_GRAND => Niveau::TropGrand,
            Genre::Area if self.rank <= RANG_COMMUNE => Niveau::Ville,
            _ => Niveau::Petit,
        };
        self
    }
}

fn nombre(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|n| n.is_finite())
}

/// Lit une réponse de Nominatim. Le meilleur lieu vient en premier, les autres suivent.
///
/// Les contours administratifs et les lieux passent avant un bâtiment ou une rue du même nom (B38).
pub fn lire(texte_cherche: &str, reponse: &Value) -> Res<Vec<Lieu>> {
    let liste = reponse.as_array().ok_or_else(illisible)?;
    let mut lieux: Vec<(bool, f64, Lieu)> = liste.iter().filter_map(|r| lire_un(texte_cherche, r)).collect();
    if lieux.is_empty() && !liste.is_empty() {
        return Err(illisible());
    }
    lieux.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
    Ok(lieux.into_iter().map(|(_, _, lieu)| lieu).collect())
}

fn illisible() -> Erreur {
    Erreur::service("Le service de cartes a envoyé une réponse illisible. Réessayez dans une minute.")
}

fn lire_un(texte_cherche: &str, r: &Value) -> Option<(bool, f64, Lieu)> {
    let texte = |cle: &str| r[cle].as_str().unwrap_or_default();
    let (lat, lon) = (nombre(&r["lat"])?, nombre(&r["lon"])?);
    let (objet, categorie, numero) = (texte("osm_type"), texte("category"), r["osm_id"].as_i64());
    // Une adresse portée par un bâtiment est un point (B114). Un code postal n'a pas d'objet du tout (B37).
    let adresse = categorie == "place" && texte("type") == "house";
    let area_id = match (objet, numero) {
        _ if adresse => None,
        ("relation", Some(n)) => Some(3_600_000_000 + n),
        ("way", Some(n)) if ["boundary", "place", "landuse"].contains(&categorie) => Some(2_400_000_000 + n),
        _ => None,
    };
    let bbox: Option<Vec<f64>> =
        r["boundingbox"].as_array().and_then(|b| b.iter().map(nombre).collect()).filter(|b: &Vec<f64>| b.len() == 4);
    let lieu = Lieu {
        kind: if area_id.is_some() { Genre::Area } else { Genre::Around },
        area_id,
        level: Niveau::Petit,
        label: Some(texte("display_name")).filter(|t| !t.is_empty()).unwrap_or(texte_cherche).into(),
        lat,
        lon,
        rank: nombre(&r["place_rank"]).map_or(30, |n| n as i64),
        sorte: Some(texte("addresstype")).filter(|t| !t.is_empty()).unwrap_or(texte("type")).into(),
        bbox: bbox.map(|b| [b[0], b[1], b[2], b[3]]),
        contour: if area_id.is_some() { Contour::lire(&r["geojson"]) } else { Contour::default() },
    }
    .avec_niveau();
    let delimite = ["relation", "way"].contains(&objet) && ["boundary", "place"].contains(&categorie);
    Some((delimite, nombre(&r["importance"]).unwrap_or(0.0), lieu))
}

/// Cache : ancien format (un seul lieu, sans contour) ou nouveau (`{"lieux": […]}`).
#[derive(Deserialize)]
#[serde(untagged)]
enum EnCache {
    Nouveau { lieux: Vec<Lieu> },
    Ancien(Value),
}

fn cle(pays: &str, texte: &str) -> String {
    format!("{pays}|{}", texte.trim().to_lowercase())
}

/// Lieux gardés pour ce texte, et leur âge en jours. Rien si l'entrée est illisible ou sans limites connues.
fn garde(base: &Base, cle: &str) -> Res<Option<(Vec<Lieu>, f64)>> {
    let ligne: Option<(String, String)> = base.lire(|c| {
        let mut requete = c.prepare_cached("SELECT result, cached_at FROM geocode_cache WHERE query=?")?;
        Ok(requete.query_row([cle], |l| Ok((l.get(0)?, l.get(1)?))).optional()?)
    })?;
    let Some((texte, date)) = ligne else {
        return Ok(None);
    };
    let lieux = match serde_json::from_str(&texte) {
        Ok(EnCache::Nouveau { lieux }) => lieux,
        Ok(EnCache::Ancien(v)) if v.get("rank").is_some() => {
            // L'ancienne app ne gardait pas le contour : une commune est à redemander une fois.
            serde_json::from_value::<Lieu>(v)
                .ok()
                .filter(|l| !l.sans_limites())
                .map(Lieu::avec_niveau)
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    };
    let age = temps::jours_depuis(&date).unwrap_or(f64::MAX);
    Ok((!lieux.is_empty()).then_some((lieux, age)))
}

/// Lieux déjà connus pour ce texte, sans aucune requête.
pub fn connus(base: &Base, pays: &str, texte: &str) -> Res<Option<Vec<Lieu>>> {
    Ok(garde(base, &cle(pays, texte))?.map(|(lieux, _)| lieux))
}

fn garder(base: &Base, cle: &str, lieux: &[Lieu]) -> Res<()> {
    let texte = serde_json::json!({ "lieux": lieux }).to_string();
    base.ecrire(|tx| {
        tx.execute(
            "INSERT OR REPLACE INTO geocode_cache (query, result, cached_at) VALUES (?,?,?)",
            [cle, &texte, &temps::maintenant()],
        )?;
        Ok(())
    })
}

/// Met en tête la réponse que l'utilisateur a choisie. Les prochaines recherches de ce texte la prendront.
pub fn retenir(base: &Base, pays: &str, texte: &str, rang: usize) -> Res<Lieu> {
    let cle = cle(pays, texte);
    let mut lieux = garde(base, &cle)?.map(|(lieux, _)| lieux).unwrap_or_default();
    if rang >= lieux.len() {
        return Err(Erreur::Introuvable("Ce lieu n'est plus dans la liste. Cherchez-le à nouveau.".into()));
    }
    let choisi = lieux.remove(rang);
    lieux.insert(0, choisi.clone());
    garder(base, &cle, &lieux)?;
    Ok(choisi)
}

/// Cherche un lieu. Le premier de la liste est le meilleur. `refaire` ignore le cache.
pub async fn chercher(base: &Base, reseau: &Reseau, r: &Reglages, texte: &str, refaire: bool) -> Res<Vec<Lieu>> {
    let texte = texte.trim();
    if texte.is_empty() {
        return Err(Erreur::saisie("Indiquez une ville, un quartier ou une adresse."));
    }
    if texte.chars().count() > 150 {
        return Err(Erreur::saisie("Ce nom de lieu est trop long : 150 caractères au plus."));
    }
    let cle = cle(&r.pays, texte);
    let connu = garde(base, &cle)?;
    if let Some((lieux, age)) = &connu
        && !refaire
        && *age < DUREE_CACHE_JOURS
    {
        return Ok(lieux.clone());
    }
    match demander(reseau, r, texte).await {
        Ok(lieux) => {
            garder(base, &cle, &lieux)?;
            Ok(lieux)
        }
        // Le service ne répond pas : un lieu connu, même ancien, vaut mieux qu'une panne.
        Err(Erreur::Service(_)) if connu.is_some() && !refaire => Ok(connu.map(|(lieux, _)| lieux).unwrap_or_default()),
        Err(e) => Err(e),
    }
}

async fn demander(reseau: &Reseau, r: &Reglages, texte: &str) -> Res<Vec<Lieu>> {
    if r.contact_osm.trim().is_empty() {
        return Err(Erreur::Accord {
            code: "contact".into(),
            message: "OpenStreetMap demande un moyen de vous joindre avant de chercher un lieu. Indiquez une adresse \
                      email ou une page web dans les Réglages. Elle n'est envoyée qu'à OpenStreetMap."
                .into(),
        });
    }
    let service = r.services.nominatim();
    let refuse = |attente| {
        Erreur::service(format!(
            "Le service de cartes refuse les demandes pour le moment. Réessayez {}.",
            refus::en_phrase(attente)
        ))
    };
    if let Some(attente) = refus::attente(service) {
        return Err(refuse(attente));
    }
    let mut parametres = vec![
        ("q", texte),
        ("format", "jsonv2"),
        ("limit", "5"),
        ("accept-language", "fr"),
        ("polygon_geojson", "1"),
        ("polygon_threshold", "0.00005"),
    ];
    if !r.pays.trim().is_empty() {
        parametres.push(("countrycodes", r.pays.trim()));
    }
    let adresse = url::Url::parse_with_params(&format!("{service}/search"), &parametres).map_err(|_| {
        Erreur::saisie("L'adresse du service de lieux n'est pas valable. Corrigez-la dans les Réglages.")
    })?;
    let _tour = reseau.politesse.tour(&hote(service).unwrap_or_default(), PAUSE).await;
    let injoignable = |e: reqwest::Error| {
        Erreur::service(format!("Impossible de joindre le service de cartes (Nominatim) : {}.", cause(&e)))
    };
    let reponse = reseau
        .services
        .get(adresse)
        .header(USER_AGENT, user_agent(Some(&r.contact_osm)))
        .timeout(DELAI)
        .send()
        .await
        .map_err(injoignable)?;
    match reponse.status() {
        StatusCode::OK => {}
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            return Err(refuse(refus::noter(service, reponse.headers())));
        }
        autre => {
            return Err(Erreur::service(format!(
                "Le service de cartes a répondu une erreur {}. Réessayez dans une minute.",
                autre.as_u16()
            )));
        }
    }
    let octets = reponse.bytes().await.map_err(injoignable)?;
    let lieux = lire(texte, &serde_json::from_slice(&octets).map_err(|_| illisible())?)?;
    if lieux.is_empty() {
        return Err(Erreur::Introuvable(format!(
            "Zone « {texte} » introuvable. Essayez par exemple « Jacquard, Saint-Étienne »."
        )));
    }
    Ok(lieux)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{Reponse, Serveur};
    use serde_json::json;
    use std::time::Instant;

    fn reglages(serveur: &Serveur) -> Reglages {
        let mut r = Reglages { contact_osm: "moi@exemple.test".into(), ..Default::default() };
        r.services.nominatim = serveur.url();
        r
    }

    fn commune() -> Value {
        json!([{"osm_type": "relation", "osm_id": 9, "category": "boundary", "type": "administrative", "place_rank": 16,
            "importance": 0.6, "display_name": "Lyon", "lat": "45.75", "lon": "4.85",
            "boundingbox": ["45.7", "45.8", "4.8", "4.9"],
            "geojson": {"type": "Polygon", "coordinates": [[[4.8, 45.7], [4.9, 45.7], [4.9, 45.8], [4.8, 45.7]]]}}])
    }

    #[tokio::test]
    async fn osm4_osm1_requete_cache_et_contact() {
        let serveur = Serveur::nouveau(|_| Reponse::json(200, &commune())).await;
        let (_d, base) = Base::d_essai();
        let (reseau, r) = (Reseau::d_essai(&[]), reglages(&serveur));
        let lieux = chercher(&base, &reseau, &r, "Lyon", false).await.unwrap();
        assert_eq!((lieux[0].level, lieux[0].area_id), (Niveau::Ville, Some(3_600_000_009)));
        assert!(!lieux[0].contour.est_vide());
        // B143 : une autre casse est le même lieu. Aucune requête de plus.
        assert_eq!(chercher(&base, &reseau, &r, " lyon ", false).await.unwrap(), lieux);
        let recues = serveur.recues();
        assert_eq!(recues.len(), 1);
        assert_eq!(recues[0].entetes["user-agent"], "ProspectionCommerces/2.0 (contact: moi@exemple.test)");
        for morceau in ["q=Lyon", "countrycodes=fr", "limit=5", "polygon_geojson=1"] {
            assert!(recues[0].chemin.contains(morceau), "{}", recues[0].chemin);
        }
        // D27 : après six mois, ou sur demande, le lieu est redemandé.
        base.ecrire(|tx| Ok(tx.execute("UPDATE geocode_cache SET cached_at='2025-01-01T00:00:00+00:00'", [])?))
            .unwrap();
        chercher(&base, &reseau, &r, "Lyon", false).await.unwrap();
        assert_eq!(serveur.recues().len(), 2);
    }

    #[tokio::test]
    async fn b118_sans_contact_aucune_requete() {
        let serveur = Serveur::nouveau(|_| Reponse::json(200, &commune())).await;
        let (_d, base) = Base::d_essai();
        let r = Reglages { contact_osm: " ".into(), ..reglages(&serveur) };
        let e = chercher(&base, &Reseau::d_essai(&[]), &r, "Lyon", false).await.unwrap_err();
        assert_eq!(e.code(), "contact");
        assert!(serveur.recues().is_empty());
    }

    #[tokio::test]
    async fn b117_un_contact_avec_des_caracteres_speciaux_ne_bloque_rien() {
        let serveur = Serveur::nouveau(|_| Reponse::json(200, &commune())).await;
        let (_d, base) = Base::d_essai();
        let r = Reglages { contact_osm: "Zoé 🥐\nzoe@exemple.test".into(), ..reglages(&serveur) };
        assert!(chercher(&base, &Reseau::d_essai(&[]), &r, "Lyon", false).await.is_ok());
        assert!(serveur.recues()[0].entetes["user-agent"].contains("zoe@exemple.test"));
    }

    #[tokio::test]
    async fn osm4_deux_requetes_sont_espacees_d_une_seconde() {
        let serveur = Serveur::nouveau(|_| Reponse::json(200, &commune())).await;
        let (_d, base) = Base::d_essai();
        let (reseau, r) = (Reseau::d_essai(&[]), reglages(&serveur));
        let debut = Instant::now();
        let (a, b) = tokio::join!(chercher(&base, &reseau, &r, "a", false), chercher(&base, &reseau, &r, "b", false));
        assert!(a.is_ok() && b.is_ok());
        assert!(debut.elapsed() >= PAUSE);
    }

    #[tokio::test]
    async fn b113_osm8_reponses_inattendues() {
        for (reponse, code, morceau) in [
            (Reponse::html("maintenance"), "service", "illisible"),
            (Reponse::json(200, &json!({"error": "x"})), "service", "illisible"),
            (Reponse::json(200, &json!([{"lat": "x"}])), "service", "illisible"),
            (Reponse::json(200, &json!([])), "introuvable", "introuvable"),
            (Reponse::nouvelle(500, ""), "service", "erreur 500"),
            (Reponse::coupure(), "service", "Impossible de joindre"),
            (Reponse::nouvelle(429, "").entete("Retry-After", "120"), "service", "dans 2 minutes"),
        ] {
            let serveur = Serveur::nouveau(move |_| reponse.clone()).await;
            let (_d, base) = Base::d_essai();
            let (reseau, r) = (Reseau::d_essai(&[]), reglages(&serveur));
            let e = chercher(&base, &reseau, &r, "Lyon", false).await.unwrap_err();
            assert_eq!(e.code(), code);
            assert!(e.to_string().contains(morceau), "{e}");
            if morceau.contains("minutes") {
                let avant = serveur.recues().len();
                assert!(chercher(&base, &reseau, &r, "Lyon", false).await.is_err());
                assert_eq!(serveur.recues().len(), avant, "aucun rappel avant le délai demandé");
            }
        }
    }

    #[tokio::test]
    async fn d32_ancien_cache_et_choix_d_une_autre_reponse() {
        let deux = json!([commune()[0], {"osm_type": "node", "osm_id": 2, "category": "place", "type": "village",
            "place_rank": 19, "importance": 0.2, "display_name": "Lyon-le-Petit", "lat": "46", "lon": "5"}]);
        let serveur = Serveur::nouveau(move |_| Reponse::json(200, &deux)).await;
        let (_d, base) = Base::d_essai();
        let (reseau, r) = (Reseau::d_essai(&[]), reglages(&serveur));
        // Ancienne entrée d'une commune, sans contour : redemandée une fois. Un point reste utilisable.
        base.ecrire(|tx| {
            for (cle, kind) in [("fr|lyon", "area"), ("fr|place jacquard", "around")] {
                let ancien = json!({"kind": kind, "area_id": 1, "label": "x", "lat": 45.0, "lon": 4.0, "rank": 16, "type": "city"});
                let maintenant = temps::maintenant();
                tx.execute("INSERT INTO geocode_cache VALUES (?,?,?)", [cle, &ancien.to_string(), &maintenant])?;
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(chercher(&base, &reseau, &r, "Place Jacquard", false).await.unwrap()[0].label, "x");
        assert_eq!(serveur.recues().len(), 0);
        assert_eq!(chercher(&base, &reseau, &r, "Lyon", false).await.unwrap().len(), 2);
        assert_eq!(retenir(&base, "fr", "LYON", 1).unwrap().label, "Lyon-le-Petit");
        assert_eq!(chercher(&base, &reseau, &r, "Lyon", false).await.unwrap()[0].label, "Lyon-le-Petit");
        assert_eq!(serveur.recues().len(), 1);
        assert!(retenir(&base, "fr", "Lyon", 9).is_err());
    }
}
