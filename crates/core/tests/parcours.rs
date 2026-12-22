//! Parcours complets par les commandes de l'app, contre des serveurs simulés : aucun appel vers l'extérieur.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use prospection_core::app::{Adresses, App};
use prospection_core::commandes::executer;
use prospection_core::deroule;
use prospection_core::essais::{Reponse, Requete, Serveur};
use prospection_core::osm::{essai_pbf, regions::essai};
use serde_json::{Value, json};

const REGION: [f64; 4] = [45.0, 46.0, 4.0, 5.0];
/// Numéro, latitude, longitude, étiquettes.
type Noeud = (i64, f64, f64, &'static [(&'static str, &'static str)]);

const COMMERCES: &[Noeud] = &[
    (1, 45.45, 4.40, &[("name", "Le Fournil"), ("shop", "bakery"), ("phone", "04 77 00 00 01")]),
    (2, 45.451, 4.40, &[("name", "Chez Paul"), ("amenity", "restaurant"), ("website", "http://chez-paul.test")]),
    (3, 45.452, 4.40, &[("name", "Pizza Roma"), ("amenity", "restaurant"), ("website", "http://disparu.test")]),
    (4, 45.453, 4.40, &[("name", "Fleurs"), ("shop", "florist"), ("contact:facebook", "https://facebook.com/fleurs")]),
];

const BON_SITE: &str = "<!doctype html><html lang=fr><head><title>Chez Paul, restaurant à Nord</title>\
    <meta name=viewport content='width=device-width, initial-scale=1'>\
    <meta name=description content='Restaurant traditionnel, ouvert midi et soir'></head><body>\
    <h1>Chez Paul</h1><p>Notre carte change chaque semaine selon le marché. Réservez votre table par téléphone, nous \
    vous accueillons du mardi au samedi dans une salle de quarante couverts avec terrasse aux beaux jours.</p>\
    <a href='tel:+33477000002'>04 77 00 00 02</a><a href='/carte'>La carte</a><a href='/reserver'>Réserver</a>\
    <a href='/mentions-legales'>Mentions légales</a></body></html>";

struct Monde {
    _dossier: tempfile::TempDir,
    app: Arc<App>,
    osm: Serveur,
    sites: Serveur,
}

fn nominatim(r: &Requete) -> Reponse {
    if !r.chemin.contains("q=Nord") {
        return Reponse::json(200, &json!([]));
    }
    let anneau = [[4.30, 45.40], [4.50, 45.40], [4.50, 45.50], [4.30, 45.50], [4.30, 45.40]];
    Reponse::json(
        200,
        &json!([{"osm_type": "relation", "osm_id": 9, "category": "boundary", "type": "administrative",
            "place_rank": 16, "display_name": "Nord", "lat": 45.45, "lon": 4.40,
            "geojson": {"type": "Polygon", "coordinates": [anneau]}}]),
    )
}

impl Monde {
    async fn nouveau() -> Self {
        let fichier = essai_pbf::fichier(1_797_000_000, COMMERCES);
        let index = essai_pbf::index("essai", "Essai", REGION);
        let osm = Serveur::nouveau(move |r| {
            if r.chemin.starts_with("/search") { nominatim(r) } else { essai::repondre(r, &index, &fichier) }
        })
        .await;
        let sites = Serveur::nouveau(|_| Reponse::html(BON_SITE)).await;
        let (dossier, app) = App::d_essai(
            // L'app cherche ces deux services pour savoir si le poste a internet : ici, `127.0.0.1`.
            &[("chez-paul.test", sites.adresse), ("127.0.0.1", osm.adresse)],
            Adresses::default(),
        );
        app.reglages
            .modifier(|r| {
                r.contact_osm = "moi@a.test".into();
                r.services.nominatim = osm.url();
                r.services.geofabrik = osm.url();
                Ok(())
            })
            .unwrap();
        Self { _dossier: dossier, app, osm, sites }
    }

    async fn faire(&self, nom: &str, parametres: Value) -> Value {
        executer(&self.app, nom, parametres).await.unwrap_or_else(|e| panic!("{nom} : {e}"))
    }

    /// Lance une tâche et rend son état final.
    async fn tache(&self, nom: &str, parametres: Value) -> Value {
        self.faire(nom, parametres).await;
        self.finir().await
    }

    async fn finir(&self) -> Value {
        assert!(self.app.taches.attendre_la_fin(Duration::from_secs(30)).await, "la tâche ne finit pas");
        self.faire("tache", Value::Null).await
    }
}

fn demande(telecharger: bool) -> Value {
    json!({"criteres": {"zone": "Nord", "groups": ["restaurants", "boutiques"]}, "telecharger": telecharger})
}

#[tokio::test]
async fn pl1_une_ville_et_un_contact_suffisent_pour_chercher() {
    let m = Monde::nouveau().await;
    assert_eq!(m.faire("situer", json!({"texte": "Nord"})).await[0]["label"], "Nord");

    // OSM-10 : rien n'est téléchargé sans accord, et la taille est annoncée.
    let refus = m.tache("apercu", demande(false)).await;
    assert_eq!((&refus["status"], &refus["code"]), (&json!("error"), &json!("region")));
    let annonce = m.faire("regions_necessaires", demande(false)).await;
    assert!(annonce[0]["octets"].as_u64().unwrap() > 0);
    assert_eq!(m.faire("regions", Value::Null).await, json!([]));

    let apercu = m.tache("apercu", demande(true)).await;
    assert_eq!(apercu["status"], "done", "{apercu}");
    assert_eq!((&apercu["result"]["found"], &apercu["result"]["kept"]), (&json!(4), &json!(4)));
    assert_eq!(m.faire("etat", Value::Null).await["count"], 0, "un aperçu n'enregistre rien");

    let fin = m.tache("chercher", demande(false)).await;
    assert_eq!(fin["status"], "done", "{fin}");
    let r = &fin["result"];
    assert_eq!((&r["found"], &r["new"]), (&json!(4), &json!(4)), "{r}");
    let etats = |nom: &str| {
        let (app, nom) = (m.app.clone(), nom.to_string());
        async move {
            let page = executer(&app, "commerces", json!({"filtres": {"q": nom}})).await.unwrap();
            page["rows"][0]["site_state"].clone()
        }
    };
    assert_eq!(etats("Chez Paul").await, "Correct");
    assert_eq!(etats("Pizza Roma").await, "Cassé");
    assert_eq!(etats("Le Fournil").await, "Site non trouvé (à vérifier)");
    let etat = m.faire("etat", Value::Null).await;
    assert_eq!((&etat["last_zone"], &etat["pending"]), (&json!("Nord"), &json!(0)));
    assert_eq!(etat["searches"][0]["status"], "terminée");

    // ANO-1 : les sites ne reçoivent que le nom de l'app, jamais le contact de l'utilisateur.
    for requete in m.sites.recues() {
        assert!(!requete.entetes["user-agent"].contains("moi@a.test"));
    }
}

#[tokio::test]
async fn osm5_osm4_ensuite_la_recherche_et_la_mise_a_jour_se_passent_de_reseau() {
    let m = Monde::nouveau().await;
    m.tache("chercher", demande(true)).await;
    m.osm.vider();
    let fin = m.tache("chercher", demande(false)).await;
    assert_eq!((&fin["status"], &fin["result"]["new"]), (&json!("done"), &json!(0)));
    m.faire("enregistrer_reglages", json!({"changements": {"hebdo": {"zones": ["Nord"], "actif": true}}})).await;
    let avant = m.app.reglages.lire().hebdo.dernier_passage;
    let fin = m.tache("lancer_hebdo", Value::Null).await;
    assert_eq!((&fin["status"], &fin["result"]["errors"]), (&json!("done"), &json!([])), "{fin}");
    assert!(m.app.reglages.lire().hebdo.dernier_passage >= avant);
    assert!(m.osm.recues().is_empty(), "{:?}", m.osm.recues());
}

#[tokio::test]
async fn osm5_b44_sans_internet_les_commerces_sont_trouves_et_aucun_site_n_est_dit_casse() {
    let m = Monde::nouveau().await;
    m.tache("telecharger_region", json!({"region": "essai"})).await;
    m.faire("situer", json!({"texte": "Nord"})).await;
    // Le même poste, sans aucun nom qui réponde.
    let coupe = prospection_core::app::Exterieur::d_essai(&[], Adresses::default());
    let app = App::ouvrir(&m.app.chemins.donnees, coupe).unwrap();
    executer(&app, "chercher", demande(false)).await.unwrap();
    assert!(app.taches.attendre_la_fin(Duration::from_secs(30)).await);
    let fin = executer(&app, "tache", Value::Null).await.unwrap();
    assert_eq!((&fin["status"], &fin["result"]["found"]), (&json!("done"), &json!(4)), "{fin}");
    assert!(fin["result"]["analyse_error"].as_str().unwrap().contains("connexion internet"));
    let casses = executer(&app, "commerces", json!({"filtres": {"states": ["Cassé"]}})).await.unwrap();
    assert_eq!(casses["total"], 0);
}

#[tokio::test]
async fn b153_une_zone_en_echec_laisse_une_trace_et_n_arrete_pas_les_autres() {
    let m = Monde::nouveau().await;
    m.tache("chercher", demande(true)).await;
    m.app
        .reglages
        .modifier(|r| {
            r.hebdo.zones = vec!["Jamais cherchée".into(), "Nord".into()];
            Ok(())
        })
        .unwrap();
    let fin = m.tache("lancer_hebdo", Value::Null).await;
    assert_eq!(fin["status"], "done", "{fin}");
    assert_eq!(fin["result"]["errors"].as_array().unwrap().len(), 1);
    let dits = m.faire("avertissements", Value::Null).await;
    assert!(dits[0].as_str().unwrap().contains("Jamais cherchée"), "{dits}");
}

#[tokio::test]
async fn b105_notion_en_panne_n_est_pas_annonce_comme_une_reussite() {
    let m = Monde::nouveau().await;
    let mut d = demande(true);
    d["criteres"]["auto_notion"] = json!(true);
    let refus = executer(&m.app, "chercher", d.clone()).await.unwrap_err();
    assert!(refus.to_string().contains("Notion n'est pas connecté"));
    m.app
        .reglages
        .modifier(|r| {
            r.notion.base_id = "0123456789abcdef0123456789abcdef".into();
            Ok(())
        })
        .unwrap();
    let cle = json!({"cle": "notion", "valeur": format!("ntn_{}", "a".repeat(40))});
    m.faire("enregistrer_cle", cle).await;
    let fin = m.tache("chercher", d).await;
    assert_eq!(fin["status"], "done", "la recherche est gardée : {fin}");
    assert!(!fin["result"]["notion_error"].as_str().unwrap().is_empty());
}

#[tokio::test]
async fn b35_b108_annuler_garde_ce_qui_est_fait_et_se_reprend() {
    let lent = Arc::new(AtomicBool::new(true));
    let m = Monde::nouveau().await;
    let l = lent.clone();
    let sites = Serveur::nouveau(move |_| {
        let attente = if l.load(Ordering::SeqCst) { Duration::from_secs(20) } else { Duration::ZERO };
        Reponse::html(BON_SITE).apres(attente)
    })
    .await;
    m.app.reseau.resolveur.fixer("chez-paul.test", sites.adresse);
    m.faire("chercher", demande(true)).await;
    tokio::time::timeout(Duration::from_secs(20), async {
        while sites.recues().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("l'analyse n'a pas commencé");
    m.faire("annuler_tache", Value::Null).await;
    assert_eq!(m.finir().await["status"], "cancelled");
    let etat = m.faire("etat", Value::Null).await;
    assert_eq!((&etat["count"], &etat["searches"][0]["found"]), (&json!(4), &json!(4)), "B110");
    assert!(etat["pending"].as_i64().unwrap() >= 1);
    lent.store(false, Ordering::SeqCst);
    assert_eq!(m.tache("analyser_en_attente", json!({"zone": "Nord"})).await["status"], "done");
    assert_eq!(m.faire("etat", Value::Null).await["pending"], 0);
    let rien = executer(&m.app, "analyser_en_attente", json!({})).await.unwrap_err();
    assert!(rien.to_string().contains("Aucun site"));
}

#[tokio::test]
async fn p2_les_reponses_sur_le_site_changent_la_fiche() {
    let m = Monde::nouveau().await;
    m.tache("chercher", demande(true)).await;
    let fournil = json!({"osm_id": "node/1"});
    assert_eq!(m.faire("commerce", fournil.clone()).await["situation"], "a_verifier");
    let vu = m.faire("verifier_sans_site", fournil.clone()).await;
    assert_eq!(vu["problems"][0]["phrase"], "Vous avez vérifié : pas de site trouvé.");
    assert_eq!(vu["situation"], "verifie_sans_site");
    assert!(vu["verifie_le"].is_string());
    let change = m.faire("changer_site", json!({"osm_id": "node/1", "adresse": "chez-paul.test"})).await;
    assert_eq!((&change["site_state"], &change["website_source"]), (&json!("Correct"), &json!("manuel")));
    let refus = executer(&m.app, "changer_site", json!({"osm_id": "node/1", "adresse": "facebook.com/x"})).await;
    assert!(refus.is_err());
    assert_eq!(m.faire("analyser", json!({"osm_id": "node/2"})).await["site_state"], "Correct");
    let sans_cle = executer(&m.app, "mesurer_vitesse", json!({"osm_id": "node/2"})).await.unwrap_err();
    assert!(sans_cle.to_string().contains("PageSpeed dans Réglages, Recherche et analyse"));
}

#[tokio::test]
async fn b13_d44_une_recherche_coupee_par_la_fermeture_est_proposee_au_retour() {
    let m = Monde::nouveau().await;
    m.tache("chercher", demande(true)).await;
    m.app
        .base
        .ecrire(|tx| {
            tx.execute("UPDATE searches SET status='en cours', finished_at=NULL", [])?;
            Ok(())
        })
        .unwrap();
    let dossier = m.app.chemins.donnees.clone();
    let rouverte = App::ouvrir(&dossier, prospection_core::app::Exterieur::d_essai(&[], Adresses::default())).unwrap();
    let proposees = executer(&rouverte, "interrompues", Value::Null).await.unwrap();
    assert_eq!((&proposees[0]["nom"], &proposees[0]["criteres"]["zone"]), (&json!("Nord"), &json!("Nord")));
    assert_eq!(executer(&rouverte, "interrompues", Value::Null).await.unwrap(), json!([]), "une seule fois");
}

/// Lance une recherche et attend que l'analyse d'un site commence. Le site ne répond qu'après 20 secondes.
async fn recherche_lente(m: &Monde) -> Serveur {
    let sites = Serveur::nouveau(|_| Reponse::html(BON_SITE).apres(Duration::from_secs(20))).await;
    m.app.reseau.resolveur.fixer("chez-paul.test", sites.adresse);
    m.faire("chercher", demande(true)).await;
    tokio::time::timeout(Duration::from_secs(20), async {
        while sites.recues().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("l'analyse n'a pas commencé");
    sites
}

#[tokio::test]
async fn b13_d44_arreter_et_fermer_propose_la_reprise_mais_pas_une_recherche_annulee() {
    for annulee in [false, true] {
        let m = Monde::nouveau().await;
        let _sites = recherche_lente(&m).await;
        if annulee {
            m.faire("annuler_tache", Value::Null).await;
        }
        assert!(m.app.arreter().await);
        let dehors = prospection_core::app::Exterieur::d_essai(&[], Adresses::default());
        let rouverte = App::ouvrir(&m.app.chemins.donnees, dehors).unwrap();
        let proposees = executer(&rouverte, "interrompues", Value::Null).await.unwrap();
        assert_eq!(proposees.as_array().unwrap().len(), usize::from(!annulee), "{proposees}");
    }
}

#[tokio::test]
async fn un_site_ajoute_hors_connexion_est_garde_et_la_fiche_le_dit() {
    let m = Monde::nouveau().await;
    m.tache("chercher", demande(true)).await;
    let coupe = prospection_core::app::Exterieur::d_essai(&[], Adresses::default());
    let app = App::ouvrir(&m.app.chemins.donnees, coupe).unwrap();
    let ajout = json!({"osm_id": "node/1", "adresse": "www.fournil.test"});
    let fiche = executer(&app, "changer_site", ajout).await.unwrap();
    assert_eq!(fiche["website"], "https://www.fournil.test/");
    assert!(fiche["avis"].as_str().unwrap().starts_with("Site enregistré."), "{}", fiche["avis"]);
    // Ici, rien n'a vraiment changé.
    let refus = executer(&app, "analyser", json!({"osm_id": "node/1"})).await.unwrap_err();
    assert!(refus.to_string().contains("Rien n'a été changé"));
}

#[tokio::test]
async fn b13_la_fermeture_ne_compte_pas_comme_un_passage_hebdomadaire() {
    let m = Monde::nouveau().await;
    m.tache("chercher", demande(true)).await;
    m.app
        .reglages
        .modifier(|r| {
            r.hebdo.zones = vec!["Nord".into()];
            r.hebdo.dernier_passage = "2026-01-01T00:00:00+00:00".into();
            Ok(())
        })
        .unwrap();
    deroule::lancer_hebdomadaire(&m.app).unwrap();
    assert!(m.app.arreter().await);
    assert_eq!(m.app.reglages.lire().hebdo.dernier_passage, "2026-01-01T00:00:00+00:00");
}

#[tokio::test]
async fn pl5_osm2_chaque_service_se_teste_et_dit_ce_qui_ne_va_pas() {
    let claude = Serveur::nouveau(|r| match (r.chemin.as_str(), r.entetes["x-api-key"].as_str()) {
        ("/v1/models/claude-haiku-5-5", "sk-ant-bonne") => Reponse::json(200, &json!({"id": "claude-haiku-5-5"})),
        ("/v1/models/claude-haiku-5-5", _) => Reponse::json(401, &json!({})),
        _ => Reponse::json(404, &json!({})),
    })
    .await;
    let adresses = Adresses { anthropic: claude.url(), ..Default::default() };
    let (_d, app) = App::d_essai(&[], adresses);
    let tester = |s: &str| {
        let (app, s) = (app.clone(), s.to_string());
        async move { executer(&app, "tester_service", json!({"service": s})).await }
    };
    assert!(tester("anthropic").await.unwrap_err().to_string().contains("rien n'est enregistré"));
    executer(&app, "enregistrer_cle", json!({"cle": "anthropic", "valeur": "sk-ant-fausse"})).await.unwrap();
    assert!(tester("anthropic").await.unwrap_err().to_string().contains("refusée"));
    executer(&app, "enregistrer_cle", json!({"cle": "anthropic", "valeur": "sk-ant-bonne"})).await.unwrap();
    assert!(tester("anthropic").await.unwrap().as_str().unwrap().contains("Clé acceptée"));
    assert!(claude.recues().iter().all(|r| r.methode == "GET"), "aucun appel payant");

    let service = Serveur::nouveau(|r| Reponse::nouvelle(if r.chemin.starts_with("/9") { 500 } else { 200 }, "")).await;
    app.reglages
        .modifier(|r| {
            r.contact_osm = "moi@a.test".into();
            r.services.nominatim = service.url();
            r.services.geofabrik = service.url();
            r.services.tuiles = format!("{}/9/{{z}}/{{x}}/{{y}}.png", service.url());
            Ok(())
        })
        .unwrap();
    assert_eq!(tester("nominatim").await.unwrap(), "Le serveur répond.");
    assert_eq!(tester("geofabrik").await.unwrap(), "Le serveur répond.");
    assert!(tester("tuiles").await.unwrap_err().to_string().contains("500"));
    let agents: Vec<String> = service.recues().iter().map(|r| r.entetes["user-agent"].clone()).collect();
    assert!(agents[0].contains("moi@a.test") && !agents[1].contains("moi@a.test"), "OSM-1 : {agents:?}");
    let aide = executer(&app, "aide_smtp", json!({"hote": "smtp.gmail.com"})).await.unwrap();
    assert!(aide.as_str().unwrap().contains("mot de passe d'application"));
}
