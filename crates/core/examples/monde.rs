//! Un petit monde simulé pour lancer l'app complète sans internet : OpenStreetMap, sites des commerces, Notion,
//! Claude, PageSpeed, fond de carte et serveur d'envoi. Tout écoute sur `127.0.0.1`. Les commerces et les numéros
//! sont fictifs, et aucun email n'est transmis.
//!
//! Les adresses en `/essai/` servent au script qui pilote l'app : lire ce qui est arrivé, ou changer le monde.
//!
//! Écrit une ligne JSON avec les adresses à donner à l'app, puis attend la fin de l'entrée standard.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use prospection_core::essais::{Reponse, Requete, Serveur};
use prospection_core::notion::faux::{BASE, CLE, FauxNotion};
use prospection_core::osm::{essai_pbf, regions::essai};
use serde_json::{Value, json};

#[allow(dead_code)]
#[path = "../tests/emails/smtp.rs"]
mod smtp;

const REGION: [f64; 4] = [45.0, 46.5, 4.0, 5.5];
const CONTOUR: [f64; 4] = [45.755, 45.795, 4.805, 4.855];

const RUES: [&str; 6] = [
    "Rue des Tilleuls",
    "Place du Marché",
    "Rue de la Gare",
    "Avenue des Platanes",
    "Montée des Tisserands",
    "Rue du 8 Mai 1945",
];

/// Nom, étiquette, et genre de site : voir `page`.
const COMMERCES: [(&str, &str, &str); 48] = [
    ("Boulangerie Marchetti", "shop=bakery", "rien"),
    ("Le Comptoir des Halles", "amenity=restaurant", "vieux"),
    ("Pizzeria Fontana", "amenity=restaurant", "mort"),
    ("Salon Mèche Folle", "shop=hairdresser", "facebook"),
    ("Garage Delmas", "shop=car_repair", "vieux"),
    ("Fleurs de Saison", "shop=florist", "bon"),
    ("Café du Pont", "amenity=cafe", "rien"),
    ("Menuiserie Aubert", "craft=carpenter", "vendre"),
    ("Optique Lumière", "shop=optician", "bon"),
    ("Boucherie Granger", "shop=butcher", "mort"),
    ("Institut Azur", "shop=beauty", "facebook"),
    ("Chez Lucette", "amenity=restaurant", "devine"),
    ("Hôtel des Voyageurs", "tourism=hotel", "vieux"),
    ("Cordonnerie Pastel", "shop=shoes", "rien"),
    ("Brasserie Le Zinc", "amenity=bar", "refus"),
    ("Agence Horizon", "office=estate_agent", "bon"),
    ("Plomberie Roussel", "craft=plumber", "rien"),
    ("La Mie du Quartier", "shop=bakery", "vieux"),
    ("Tabac de la Gare", "shop=tobacco", "rien"),
    ("Électricité Morin", "craft=electrician", "mort"),
    ("Atelier Camille", "shop=clothes", "facebook"),
    ("Crêperie Ty Breizh", "amenity=restaurant", "vieux"),
    ("Pressing Net Plus", "shop=laundry", "rien"),
    ("Le Bistrot d'Anna", "amenity=restaurant", "possible"),
    ("Librairie Page Une", "shop=books", "bon"),
    ("Fromagerie Vidal", "shop=cheese", "rien"),
    ("Studio Pilates Nord", "leisure=fitness_centre", "vieux"),
    ("Sushi Kami", "amenity=restaurant", "vendre"),
    ("Coiffure Émilie", "shop=hairdresser", "rien"),
    ("Cave des Tisserands", "shop=wine", "mort"),
    ("Cycles Bonnard", "shop=bicycle", "vieux"),
    ("Bijouterie Perle", "shop=jewelry", "bon"),
    ("Le Four à Bois", "amenity=restaurant", "rien"),
    ("Tapisserie Leroux", "craft=upholsterer", "rien"),
    ("Pharmacie du Marché", "amenity=pharmacy", "bon"),
    ("Kebab Istanbul", "amenity=fast_food", "facebook"),
    ("Chocolaterie Noyer", "shop=chocolate", "vieux"),
    ("Peinture Girard", "craft=painter", "mort"),
    ("Barber Street", "shop=hairdresser", "facebook"),
    ("Traiteur Benali", "shop=deli", "rien"),
    ("Serrurerie Colin", "craft=locksmith", "refus"),
    ("Le Jardin de Mila", "shop=florist", "rien"),
    ("Photo Contraste", "craft=photographer", "vieux"),
    ("Auberge du Coteau", "amenity=restaurant", "mort"),
    ("Couture Inès", "craft=tailor", "rien"),
    ("Toilettage Médor", "shop=pet_grooming", "facebook"),
    ("Glacier Polaire", "amenity=ice_cream", "rien"),
    ("Imprimerie Dubreuil", "craft=printer", "vieux"),
];

/// Les sites que l'app doit deviner portent un nom en `.fr`, comme dans la vraie vie. Ils restent simulés.
fn domaine(nom: &str, genre: &str) -> String {
    let lettres = prospection_core::texte::plier(nom);
    let mots: Vec<&str> = lettres.split(|c: char| !c.is_ascii_alphanumeric()).filter(|m| !m.is_empty()).collect();
    let fin = if matches!(genre, "devine" | "possible") { "fr" } else { "test" };
    format!("{}.{fin}", mots.join("-"))
}

struct Fiche {
    nom: String,
    genre: String,
    telephone: String,
    adresse: String,
}

/// Réponse du site d'un commerce, selon son genre.
fn page(f: &Fiche) -> Reponse {
    let Fiche { nom, telephone, adresse, .. } = f;
    let tel = telephone.replace(' ', "");
    match f.genre.as_str() {
        "bon" | "devine" => Reponse::html(format!(
            "<!doctype html><html lang=fr><head><title>{nom}</title><meta name=viewport content='width=device-width, \
             initial-scale=1'><meta name=description content='{nom}, votre commerce de quartier.'></head><body>\
             <h1>{nom}</h1><p>Nous vous accueillons du mardi au samedi. Notre équipe prépare chaque commande sur place, \
             avec des fournisseurs de la région. Passez nous voir ou appelez pour réserver un créneau.</p>\
             <p>{adresse}</p><a href='tel:{tel}'>{telephone}</a><a href='/contact'>Contact</a>\
             <a href='/carte'>La carte</a><a href='/reserver'>Réserver</a><a href='/mentions'>Mentions légales</a>\
             </body></html>"
        )),
        "possible" => Reponse::html(format!(
            "<!doctype html><html lang=fr><head><title>{nom}, restaurant</title><meta name=viewport \
             content='width=device-width'></head><body><h1>{nom}</h1><p>Cuisine du marché à Lyon, midi et soir, dans une \
             petite salle de vingt couverts. La carte change toutes les deux semaines.</p></body></html>"
        )),
        "vieux" => Reponse::html(format!(
            "<html><head><title>{nom}</title></head><body bgcolor=white><table width=900><tr><td><font size=4>Bienvenue \
             chez {nom}</font><p>Nous sommes heureux de vous accueillir dans notre établissement depuis de nombreuses \
             années. Retrouvez ici nos horaires, notre adresse et toutes nos nouveautés.</p><p>Tél. {telephone}</p>\
             <p>Copyright 2014 {nom}</p></td></tr></table></body></html>"
        )),
        "vendre" => Reponse::html(
            "<html><head><title>Domaine à vendre</title></head><body><h1>Ce nom de domaine est à vendre</h1>\
             <p>Faites une offre pour acheter ce domaine.</p></body></html>",
        ),
        "refus" => Reponse::nouvelle(403, "Forbidden"),
        _ => Reponse::nouvelle(404, ""),
    }
    .apres(Duration::from_millis(120))
}

fn nominatim(r: &Requete) -> Reponse {
    let [sud, nord, ouest, est] = CONTOUR;
    let anneau = [[ouest, sud], [est, sud], [est, nord], [ouest, nord], [ouest, sud]];
    let lieu = |nom: &str, rang: u32| {
        json!({"osm_type": "relation", "osm_id": rang, "category": "boundary", "type": "administrative",
            "place_rank": rang, "display_name": nom, "lat": f64::midpoint(sud, nord), "lon": f64::midpoint(ouest, est),
            "geojson": {"type": "Polygon", "coordinates": [anneau]}})
    };
    let chemin = r.chemin.to_lowercase();
    if chemin.contains("nulle") {
        return Reponse::json(200, &json!([]));
    }
    if chemin.contains("saint") {
        return Reponse::json(
            200,
            &json!([lieu("Saint-Martin, Rhône, France", 16), lieu("Saint-Martin, Ain, France", 16)]),
        );
    }
    Reponse::json(200, &json!([lieu("La Colline, Lyon, France", 20)]))
}

fn claude(r: &Requete) -> Reponse {
    if r.chemin.starts_with("/anthropic/v1/models") {
        return Reponse::json(200, &json!({"id": "claude-haiku-5-5", "type": "model"}));
    }
    let email = json!({"objet": "Votre site, vu ce matin", "corps": "Bonjour,\n\nJ'ai regardé votre page ce matin. Elle \
        s'affiche mal sur un téléphone : il faut zoomer pour lire vos horaires.\n\nJe peux vous montrer une version \
        corrigée en dix minutes, chez vous ou au téléphone.\n\nBonne journée,"});
    Reponse::json(
        200,
        &json!({"stop_reason": "end_turn", "usage": {"input_tokens": 620, "output_tokens": 130},
            "content": [{"type": "text", "text": email.to_string()}]}),
    )
    .apres(Duration::from_millis(400))
}

/// Numéro, latitude, longitude, étiquettes.
type Noeud<T> = (i64, f64, f64, Vec<(T, T)>);

fn main() {
    let moteur = tokio::runtime::Runtime::new().expect("moteur");
    moteur.block_on(async {
        let mut fiches = Vec::new();
        let mut objets: Vec<Noeud<String>> = Vec::new();
        for (i, (nom, tag, genre)) in COMMERCES.iter().enumerate() {
            let (rue, numero) = (RUES[i % RUES.len()], 3 + (i * 7) % 60);
            // Numéros réservés par l'Arcep aux œuvres de fiction.
            let telephone = format!("04 65 71 {:02} {:02}", 10 + i, (i * 37) % 100);
            let (cle, valeur) = tag.split_once('=').expect("étiquette");
            let mut tags = vec![
                ("name", (*nom).to_string()),
                (cle, valeur.to_string()),
                ("addr:street", rue.to_string()),
                ("addr:housenumber", numero.to_string()),
                ("addr:postcode", "69004".to_string()),
                ("addr:city", "Lyon".to_string()),
                ("opening_hours", "Tu-Sa 09:00-19:00".to_string()),
            ];
            if i % 7 != 6 {
                tags.push(("phone", telephone.clone()));
            }
            let domaine = domaine(nom, genre);
            if i % 3 != 2 {
                tags.push(("email", format!("contact@{domaine}")));
            }
            match *genre {
                "rien" | "possible" | "devine" => {}
                "facebook" => tags.push(("contact:facebook", format!("https://www.facebook.com/{}", &domaine[..5]))),
                _ => tags.push(("website", format!("http://{domaine}"))),
            }
            let (lat, lon) = (45.760 + (i as f64 * 0.0137) % 0.031, 4.810 + (i as f64 * 0.0091) % 0.040);
            objets.push((i as i64 + 1, lat, lon, tags.into_iter().map(|(c, v)| (c.to_string(), v)).collect()));
            fiches.push((domaine, Fiche {
                nom: (*nom).into(),
                genre: (*genre).into(),
                telephone,
                adresse: format!("{numero} {rue}, 69004 Lyon"),
            }));
        }
        let noms: Vec<String> =
            fiches.iter().filter(|(_, f)| f.genre != "mort" && f.genre != "rien").map(|(d, _)| d.clone()).collect();
        let prets: Vec<Noeud<&str>> = objets
            .iter()
            .map(|(id, lat, lon, tags)| (*id, *lat, *lon, tags.iter().map(|(c, v)| (c.as_str(), v.as_str())).collect()))
            .collect();
        let vues: Vec<_> = prets.iter().map(|(id, lat, lon, tags)| (*id, *lat, *lon, tags.as_slice())).collect();
        let hier = chrono::Utc::now().timestamp() - 86_400;
        let fichier = essai_pbf::fichier(hier, &vues);
        let index = essai_pbf::index("rhone-alpes", "Rhône-Alpes", REGION);
        let tuile = include_bytes!("tuile.png").to_vec();

        let notion = Arc::new(FauxNotion::nouveau().await);
        let refuser = Arc::new(AtomicBool::new(false));
        let refus = refuser.clone();
        let courrier = smtp::Smtp::nouveau(smtp::Chiffrement::Starttls, move |_| {
            if refus.swap(false, Ordering::SeqCst) { smtp::Sort::RefuserAdresse(550) } else { smtp::Sort::Accepter }
        })
        .await;
        let racine: String = courrier.racine.iter().map(|o| format!("{o:02x}")).collect();
        let (adresse_smtp, base) = (courrier.adresse, notion.clone());
        let appels_claude = AtomicUsize::new(0);
        let serveur = Serveur::nouveau(move |r| {
            if let Some((_, fiche)) = fiches.iter().find(|(d, _)| r.hote() == d || r.hote() == format!("www.{d}")) {
                return page(fiche);
            }
            match r.chemin.as_str() {
                c if c.starts_with("/search") => nominatim(r),
                c if c.starts_with("/tuiles/") => Reponse::nouvelle(200, tuile.clone()).entete("Content-Type", "image/png"),
                c if c.starts_with("/anthropic/") => {
                    appels_claude.fetch_add(1, Ordering::SeqCst);
                    claude(r)
                }
                "/essai/claude" => Reponse::json(200, &json!(appels_claude.load(Ordering::SeqCst))),
                "/essai/emails" => {
                    let recus = courrier.recus();
                    let recus = recus.iter().map(|e| json!({"de": e.de, "a": e.a, "texte": e.texte}));
                    Reponse::json(200, &recus.collect())
                }
                // Le prochain email est refusé par le serveur d'envoi.
                "/essai/refuser" => {
                    refuser.store(true, Ordering::SeqCst);
                    Reponse::json(200, &Value::Null)
                }
                // Le corps nomme les colonnes qu'un associé a supprimées dans Notion.
                "/essai/notion/retirer" => {
                    let noms = r.json();
                    noms.as_array().into_iter().flatten().filter_map(Value::as_str).for_each(|n| base.retirer_colonne(n));
                    Reponse::json(200, &json!(base.colonnes()))
                }
                "/essai/notion/ecritures" => Reponse::json(200, &json!(base.ecritures())),
                c if c.starts_with("/pagespeed/") => Reponse::json(200, &vitesse()),
                "/status" => Reponse::nouvelle(200, "OK"),
                _ => essai::repondre(r, &index, &fichier),
            }
        })
        .await;
        let sortie = json!({"url": serveur.url(), "notion": notion.serveur.url(), "notion_base": BASE, "notion_cle": CLE,
            "smtp": format!("{}={adresse_smtp}={racine}", smtp::HOTE), "smtp_hote": smtp::HOTE,
            "smtp_mot_de_passe": smtp::MOT_DE_PASSE, "noms": noms.join(",") + ",127.0.0.1"});
        println!("{sortie}");
        // Le programme qui nous a lancés ferme notre entrée quand il a fini.
        let _ = tokio::task::spawn_blocking(|| std::io::stdin().lines().count()).await;
    });
}

fn vitesse() -> Value {
    json!({"lighthouseResult": {"categories": {"performance": {"score": 0.42}}, "audits": {
        "largest-contentful-paint": {"numericValue": 5200.0}, "total-byte-weight": {"numericValue": 3_400_000.0}}}})
}
