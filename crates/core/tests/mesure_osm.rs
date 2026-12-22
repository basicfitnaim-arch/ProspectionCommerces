//! Mesure de la lecture d'une grande région, sur un fichier fabriqué. À lancer à la main :
//! `cargo test --test mesure_osm -- --ignored --nocapture`

use std::fs::File;
use std::io::BufWriter;
use std::time::Instant;

use prospection_core::base::Base;
use prospection_core::chemins::Chemins;
use prospection_core::osm::essai_pbf::{Fabrique, index};
use prospection_core::osm::overpass::Memoire;
use prospection_core::osm::{pbf, regions};
use prospection_core::recherche::{Contexte, Criteres, apercu, rechercher};
use prospection_core::reglages::Reglages;
use prospection_core::reseau::Reseau;
use prospection_core::secrets::Secrets;
use prospection_core::taches::Tache;

/// À peu près la taille d'une grande région française.
const NOEUDS: i64 = 50_000_000;
const CHEMINS: i64 = 7_200_000;
const COMMERCES: i64 = 60_000;

/// Suite de nombres entre 0 et 1, toujours la même.
fn hasard(n: i64) -> f64 {
    let melange = (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((melange ^ (melange >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9) >> 11) as f64 / (1_u64 << 53) as f64
}

fn fabriquer(sortie: File) -> std::io::Result<()> {
    let mut f = Fabrique::nouvelle(BufWriter::new(sortie), chrono::Utc::now().timestamp())?;
    let types = ["bakery", "hairdresser", "florist", "clothes", "butcher"];
    for n in 0..NOEUDS {
        let (lat, lon) = (45.0 + hasard(n / 50) + hasard(n) / 500.0, 4.0 + hasard(n / 50 + 7) + hasard(n + 7) / 500.0);
        if n % (NOEUDS / COMMERCES * 2) == 0 {
            let nom = format!("Commerce {n}");
            let tags = [("name", nom.as_str()), ("shop", types[(n % 5) as usize]), ("phone", "0477000000")];
            f.noeud(n, lat, lon, &tags)?;
        } else {
            f.noeud(n, lat, lon, &[])?;
        }
    }
    f.couper()?;
    for n in 0..CHEMINS {
        let debut = (hasard(n) * (NOEUDS - 10) as f64) as i64;
        let coins: Vec<i64> = (debut..debut + 8).collect();
        if n % (CHEMINS / COMMERCES * 2) == 0 {
            let nom = format!("Magasin {n}");
            f.chemin(n, &coins, &[("name", &nom), ("shop", types[(n % 5) as usize]), ("building", "yes")])?;
        } else {
            f.chemin(n, &coins, &[("building", "yes")])?;
        }
    }
    f.finir().map(|_| ())
}

#[tokio::test]
#[ignore = "mesure : une minute et 300 Mo de disque"]
async fn lecture_d_une_grande_region() {
    let dossier = tempfile::tempdir().unwrap();
    let chemins = Chemins::ouvrir(dossier.path()).unwrap();
    let base = Base::ouvrir(&chemins.base()).unwrap();
    let chemin = chemins.regions().join("mesure.osm.pbf");
    fabriquer(File::create(&chemin).unwrap()).unwrap();
    println!("fichier : {} Mo", std::fs::metadata(&chemin).unwrap().len() / 1_000_000);

    let debut = Instant::now();
    let lecture = pbf::lire(&chemin, &|_| true).unwrap();
    println!("lecture : {:?}, {} commerces", debut.elapsed(), lecture.commerces.len());
    std::fs::remove_file(&chemin).unwrap();
    let region = regions::lire_index(index("essai", "Essai", [44.0, 47.0, 3.0, 6.0]).to_string().as_bytes()).unwrap();
    for essai in ["premier rangement", "remplacement"] {
        let debut = Instant::now();
        base.ecrire(|tx| pbf::enregistrer(tx, &region[0], &lecture, "")).unwrap();
        println!("{essai} : {:?}", debut.elapsed());
    }
    println!("base : {} Mo", std::fs::metadata(chemins.base()).unwrap().len() / 1_000_000);

    let ville = serde_json::json!({"lieux": [{"kind": "area", "area_id": 1, "level": "ville", "label": "Ville",
        "lat": 45.5, "lon": 4.5, "rank": 16, "type": "city",
        "contour": [[[[4.4, 45.4], [4.6, 45.4], [4.6, 45.6], [4.4, 45.6], [4.4, 45.4]]]]}]});
    base.ecrire(|tx| {
        let maintenant = prospection_core::temps::maintenant();
        tx.execute("INSERT INTO geocode_cache VALUES ('fr|ville', ?, ?)", [ville.to_string(), maintenant])?;
        Ok(())
    })
    .unwrap();
    let (reseau, reglages) = (Reseau::d_essai(&[]), Reglages::default());
    let (secrets, memoire) = (Secrets::d_essai(), Memoire::default());
    let cx = Contexte {
        base: &base,
        chemins: &chemins,
        reseau: &reseau,
        reglages: &reglages,
        secrets: &secrets,
        memoire: &memoire,
    };
    let c = Criteres { zone: "Ville".into(), groups: vec!["boutiques".into()], ..Default::default() };
    let debut = Instant::now();
    let trouves = apercu(cx, &Tache::d_essai(), &c, false).await.unwrap().found;
    println!("aperçu : {:?}, {trouves} commerces", debut.elapsed());
    for essai in ["première recherche", "seconde recherche"] {
        let debut = Instant::now();
        let r = rechercher(cx, &Tache::d_essai(), &c).await.unwrap();
        println!("{essai} : {:?}, {} gardés", debut.elapsed(), r.found);
    }
}
