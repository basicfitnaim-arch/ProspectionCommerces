//! Lieux, requêtes et conversion donnent les sorties de l'ancienne app.
//!
//! Écarts voulus : `operator:wikidata` ne suffit plus à faire une enseigne (P13).

use prospection_core::categories::{GROUPES, Selection, TYPES};
use prospection_core::osm::lieux;
use prospection_core::osm::overpass::{Portee, convertir_element, requete};
use serde_json::{Value, json};

fn cas() -> Value {
    let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/overpass.json");
    serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap()
}

fn attendu<'a>(cas: &'a Value, cle: &str) -> &'a Value {
    cas.get("attendu_rust").unwrap_or(&cas[cle])
}

#[test]
fn b115_b116_b119_objet_vers_commerce() {
    let cas = cas();
    let elements = cas["elements"].as_array().unwrap();
    assert_eq!(elements.len(), 22);
    for un in elements {
        let mut voulu = attendu(un, "commerce").clone();
        if un["cas"] == "exploitant avec wikidata" {
            voulu["is_chain"] = json!(0); // P13
        }
        let obtenu = convertir_element(&un["element"]).map_or(Value::Null, |c| {
            json!({"osm_id": c.osm_id, "name": c.name, "category_group": c.category_group, "category": c.category,
                "osm_tag": c.osm_tag, "address": c.address, "phone": c.phone, "email": c.email, "website": c.website,
                "social": c.social, "opening_hours": c.opening_hours, "lat": c.lat, "lon": c.lon,
                "is_chain": i32::from(c.is_chain), "brand": c.brand})
        });
        assert_eq!(obtenu, voulu, "{}", un["cas"]);
    }
}

#[test]
fn b37_b38_b114_choix_du_lieu() {
    let cas = cas();
    let geocodage = cas["geocodage"].as_array().unwrap();
    assert_eq!(geocodage.len(), 9);
    for un in geocodage {
        let lieux = lieux::lire("la zone", &un["nominatim"]).unwrap();
        match lieux.first() {
            Some(lieu) => assert_eq!(&serde_json::to_value(lieu).unwrap(), attendu(un, "zone"), "{}", un["cas"]),
            None => assert!(attendu(un, "zone")["erreur"].as_str().unwrap().contains("introuvable")),
        }
    }
}

#[test]
fn b42_requetes_pour_un_serveur_personnel() {
    let cas = cas();
    let aire = Portee::Surface(cas["zones"]["aire"]["area_id"].as_i64().unwrap());
    let rayon = Portee::Cercle { lat: 45.4401, lon: 4.38725, rayon_m: 500 };
    let comparer = |selection: &Selection, requetes: &Value, nom: &str| {
        let mut vues = 0;
        for (cle, portee, delai) in [
            ("complete_aire", aire, 180),
            ("complete_rayon", rayon, 180),
            ("assistant_aire", aire, 150),
            ("assistant_rayon", rayon, 30),
        ] {
            if let Some(voulue) = requetes[cle].as_str() {
                assert_eq!(requete(selection, portee, delai), voulue, "{nom}, {cle}");
                vues += 1;
            }
        }
        assert!(vues > 0, "{nom} : aucune requête comparée");
    };
    for g in GROUPES {
        let selection = Selection::nouvelle::<&str, _>(&[], &[g.cle]).unwrap();
        comparer(&selection, &cas["categories"][g.cle]["requetes"], g.cle);
    }
    for t in TYPES {
        let selection = Selection::nouvelle::<_, &str>(&[t.tag], &[]).unwrap();
        comparer(&selection, &cas["types"][t.tag]["requetes"], t.tag);
    }
    for un in cas["selections"].as_array().unwrap() {
        let textes =
            |cle: &str| un[cle].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect::<Vec<_>>();
        let selection = Selection::nouvelle(&textes("types"), &textes("categories")).unwrap();
        comparer(&selection, attendu(un, "requetes"), &un["cas"].to_string());
    }
}
