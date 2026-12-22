//! Objet OpenStreetMap vers commerce.

use std::collections::HashMap;

use crate::adresse::Adresse;
use crate::base::commerces::DonneesOsm;
use crate::categories::{self, Etiquettes};
use crate::texte::plier;

use super::est_reseau_social;

/// Étiquettes gardées en base : celles qui servent à classer, à joindre et à situer un commerce.
const GARDEES: &[&str] = &[
    "name",
    "brand",
    "brand:wikidata",
    "phone",
    "contact:phone",
    "contact:mobile",
    "mobile",
    "email",
    "contact:email",
    "website",
    "contact:website",
    "url",
    "operator:website",
    "contact:facebook",
    "facebook",
    "contact:instagram",
    "instagram",
    "opening_hours",
    "addr:housenumber",
    "addr:street",
    "addr:place",
    "addr:postcode",
    "addr:city",
];
const SITES: [&str; 4] = ["website", "contact:website", "url", "operator:website"];
const RESEAUX: [(&str, &str); 4] = [
    ("contact:facebook", "facebook.com"),
    ("facebook", "facebook.com"),
    ("contact:instagram", "instagram.com"),
    ("instagram", "instagram.com"),
];
/// Ici, `brand` est la marque vendue ou réparée, pas l'enseigne du commerce.
const GARAGES: [&str; 5] = ["car", "car_repair", "car_parts", "motorcycle", "tyres"];

pub fn est_utile(cle: &str) -> bool {
    categories::CLES.contains(&cle) || GARDEES.contains(&cle)
}

fn premiere(tags: &Etiquettes, cles: &[&str]) -> String {
    let valeur = cles.iter().find_map(|c| tags.get(*c).filter(|v| !v.is_empty()));
    valeur.and_then(|v| v.split(';').next()).unwrap_or_default().trim().to_string()
}

fn avec_schema(adresse: &str) -> String {
    let debut = adresse.get(..8).unwrap_or(adresse).to_lowercase();
    if debut.starts_with("http://") || debut.starts_with("https://") {
        adresse.to_string()
    } else {
        format!("http://{adresse}")
    }
}

/// Premier vrai site et première page de réseau social, toutes clés et toutes valeurs confondues (B116).
fn site_et_reseau(tags: &Etiquettes) -> (String, String) {
    let (mut site, mut social) = (String::new(), String::new());
    let valeurs = SITES.iter().filter_map(|c| tags.get(*c)).flat_map(|v| v.split(';'));
    for valeur in valeurs.map(str::trim).filter(|v| !v.is_empty()) {
        let place = if est_reseau_social(valeur) { &mut social } else { &mut site };
        if place.is_empty() {
            *place = avec_schema(valeur);
        }
    }
    if social.is_empty() {
        social = RESEAUX
            .iter()
            .map(|(cle, hote)| (premiere(tags, &[cle]), hote))
            .find(|(valeur, _)| !valeur.is_empty())
            .map(|(valeur, hote)| page_sociale(&valeur, hote))
            .unwrap_or_default();
    }
    (site, social)
}

/// Une adresse est gardée, un pseudo devient l'adresse de sa page. Un pseudo peut contenir des points (B115).
fn page_sociale(valeur: &str, hote: &str) -> String {
    if valeur.contains("://") {
        valeur.to_string()
    } else if est_reseau_social(valeur) {
        format!("https://{valeur}")
    } else {
        format!("https://www.{hote}/{}", valeur.trim_start_matches(['@', '/']))
    }
}

/// Commerce décrit par un objet OpenStreetMap. Rien s'il n'a pas de nom.
pub fn convertir(osm_id: &str, position: Option<(f64, f64)>, tags: &Etiquettes) -> Option<DonneesOsm> {
    let name = tags.get("name").map(|n| n.trim()).filter(|n| !n.is_empty())?.to_string();
    let classement = categories::classer(tags);
    let (website, social) = site_et_reseau(tags);
    let valeur = |cle: &str| tags.get(cle).cloned().unwrap_or_default();
    let adresse = Adresse {
        numero: valeur("addr:housenumber").trim().into(),
        rue: tags.get("addr:street").or_else(|| tags.get("addr:place")).map_or("", |r| r.trim()).into(),
        code_postal: valeur("addr:postcode").trim().into(),
        ville: valeur("addr:city").trim().into(),
    };
    Some(DonneesOsm {
        osm_id: osm_id.into(),
        name,
        category_group: classement.category_group,
        category: classement.category,
        osm_tag: classement.osm_tag,
        address: adresse.ecrire(),
        street: adresse.rue,
        housenumber: adresse.numero,
        postcode: adresse.code_postal,
        city: adresse.ville,
        phone: premiere(tags, &["phone", "contact:phone", "contact:mobile", "mobile"]),
        email: premiere(tags, &["email", "contact:email"]),
        website,
        social,
        opening_hours: valeur("opening_hours"),
        lat: position.map(|p| p.0),
        lon: position.map(|p| p.1),
        is_chain: enseigne_declaree(tags),
        brand: valeur("brand"),
        tags: tags.iter().filter(|(c, _)| est_utile(c)).map(|(c, v)| (c.clone(), v.clone())).collect(),
    })
}

fn enseigne_declaree(tags: &Etiquettes) -> bool {
    tags.get("brand:wikidata").is_some_and(|v| !v.trim().is_empty())
}

/// Dit, pour chaque objet, s'il appartient à une enseigne nationale (P13) : `brand:wikidata`, ou une marque
/// vue au moins trois fois dans l'ensemble. Les garages gardent la première règle seule.
pub fn enseignes(objets: &[&Etiquettes]) -> Vec<bool> {
    let marque = |t: &Etiquettes| {
        let garage = t.get("shop").is_some_and(|v| v.split(';').any(|p| GARAGES.contains(&p.trim())));
        t.get("brand").map(|b| plier(b.trim())).filter(|b| !b.is_empty() && !garage)
    };
    let mut nombre: HashMap<String, usize> = HashMap::new();
    for m in objets.iter().filter_map(|t| marque(t)) {
        *nombre.entry(m).or_default() += 1;
    }
    objets.iter().map(|t| enseigne_declaree(t) || marque(t).is_some_and(|m| nombre[&m] >= 3)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(paires: &[(&str, &str)]) -> Etiquettes {
        paires.iter().map(|(c, v)| ((*c).to_string(), (*v).to_string())).collect()
    }

    #[test]
    fn b115_un_pseudo_avec_un_point_n_est_pas_un_site() {
        for (cle, valeur, attendu) in [
            ("contact:instagram", "@le.petit.cafe", "https://www.instagram.com/le.petit.cafe"),
            ("facebook", "boulangerie.dupont.42", "https://www.facebook.com/boulangerie.dupont.42"),
            ("instagram", "instagram.com/belle", "https://instagram.com/belle"),
            ("facebook", "http://fb.me/a", "http://fb.me/a"),
        ] {
            let c = convertir("node/1", None, &tags(&[("name", "A"), ("shop", "bakery"), (cle, valeur)])).unwrap();
            assert_eq!((c.social.as_str(), c.website.as_str()), (attendu, ""));
        }
    }

    #[test]
    fn b116_le_vrai_site_est_trouve_apres_la_page_facebook() {
        for (cle, valeur) in [("contact:website", "a.test"), ("url", "https://facebook.com/b; http://a.test")] {
            let t =
                tags(&[("name", "A"), ("shop", "bakery"), ("website", "https://www.facebook.com/a"), (cle, valeur)]);
            let c = convertir("node/1", None, &t).unwrap();
            assert_eq!((c.website.as_str(), c.social.as_str()), ("http://a.test", "https://www.facebook.com/a"));
        }
    }

    #[test]
    fn d28_p13_enseignes() {
        let vival = tags(&[("shop", "convenience"), ("brand", "Vival")]);
        let garage = tags(&[("shop", "car_repair"), ("brand", "Renault")]);
        let theatre = tags(&[("amenity", "theatre"), ("operator:wikidata", "Q1")]);
        let declaree = tags(&[("shop", "car"), ("brand", "Renault"), ("brand:wikidata", "Q2")]);
        let seule = tags(&[("shop", "bakery"), ("brand", "Chez Paul")]);
        let objets = [&vival, &vival, &vival, &garage, &garage, &garage, &theatre, &declaree, &seule];
        assert_eq!(enseignes(&objets), [true, true, true, false, false, false, false, true, false]);
        assert_eq!(enseignes(&objets[1..]), [false, false, false, false, false, false, true, false]);
    }

    #[test]
    fn b120_les_etiquettes_utiles_sont_gardees() {
        let t = tags(&[("name", "Le Fournil"), ("shop", "bakery"), ("amenity", "cafe"), ("wheelchair", "yes")]);
        let c = convertir("node/1", Some((45.0, 4.0)), &t).unwrap();
        assert_eq!(c.tags.keys().collect::<Vec<_>>(), ["amenity", "name", "shop"]);
    }
}
