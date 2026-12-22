//! Essais de la recherche, avec de faux services et de petits fichiers régionaux.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

use super::*;
use crate::base::commerces::tests::relire;
use crate::essais::{Reponse, Requete, Serveur};
use crate::osm::essai_pbf;
use crate::osm::pbf;
use crate::osm::regions::{Region, essai, lire_index};
use crate::suivi::Statut;

const NORD: [f64; 4] = [45.40, 45.50, 4.30, 4.50];
const SUD: [f64; 4] = [45.30, 45.40, 4.30, 4.50];
/// Une région qui contient les deux communes d'essai.
const REGION: [f64; 4] = [45.0, 46.0, 4.0, 5.0];

type Objet<'a> = (i64, f64, f64, &'a [(&'a str, &'a str)]);

const FOURNIL: Objet<'_> = (1, 45.45, 4.40, &[("name", "Le Fournil"), ("shop", "bakery"), ("phone", "0477000001")]);
const CAFE: Objet<'_> = (2, 45.451, 4.40, &[("name", "Café du Nord"), ("amenity", "cafe"), ("website", "cafe.test")]);
const VOISIN: Objet<'_> = (3, 45.399, 4.40, &[("name", "Pain du Sud"), ("shop", "bakery")]);
const FLEURS: Objet<'_> = (4, 45.46, 4.41, &[("name", "Rose Fleurs"), ("shop", "florist")]);

struct Monde {
    _dossier: tempfile::TempDir,
    base: Base,
    chemins: Chemins,
    reseau: Reseau,
    reglages: Reglages,
    secrets: Secrets,
    memoire: Memoire,
    nominatim: Serveur,
    geofabrik: Serveur,
}

fn commune(nom: &str, [sud, nord, ouest, est]: [f64; 4]) -> Value {
    let anneau = [[ouest, sud], [est, sud], [est, nord], [ouest, nord], [ouest, sud]];
    json!({"osm_type": "relation", "osm_id": 9, "category": "boundary", "type": "administrative", "place_rank": 16,
        "display_name": nom, "lat": f64::midpoint(sud, nord), "lon": f64::midpoint(ouest, est),
        "geojson": {"type": "Polygon", "coordinates": [anneau]}})
}

fn lieu(requete: &Requete) -> Reponse {
    let point = |lat: f64| {
        json!({"osm_type": "node", "osm_id": 5, "category": "place", "type": "suburb", "place_rank": 20,
        "display_name": "Jacquard", "lat": lat, "lon": 4.40})
    };
    let mut sans_limites = commune("Floue", NORD);
    sans_limites["geojson"] = json!({"type": "Point", "coordinates": [4.4, 45.45]});
    let mut departement = commune("Loire", NORD);
    departement["place_rank"] = json!(12);
    let trouve = [
        ("q=Nord", commune("Nord", NORD)),
        ("q=Sud", commune("Sud", SUD)),
        ("q=Jacquard", point(45.45)),
        ("q=Floue", sans_limites),
        ("q=Loire", departement),
    ];
    let reponse = trouve.into_iter().find(|(q, _)| requete.chemin.contains(q)).map(|(_, r)| r);
    Reponse::json(200, &Value::Array(reponse.into_iter().collect()))
}

impl Monde {
    async fn nouveau() -> Self {
        Self::avec_geofabrik(|_| Reponse::nouvelle(503, "")).await
    }

    async fn avec_geofabrik(repondre: impl Fn(&Requete) -> Reponse + Send + Sync + 'static) -> Self {
        let dossier = tempfile::tempdir().unwrap();
        let chemins = Chemins::ouvrir(dossier.path()).unwrap();
        let base = Base::ouvrir(&chemins.base()).unwrap();
        let (nominatim, geofabrik) = (Serveur::nouveau(lieu).await, Serveur::nouveau(repondre).await);
        let mut reglages = Reglages { contact_osm: "moi@a.test".into(), ..Default::default() };
        reglages.services.nominatim = nominatim.url();
        reglages.services.geofabrik = geofabrik.url();
        Self {
            _dossier: dossier,
            base,
            chemins,
            reseau: Reseau::d_essai(&[]),
            reglages,
            secrets: Secrets::d_essai(),
            memoire: Memoire::default(),
            nominatim,
            geofabrik,
        }
    }

    fn cx(&self) -> Contexte<'_> {
        Contexte {
            base: &self.base,
            chemins: &self.chemins,
            reseau: &self.reseau,
            reglages: &self.reglages,
            secrets: &self.secrets,
            memoire: &self.memoire,
        }
    }

    /// Installe la région d'essai. `heures` : date des données, par rapport à maintenant.
    fn installer(&self, heures: i64, commerces: &[Objet<'_>]) {
        let date = chrono::Utc::now().timestamp() + heures * 3600;
        let chemin = self.chemins.regions().join("essai.osm.pbf");
        std::fs::write(&chemin, essai_pbf::fichier(date, commerces)).unwrap();
        let lecture = pbf::lire(&chemin, &|_| true).unwrap();
        self.base.ecrire(|tx| pbf::enregistrer(tx, &region(), &lecture, "")).unwrap();
    }

    async fn chercher(&self, criteres: &Criteres) -> Resultat {
        let resultat = rechercher(self.cx(), &Tache::d_essai(), criteres).await.unwrap();
        clore(&self.base, resultat.historique, Ok(())).unwrap();
        resultat
    }

    async fn apercu(&self, criteres: &Criteres) -> Apercu {
        apercu(self.cx(), &Tache::d_essai(), criteres, false).await.unwrap()
    }

    /// Sites que l'analyse prendra vraiment après cette recherche.
    async fn sites_a_analyser(&self, criteres: &Criteres) -> Vec<String> {
        let gardes = self.chercher(criteres).await.gardes.into_iter().map(|id| relire(&self.base, &id));
        let jours = self.reglages.analyse.reanalyse_apres_jours;
        gardes.filter(|c| !c.website.is_empty() && analyse::est_a_analyser(c, jours)).map(|c| c.osm_id).collect()
    }

    fn executer(&self, sql: &str) {
        self.base.ecrire(|tx| Ok(tx.execute_batch(sql)?)).unwrap();
    }

    fn texte(&self, sql: &str) -> String {
        self.base.lire(|c| Ok(c.query_row(sql, [], |l| l.get::<_, Option<String>>(0))?)).unwrap().unwrap_or_default()
    }

    fn disparu(&self, osm_id: &str) -> bool {
        relire(&self.base, osm_id).gone
    }
}

fn region() -> Region {
    lire_index(essai_pbf::index("essai", "Essai", REGION).to_string().as_bytes()).unwrap().remove(0)
}

fn criteres(zone: &str, types: &[&str]) -> Criteres {
    let groups = if types.is_empty() { GROUPES.iter().map(|g| g.cle.to_string()).collect() } else { Vec::new() };
    let types = types.iter().map(|t| (*t).to_string()).collect();
    Criteres { zone: zone.into(), types, groups, exclude_chains: false, ..Default::default() }
}

fn tries(ids: &[String]) -> Vec<&str> {
    let mut ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    ids.sort_unstable();
    ids
}

#[tokio::test]
async fn b40_b41_seuls_les_commerces_du_vrai_contour_sont_gardes() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL, CAFE, VOISIN]);
    let sud = m.chercher(&criteres("Sud", &[])).await;
    assert_eq!(sud.gardes, ["node/3"]);
    let nord = m.chercher(&criteres("Nord", &[])).await;
    assert_eq!(tries(&nord.gardes), ["node/1", "node/2"], "la commune voisine n'est ni prise ni rattachée");
    m.installer(1, &[FOURNIL, CAFE, VOISIN]);
    assert_eq!(m.chercher(&criteres("Nord", &[])).await.gone, 0);
    assert!(!m.disparu("node/3"));
    assert_eq!(m.base.lire(|c| commerces::zones_de(c, "node/3")).unwrap(), ["Sud"]);
}

#[tokio::test]
async fn b39_b150_une_recherche_limitee_ne_cache_pas_le_reste() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL, CAFE, FLEURS]);
    let limitee = Criteres { max_results: 1, ..criteres("Nord", &["shop=bakery", "shop=florist"]) };
    let apercu_limite = m.apercu(&limitee).await;
    assert_eq!((apercu_limite.found, apercu_limite.kept, apercu_limite.removed.au_dela_du_maximum), (2, 1, 1));
    m.chercher(&limitee).await;
    // Les types jamais demandés et ceux laissés de côté sont toujours là.
    assert_eq!(m.apercu(&criteres("Nord", &[])).await.found, 3);
    assert_eq!(m.chercher(&criteres("Nord", &["amenity=cafe"])).await.gardes, ["node/2"]);
}

#[tokio::test]
async fn b34_b109_b149_disparus_selon_les_types_demandes() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL, CAFE, FLEURS]);
    m.chercher(&criteres("Nord", &[])).await;
    // Le fleuriste devient un café : il existe encore. La boulangerie ferme.
    let devenu: Objet<'_> = (4, 45.46, 4.41, &[("name", "Rose"), ("amenity", "cafe")]);
    m.installer(1, &[CAFE, devenu]);
    let fleurs = m.chercher(&criteres("Nord", &["shop=florist"])).await;
    assert_eq!((fleurs.total_zone, fleurs.gone), (0, 0), "les autres types ne disparaissent pas");
    assert!(!m.disparu("node/1") && !m.disparu("node/4"));
    let pain = m.chercher(&criteres("Nord", &["shop=bakery"])).await;
    assert_eq!((pain.total_zone, pain.gone), (0, 1), "le dernier de son type est marqué");
    assert!(m.disparu("node/1"));
    // Le nombre affiché à côté de la zone ne compte pas les disparus (B149).
    assert_eq!(m.base.lire(zones).unwrap()[0].commerces, 2);
    m.installer(2, &[FOURNIL, CAFE, devenu]);
    m.chercher(&criteres("Nord", &[])).await;
    assert!(!m.disparu("node/1"), "il revient s'il réapparaît");
}

#[tokio::test]
async fn b36_p13_au_dela_de_la_moitie_rien_ne_disparait() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL, CAFE, FLEURS]);
    m.chercher(&criteres("Nord", &[])).await;
    m.installer(1, &[CAFE]);
    let r = m.chercher(&criteres("Nord", &[])).await;
    assert_eq!(r.gone, 0);
    assert!(r.remarque.contains("2 commerces connus sur 3"), "{}", r.remarque);
    // Des données plus vieilles que la dernière observation ne prouvent rien.
    m.installer(-48, &[FOURNIL, CAFE]);
    assert_eq!(m.chercher(&criteres("Nord", &[])).await.gone, 0);
}

#[tokio::test]
async fn b121_b144_le_rayon_des_reglages_est_le_seul_utilise() {
    let mut m = Monde::nouveau().await;
    let loin: Objet<'_> = (6, 45.4572, 4.40, &[("name", "Loin"), ("shop", "books")]); // 800 m
    m.installer(-1, &[FOURNIL, CAFE, loin]);
    m.reglages.analyse.rayon_quartier_m = 1000;
    assert_eq!(m.chercher(&criteres("Jacquard", &[])).await.found, 3);
    m.reglages.analyse.rayon_quartier_m = 300;
    m.installer(1, &[FOURNIL, CAFE, loin]);
    let r = m.chercher(&criteres("Jacquard", &[])).await;
    assert_eq!((r.found, r.gone), (2, 0));
    assert!(!m.disparu("node/6"));
    let rayon = Criteres { scope: Etendue::Radius, radius_m: Some(900), ..criteres("Jacquard", &[]) };
    assert_eq!(m.apercu(&rayon).await.found, 3);
    assert_eq!(rayon.definition().nom(), "Jacquard (900 m)");
}

#[tokio::test]
async fn b122_l_apercu_annonce_les_sites_que_la_recherche_analysera() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL, CAFE]);
    let tout = criteres("Nord", &[]);
    assert_eq!(m.apercu(&tout).await.to_analyze, 1);
    assert_eq!(m.sites_a_analyser(&tout).await, ["node/2"]);
    m.executer(
        "UPDATE businesses SET analyzed_url=website, site_state='Correct', analyzed_at=last_seen WHERE website<>''",
    );
    assert_eq!(m.apercu(&tout).await.to_analyze, 0);
    let refaire = apercu(m.cx(), &Tache::d_essai(), &tout, true).await.unwrap();
    assert_eq!(refaire.to_analyze, 1, "« Analyser de nouveau les sites déjà vus »");
    assert!(m.sites_a_analyser(&tout).await.is_empty());
    m.executer("UPDATE businesses SET analyzed_at='2026-01-01T00:00:00+00:00' WHERE website<>''");
    assert_eq!((m.apercu(&tout).await.to_analyze, m.sites_a_analyser(&tout).await.len()), (1, 1));
}

#[tokio::test]
async fn b110_l_historique_garde_les_nombres_connus() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL, CAFE]);
    let r = rechercher(m.cx(), &Tache::d_essai(), &criteres("Nord", &[])).await.unwrap();
    // L'utilisateur annule pendant l'analyse des sites.
    clore(&m.base, r.historique, Err(&Erreur::Annule)).unwrap();
    let ligne = || {
        m.texte(
            "SELECT status||'|'||ifnull(found,'?')||'|'||ifnull(new,'?')||'|'||message FROM searches ORDER BY id DESC",
        )
    };
    assert_eq!(ligne(), "annulée|2|2|");
    // Annulée avant la réponse : les nombres sont inconnus, pas nuls.
    let tache = Tache::d_essai();
    tache.annuler();
    assert!(matches!(rechercher(m.cx(), &tache, &criteres("Nord", &[])).await, Err(Erreur::Annule)));
    assert_eq!(ligne(), "annulée|?|?|");
    assert!(rechercher(m.cx(), &Tache::d_essai(), &criteres("Nulle part", &[])).await.is_err());
    assert!(ligne().starts_with("erreur|?|?|Zone « Nulle part » introuvable"), "{}", ligne());
}

#[tokio::test]
async fn b111_une_page_facebook_ajoutee_est_reprise() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL]);
    m.chercher(&criteres("Nord", &[])).await;
    let avant = relire(&m.base, "node/1");
    assert_eq!((avant.site_state, avant.score), (Some(EtatSite::NonTrouve), None));
    let avec: Objet<'_> =
        (1, 45.45, 4.40, &[("name", "Le Fournil"), ("shop", "bakery"), ("contact:facebook", "lefournil")]);
    m.installer(1, &[avec]);
    m.chercher(&criteres("Nord", &[])).await;
    let apres = relire(&m.base, "node/1");
    assert!(apres.potential_reason.contains("réseau social"), "{}", apres.potential_reason);
    assert!(apres.priority_reason.contains("réseau"), "{}", apres.priority_reason);
    assert!(apres.problems.is_empty());
    assert_eq!(m.apercu(&criteres("Nord", &[])).await.social_only, 1);
}

#[tokio::test]
async fn b120_d30_les_etiquettes_multiples_se_retrouvent() {
    let m = Monde::nouveau().await;
    let mixte: Objet<'_> =
        (7, 45.45, 4.4, &[("name", "Le Fournil Café"), ("shop", "bakery;pastry"), ("amenity", "cafe")]);
    m.installer(-1, &[mixte]);
    for tag in ["amenity=cafe", "shop=bakery", "shop=pastry", "amenity=cafe"] {
        assert_eq!(m.chercher(&criteres("Nord", &[tag])).await.gardes, ["node/7"], "{tag}");
    }
    assert_eq!(relire(&m.base, "node/7").category, "Boulangerie");
}

#[tokio::test]
async fn b42_un_type_et_une_categorie_entiere() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL, CAFE, FLEURS]);
    let c = Criteres { groups: vec!["restaurants".into()], ..criteres("Nord", &["shop=bakery"]) };
    assert_eq!(tries(&m.chercher(&c).await.gardes), ["node/1", "node/2"]);
}

#[tokio::test]
async fn b43_osm4_une_zone_suivie_se_relance_sans_nominatim() {
    let mut m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL, CAFE]);
    let c = Criteres { scope: Etendue::Radius, radius_m: Some(500), ..criteres("Jacquard", &["shop=bakery"]) };
    let r = m.chercher(&c).await;
    assert_eq!(r.zone_name, "Jacquard (500 m)");
    m.executer("DELETE FROM geocode_cache");
    m.reglages.contact_osm = String::new();
    m.nominatim.vider();
    let relance = relancer(m.cx(), &Tache::d_essai(), &r.zone_cle).await.unwrap();
    assert_eq!(
        (relance.zone_name.as_str(), relance.gardes.as_slice()),
        ("Jacquard (500 m)", &["node/1".to_string()][..])
    );
    assert!(m.nominatim.recues().is_empty());
    // D19 : une zone importée, sans critères, est relancée sur tout. Sans lieu connu, l'app l'explique.
    m.executer("UPDATE zones SET criteres='{}'");
    assert_eq!(relancer(m.cx(), &Tache::d_essai(), &r.zone_cle).await.unwrap().found, 2);
    m.executer(r#"UPDATE zones SET lieu='{"texte":"Jacquard","rayon_m":500}'"#);
    let e = relancer(m.cx(), &Tache::d_essai(), &r.zone_cle).await.unwrap_err();
    assert!(e.to_string().contains("n'a pas encore été située"), "{e}");
    assert!(relancer(m.cx(), &Tache::d_essai(), "ailleurs").await.is_err());
}

#[tokio::test]
async fn p13_un_commerce_qui_change_de_numero_garde_son_suivi() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL, CAFE, FLEURS]);
    m.chercher(&criteres("Nord", &[])).await;
    m.executer(
        "INSERT INTO followups (osm_id, status, note, updated_at) VALUES ('node/1','interesse','rappeler','x');
         INSERT INTO interactions (osm_id, at, canal, resultat) VALUES ('node/1','x','appel','rdv');
         INSERT INTO notion_links (osm_id, page_id, hash) VALUES ('node/1','page','h');",
    );
    // Redessiné 20 m plus loin sous un autre numéro. Un homonyme à 300 m n'est pas le même.
    let redessine: Objet<'_> = (11, 45.4502, 4.40, FOURNIL.3);
    let homonyme: Objet<'_> = (12, 45.4627, 4.41, FLEURS.3);
    m.installer(1, &[redessine, homonyme, CAFE]);
    let r = m.chercher(&criteres("Nord", &["shop=bakery"])).await;
    assert_eq!((r.rattaches, r.new, r.gone), (1, 0, 0));
    let c = relire(&m.base, "node/11");
    assert_eq!((c.status, c.note.as_str(), c.notion_page_id.as_deref()), (Statut::Interesse, "rappeler", Some("page")));
    assert_eq!(m.texte("SELECT osm_id FROM interactions"), "node/11");
    assert_eq!(m.texte("SELECT hash FROM notion_links"), "");
    assert_eq!(
        m.texte("SELECT group_concat(osm_id) FROM business_zones WHERE osm_id IN ('node/1','node/11')"),
        "node/11"
    );
    assert!(m.base.lire(|b| commerces::lire(b, "node/1")).unwrap().is_none());
    let fleurs = m.chercher(&criteres("Nord", &["shop=florist"])).await;
    assert_eq!((fleurs.rattaches, fleurs.new, fleurs.gone), (0, 1, 1));
}

#[tokio::test]
async fn p13_nouveau_veut_dire_apparu_dans_openstreetmap() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL, CAFE]);
    m.chercher(&criteres("Nord", &["shop=bakery"])).await;
    m.executer("UPDATE business_zones SET first_seen='2026-10-01T00:00:00+00:00'");
    // Le café était déjà là, seulement pas demandé. Les fleurs apparaissent avec le nouveau fichier.
    m.installer(1, &[FOURNIL, CAFE, FLEURS]);
    m.chercher(&criteres("Nord", &[])).await;
    let nouveaux = "SELECT group_concat(osm_id) FROM business_zones
        WHERE first_seen > (SELECT min(first_seen) FROM business_zones)";
    assert_eq!(m.texte(nouveaux), "node/4");
}

#[tokio::test]
async fn criteres_et_saisies_de_l_utilisateur() {
    let m = Monde::nouveau().await;
    let enseigne: Objet<'_> = (8, 45.45, 4.41, &[("name", "Paul"), ("shop", "bakery"), ("brand:wikidata", "Q1")]);
    m.installer(-1, &[FOURNIL, CAFE, FLEURS, enseigne]);
    let c = Criteres { exclude_chains: true, require_phone: true, ..criteres("Nord", &[]) };
    let a = m.apercu(&c).await;
    assert_eq!((a.found, a.kept, a.removed.enseignes, a.removed.sans_telephone), (4, 1, 1, 2));
    let sans_site = Criteres { only_no_site: true, ..criteres("Nord", &[]) };
    assert_eq!(m.apercu(&sans_site).await.removed.ont_un_site, 1);
    // Un téléphone ou un site saisi à la main compte autant que celui d'OpenStreetMap.
    m.chercher(&criteres("Nord", &[])).await;
    m.base
        .ecrire(|tx| {
            tx.execute("UPDATE businesses SET phone='01', phone_manuel='01' WHERE osm_id='node/4'", [])?;
            commerces::changer_site(tx, "node/4", "https://rose.test", "manuel")
        })
        .unwrap();
    assert_eq!(m.apercu(&c).await.kept, 2);
    assert_eq!(m.apercu(&sans_site).await.removed.ont_un_site, 2);
    let e = rechercher(m.cx(), &Tache::d_essai(), &Criteres { groups: vec![], ..criteres("Nord", &["x=y"]) }).await;
    assert!(e.unwrap_err().to_string().contains("Choisissez au moins un type"));
}

#[tokio::test]
async fn osm10_osm11_region_absente_puis_geofabrik_en_panne() {
    let fichier = essai_pbf::fichier(1_790_000_000, &[FOURNIL, CAFE]);
    let index = essai_pbf::index("essai", "Essai", REGION);
    let m = Monde::avec_geofabrik(move |r| essai::repondre(r, &index, &fichier)).await;
    let c = criteres("Nord", &[]);
    let e = rechercher(m.cx(), &Tache::d_essai(), &c).await.unwrap_err();
    assert_eq!(e.code(), "region");
    assert!(e.to_string().contains("Essai (moins de 1 Mo)"), "{e}");
    assert_eq!(m.texte("SELECT count(*)||'' FROM searches"), "0", "la recherche n'a pas commencé");
    let annonces = regions_necessaires(m.cx(), &c).await.unwrap();
    assert_eq!((annonces.len(), annonces[0].id.as_str()), (1, "essai"));
    let t = Tache::d_essai();
    regions::telecharger(&m.base, &m.chemins, &m.reseau, &m.reglages, &t, "essai").await.unwrap();
    assert!(regions_necessaires(m.cx(), &c).await.unwrap().is_empty());
    m.geofabrik.vider();
    assert_eq!(m.chercher(&c).await.found, 2);
    assert!(m.geofabrik.recues().is_empty(), "OSM-5 : plus aucun besoin du réseau");
    let vieilles =
        |m: &Monde| m.base.lire(|b| regions_a_rafraichir(b, &["nord".into(), "x".into()], 700)).unwrap().len();
    assert_eq!(vieilles(&m), 0);
    m.executer("UPDATE regions SET telechargee_le='2026-01-01T00:00:00+00:00'");
    assert_eq!(vieilles(&m), 1);

    // Sans région et sans Geofabrik : les commerces connus, avec leur date.
    let mut panne = Monde::nouveau().await;
    panne.installer(-1, &[FOURNIL]);
    panne.chercher(&c).await;
    panne.executer("DELETE FROM regions; DELETE FROM catalogue");
    let a = panne.apercu(&c).await;
    assert_eq!((a.found, a.source), (1, Source::Locale));
    assert!(a.source_error.contains("Geofabrik") && !a.source_date.is_empty(), "{}", a.source_error);
    assert_eq!(panne.chercher(&c).await.gone, 0);
    let e = apercu(panne.cx(), &Tache::d_essai(), &criteres("Sud", &[]), false).await.unwrap_err();
    assert!(e.to_string().ends_with("Aucun commerce correspondant n'est déjà dans la base locale."), "{e}");
    panne.reglages.services.geofabrik = "http://127.0.0.1:9".into();
    let local = Criteres { local_only: true, ..c };
    assert_eq!(panne.apercu(&local).await.source_error, "");
}

#[tokio::test]
async fn osm5_une_region_voisine_n_est_exigee_que_si_elle_compte() {
    let deux = |coupure: f64| {
        let mut index = essai_pbf::index("essai", "Essai", [45.0, 46.0, 4.0, coupure]);
        let voisine = essai_pbf::index("voisine", "Voisine", [45.0, 46.0, coupure, 5.0]);
        index["features"].as_array_mut().unwrap().push(voisine["features"][0].clone());
        index
    };
    for (coupure, attendues) in [(4.4065, 1), (4.401, 2)] {
        let index = deux(coupure);
        let m = Monde::avec_geofabrik(move |r| essai::repondre(r, &index, b"")).await;
        // Un cercle de 700 m autour de 4,40 : il déborde de peu, ou de moitié.
        let annonces = regions_necessaires(m.cx(), &criteres("Jacquard", &[])).await.unwrap();
        assert_eq!((annonces.len(), annonces[0].id.as_str()), (attendues, "essai"), "coupure à {coupure}");
    }
}

#[tokio::test]
async fn d32_lieu_sans_limites_et_lieu_trop_grand() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL, CAFE, FLEURS]);
    let a = m.apercu(&criteres("Floue", &[])).await;
    assert_eq!(a.found, 2, "à 700 m du centre");
    assert!(a.remarque.contains("ne sont pas connues"), "{}", a.remarque);
    let e = apercu(m.cx(), &Tache::d_essai(), &criteres("Loire", &[]), false).await.unwrap_err();
    assert!(e.to_string().contains("est trop grand"), "{e}");
    let rayon = Criteres { scope: Etendue::Radius, radius_m: None, ..criteres("Loire", &[]) };
    assert_eq!(m.apercu(&rayon).await.zone_name, "Loire (1000 m)");
}

#[tokio::test]
async fn osm12_b36_b109_avec_un_serveur_personnel() {
    let m = Monde::nouveau().await;
    let tour = Arc::new(AtomicUsize::new(0));
    let t = tour.clone();
    let serveur = Serveur::nouveau(move |_| {
        let element = |id: i64, nom: &str, tag: [&str; 2]| {
            json!({"type": "node", "id": id, "lat": 45.45, "lon": 4.4 + id as f64 / 100.0, "tags": {"name": nom, tag[0]: tag[1]}})
        };
        let (a, b, c) =
            (element(1, "A", ["shop", "bakery"]), element(2, "B", ["shop", "bakery"]), element(3, "C", ["shop", "bakery"]));
        match t.fetch_add(1, Ordering::SeqCst) {
            0 => Reponse::json(200, &json!({"elements": [a, b, c]})),
            1 => Reponse::json(200, &json!({"elements": [], "remark": "runtime error: timeout"})),
            _ => Reponse::json(200, &json!({"elements": [a, b]})),
        }
    })
    .await;
    m.secrets.ecrire(Cle::Overpass, &format!("{}/interpreter", serveur.url())).unwrap();
    let c = criteres("Nord", &["shop=bakery"]);
    assert_eq!(m.apercu(&c).await.source, Source::Serveur);
    assert_eq!(m.chercher(&c).await.new, 3);
    assert_eq!(serveur.recues().len(), 1, "la recherche reprend la réponse de l'aperçu");
    m.memoire.oublier();
    let r = m.chercher(&c).await;
    assert_eq!((r.source, r.found, r.gone), (Source::Locale, 3, 0), "une réponse incomplète ne marque rien");
    assert!(r.source_error.contains("une partie"));
    assert_eq!(m.chercher(&c).await.gone, 1);
    assert!(m.disparu("node/3"));
}

#[tokio::test]
async fn d40_d44_derniere_zone_et_recherche_interrompue() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL, CAFE]);
    m.chercher(&criteres("Nord", &[])).await;
    m.chercher(&criteres("Sud", &[])).await;
    let derniere = m.base.lire(derniere_zone).unwrap().unwrap();
    assert_eq!((derniere.nom.as_str(), derniere.commerces), ("Nord", 2), "Sud n'a rien donné");
    m.executer("UPDATE businesses SET gone=1 WHERE osm_id='node/1'");
    let noms: Vec<(String, i64)> = m.base.lire(zones).unwrap().into_iter().map(|z| (z.nom, z.commerces)).collect();
    assert_eq!(noms, [("Nord".into(), 1), ("Sud".into(), 0)], "B149 : sans les disparus");
    let coupee = Criteres { require_phone: true, ..criteres("Nord", &["shop=bakery"]) };
    rechercher(m.cx(), &Tache::d_essai(), &coupee).await.unwrap();
    assert_eq!(interrompues(&m.base).unwrap(), [coupee]);
    assert_eq!(m.texte("SELECT status||found FROM searches ORDER BY id DESC"), "interrompue1");
    assert!(interrompues(&m.base).unwrap().is_empty());
}

#[tokio::test]
async fn b143_situer_et_la_meme_zone_dans_une_autre_casse() {
    let m = Monde::nouveau().await;
    m.installer(-1, &[FOURNIL]);
    assert_eq!(situer(m.cx(), "Nord (500 m)", false).await.unwrap()[0].label, "Nord");
    m.chercher(&criteres("Nord", &[])).await;
    m.chercher(&criteres(" nord ", &[])).await;
    assert_eq!(m.base.lire(zones).unwrap().len(), 1);
    assert_eq!(m.nominatim.recues().len(), 1);
}
