//! Mesures de vitesse, à lancer en version optimisée :
//!
//! - `serveur` : serveur simulé pour l'analyse, avec une latence par site. Rend son adresse, puis attend.
//! - `analyse <adresse> <nombre>` : analyse d'autant de sites, avec les réglages d'origine.

use std::time::{Duration, Instant};

use prospection_core::analyse;
use prospection_core::base::{Base, commerces};
use prospection_core::essais::{Reponse, Serveur};
use prospection_core::reglages::Reglages;
use prospection_core::reseau::Reseau;
use prospection_core::taches::Tache;
use serde_json::json;

/// De 200 à 799 ms selon le site : l'ordre de grandeur d'un petit site d'artisan.
fn latence(hote: &str) -> Duration {
    let numero: u64 = hote.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
    Duration::from_millis(200 + numero * 37 % 600)
}

async fn serveur() {
    let texte = "Pain au levain, viennoiseries du matin et tartes aux fruits de saison. ".repeat(300);
    let serveur = Serveur::nouveau(move |r| {
        Reponse::html(format!(
            "<!doctype html><html lang=fr><head><title>{0}</title><meta name=viewport content='width=device-width'>\
             </head><body><h1>{0}</h1><p>{texte}</p><a href='tel:+33465710000'>04 65 71 00 00</a></body></html>",
            r.hote()
        ))
        .apres(latence(r.hote()))
    })
    .await;
    println!("{}", serveur.url());
    let _ = tokio::task::spawn_blocking(|| std::io::stdin().lines().count()).await;
}

async fn analyser(adresse: &str, n: usize) {
    let serveur = adresse.trim_start_matches("http://").parse().expect("adresse du serveur");
    let noms: Vec<String> = (0..n).map(|i| format!("site{i}.test")).collect();
    let noms: Vec<_> = noms.iter().map(|n| (n.as_str(), serveur)).collect();
    let (_dossier, base) = Base::d_essai();
    let ids: Vec<String> = (0..n).map(|i| format!("node/{i}")).collect();
    base.ecrire(|tx| {
        let zone = commerces::zone(tx, "essai")?;
        for (i, id) in ids.iter().enumerate() {
            let fiche = commerces::DonneesOsm {
                osm_id: id.clone(),
                name: format!("Commerce {i}"),
                category_group: "boutiques".into(),
                website: format!("http://site{i}.test"),
                ..Default::default()
            };
            commerces::enregistrer(tx, &fiche, &zone, "2026-12-21T08:00:00+00:00")?;
        }
        Ok(())
    })
    .expect("préparation");
    let reseau = Reseau::d_essai(&noms);
    let debut = Instant::now();
    let bilan = analyse::lot(&base, &reseau, &Reglages::default(), &Tache::d_essai(), &ids).await.expect("analyse");
    let secondes = debut.elapsed().as_secs_f64();
    println!("{}", json!({"sites": n, "secondes": (secondes * 100.0).round() / 100.0, "etats": bilan.par_etat}));
}

#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["serveur"] => serveur().await,
        ["analyse", adresse, n] => analyser(adresse, n.parse().expect("nombre")).await,
        _ => eprintln!("serveur | analyse <adresse> <nombre>"),
    }
}
