//! Les règles : de ce qui a été téléchargé à un état, une note et des phrases.
//!
//! Une phrase n'est écrite que si elle resterait vraie dite au commerçant (P3). Chaque règle a son code.

use std::sync::LazyLock;
use std::time::Duration;

use chrono::{Datelike, Months, NaiveDate};
use regex::Regex;

use crate::analyse::contacts;
use crate::analyse::page::Faits;
use crate::analyse::telecharger::{Echec, LECTURE_MAX, Page, Telechargement, lire_adresse};
use crate::analyse::{EtatSite, Probleme, Resultat};
use crate::osm::hote;
use crate::reseau::domaine_enregistrable;

/// Au-delà, la page est lente.
pub const LENT: Duration = Duration::from_secs(3);
const TRES_LENT: Duration = Duration::from_secs(6);
/// Une page plus longue n'est jamais prise pour une page d'attente.
const TEXTE_COURT: usize = 1_500;
const PAGE_LOURDE: usize = 1_500_000;

const HEBERGEURS_GRATUITS: [(&str, &str); 20] = [
    ("wixsite.com", "Wix"),
    ("jimdofree.com", "Jimdo"),
    ("jimdo.com", "Jimdo"),
    ("jimdosite.com", "Jimdo"),
    ("e-monsite.com", "e-monsite"),
    ("site123.me", "Site123"),
    ("webnode.fr", "Webnode"),
    ("webnode.com", "Webnode"),
    ("wordpress.com", "WordPress.com"),
    ("blogspot.com", "Blogger"),
    ("over-blog.com", "Over-blog"),
    ("pagesperso-orange.fr", "Pages perso Orange"),
    ("free.fr", "Pages perso Free"),
    ("business.site", "Google Sites"),
    ("sites.google.com", "Google Sites"),
    ("weebly.com", "Weebly"),
    ("godaddysites.com", "GoDaddy"),
    ("pagesjaunes.fr", "PagesJaunes"),
    ("solocal.com", "Solocal"),
    ("123website.fr", "123website"),
];

/// Domaine à vendre, réservé ou expiré, et page par défaut d'un hébergeur. Cherché dans le texte visible (B45, B139).
const PLUS_DE_SITE: [&str; 44] = [
    "domain is for sale",
    "this domain may be for sale",
    "buy this domain",
    "domaine est à vendre",
    "domaine à vendre",
    "acheter ce domaine",
    "acheter ce nom de domaine",
    "domain parking",
    "parked domain",
    "domain is parked",
    "domain auction",
    "ce domaine a été réservé",
    "domaine réservé",
    "domaine a été enregistré",
    "domaine est enregistré",
    "domain has been registered",
    "this domain has expired",
    "domain has expired",
    "le nom de domaine a expiré",
    "domaine a expiré",
    "domaine est expiré",
    "domaine expiré",
    "default web site page",
    "it works!",
    "welcome to nginx",
    "index of /",
    "apache2 ubuntu default page",
    "apache2 debian default page",
    "test page for the apache",
    "web server's default page",
    "default plesk page",
    "votre domaine a bien été créé",
    "votre hébergement est",
    "aucun site avec ce nom",
    "aucun site n'est",
    "aucun site web n'est",
    "site introuvable",
    "site not found",
    "isn't connected to a",
    "not connected to a site",
    "account suspended",
    "account has been suspended",
    "compte suspendu",
    "hébergement suspendu",
];

/// Traces laissées dans le code par les vendeurs de domaines.
const VENDEURS: [&str; 7] =
    ["sedoparking", "parkingcrew", "bodis.com", "dan.com/buy", "afternic", "domainorder", "hugedomains"];

/// Page d'attente (D06).
const ATTENTE: [&str; 9] = [
    "site en construction",
    "page en construction",
    "en cours de construction",
    "en cours de création",
    "under construction",
    "coming soon",
    "bientôt en ligne",
    "site bientôt disponible",
    "site web bientôt",
];

const MAINTENANCE: [&str; 5] =
    ["en maintenance", "en cours de maintenance", "under maintenance", "scheduled maintenance", "maintenance mode"];

/// Arrêt voulu par le commerce, annoncé sur la page.
const PAUSE: [&str; 5] =
    ["actuellement en pause", "site en pause", "site est en pause", "momentanément fermé", "temporairement fermé"];

/// Pages qui demandent de prouver qu'on n'est pas un robot (P4).
const ANTI_ROBOT: [&str; 13] = [
    "cf_chl_opt",
    "captcha-delivery.com",
    "_incapsula_resource",
    "sgcaptcha",
    "ddos-guard",
    "px-captcha",
    "awswafcookiedomainlist",
    "tiger protect",
    "just a moment...",
    "checking your browser",
    "verify you are human",
    "vérifiez que vous êtes humain",
    "vérification de votre navigateur",
];

/// Phrase, code et libellé court, avec les points retirés.
type Constat = (i64, Probleme);

fn probleme(code: &str, court: &str, phrase: impl Into<String>) -> Probleme {
    Probleme { code: code.into(), phrase: phrase.into(), court: court.into() }
}

/// Codes qui ne disent rien du site : le serveur refuse les robots (P4).
pub(crate) fn est_un_blocage(statut: u16, serveur: &str) -> bool {
    matches!(statut, 401 | 403 | 405 | 406 | 409 | 418 | 429 | 451 | 999)
        || (statut == 503 && serveur.to_lowercase().contains("cloudflare"))
}

/// Une page d'attente courte, ou qui l'annonce dans son titre (D06).
fn annonce(f: &Faits, formules: &[&str]) -> bool {
    let titre = f.titre.as_deref().unwrap_or_default().to_lowercase();
    let longueur = f.longueur();
    let trouve = |t: &str| formules.iter().any(|m| t.contains(m));
    longueur < TEXTE_COURT
        && (trouve(&titre) || f.h1.iter().any(|h| trouve(h)) || (longueur < 400 && trouve(&f.texte_min)))
}

/// Domaine à vendre, page d'attente ou page par défaut de l'hébergeur (P3).
pub(crate) fn n_affiche_plus_de_site(f: &Faits) -> bool {
    let court = f.longueur() < TEXTE_COURT;
    annonce(f, &ATTENTE)
        || (court && PLUS_DE_SITE.iter().any(|m| f.texte_min.contains(m)))
        || (court && VENDEURS.iter().any(|m| f.source.contains(m)))
}

fn est_anti_robot(f: &Faits) -> bool {
    f.longueur() < TEXTE_COURT && ANTI_ROBOT.iter().any(|m| f.source.contains(m))
}

/// Phrase pour un commerce dont on ne connaît qu'une page de réseau social.
pub(crate) fn reseau_social(adresse: &str) -> Probleme {
    let hote = hote(adresse).unwrap_or_default();
    let (nom, court) = match hote.as_str() {
        h if h.contains("instagram") => ("Instagram", "page Instagram au lieu d'un site"),
        h if h.contains("facebook") || h.starts_with("fb.") => ("Facebook", "page Facebook au lieu d'un site"),
        h if h.contains("tiktok") => ("TikTok", "page TikTok au lieu d'un site"),
        h if h.contains("linktr") => ("Linktree", "page Linktree au lieu d'un site"),
        _ => ("réseau social", "réseau social au lieu d'un site"),
    };
    probleme(
        "reseau_social",
        court,
        format!(
            "Nous n'avons trouvé qu'une page {nom}, pas de site à son nom : le commerce dépend du réseau social et \
             apparaît mal dans Google."
        ),
    )
}

pub(crate) fn aucun_site() -> Probleme {
    probleme(
        "aucun_site",
        "aucun site",
        "Aucun site indiqué dans OpenStreetMap (à vérifier : le commerce peut en avoir un).",
    )
}

/// L'adresse connue ne marche plus, mais un autre site est peut-être celui du commerce : rien à lui reprocher.
pub(crate) fn vers_un_autre_site(r: &Resultat, autre: &str) -> Resultat {
    let phrase = format!(
        "L'adresse indiquée ne marche plus, mais ce site est peut-être le sien : {autre}. À vérifier avant d'appeler."
    );
    mettre_en_doute(r, probleme("autre_site", "autre site possible", phrase))
}

/// L'adresse connue ne marche plus, et une autre adresse à ce nom n'a pas permis de conclure.
pub(crate) fn autre_site_illisible(r: &Resultat) -> Resultat {
    let phrase = "L'adresse indiquée ne marche plus, mais une autre adresse à ce nom n'a pas pu être vérifiée : à regarder \
                  avant d'appeler.";
    mettre_en_doute(r, probleme("autre_site_illisible", "à relancer", phrase))
}

/// La panne constatée passe dans les informations : elle n'est plus un reproche.
fn mettre_en_doute(r: &Resultat, doute: Probleme) -> Resultat {
    let mut infos = r.infos.clone();
    infos.extend(r.problems.iter().map(|p| p.phrase.clone()));
    Resultat { etat: EtatSite::NonVerifiable, score: None, problems: vec![doute], infos, ..r.clone() }
}

/// Vrai si le jugement serait « Cassé », ou si la connexion du poste est en cause : un second essai est nécessaire.
pub(crate) fn est_a_confirmer(recu: &Telechargement) -> bool {
    match recu {
        Telechargement::Echec(_) | Telechargement::Poste { .. } => true,
        Telechargement::Page(page) => {
            est_un_delai(page.statut) || verdict_direct(page).is_some_and(|(etat, _)| etat == EtatSite::Casse)
        }
        _ => false,
    }
}

/// Juge ce qui a été téléchargé. Ne lit ni le réseau ni l'horloge.
pub fn juger(adresse: &str, recu: &Telechargement, categorie: &str, aujourdhui: NaiveDate) -> Resultat {
    let sans_page = |etat, p: Probleme| Resultat {
        adresse: adresse.into(),
        etat,
        score: (etat == EtatSite::Casse).then_some(0),
        problems: vec![p],
        url_finale: if etat == EtatSite::NonTrouve { String::new() } else { adresse.into() },
        ..Resultat::default()
    };
    match recu {
        Telechargement::SansAdresse => sans_page(EtatSite::NonTrouve, aucun_site()),
        Telechargement::Invalide => sans_page(
            EtatSite::Casse,
            probleme("adresse_invalide", "adresse invalide", "L'adresse du site indiquée est invalide."),
        ),
        Telechargement::Social => sans_page(EtatSite::NonTrouve, reseau_social(adresse)),
        Telechargement::VersSocial(url) => Resultat {
            url_finale: url.to_string(),
            ..sans_page(
                EtatSite::NonTrouve,
                probleme(
                    "vers_reseau_social",
                    "réseau social au lieu d'un site",
                    "L'adresse indiquée renvoie vers un réseau social : nous n'avons pas trouvé de vrai site à son nom.",
                ),
            )
        },
        // Un serveur lent n'est pas un site cassé : le résultat est incomplet, il sera refait (P4).
        Telechargement::Echec(Echec::Delai) => sans_page(EtatSite::NonVerifiable, trop_lent()),
        Telechargement::Echec(echec) => sans_page(EtatSite::Casse, injoignable(*echec)),
        Telechargement::Poste { hors_ligne } => Resultat {
            du_poste: true,
            hors_ligne: *hors_ligne,
            ..sans_page(
                EtatSite::NonVerifiable,
                probleme(
                    "connexion_du_poste",
                    "à relancer",
                    "Le site n'a pas pu être vérifié : la connexion internet ou le DNS de ce poste n'a pas répondu. \
                     À relancer.",
                ),
            )
        },
        Telechargement::Illisible => sans_page(
            EtatSite::NonVerifiable,
            probleme(
                "illisible",
                "à regarder",
                "L'app n'a pas su lire ce site : à regarder à la main avant d'appeler.",
            ),
        ),
        Telechargement::Page(page) => juger_page(adresse, page, categorie, aujourdhui),
    }
}

fn trop_lent() -> Probleme {
    let phrase = "Le site n'a pas répondu à temps : à vérifier à nouveau avant d'appeler.";
    probleme("delai_depasse", "à relancer", phrase)
}

/// Délai dépassé derrière un relais : la panne est peut-être passagère.
fn est_un_delai(statut: u16) -> bool {
    matches!(statut, 408 | 504 | 522 | 524)
}

fn injoignable(echec: Echec) -> Probleme {
    match echec {
        Echec::Delai => trop_lent(),
        Echec::Introuvable => probleme(
            "domaine_introuvable",
            "domaine introuvable",
            // Le domaine n'a pas forcément expiré : il existe parfois encore, sans site ou à une adresse voisine.
            "L'adresse du site n'existe plus (nom de domaine introuvable).",
        ),
        Echec::Tls | Echec::Certificat => probleme(
            "tls",
            "certificat invalide",
            "Le site a un problème de sécurité (certificat) qui empêche de l'ouvrir.",
        ),
        Echec::Boucle => probleme(
            "boucle",
            "redirections infinies",
            "Le site tourne en boucle (redirections infinies) et ne s'affiche jamais.",
        ),
        Echec::Connexion | Echec::DnsPassager | Echec::Local => {
            probleme("injoignable", "injoignable", "Le site est injoignable : impossible de s'y connecter.")
        }
    }
}

fn erreur_http(statut: u16) -> Probleme {
    let libelle = match statut {
        404 => "page introuvable",
        410 => "page supprimée",
        500 => "erreur du serveur",
        502 => "serveur en panne",
        503 => "site indisponible",
        _ => "erreur",
    };
    probleme(
        "erreur_http",
        &format!("erreur {statut}"),
        format!("Le site affiche une erreur ({statut}, {libelle}) : les clients tombent sur une page cassée."),
    )
}

fn juger_page(adresse: &str, page: &Page, categorie: &str, aujourdhui: NaiveDate) -> Resultat {
    let mut resultat = Resultat {
        adresse: adresse.into(),
        url_finale: page.url.to_string(),
        duree_s: Some(page.duree.as_secs_f64()),
        infos: infos(adresse, page),
        ..Resultat::default()
    };
    if let Some((etat, constat)) = verdict_direct(page) {
        resultat.etat = etat;
        resultat.score = (etat == EtatSite::Casse).then_some(0);
        resultat.problems = vec![constat];
        return resultat;
    }
    let vide = Faits::default();
    let f = page.faits.as_ref().unwrap_or(&vide);
    resultat.contacts = contacts::trouver(f);
    resultat.infos.extend(resultat.contacts.en_phrases());
    let mut constats = bareme(page, f, categorie, aujourdhui);
    // À égalité de points, l'ordre des règles est gardé.
    constats.sort_by_key(|(points, _)| -points);
    let score = (100 - constats.iter().map(|(points, _)| points).sum::<i64>()).max(0);
    resultat.score = Some(score);
    resultat.etat = if score >= 70 { EtatSite::Correct } else { EtatSite::Faible };
    resultat.problems = constats.into_iter().map(|(_, p)| p).collect();
    resultat
}

/// Cas où une seule phrase suffit : la page ne se note pas.
fn verdict_direct(page: &Page) -> Option<(EtatSite, Probleme)> {
    use EtatSite::{Casse, NonVerifiable};
    let bloque = |precision: &str| {
        let phrase = format!(
            "Le site existe mais bloque les visites automatiques ({precision}protection anti-robots) : à regarder à \
             la main avant d'appeler."
        );
        Some((NonVerifiable, probleme("anti_robot", "à regarder", phrase)))
    };
    if est_un_blocage(page.statut, &page.serveur) {
        return bloque(&format!("code {}, ", page.statut));
    }
    if page.faits.as_ref().is_some_and(est_anti_robot) {
        return bloque("");
    }
    if (page.statut < 400 || page.statut == 503) && page.faits.as_ref().is_some_and(|f| annonce(f, &MAINTENANCE)) {
        let phrase = "Le site est en maintenance : à regarder à nouveau avant d'appeler.";
        return Some((NonVerifiable, probleme("maintenance", "en maintenance", phrase)));
    }
    if (page.statut < 400 || page.statut == 503) && page.faits.as_ref().is_some_and(|f| annonce(f, &PAUSE)) {
        let phrase = "Le site annonce qu'il est en pause : à regarder à nouveau avant d'appeler.";
        return Some((NonVerifiable, probleme("maintenance", "en pause", phrase)));
    }
    if est_un_delai(page.statut) {
        return Some((NonVerifiable, trop_lent()));
    }
    if page.statut >= 400 {
        return Some((Casse, erreur_http(page.statut)));
    }
    let Some(f) = &page.faits else {
        let genre = page.type_contenu.as_deref().unwrap_or_default().split(';').next().unwrap_or_default().trim();
        let phrase = format!("L'adresse ne mène pas à une page web (contenu de type {genre}).");
        return Some((Casse, probleme("pas_une_page", "pas une page web", phrase)));
    };
    if n_affiche_plus_de_site(f) {
        return Some((Casse, probleme("plus_de_site", "plus de site", "L'adresse n'affiche plus de site.")));
    }
    if f.est_blanche() {
        return Some((Casse, probleme("page_blanche", "page blanche", "L'adresse affiche une page blanche.")));
    }
    if f.est_javascript() && f.longueur_hors_titre < 100 {
        let phrase = "Le site se construit dans le navigateur et l'app ne peut pas le lire : à regarder à la main \
                      avant d'appeler.";
        return Some((NonVerifiable, probleme("javascript", "à regarder", phrase)));
    }
    None
}

/// `6,4` ou `6`.
fn decimale(valeur: f64) -> String {
    format!("{valeur:.1}").trim_end_matches(".0").replace('.', ",")
}

fn bareme(page: &Page, f: &Faits, categorie: &str, aujourdhui: NaiveDate) -> Vec<Constat> {
    let mut constats: Vec<Constat> = Vec::new();
    let mut si = |vrai: bool, points: i64, code: &str, court: &str, phrase: &str| {
        if vrai {
            constats.push((points, probleme(code, court, phrase)));
        }
    };
    let hote_final = page.url.host_str().unwrap_or_default();
    // Ce que l'app n'a pas reçu peut quand même exister sur le site (B46, P3).
    let ailleurs = f.cadres || (f.page_incluse && f.longueur() < 250);
    let contenu_visible = !ailleurs && !f.est_javascript();
    // Une page coupée n'a pas de bas de page : ne rien dire de ce qui y manque.
    let page_entiere = contenu_visible && !page.coupee;

    si(
        page.lien_mort,
        5,
        "lien_mort",
        "lien périmé dans OSM",
        "Le lien du site indiqué dans les annuaires (OpenStreetMap) mène à une page qui n'existe plus.",
    );
    let en_http = page.url.scheme() != "https";
    si(
        en_http && !page.https_possible,
        20,
        "https",
        "pas de HTTPS",
        "Le site n'est pas sécurisé (pas de HTTPS) : Chrome affiche « Non sécurisé » à côté de l'adresse.",
    );
    si(
        en_http && page.https_possible,
        10,
        "https_sans_redirection",
        "HTTPS non utilisé",
        "Le site a une version sécurisée, mais n'y envoie pas ses visiteurs.",
    );
    si(
        page.certificat_refuse,
        15,
        "certificat",
        "certificat invalide",
        "Le certificat de sécurité du site est invalide ou expiré : les navigateurs affichent un avertissement.",
    );
    let mobile = f.viewport.as_deref().is_some_and(|v| {
        let v = v.replace(' ', "");
        v.contains("device-width") || v.contains("initial-scale=1")
    });
    si(
        !mobile,
        20,
        "mobile",
        "pas adapté au mobile",
        "Le site n'est pas adapté aux téléphones : il s'affiche en tout petit sur mobile, alors que la majorité des \
         clients cherchent sur leur téléphone.",
    );
    if let Some(annee) = annee_du_copyright(&f.texte, aujourdhui.year()).filter(|_| contenu_visible) {
        // L'âge se compte à la date d'il y a trois mois : rien ne change au 1er janvier (D12).
        let age = (aujourdhui - Months::new(3)).year() - annee;
        si(
            age >= 2,
            if age >= 3 { 15 } else { 5 },
            "copyright",
            &format!("copyright de {annee}"),
            &format!("Le bas de page affiche encore « © {annee} »."),
        );
    }
    si(
        f.flash,
        15,
        "flash",
        "utilise Flash",
        "Le site utilise Flash, une technologie qui ne fonctionne plus dans aucun navigateur depuis 2021.",
    );
    si(
        f.cadres && !f.flash,
        15,
        "cadres",
        "technique obsolète",
        "Le site est construit avec des « cadres » (technique des années 2000), mal lus par Google et les téléphones.",
    );
    if let Some(version) = jquery_1(f) {
        si(
            true,
            5,
            "jquery",
            "technique ancienne",
            &format!(
                "Le site utilise des briques techniques très anciennes (jQuery {version}), signe qu'il n'a pas été \
                 modernisé."
            ),
        );
    }
    if let Some(marque) = hebergeur_gratuit(hote_final) {
        si(
            true,
            15,
            "adresse_gratuite",
            "adresse gratuite",
            &format!(
                "Le site est sur une adresse gratuite {marque} ({hote_final}) au lieu d'un nom de domaine à son nom : \
                 moins professionnel et moins bien référencé."
            ),
        );
    }
    let tres_lent = page.duree > TRES_LENT;
    si(
        page.duree > LENT && page.mesuree_deux_fois,
        if tres_lent { 15 } else { 10 },
        if tres_lent { "tres_lent" } else { "lent" },
        if tres_lent { "très lent" } else { "lent" },
        &format!("La page d'accueil a mis {} s à répondre.", decimale(page.duree.as_secs_f64())),
    );
    si(
        contenu_visible && f.longueur() < 250,
        10,
        "peu_de_texte",
        "presque vide",
        "La page d'accueil ne contient presque pas de texte : rien pour convaincre le client ni pour être trouvé sur \
         Google.",
    );
    const TITRES_VIDES: [&str; 9] =
        ["", "accueil", "home", "untitled", "sans titre", "index", "page d'accueil", "bienvenue", "welcome"];
    let titre = f.titre.as_deref().unwrap_or_default().trim().to_lowercase();
    si(
        TITRES_VIDES.contains(&titre.as_str()),
        5,
        "titre",
        "pas de titre",
        "La page n'a pas de titre clair : dans Google, le résultat n'indique pas le nom ni l'activité du commerce.",
    );
    let description = f.description.as_deref().unwrap_or_default().chars().count();
    si(
        description == 0,
        5,
        "description",
        "pas de description",
        "Pas de description pour Google : le texte affiché sous le lien dans les résultats est choisi au hasard.",
    );
    si(
        (1..30).contains(&description),
        5,
        "description_courte",
        "description très courte",
        "La description affichée dans Google est très courte.",
    );
    let liens = f.liens_en_texte();
    si(
        page_entiere && !f.liens.iter().any(|l| l.href.to_lowercase().starts_with("tel:")),
        5,
        "telephone",
        "pas de tél. cliquable",
        "Pas de numéro de téléphone cliquable : sur mobile, le client ne peut pas appeler d'un simple toucher.",
    );
    static MENTIONS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(mentions?|informations?|notices?)[\s_-]*l[ée]gales?|legal|cgv|conditions g[ée]n[ée]rales|impressum",
        )
        .expect("motif")
    });
    si(
        page_entiere && !MENTIONS.is_match(&liens) && !MENTIONS.is_match(&f.texte_min),
        10,
        "mentions",
        "pas de mentions légales",
        "Aucun lien vers les mentions légales : elles sont obligatoires en France pour tout site professionnel.",
    );
    static CONTACT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"contact|nous [ée]crire|devis|rendez-vous|mailto:").expect("motif"));
    si(
        page_entiere && !f.formulaire && !CONTACT.is_match(&liens),
        5,
        "contact",
        "pas de contact",
        "Pas de page ni de formulaire de contact : le client ne peut pas écrire facilement.",
    );
    si(
        page_entiere && categorie == "restaurants" && !carte_ou_reservation(f, &liens),
        10,
        "restaurant",
        "ni carte ni réservation",
        "Sur la page d'accueil, ni carte ni réservation en ligne : c'est ce que les clients cherchent en premier pour \
         un restaurant.",
    );
    let taille = if page.octets >= LECTURE_MAX && page.coupee {
        "plus de 3 Mo".to_string()
    } else {
        format!("{} Mo", format!("{:.1}", page.octets as f64 / 1e6).replace('.', ","))
    };
    si(
        page.octets > PAGE_LOURDE,
        5,
        "poids",
        "page très lourde",
        &format!("La page d'accueil est très lourde ({taille} de code) : lente à charger sur mobile."),
    );
    constats
}

fn hebergeur_gratuit(hote: &str) -> Option<&'static str> {
    let correspond = |d: &str| hote == d || hote.strip_suffix(d).is_some_and(|debut| debut.ends_with('.'));
    HEBERGEURS_GRATUITS.iter().find(|(d, _)| correspond(d)).map(|(_, marque)| *marque)
}

/// Version de jQuery 1.x chargée par la page (B124).
fn jquery_1(f: &Faits) -> Option<String> {
    static VERSION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)jquery[.-]?(1\.\d+(?:\.\d+)?)(?:\.min|\.slim)*\.js|jquery/(1\.\d+(?:\.\d+)?)/|jquery(?:\.min)?\.js\?(?:.*&)?ver=(1\.\d+(?:\.\d+)?)",
        )
        .expect("motif")
    });
    f.scripts.iter().find_map(|src| {
        let m = VERSION.captures(src)?;
        (1..=3).find_map(|i| m.get(i)).map(|v| v.as_str().to_string())
    })
}

/// Carte ou réservation visible depuis l'accueil (B47, P3).
fn carte_ou_reservation(f: &Faits, liens: &str) -> bool {
    static PARTOUT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"\bla carte\b|\bnotre carte\b|\bnos cartes\b|nos plats|r[ée]serv(?:er|ez|ation)|booking|thefork|lafourchette|zenchef|commander|click|\bmenus? (?:du|de|à|midi|enfants?|dégustation)|\d ?€",
        )
        .expect("motif")
    });
    static RUBRIQUES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"\b(?:cartes?|menus?|pizzas?|burgers?|formules?|tarifs?|prix|plats?|entrées|desserts?|boissons|vins|cocktails?|bières|tapas|sushis?|makis?|tacos|kebabs?|paninis?|sandwich(?:s|es)?|salades?|crêpes?|crepes?|galettes?|grillades?|spécialités|specialites|suggestions|ardoise|brunch)\b",
        )
        .expect("motif")
    });
    // Un lien qui ne fait qu'ouvrir la navigation (`#`) ne compte pas.
    let rubrique = |l: &crate::analyse::page::Lien| {
        let adresse = l.href.to_lowercase();
        !adresse.is_empty()
            && !adresse.starts_with('#')
            && !adresse.starts_with("javascript:")
            && (RUBRIQUES.is_match(&l.texte) || RUBRIQUES.is_match(&adresse.replace(['_', '-', '/', '.'], " ")))
    };
    let distinctes: std::collections::HashSet<&str> =
        RUBRIQUES.find_iter(&f.texte_min).map(|m| m.as_str()).filter(|m| !m.starts_with("menu")).collect();
    PARTOUT.is_match(liens) || PARTOUT.is_match(&f.texte_min) || f.liens.iter().any(rubrique) || distinctes.len() >= 3
}

/// Année la plus récente affichée à côté d'un ©, ou rien (B49).
fn annee_du_copyright(texte: &str, courante: i32) -> Option<i32> {
    static MARQUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)©|&copy;|\(c\)|copyright").expect("motif"));
    static APRES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^([^0-9]{0,30}?)((?:19|20)\d{2})(\d?)(?:\s*(?:[-–—/à]|au\b)\s*((?:19|20)\d{2})(\d?))?")
            .expect("motif")
    });
    static AVANT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:^|\D)((?:19|20)\d{2})\s*[-–—]?\s*$").expect("motif"));
    static CREATION: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)(?:depuis|fondée? en|créée? en|since|n[ée]e? en)\s*$").expect("motif"));
    let mut annees: Vec<i32> = Vec::new();
    for marque in MARQUE.find_iter(texte) {
        if let Some(m) = APRES.captures(&texte[marque.end()..])
            && !CREATION.is_match(&m[1])
        {
            // Un cinquième chiffre : c'est un code postal ou un numéro.
            if m[3].is_empty() {
                annees.extend(m[2].parse::<i32>());
            }
            if let Some(fin) = m.get(4).filter(|_| m.get(5).is_some_and(|c| c.as_str().is_empty())) {
                annees.extend(fin.as_str().parse::<i32>());
            }
        }
        if let Some(m) = AVANT.captures(&texte[..marque.start()]) {
            annees.extend(m[1].parse::<i32>());
        }
    }
    annees.into_iter().filter(|a| (1995..=courante).contains(a)).max()
}

/// Informations sans jugement, pour la fiche.
fn infos(adresse: &str, page: &Page) -> Vec<String> {
    let mut infos = Vec::new();
    let depart = lire_adresse(adresse).and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    let arrivee = page.url.host_str().unwrap_or_default();
    if !meme_site(&depart, arrivee) {
        infos.push(format!("L'adresse indiquée mène à {arrivee}."));
    }
    infos
}

/// Deux hôtes d'un même site. Deux pages d'un hébergeur gratuit sont deux sites (B133).
pub(crate) fn meme_site(a: &str, b: &str) -> bool {
    let nu = |h: &str| h.strip_prefix("www.").unwrap_or(h).to_lowercase();
    let (a, b) = (nu(a), nu(b));
    a == b || (hebergeur_gratuit(&a).is_none() && domaine_enregistrable(&a) == domaine_enregistrable(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::priorite::libelle_court;

    const PAGE: &str = include_str!("../../../../tests/fixtures/analyseur/pages/reference.html");

    fn date() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 7, 1).unwrap()
    }

    fn page(html: &str) -> Page {
        Page {
            url: "https://a.test/".parse().unwrap(),
            statut: 200,
            serveur: String::new(),
            type_contenu: Some("text/html".into()),
            faits: Some(Faits::lire(html)),
            octets: html.len(),
            coupee: false,
            duree: Duration::from_millis(200),
            mesuree_deux_fois: false,
            certificat_refuse: false,
            lien_mort: false,
            https_possible: false,
        }
    }

    fn codes(html: &str, categorie: &str) -> Vec<String> {
        juger_page("https://a.test/", &page(html), categorie, date()).problems.into_iter().map(|p| p.code).collect()
    }

    /// La page de référence, avec un ajout dans l'en-tête ou dans le corps.
    fn avec(ajout: &str) -> String {
        PAGE.replace("<footer>", &format!("{ajout}<footer>"))
    }

    fn sans(motif: &str) -> String {
        assert!(PAGE.contains(motif));
        PAGE.replace(motif, "")
    }

    #[test]
    fn la_page_de_reference_est_parfaite() {
        assert!(codes(PAGE, "").is_empty());
    }

    #[test]
    fn b45_b139_page_d_attente_lue_dans_le_texte_visible() {
        for f in ["Coming soon", "Domaine réservé", "sedoparking"] {
            let cache = avec(&format!("<script>var t = '{f}';</script><!-- {f} -->"));
            assert_eq!(codes(&cache, "").len(), usize::from(f == "sedoparking"), "{f}");
        }
        assert_eq!(codes("<title>a.test</title><h1>Ce nom de domaine est &agrave; vendre</h1>", ""), ["plus_de_site"]);
        assert_eq!(codes("<p>Il n'existe aucun site avec ce nom</p>", ""), ["plus_de_site"]);
    }

    #[test]
    fn d06_en_construction_dans_un_titre_ou_une_page_tres_courte() {
        let long = "Notre atelier de menuiserie travaille le bois. ".repeat(12);
        assert_eq!(codes("<p>Notre site est en cours de construction, revenez vite.</p>", ""), ["plus_de_site"]);
        assert_eq!(codes(&format!("<h1>Site en construction</h1><p>{long}</p>"), ""), ["plus_de_site"]);
        let phrase = format!("<p>{long} Une maison en cours de construction.</p>");
        assert!(!codes(&phrase, "").contains(&"plus_de_site".to_string()));
        assert_eq!(codes("<h1>Site en maintenance</h1>", ""), ["maintenance"]);
    }

    #[test]
    fn b46_rien_n_est_dit_de_ce_que_l_app_ne_voit_pas() {
        let entete = "<title>Le Bistrot</title><meta name=viewport content='width=device-width'>";
        let texte = "Bienvenue au Bistrot de Testville, cuisine de saison. ".repeat(3);
        for conteneur in ["<div id=root>", "<div id='__nuxt'>", "<div id=___gatsby>", "<div id=__next>", "<app-root>"] {
            let html = format!("{entete}{conteneur}{texte}</div><script src=a.js></script>");
            assert_eq!(codes(&html, "restaurants"), ["description"], "{conteneur}");
            let vide = format!("{entete}{conteneur}</div><script src=a.js></script>");
            assert_eq!(codes(&vide, "restaurants"), ["javascript"], "{conteneur}");
        }
        // Trouvé sur de vrais sites : tout le contenu est dans une page incluse, ou écrit par un seul script.
        let incluse = format!("{entete}<iframe src=accueil.html></iframe>");
        assert_eq!(codes(&incluse, "restaurants"), ["description"]);
        let module = format!("{entete}<script type=\"module\" src=a.js></script><h1>Redirection en cours…</h1>");
        assert_eq!(codes(&module, "restaurants"), ["javascript"]);
        let cadres = "<title>Garage Dupont</title><frameset><frame src=a.html></frameset>";
        assert_eq!(codes(cadres, "restaurants"), ["mobile", "cadres", "description"]);
    }

    #[test]
    fn b47_restaurant_sans_carte() {
        let restaurant = |html: &str| codes(html, "restaurants").contains(&"restaurant".to_string());
        for rien in ["<p>Tous droits réservés</p>", "<a href='#'>Menu</a>", "<button>Menu</button>"] {
            assert!(restaurant(&avec(rien)), "{rien}");
        }
        for present in [
            "<a href=/menu>Menu</a>",
            "<p>Menu du jour</p>",
            "<p>Menu à 15 €</p>",
            "<a href=/r>Réservez</a>",
            "<a href=/p/nos-pizzas.html>Voir</a>",
            "<a href=/x>Burgers</a>",
            "<p>Pizzas, salades et desserts</p>",
        ] {
            assert!(!restaurant(&avec(present)), "{present}");
        }
    }

    #[test]
    fn b49_annee_du_copyright() {
        for (texte, attendue) in [
            ("© 2015 — 2026 Martin", Some(2026)),
            ("© 2015 au 2024", Some(2024)),
            ("2026 © Martin, fondée en 1998", Some(2026)),
            ("© Martin, fondée en 1998", None),
            ("© depuis 1998", None),
            ("© Martin, 20200 Bastia", None),
            ("Copyright (c) 2012 Martin", Some(2012)),
            ("© 2015-2019", Some(2019)),
            ("© 1990", None),
            ("© 2031", None),
            ("Garage 2010", None),
        ] {
            assert_eq!(annee_du_copyright(texte, 2026), attendue, "{texte}");
        }
    }

    #[test]
    fn d12_rien_ne_change_au_premier_janvier() {
        let html = PAGE.replace("© 2026", "© 2024");
        let nombre = |a, m| {
            let le = NaiveDate::from_ymd_opt(a, m, 1).unwrap();
            juger_page("https://a.test/", &page(&html), "", le).score
        };
        assert_eq!((nombre(2026, 1), nombre(2026, 12)), (Some(100), Some(95)));
        assert_eq!((nombre(2027, 1), nombre(2027, 5)), (Some(95), Some(85)));
    }

    #[test]
    fn b124_jquery_1_dans_ses_formes_courantes() {
        for (src, vu) in [
            ("jquery-1.4.2.min.js", true),
            ("/ajax/libs/jquery/1.12.4/jquery.min.js", true),
            ("/wp-includes/js/jquery/jquery.js?ver=1.12.4", true),
            ("/js/jquery.min.js?a=b&ver=1.12.4", true),
            ("jquery-3.7.1.min.js", false),
            ("/jquery/jquery.min.js?ver=3.7.1", false),
            ("jquery-ui-1.12.1.min.js", false),
        ] {
            assert_eq!(codes(&avec(&format!("<script src='{src}'></script>")), "") == ["jquery"], vu, "{src}");
        }
        let vieux_ie = "<!--[if lt IE 9]><script src='jquery-1.12.4.min.js'></script><![endif]-->";
        assert!(codes(&avec(vieux_ie), "").is_empty());
    }

    #[test]
    fn b126_initial_scale_suffit() {
        let v = |contenu: &str| codes(&PAGE.replace("width=device-width, initial-scale=1", contenu), "").is_empty();
        assert!(v("initial-scale=1") && v("initial-scale = 1.0") && v("WIDTH=Device-Width"));
        assert!(!v("width=1024"));
    }

    #[test]
    fn b127_flash_seulement_dans_une_balise_flash() {
        assert!(codes(&avec("<!-- a.swf --><script>var s='lecteur.swf';</script><p>a.swf</p>"), "").is_empty());
        assert_eq!(codes(&avec("<object><param name=movie value=intro.swf></object>"), ""), ["flash"]);
        assert_eq!(codes(&avec("<embed src='a.SWF'>"), ""), ["flash"]);
    }

    #[test]
    fn b128_un_numero_en_texte_n_est_pas_cliquable() {
        let base = sans("<a href=\"tel:+33400000000\">Appeler la boutique</a>");
        assert_eq!(codes(&base.replace("<footer>", "<p>Hôtel: 04 77</p><footer>"), ""), ["telephone"]);
        assert!(codes(&base.replace("<footer>", "<a href='TEL:0477'>04 77</a><footer>"), "").is_empty());
    }

    #[test]
    fn b129_autres_noms_des_mentions_legales() {
        let base = sans("<a href=\"/mentions-legales\">Mentions légales</a>");
        assert_eq!(codes(&base, ""), ["mentions"]);
        for nom in ["Informations légales", "Mention légale", "Notice légale", "CGV"] {
            assert!(codes(&base.replace("<footer>", &format!("<a href=/i>{nom}</a><footer>")), "").is_empty(), "{nom}");
        }
    }

    #[test]
    fn b130_seul_un_formulaire_de_message_compte() {
        let base = sans("<a href=\"/contact\">Contact</a>");
        let form = |f: &str| codes(&base.replace("<footer>", &format!("{f}<footer>")), "");
        assert_eq!(form("<form><input type=search></form>"), ["contact"]);
        assert_eq!(form("<form><input type=email></form><textarea></textarea>"), ["contact"]);
        assert!(form("<form><div><textarea></textarea></div></form>").is_empty());
    }

    #[test]
    fn b125_b133_domaines() {
        assert_eq!(hebergeur_gratuit("martin.wixsite.com"), Some("Wix"));
        assert_eq!(hebergeur_gratuit("monwixsite.com"), None);
        for (a, b, meme) in [
            ("www.a.fr", "a.fr", true),
            ("boutique.a.fr", "a.fr", true),
            ("boulangerie.asso.fr", "garage.asso.fr", false),
            ("martin.free.fr", "dupont.free.fr", false),
            ("a.fr", "a.com", false),
        ] {
            assert_eq!(meme_site(a, b), meme, "{a} {b}");
        }
    }

    #[test]
    fn b135_taille_annoncee() {
        let phrase = |octets, coupee| {
            let p = Page { octets, coupee, ..page(PAGE) };
            juger_page("https://a.test/", &p, "", date()).problems.pop().unwrap().phrase
        };
        assert!(phrase(1_900_000, false).contains("(1,9 Mo de code)"));
        assert!(phrase(LECTURE_MAX, true).contains("(plus de 3 Mo de code)"));
    }

    #[test]
    fn une_page_coupee_ne_dit_rien_de_son_bas_de_page() {
        let html = format!("<title>Garage Dupont</title><p>{}</p>", "mécanique ".repeat(60));
        let entiere = codes(&html, "restaurants");
        let coupee = juger_page("https://a.test/", &Page { coupee: true, ..page(&html) }, "restaurants", date());
        let coupee: Vec<_> = coupee.problems.into_iter().map(|p| p.code).collect();
        assert_eq!(entiere, ["mobile", "mentions", "restaurant", "description", "telephone", "contact"]);
        assert_eq!(coupee, ["mobile", "description"]);
    }

    #[test]
    fn p4_anti_robot_et_page_blanche() {
        let robot = "<title>Just a moment...</title><script>window._cf_chl_opt={}</script>";
        assert_eq!(codes(robot, ""), ["anti_robot"]);
        assert_eq!(codes("<title>Martin</title>", ""), ["page_blanche"]);
        assert!(!codes("<title>Martin</title><img src=a.jpg>", "").contains(&"page_blanche".to_string()));
        for statut in [401, 403, 405, 406, 409, 418, 429, 451, 999] {
            let r = juger_page("", &Page { statut, ..page("") }, "", date());
            assert_eq!((r.etat, r.score), (EtatSite::NonVerifiable, None), "{statut}");
        }
    }

    #[test]
    fn p3_autre_domaine_sans_reproche() {
        let r = juger_page("https://ancien.test/", &page(PAGE), "", date());
        assert_eq!((r.score, r.problems.len()), (Some(100), 0));
        assert_eq!(r.infos[0], "L'adresse indiquée mène à a.test.");
    }

    /// Les phrases gardées ont le même libellé court que dans l'ancienne app.
    #[test]
    fn les_libelles_courts_sont_ceux_d_avant() {
        let html = "<frameset><frame src=a.html></frameset>";
        let p = Page { url: "http://a.free.fr/".parse().unwrap(), lien_mort: true, ..page(html) };
        let mut vus = juger_page("http://a.free.fr/", &p, "", date()).problems;
        vus.extend(juger_page("https://a.test/", &page("<img src=a>"), "", date()).problems);
        vus.extend([404, 500].map(erreur_http));
        vus.extend([Echec::Tls, Echec::Boucle, Echec::Connexion].map(injoignable));
        vus.extend([aucun_site(), reseau_social("https://facebook.com/a"), reseau_social("https://instagram.com/a")]);
        assert!(vus.len() > 15);
        for p in vus {
            assert_eq!(p.court, libelle_court(&p.phrase), "{}", p.code);
        }
    }

    #[test]
    fn p3_un_domaine_introuvable_n_a_pas_forcement_expire() {
        // `lyon8.sushihand.fr` n'existe plus, mais `sushihand.fr` marche ; `gfi.world` existe encore, sans site.
        let r = juger("https://lyon8.a.test", &Telechargement::Echec(Echec::Introuvable), "", date());
        assert_eq!((r.etat, r.problems[0].court.as_str()), (EtatSite::Casse, "domaine introuvable"));
        assert!(!r.problems[0].phrase.contains("expiré"));
    }

    #[test]
    fn p4_un_site_en_pause_n_est_pas_casse() {
        // Relevé sur un vrai site, avec le code 503.
        let html = "<title>Sovalfi</title><h1>Sovalfi</h1><p>Le site est actuellement en pause.</p>";
        for statut in [200, 503] {
            let r = juger_page("", &Page { statut, ..page(html) }, "", date());
            assert_eq!((r.etat, r.problems[0].code.as_str()), (EtatSite::NonVerifiable, "maintenance"));
        }
        let panne = Page { statut: 503, ..page("<h1>503 Service Temporarily Unavailable</h1>") };
        assert_eq!(juger_page("", &panne, "", date()).etat, EtatSite::Casse);
        let longue = format!("<p>Le salon est temporairement fermé le lundi.</p><p>{}</p>", "mot ".repeat(200));
        assert_ne!(juger_page("", &page(&longue), "", date()).etat, EtatSite::NonVerifiable);
    }

    #[test]
    fn p4_un_serveur_trop_lent_est_a_revoir_et_non_casse() {
        let r = juger("https://a.test", &Telechargement::Echec(Echec::Delai), "", date());
        assert_eq!((r.etat, r.score, r.problems[0].code.as_str()), (EtatSite::NonVerifiable, None, "delai_depasse"));
        for statut in [408, 504, 522, 524] {
            let p = Page { statut, ..page("<h1>Gateway Timeout</h1>") };
            assert_eq!(juger_page("", &p, "", date()).etat, EtatSite::NonVerifiable);
            assert!(est_a_confirmer(&Telechargement::Page(Box::new(p))));
        }
    }

    #[test]
    fn p3_la_lenteur_demande_deux_mesures() {
        let lente = |mesuree_deux_fois| Page { duree: Duration::from_secs(7), mesuree_deux_fois, ..page(PAGE) };
        let codes = |p: &Page| juger_page("https://a.test/", p, "", date()).problems.len();
        assert_eq!((codes(&lente(false)), codes(&lente(true))), (0, 1));
    }
}
