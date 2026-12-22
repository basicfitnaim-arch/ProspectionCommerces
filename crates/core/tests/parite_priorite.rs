//! La priorité et ses libellés donnent exactement les sorties de l'ancienne app.

use prospection_core::analyse::{EtatSite, Probleme};
use prospection_core::base::commerces::Commerce;
use prospection_core::priorite::{calculer, libelle_court};
use serde_json::Value;

fn cas() -> Value {
    let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/priorite.json");
    serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap()
}

/// Un cas avec un bug connu se compare à la sortie voulue.
fn attendu(cas: &Value) -> &Value {
    cas.get("attendu_rust").unwrap_or(&cas["attendu"])
}

fn texte(entree: &Value, cle: &str) -> String {
    entree[cle].as_str().unwrap_or_default().to_string()
}

#[test]
fn b50_b140_b141_b142_priorites_et_raisons() {
    let cas = cas();
    let liste = cas["priorites"].as_array().unwrap();
    assert_eq!(liste.len(), 56);
    for un in liste {
        let e = &un["entree"];
        let problems = e["problems"].as_array().into_iter().flatten().filter_map(Value::as_str);
        let commerce = Commerce {
            website: texte(e, "website"),
            site_state: e["site_state"].as_str().and_then(EtatSite::lire),
            score: e["score"].as_i64(),
            problems: problems
                .map(|p| Probleme { code: String::new(), phrase: p.into(), court: libelle_court(p) })
                .collect(),
            phone: texte(e, "phone"),
            email: texte(e, "email"),
            social: texte(e, "social"),
            category_group: texte(e, "category_group"),
            is_chain: e["is_chain"].as_i64().unwrap_or(0) != 0,
            brand: texte(e, "brand"),
            gone: e["gone"].as_i64().unwrap_or(0) != 0,
            ..Default::default()
        };
        let (priorite, raison) = calculer(&commerce);
        assert_eq!(priorite, attendu(un)["priorite"].as_i64().unwrap(), "{}", un["nom"]);
        assert_eq!(raison, attendu(un)["raison"].as_str().unwrap(), "{}", un["nom"]);
    }
}

#[test]
fn libelles_courts() {
    for un in cas()["raisons_courtes"].as_array().unwrap() {
        assert_eq!(libelle_court(un["probleme"].as_str().unwrap()), attendu(un).as_str().unwrap());
    }
}
