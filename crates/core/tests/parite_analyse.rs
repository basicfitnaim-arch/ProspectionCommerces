//! L'analyse rend les mêmes états, notes et phrases que l'ancienne app sur ses 87 cas figés, sauf les écarts
//! décidés, listés ici avec leur décision.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use chrono::NaiveDate;
use prospection_core::analyse::telecharger::{Echec, LECTURE_MAX, Lecteur, LecteurWeb, Reponse};
use prospection_core::analyse::{self, Resultat};
use prospection_core::essais;
use prospection_core::reglages::Reglages;
use prospection_core::reseau::Reseau;
use serde::Deserialize;
use url::Url;

#[derive(Deserialize)]
struct Fixtures {
    date_reference: NaiveDate,
    cas: Vec<Cas>,
    statuts_http: Vec<Statut>,
    hebergeurs_gratuits: Vec<Hebergeur>,
    marqueurs_hors_ligne: Vec<String>,
    reseaux_sociaux: Vec<Social>,
}

#[derive(Deserialize)]
struct Cas {
    nom: String,
    simule: bool,
    appel: Appel,
    reponses: Vec<Simulee>,
    /// Ce que rendait l'ancienne app, parfois une erreur.
    attendu: serde_json::Value,
    /// Ce qu'elle aurait dû rendre, pour un cas qui montre un bug.
    attendu_rust: Option<Attendu>,
}

#[derive(Deserialize)]
struct Appel {
    url: Option<String>,
    categorie_groupe: Option<String>,
}

#[derive(Deserialize)]
struct Simulee {
    url: String,
    statut: Option<u16>,
    #[serde(default)]
    en_tetes: BTreeMap<String, String>,
    corps: Option<String>,
    complete_avec_des_espaces_jusqu_a: Option<usize>,
    latence_s: Option<f64>,
    certificat: Option<String>,
    erreur: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Attendu {
    score: Option<i64>,
    etat: String,
    problemes: Vec<String>,
    /// Vide en base quand l'ancienne app rendait `null`.
    #[serde(deserialize_with = "vide_si_nul")]
    url_finale: String,
}

fn vide_si_nul<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

#[derive(Deserialize)]
struct Statut {
    statut: u16,
    en_tete_server: Option<String>,
    attendu: Attendu,
}

#[derive(Deserialize)]
struct Hebergeur {
    url: String,
    attendu: Attendu,
}

#[derive(Deserialize)]
struct Social {
    url: String,
    phrase: String,
}

const HTTPS: &str = "Le site n'est pas sécurisé (pas de HTTPS) : Chrome affiche « Non sécurisé » à côté de l'adresse.";
const PLUS_DE_SITE: &str = "L'adresse n'affiche plus de site.";
const RESTAURANT: &str = "Sur la page d'accueil, ni carte ni réservation en ligne : c'est ce que les clients \
                          cherchent en premier pour un restaurant.";

/// Écarts voulus : nom du cas, décision, état, note, phrases.
type Ecart = (&'static str, &'static str, &'static str, Option<i64>, &'static [&'static str]);

const ECARTS: &[Ecart] = &[
    ("copyright_2_ans", "P3", "Correct", Some(75), &[HTTPS, "Le bas de page affiche encore « © 2024 »."]),
    ("copyright_3_ans", "P3", "Faible", Some(65), &[HTTPS, "Le bas de page affiche encore « © 2023 »."]),
    ("encodage_windows1252_meta", "P3", "Faible", Some(65), &[HTTPS, "Le bas de page affiche encore « © 2015 »."]),
    ("encodage_utf8_octet_invalide", "P3", "Faible", Some(65), &[HTTPS, "Le bas de page affiche encore « © 2015 »."]),
    (
        "https_non_redirige",
        "P3",
        "Correct",
        Some(90),
        // L'adresse finale reste en `http` : c'est là que les visiteurs arrivent.
        &["Le site a une version sécurisée, mais n'y envoie pas ses visiteurs."],
    ),
    (
        "application_js",
        "P3",
        "Non vérifiable (à regarder)",
        None,
        &["Le site se construit dans le navigateur et l'app ne peut pas le lire : à regarder à la main avant \
           d'appeler."],
    ),
    (
        "cumul",
        "P3",
        "Faible",
        Some(0),
        &[
            HTTPS,
            "Le site n'est pas adapté aux téléphones : il s'affiche en tout petit sur mobile, alors que la majorité \
             des clients cherchent sur leur téléphone.",
            "Le bas de page affiche encore « © 2009 ».",
            "Le site utilise Flash, une technologie qui ne fonctionne plus dans aucun navigateur depuis 2021.",
            "La page d'accueil ne contient presque pas de texte : rien pour convaincre le client ni pour être trouvé \
             sur Google.",
            "Aucun lien vers les mentions légales : elles sont obligatoires en France pour tout site professionnel.",
            "Le site utilise des briques techniques très anciennes (jQuery 1.4.2), signe qu'il n'a pas été modernisé.",
            "La page n'a pas de titre clair : dans Google, le résultat n'indique pas le nom ni l'activité du commerce.",
            "Pas de description pour Google : le texte affiché sous le lien dans les résultats est choisi au hasard.",
            "Pas de numéro de téléphone cliquable : sur mobile, le client ne peut pas appeler d'un simple toucher.",
            "Pas de page ni de formulaire de contact : le client ne peut pas écrire facilement.",
        ],
    ),
    ("en_construction", "P3", "Cassé", Some(0), &[PLUS_DE_SITE]),
    ("a_vendre_entites", "P3", "Cassé", Some(0), &[PLUS_DE_SITE]),
    ("redirection_autre_domaine", "P3", "Correct", Some(100), &[]),
    ("hebergeur_gratuit_vers_domaine_propre", "P3", "Correct", Some(100), &[]),
    ("description_29", "P3", "Correct", Some(75), &[HTTPS, "La description affichée dans Google est très courte."]),
    ("lenteur_3_5", "P3", "Correct", Some(90), &["La page d'accueil a mis 3,5 s à répondre."]),
    ("lenteur_6_0", "P3", "Correct", Some(90), &["La page d'accueil a mis 6 s à répondre."]),
    ("lenteur_7_2", "P3", "Correct", Some(85), &["La page d'accueil a mis 7,2 s à répondre."]),
    ("restaurant_sans_carte", "P3", "Correct", Some(70), &[HTTPS, RESTAURANT]),
    ("restaurant_droits_reserves", "P3", "Correct", Some(70), &[HTTPS, RESTAURANT]),
    ("domaine_introuvable", "P3", "Cassé", Some(0), &["L'adresse du site n'existe plus (nom de domaine introuvable)."]),
    (
        "delai_depasse",
        "P4",
        "Non vérifiable (à regarder)",
        None,
        &["Le site n'a pas répondu à temps : à vérifier à nouveau avant d'appeler."],
    ),
    ("page_vide", "P4", "Cassé", Some(0), &["L'adresse affiche une page blanche."]),
];

fn dossier() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/analyseur")
}

fn fixtures() -> Fixtures {
    serde_json::from_slice(&std::fs::read(dossier().join("attendus.json")).unwrap()).unwrap()
}

impl Simulee {
    fn octets(&self) -> Vec<u8> {
        let mut octets = self.corps.as_ref().map(|c| std::fs::read(dossier().join(c)).unwrap()).unwrap_or_default();
        octets.resize(octets.len().max(self.complete_avec_des_espaces_jusqu_a.unwrap_or(0)), b' ');
        octets
    }
}

/// Sert les réponses d'un cas sans réseau. Une adresse absente refuse la connexion.
#[derive(Default)]
struct Simulation {
    reponses: HashMap<String, Result<(Reponse, bool), Echec>>,
    /// La connexion du poste.
    en_ligne: bool,
    demandees: Mutex<Vec<String>>,
}

impl Simulation {
    fn nouvelle(reponses: &[Simulee]) -> Self {
        let lire = |r: &Simulee| match r.erreur.as_deref() {
            Some(erreur) => Err(match erreur {
                "connexion_refusee" => Echec::Connexion,
                "dns_introuvable" => Echec::Introuvable,
                "dns_temporaire" => Echec::DnsPassager,
                "delai_lecture" => Echec::Delai,
                "tls_echec" => Echec::Tls,
                "trop_de_redirections" => Echec::Boucle,
                autre => panic!("erreur inconnue : {autre}"),
            }),
            None => {
                let entete = |nom: &str| {
                    r.en_tetes.iter().find(|(n, _)| n.eq_ignore_ascii_case(nom)).map(|(_, v)| v.to_string())
                };
                let mut corps = r.octets();
                let coupee = corps.len() > LECTURE_MAX;
                corps.truncate(LECTURE_MAX);
                let reponse = Reponse {
                    statut: r.statut.unwrap(),
                    type_contenu: entete("content-type"),
                    serveur: entete("server").unwrap_or_default(),
                    // Les fixtures écrivent les octets latin-1 comme des caractères.
                    emplacement: entete("location").map(|l| l.chars().map(|c| c as u8).collect()),
                    corps,
                    coupee,
                    duree: Duration::from_secs_f64(r.latence_s.unwrap_or(0.1)),
                    ..Reponse::default()
                };
                Ok((reponse, r.certificat.is_none()))
            }
        };
        let reponses = reponses.iter().map(|r| (Url::parse(&r.url).unwrap().to_string(), lire(r))).collect();
        Self { reponses, en_ligne: true, ..Self::default() }
    }
}

impl Lecteur for Simulation {
    async fn lire(&self, url: &Url, _cookies: &str, certificat: bool) -> Result<Reponse, Echec> {
        self.demandees.lock().unwrap().push(url.to_string());
        match self.reponses.get(url.as_str()) {
            Some(Ok((_, false))) if certificat => Err(Echec::Certificat),
            Some(Ok((reponse, _))) => Ok(reponse.clone()),
            Some(Err(echec)) => Err(*echec),
            None => Err(Echec::Connexion),
        }
    }

    async fn en_ligne(&self) -> bool {
        self.en_ligne
    }
}

fn obtenu(r: &Resultat) -> Attendu {
    Attendu {
        score: r.score,
        etat: r.etat.texte().into(),
        problemes: r.problems.iter().map(|p| p.phrase.clone()).collect(),
        url_finale: r.url_finale.clone(),
    }
}

/// Toutes les différences d'un coup, pour les corriger ensemble.
fn comparer(differences: &mut Vec<String>, nom: &str, r: &Resultat, attendu: &Attendu) {
    let obtenu = obtenu(r);
    if obtenu != *attendu {
        differences.push(format!("{nom}\n  attendu {attendu:?}\n  obtenu  {obtenu:?}"));
    }
    for p in &r.problems {
        assert!(!p.code.is_empty() && !p.court.is_empty() && p.phrase.ends_with('.'), "{nom} : {p:?}");
    }
}

fn attendu_du_cas(cas: &Cas) -> Attendu {
    let ancien = || serde_json::from_value(cas.attendu.clone()).unwrap();
    let mut attendu = cas.attendu_rust.clone().unwrap_or_else(ancien);
    if let Some((_, _, etat, score, phrases)) = ECARTS.iter().find(|(nom, ..)| *nom == cas.nom) {
        let ecart = (*etat, *score, phrases.iter().map(ToString::to_string).collect::<Vec<_>>());
        let avant = (attendu.etat.as_str(), attendu.score, attendu.problemes.clone());
        assert_ne!(avant, ecart, "{} n'est plus un écart", cas.nom);
        (attendu.etat, attendu.score, attendu.problemes) = (ecart.0.into(), ecart.1, ecart.2);
        if cas.nom == "https_non_redirige" {
            attendu.url_finale = "http://boulangerie.test/".into();
        }
    }
    attendu
}

async fn analyser(lecteur: &impl Lecteur, url: &str, categorie: &str, date: NaiveDate) -> Resultat {
    analyse::analyser(lecteur, url, categorie, date, Duration::ZERO).await
}

#[tokio::test]
async fn cas_simules() {
    let fixtures = fixtures();
    let mut differences = Vec::new();
    for cas in fixtures.cas.iter().filter(|c| c.simule) {
        let simulation = Simulation::nouvelle(&cas.reponses);
        let categorie = cas.appel.categorie_groupe.as_deref().unwrap_or_default();
        let r = analyser(&simulation, cas.appel.url.as_deref().unwrap_or_default(), categorie, fixtures.date_reference)
            .await;
        comparer(&mut differences, &cas.nom, &r, &attendu_du_cas(cas));
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

/// Ces cas passent par le vrai client HTTP, contre un serveur du poste.
#[tokio::test]
async fn cas_servis_en_local() {
    let fixtures = fixtures();
    let chemin = |url: &str| url.trim_start_matches("http://{SERVEUR}").to_string();
    let mut pages: HashMap<String, essais::Reponse> = HashMap::new();
    for r in fixtures.cas.iter().filter(|c| !c.simule).flat_map(|c| &c.reponses) {
        let mut reponse = essais::Reponse::nouvelle(r.statut.unwrap(), r.octets());
        for (nom, valeur) in &r.en_tetes {
            reponse = reponse.entete(nom, valeur);
        }
        pages.insert(chemin(&r.url), reponse);
    }
    let serveur = essais::Serveur::nouveau(move |q| {
        let absente = || essais::Reponse::nouvelle(404, "").entete("Content-Type", "text/html");
        let mut reponse = pages.get(&q.chemin).cloned().unwrap_or_else(absente);
        for (_, valeur) in &mut reponse.entetes {
            *valeur = valeur.replace("{SERVEUR}", q.hote());
        }
        reponse
    })
    .await;
    let hote = serveur.adresse.to_string();
    let reseau = Reseau::d_essai(&[("nominatim.openstreetmap.org", serveur.adresse)]);
    let reglages = Reglages::default();
    let lecteur = LecteurWeb::nouveau(&reseau, &reglages);
    let mut differences = Vec::new();
    for cas in fixtures.cas.iter().filter(|c| !c.simule) {
        let url = cas.appel.url.as_deref().unwrap_or_default().replace("{SERVEUR}", &hote);
        let categorie = cas.appel.categorie_groupe.as_deref().unwrap_or_default();
        let r = analyser(&lecteur, &url, categorie, fixtures.date_reference).await;
        let mut attendu = attendu_du_cas(cas);
        attendu.url_finale = attendu.url_finale.replace("{SERVEUR}", &hote);
        comparer(&mut differences, &cas.nom, &r, &attendu);
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
    let q = &serveur.recues()[0];
    assert_eq!(q.entetes["accept"], "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8");
    assert_eq!(q.entetes["accept-language"], "fr-FR,fr;q=0.9");
    assert_eq!(q.entetes["user-agent"], "ProspectionCommerces/2.0");
}

#[test]
fn chaque_ecart_correspond_a_un_cas() {
    let fixtures = fixtures();
    for (nom, decision, ..) in ECARTS {
        assert!(fixtures.cas.iter().any(|c| c.nom == *nom), "{nom} ({decision})");
    }
    assert_eq!(fixtures.cas.len(), 87);
}

fn page(url: &str, statut: u16, corps: &str) -> Simulee {
    Simulee {
        url: url.into(),
        statut: Some(statut),
        en_tetes: BTreeMap::from([("Content-Type".into(), "text/html; charset=utf-8".into())]),
        corps: Some(corps.into()),
        complete_avec_des_espaces_jusqu_a: None,
        latence_s: None,
        certificat: None,
        erreur: None,
    }
}

#[tokio::test]
async fn codes_http() {
    let fixtures = fixtures();
    let mut differences = Vec::new();
    for s in &fixtures.statuts_http {
        let mut reponse = page("https://boulangerie.test/", s.statut, "pages/reference.html");
        reponse.en_tetes.extend(s.en_tete_server.iter().map(|v| ("Server".to_string(), v.clone())));
        let simulation = Simulation::nouvelle(&[reponse]);
        let r = analyser(&simulation, "https://boulangerie.test/", "", fixtures.date_reference).await;
        let mut attendu = s.attendu.clone();
        // P4 : ces codes viennent d'un pare-feu, pas d'une page cassée.
        if matches!(s.statut, 405 | 406) {
            attendu = Attendu {
                score: None,
                etat: "Non vérifiable (à regarder)".into(),
                problemes: vec![format!(
                    "Le site existe mais bloque les visites automatiques (code {}, protection anti-robots) : à \
                     regarder à la main avant d'appeler.",
                    s.statut
                )],
                ..attendu
            };
        }
        // P4 : un relais qui n'a pas eu de réponse à temps ne prouve pas que le site est cassé.
        if matches!(s.statut, 408 | 504 | 522 | 524) {
            attendu = Attendu {
                score: None,
                etat: "Non vérifiable (à regarder)".into(),
                problemes: vec!["Le site n'a pas répondu à temps : à vérifier à nouveau avant d'appeler.".into()],
                ..attendu
            };
        }
        comparer(&mut differences, &s.statut.to_string(), &r, &attendu);
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[tokio::test]
async fn hebergeurs_gratuits() {
    let fixtures = fixtures();
    let mut differences = Vec::new();
    for h in &fixtures.hebergeurs_gratuits {
        let simulation = Simulation::nouvelle(&[page(&h.url, 200, "pages/reference.html")]);
        let r = analyser(&simulation, &h.url, "", fixtures.date_reference).await;
        comparer(&mut differences, &h.url, &r, &h.attendu);
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[tokio::test]
async fn marqueurs_hors_ligne() {
    let fixtures = fixtures();
    let url = "https://boulangerie.test/";
    for marqueur in &fixtures.marqueurs_hors_ligne {
        let mut simulation = Simulation::nouvelle(&[page(url, 200, "pages/reference.html")]);
        let Some(Ok((reponse, _))) = simulation.reponses.get_mut(url) else { unreachable!() };
        reponse.corps = format!("<html><body><p>{marqueur}</p></body></html>").into_bytes();
        let r = analyser(&simulation, url, "", fixtures.date_reference).await;
        assert_eq!((r.etat.texte(), r.score, r.problems[0].phrase.as_str()), ("Cassé", Some(0), PLUS_DE_SITE));
    }
}

#[tokio::test]
async fn reseaux_sociaux() {
    let fixtures = fixtures();
    for s in &fixtures.reseaux_sociaux {
        let simulation = Simulation::default();
        let r = analyser(&simulation, &s.url, "", fixtures.date_reference).await;
        assert_eq!((r.etat.texte(), r.score), ("Site non trouvé (à vérifier)", None), "{}", s.url);
        assert_eq!((r.problems[0].phrase.as_str(), r.url_finale.as_str()), (s.phrase.as_str(), ""), "{}", s.url);
        assert!(simulation.demandees.lock().unwrap().is_empty(), "aucune requête vers un réseau social");
    }
}
