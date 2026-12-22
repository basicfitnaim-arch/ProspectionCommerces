//! Catégories, types et classement donnent les sorties de l'ancienne app.

use prospection_core::categories::{self, Etiquettes, GROUPES, Selection, TYPES};
use serde_json::Value;

fn cas() -> Value {
    let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/overpass.json");
    serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap()
}

fn attendu<'a>(cas: &'a Value, cle: &str) -> &'a Value {
    cas.get("attendu_rust").unwrap_or(&cas[cle])
}

fn etiquettes(v: &Value) -> Etiquettes {
    v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())).collect()
}

#[test]
fn les_huit_categories_et_leurs_filtres() {
    let cas = cas();
    let attendues = cas["categories"].as_object().unwrap();
    assert_eq!(attendues.keys().collect::<Vec<_>>(), GROUPES.iter().map(|g| g.cle).collect::<Vec<_>>());
    for groupe in GROUPES {
        let g = &attendues[groupe.cle];
        assert_eq!((groupe.libelle, groupe.icone), (g["libelle"].as_str().unwrap(), g["icone"].as_str().unwrap()));
        let filtres = Selection::nouvelle::<&str, _>(&[], &[groupe.cle]).unwrap().filtres_overpass();
        let voulus: Vec<&str> = g["filtres"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert_eq!(filtres, voulus);
    }
}

#[test]
fn les_185_types() {
    let cas = cas();
    let attendus = cas["types"].as_object().unwrap();
    assert_eq!((TYPES.len(), attendus.len()), (185, 185));
    for t in TYPES {
        assert_eq!(t.libelle, attendus[t.tag]["libelle"].as_str().unwrap());
        assert_eq!(t.groupe, attendus[t.tag]["categorie"].as_str().unwrap());
        // Chaque type est trouvé par sa catégorie, et par elle seule.
        let (cle, valeur) = t.tag.split_once('=').unwrap();
        let seule = Etiquettes::from([(cle.to_string(), valeur.to_string())]);
        for g in GROUPES {
            let selection = Selection::nouvelle::<&str, _>(&[], &[g.cle]).unwrap();
            assert_eq!(selection.accepte(&seule), g.cle == t.groupe, "{} dans {}", t.tag, g.cle);
        }
    }
}

#[test]
fn b119_classement_des_commerces() {
    for un in cas()["classement"].as_array().unwrap() {
        let tags = etiquettes(&un["tags"]);
        let mut voulu = attendu(un, "resultat").clone();
        if tags.get("shop").is_some_and(|v| v == "yes") {
            voulu["category"] = "Boutique".into(); // D29 : « yes » ne dit rien de l'activité.
        }
        if tags.get("shop").is_some_and(|v| v == "bakery;pastry") {
            // D30 : la première valeur connue classe le commerce.
            (voulu["category"], voulu["osm_tag"]) = ("Boulangerie".into(), "shop=bakery".into());
        }
        assert_eq!(serde_json::to_value(categories::classer(&tags)).unwrap(), voulu, "{tags:?}");
    }
}

#[test]
fn b42_types_et_categories_s_ajoutent() {
    let selection = Selection::nouvelle(&["craft=plumber"], &["restaurants"]).unwrap();
    for (cle, valeur, attendu) in [("craft", "plumber", true), ("amenity", "bar", true), ("shop", "bakery", false)] {
        assert_eq!(selection.accepte(&Etiquettes::from([(cle.into(), valeur.into())])), attendu);
    }
    assert!(Selection::nouvelle(&["inconnu=1"], &["rien"]).is_err());
}

#[test]
fn b75_tous_les_types_choisis_sont_gardes() {
    let tous: Vec<&str> = TYPES.iter().map(|t| t.tag).collect();
    assert_eq!(Selection::nouvelle::<_, &str>(&tous, &[]).unwrap().types().len(), 185);
}

#[test]
fn b123_d31_choix_dans_l_ordre_alphabetique_et_sans_doublon() {
    let choix = categories::choix();
    let boutiques: Vec<&str> = choix[0].types.iter().map(|t| t.label).collect();
    let rang = |libelle: &str| boutiques.iter().position(|l| *l == libelle).unwrap();
    assert!(rang("Électronique") < rang("Fleuriste") && rang("Épicerie") < rang("Fleuriste"));
    let caviste = choix[0].types.iter().find(|t| t.label == "Caviste").unwrap();
    assert_eq!(caviste.tags, ["shop=wine", "shop=alcohol"]);
    assert_eq!(choix.iter().flat_map(|g| &g.types).map(|t| t.tags.len()).sum::<usize>(), 185);
}
