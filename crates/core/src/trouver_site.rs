//! Recherche du site d'un commerce (P1).
//!
//! L'app essaie quelques adresses et ne retient que celles dont la page prouve qu'il s'agit du bon commerce.
//! Une preuve sûre (téléphone, ou adresse complète) fait adopter le site. Une preuve probable (nom et ville) le
//! propose seulement : l'utilisateur répond.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use chrono::{TimeDelta, Utc};
use futures::StreamExt;
use rusqlite::{Connection, Transaction, params};
use serde::Serialize;
use tokio::sync::mpsc;
use url::Url;

use crate::analyse::telecharger::{Arrivee, Echec, Lecteur, LecteurWeb, lire_adresse, lire_faits, suivre};
use crate::analyse::{self, page::Faits, regles};
use crate::base::Base;
use crate::base::commerces::{self, Commerce, changer_site};
use crate::osm::{est_reseau_social, hote};
use crate::potentiel::{self, DUREE_VERIFICATION, SituationSite, situation};
use crate::reglages::Reglages;
use crate::reseau::{Reseau, domaine_enregistrable};
use crate::taches::Tache;
use crate::texte::{mots, plier, pluriel};
use crate::{Erreur, Res, temps};

const CANDIDATS_MAX: usize = 8;
/// En dessous, une page n'en dit pas assez pour reconnaître son propriétaire ou l'écarter.
const TROP_COURT: usize = 400;
/// Jours avant de refaire une recherche à laquelle il a manqué une réponse.
const REESSAI: f64 = 7.0;
/// Une adresse devinée ne vaut pas une longue attente.
const DELAI_MAX_S: f64 = 8.0;

/// Petits mots, sans poids dans un nom.
const VIDES: [&str; 16] =
    ["le", "la", "les", "l", "de", "du", "des", "d", "et", "a", "au", "aux", "en", "the", "chez", "s"];

/// Mots de métier. Un nom qui n'a rien d'autre (« Boulangerie ») ne désigne aucun commerce en particulier.
const METIERS: [&str; 44] = [
    "alimentation",
    "artisan",
    "atelier",
    "auto",
    "automobile",
    "bar",
    "beaute",
    "boucherie",
    "boulangerie",
    "boutique",
    "brasserie",
    "cafe",
    "centre",
    "charcuterie",
    "coiffeur",
    "coiffure",
    "cordonnerie",
    "creperie",
    "ecole",
    "epicerie",
    "ferme",
    "fleuriste",
    "fleurs",
    "fromagerie",
    "garage",
    "hotel",
    "institut",
    "kebab",
    "laverie",
    "librairie",
    "magasin",
    "marche",
    "opticien",
    "optique",
    "patisserie",
    "pharmacie",
    "pizza",
    "pizzeria",
    "presse",
    "pressing",
    "restaurant",
    "salon",
    "tabac",
    "traiteur",
];

/// Fournisseurs d'email du grand public : leur domaine n'est pas celui du commerce.
const EMAILS_PUBLICS: [&str; 34] = [
    "gmail.com",
    "googlemail.com",
    "orange.fr",
    "wanadoo.fr",
    "hotmail.fr",
    "hotmail.com",
    "yahoo.fr",
    "yahoo.com",
    "yahoo.it",
    "free.fr",
    "sfr.fr",
    "laposte.net",
    "outlook.fr",
    "outlook.com",
    "live.fr",
    "live.com",
    "icloud.com",
    "bbox.fr",
    "neuf.fr",
    "cegetel.net",
    "numericable.fr",
    "aol.com",
    "me.com",
    "mac.com",
    "msn.com",
    "ymail.com",
    "gmx.fr",
    "gmx.com",
    "protonmail.com",
    "proton.me",
    "club-internet.fr",
    "aliceadsl.fr",
    "dbmail.com",
    "noos.fr",
];

/// Annuaires et plateformes : une page y prouve que le commerce existe, pas qu'il a un site.
const ANNUAIRES: [&str; 22] = [
    "pagesjaunes.fr",
    "mappy.com",
    "yelp.fr",
    "yelp.com",
    "tripadvisor.fr",
    "tripadvisor.com",
    "google.com",
    "google.fr",
    "societe.com",
    "pappers.fr",
    "petitfute.com",
    "justacote.com",
    "planity.com",
    "treatwell.fr",
    "doctolib.fr",
    "thefork.fr",
    "lafourchette.com",
    "ubereats.com",
    "deliveroo.fr",
    "just-eat.fr",
    "wikipedia.org",
    "horaires.lefigaro.fr",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Preuve {
    /// Le site a le même nom que l'adresse des annuaires, qui ne marche plus.
    MemeNom,
    /// Le nom et la ville : c'est peut-être un homonyme.
    NomEtVille,
    Adresse,
    Telephone,
}

impl Preuve {
    /// Une preuve sûre suffit pour adopter le site.
    pub fn est_sure(self) -> bool {
        matches!(self, Self::Adresse | Self::Telephone)
    }

    pub fn phrase(self) -> &'static str {
        match self {
            Self::Telephone => "Son numéro de téléphone est sur la page d'accueil.",
            Self::Adresse => "Son adresse est sur la page d'accueil.",
            Self::NomEtVille => "Son nom et sa ville sont sur la page d'accueil.",
            Self::MemeNom => "Ce site porte le même nom que son ancienne adresse.",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Proposition {
    pub url: String,
    pub preuve: Preuve,
}

/// Ce qu'a donné la recherche pour un commerce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recherche {
    Trouve(Proposition),
    Rien,
    /// Un serveur trop lent ou une réponse manquante : la recherche sera refaite dans 7 jours, sans en attendre 180.
    Incomplete,
    /// Le poste n'a plus de connexion.
    HorsLigne,
}

/// Un commerce à chercher, avec ce qu'il faut pour le reconnaître.
#[derive(Debug, Clone, Default)]
struct Fiche {
    osm_id: String,
    nom: String,
    candidats: Vec<String>,
    /// Neuf derniers chiffres du téléphone, ou vide.
    telephone: String,
    numero: String,
    rue: Vec<String>,
    /// Mots du nom à retrouver dans la page. Vide si le nom ne désigne personne en particulier.
    nom_utile: Vec<String>,
    villes: Vec<Vec<String>>,
    code_postal: String,
    departement: String,
    rejetes: Vec<String>,
    /// Nom de l'adresse qui ne marche plus, sans extension ni tiret. Vide s'il ne désigne personne.
    ancien: String,
    /// Domaine principal, quand l'adresse qui ne marche plus en est un sous-domaine à son nom.
    parent: String,
    /// Adresses au même nom que l'ancienne, à un tiret ou une extension près.
    voisines: Vec<String>,
}

/// Vrai si le site d'un commerce est à chercher : indépendant, sans site ni proposition, pas cherché depuis 180 jours.
pub fn est_a_chercher(c: &Commerce) -> bool {
    let recent = |le: &str| temps::jours_depuis(le).is_some_and(|j| j < DUREE_VERIFICATION);
    !c.is_chain
        && !c.gone
        && situation(c) == SituationSite::AVerifier
        && !c.site_cherche_le.as_deref().is_some_and(recent)
}

/// Mots comparables : sans accents, abréviations d'adresse écrites en entier, petits mots retirés.
fn mots_utiles(texte: &str) -> Vec<String> {
    let entier = |mot: String| -> String {
        match mot.as_str() {
            "av" | "ave" => "avenue",
            "bd" | "bld" | "blvd" | "boul" => "boulevard",
            "st" => "saint",
            "ste" => "sainte",
            "pl" => "place",
            "rte" => "route",
            "imp" => "impasse",
            "sq" => "square",
            "crs" => "cours",
            "fg" | "fbg" => "faubourg",
            "chem" | "che" => "chemin",
            "dr" => "docteur",
            "gal" => "general",
            "mal" => "marechal",
            "pdt" => "president",
            _ => return mot,
        }
        .into()
    };
    mots(texte).into_iter().map(entier).filter(|m| !VIDES.contains(&m.as_str())).collect()
}

fn sans_www(hote: &str) -> &str {
    hote.strip_prefix("www.").unwrap_or(hote)
}

fn domaine_du_site(site: &str) -> Option<String> {
    hote(site).map(|h| sans_www(&h).to_string())
}

fn est_dans(hote: &str, liste: &[&str]) -> bool {
    liste.iter().any(|d| hote == *d || hote.strip_suffix(d).is_some_and(|debut| debut.ends_with('.')))
}

/// Nom écrit comme un nom de domaine : collé, puis avec des tirets, avec et sans les petits mots.
fn noms_de_domaine(nom: &str) -> Vec<String> {
    let tous = mots(&nom.replace('&', " et "));
    if tous.iter().all(|m| VIDES.contains(&m.as_str()) || METIERS.contains(&m.as_str())) {
        return Vec::new();
    }
    let utiles: Vec<String> = tous.iter().filter(|m| !VIDES.contains(&m.as_str())).cloned().collect();
    let mut noms: Vec<String> = Vec::new();
    for mots in [&tous, &utiles] {
        for lien in ["", "-"] {
            let nom = mots.join(lien);
            // Un nom écrit dans un autre alphabet ne se devine pas.
            if nom.is_ascii() && (5..=40).contains(&nom.len()) && !noms.contains(&nom) {
                noms.push(nom);
            }
        }
    }
    noms
}

/// Domaines à essayer, dans l'ordre, sans doublon ni site écarté.
fn candidats(c: &Commerce, homonymes: &[String]) -> Vec<String> {
    let email = c.email.rsplit_once('@').map(|(_, d)| d.trim().to_lowercase());
    let email = email.filter(|d| d.contains('.') && !est_dans(d, &EMAILS_PUBLICS));
    let noms = noms_de_domaine(&c.name);
    // « Alebrije » est à l'adresse `restaurant-alebrije.fr`.
    let precis = c.category_group == "restaurants" && !noms.is_empty() && !plier(&c.name).contains("restaurant");
    let utiles: Vec<String> = mots(&c.name).into_iter().filter(|m| !VIDES.contains(&m.as_str())).collect();
    let avec_metier = ["-", ""].map(|lien| format!("restaurant{lien}{}.fr", utiles.join(lien)));
    let avec_metier = avec_metier.into_iter().filter(|n| precis && n.is_ascii());
    let noms = noms.into_iter().flat_map(|n| [format!("{n}.fr"), format!("{n}.com")]).chain(avec_metier);
    let rejetes: Vec<String> = c.sites_rejetes.iter().filter_map(|s| domaine_du_site(s)).collect();
    let mut liste: Vec<String> = Vec::new();
    for domaine in email.into_iter().chain(homonymes.iter().filter_map(|s| domaine_du_site(s))).chain(noms) {
        let valable =
            lire_adresse(&domaine).is_some() && !est_reseau_social(&domaine) && !est_dans(&domaine, &ANNUAIRES);
        if valable && !rejetes.contains(&domaine) && !liste.contains(&domaine) {
            liste.push(domaine);
        }
    }
    liste.truncate(CANDIDATS_MAX);
    liste
}

/// Prépare les fiches à chercher. Les commerces qui n'ont pas à l'être sont laissés de côté.
fn preparer(c: &Connection, ids: &[String]) -> Res<Vec<Fiche>> {
    let mut departements: HashMap<String, String> = HashMap::new();
    let mut fiches = Vec::new();
    for id in ids {
        if let Some(commerce) = commerces::lire(c, id)?.filter(|c| !c.is_chain && !c.gone && c.website.is_empty()) {
            fiches.push(decrire(c, commerce, &mut departements)?);
        }
    }
    Ok(fiches)
}

fn decrire(c: &Connection, commerce: Commerce, departements: &mut HashMap<String, String>) -> Res<Fiche> {
    // Beaucoup de fiches n'ont ni ville ni code postal : la zone où le commerce a été trouvé en tient lieu.
    let zones = commerces::zones_de(c, &commerce.osm_id)?;
    let mut departement: String = commerce.postcode.chars().take(2).collect();
    if commerce.postcode.len() != 5
        && let Some(zone) = zones.first()
    {
        if !departements.contains_key(zone) {
            departements.insert(zone.clone(), departement_de(c, zone)?);
        }
        departement.clone_from(&departements[zone]);
    }
    let villes = if commerce.city.is_empty() { zones } else { vec![commerce.city.clone()] };
    let mut homonymes = c.prepare_cached(
        "SELECT DISTINCT website FROM businesses WHERE nom_plie=?1 AND website<>'' AND osm_id<>?2 LIMIT 3",
    )?;
    let homonymes = homonymes
        .query_map([&plier(&commerce.name), &commerce.osm_id], |l| l.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let premier = commerce.phone.split([';', ',']).next().unwrap_or_default();
    let chiffres: String = premier.chars().filter(char::is_ascii_digit).collect();
    let nom_utile = mots_utiles(&commerce.name);
    let precis = nom_utile.iter().any(|m| !METIERS.contains(&m.as_str()));
    Ok(Fiche {
        candidats: candidats(&commerce, &homonymes),
        telephone: chiffres.get(chiffres.len().saturating_sub(9)..).filter(|t| t.len() == 9).unwrap_or("").into(),
        numero: commerce.housenumber.chars().take_while(char::is_ascii_digit).collect(),
        rue: mots_utiles(&commerce.street),
        nom_utile: if precis { nom_utile } else { Vec::new() },
        villes: villes.iter().map(|v| mots_de_ville(v)).filter(|v| !v.is_empty()).collect(),
        code_postal: commerce.postcode,
        departement,
        rejetes: commerce.sites_rejetes.iter().filter_map(|s| domaine_du_site(s)).collect(),
        nom: commerce.name,
        osm_id: commerce.osm_id,
        ancien: String::new(),
        parent: String::new(),
        voisines: Vec::new(),
    })
}

/// Fiche d'un commerce dont l'adresse connue ne marche plus. Les adresses proches de l'ancienne passent d'abord :
/// `maraval-couture.fr` est devenu `maravalcouture.fr`, et `moussclub.com` est devenu `moussclub.fr`.
fn preparer_ailleurs(c: &Connection, osm_id: &str, adresse: &str) -> Res<Option<Fiche>> {
    let Some(commerce) = commerces::lire(c, osm_id)?.filter(|c| !c.gone) else { return Ok(None) };
    let Some(morte) = domaine_du_site(adresse) else { return Ok(None) };
    let mut f = decrire(c, commerce, &mut HashMap::new())?;
    let racine = domaine_enregistrable(&morte);
    let nom = racine.split('.').next().unwrap_or_default().to_string();
    let colle = nom.replace('-', "");
    let mut proches = Vec::new();
    if racine == morte {
        if !nom.starts_with("xn--") {
            proches = [&nom, &colle].into_iter().flat_map(|n| [format!("{n}.fr"), format!("{n}.com")]).collect();
        }
        if colle.len() >= 5 && !METIERS.contains(&colle.as_str()) {
            f.ancien = colle;
            f.voisines.clone_from(&proches);
        }
    } else if f.nom_utile.iter().any(|m| m.len() >= 4 && !METIERS.contains(&m.as_str()) && colle.contains(m.as_str())) {
        // `lyon8.sushihand.fr` : le site principal est celui du commerce. Chez un hébergeur, il ne porte pas son nom.
        proches.push(racine.clone());
        f.parent = racine;
    }
    let mut liste: Vec<String> = Vec::new();
    for domaine in proches.into_iter().chain(std::mem::take(&mut f.candidats)) {
        if domaine != morte && !f.rejetes.contains(&domaine) && !liste.contains(&domaine) {
            liste.push(domaine);
        }
    }
    liste.truncate(CANDIDATS_MAX);
    f.candidats = liste;
    Ok(Some(f))
}

/// Cherche si un commerce dont l'adresse ne marche plus a un site ailleurs. Dire « votre site est cassé » à un
/// commerce qui a seulement changé d'adresse serait faux.
pub(crate) async fn ailleurs<L: Lecteur>(
    lecteur: &L,
    base: &Base,
    reseau: &Reseau,
    reglages: &Reglages,
    osm_id: &str,
    adresse: &str,
    pause: Duration,
) -> Recherche {
    if !reglages.analyse.chercher_sites {
        return Recherche::Rien;
    }
    match base.lire(|c| preparer_ailleurs(c, osm_id, adresse)) {
        Ok(Some(fiche)) => chercher(lecteur, reseau, reglages, fiche, pause).await,
        _ => Recherche::Rien,
    }
}

/// Propose un site à l'utilisateur, sans toucher à l'adresse connue.
pub(crate) fn proposer(tx: &Transaction<'_>, osm_id: &str, p: &Proposition) -> Res<()> {
    tx.execute(
        "UPDATE businesses SET site_possible=?, site_possible_preuve=? WHERE osm_id=?",
        params![p.url, p.preuve.phrase(), osm_id],
    )?;
    Ok(())
}

/// `Lyon 7e Arrondissement` donne `lyon` ; `Saint-Étienne (5 km)` donne `saint etienne`.
fn mots_de_ville(ville: &str) -> Vec<String> {
    let ville = ville.split(['(', ',', '+']).next().unwrap_or_default();
    let garde =
        |m: &String| !m.starts_with(|c: char| c.is_ascii_digit()) && !["arrondissement", "cedex"].contains(&m.as_str());
    mots_utiles(ville).into_iter().filter(garde).collect()
}

/// Département le plus courant parmi les commerces d'une zone.
fn departement_de(c: &Connection, zone: &str) -> Res<String> {
    let mut requete = c.prepare_cached(
        "SELECT substr(b.postcode,1,2) FROM business_zones l JOIN businesses b ON b.osm_id=l.osm_id
         WHERE l.zone=? AND length(b.postcode)=5 GROUP BY 1 ORDER BY count(*) DESC LIMIT 1",
    )?;
    let mut lignes = requete.query_map([crate::texte::cle_zone(zone)], |l| l.get(0))?;
    Ok(lignes.next().transpose()?.unwrap_or_default())
}

/// La preuve que cette page est celle du commerce. `candidat` est le domaine essayé, `ici` celui de la page reçue.
fn reconnaitre(f: &Fiche, page: &Faits, candidat: &str, ici: &str) -> Option<Preuve> {
    prouver(f, page, ici).or_else(|| {
        if candidat == f.parent && !page.est_blanche() {
            return Some(Preuve::MemeNom);
        }
        // « Mouss club » se lit `moussclub` dans l'adresse.
        let colle = mots(&page.texte).concat();
        let meme_nom = !f.ancien.is_empty() && colle.contains(&f.ancien);
        (meme_nom && est_sur_place(f, page, ici)).then_some(Preuve::MemeNom)
    })
}

fn contient(texte: &[String], suite: &[String]) -> usize {
    if suite.is_empty() { 0 } else { texte.windows(suite.len()).filter(|w| *w == suite).count() }
}

/// Vrai si la page cite la ville ou un code postal du département. Une ville citée seulement dans un lien vers un
/// autre site ne compte pas : c'est celle de quelqu'un d'autre.
fn est_sur_place(f: &Fiche, page: &Faits, ici: &str) -> bool {
    let mots_lus = mots_utiles(&page.texte);
    let ici = domaine_enregistrable(ici);
    let vers_un_autre = |href: &str| {
        href.contains("//") && hote(href).is_some_and(|h| !ici.is_empty() && domaine_enregistrable(&h) != ici)
    };
    let dehors: Vec<Vec<String>> =
        page.liens.iter().filter(|l| vers_un_autre(&l.href)).map(|l| mots_utiles(&l.texte)).collect();
    let du_departement = |m: &String| {
        f.departement.len() == 2
            && m.len() == 5
            && m.starts_with(&f.departement)
            && m.chars().all(|c| c.is_ascii_digit())
    };
    f.villes.iter().any(|v| contient(&mots_lus, v) > dehors.iter().map(|d| contient(d, v)).sum())
        || mots_lus.iter().any(du_departement)
}

fn prouver(f: &Fiche, page: &Faits, ici: &str) -> Option<Preuve> {
    if f.telephone.len() == 9 && contient_le_telephone(&page.source, &f.telephone) {
        return Some(Preuve::Telephone);
    }
    let lus: Vec<String> = mots_utiles(&page.texte);
    // La même rue existe dans beaucoup de villes : la ville ou le code postal doit y être aussi.
    let ville = f.villes.iter().any(|v| contient(&lus, v) > 0);
    if (ville || lus.contains(&f.code_postal)) && contient_l_adresse(&lus, &f.numero, &f.rue) {
        return Some(Preuve::Adresse);
    }
    let vus: HashSet<&str> = lus.iter().map(String::as_str).collect();
    let nom = !f.nom_utile.is_empty() && f.nom_utile.iter().all(|m| vus.contains(m.as_str()));
    (nom && est_sur_place(f, page, ici)).then_some(Preuve::NomEtVille)
}

/// Le numéro écrit d'une façon ou d'une autre : `04 77 00 00 00`, `+33 (0)4.77.00.00.00`, `tel:+33477000000`.
fn contient_le_telephone(source: &str, neuf_chiffres: &str) -> bool {
    let source = source.replace("&nbsp;", " ").replace("&#160;", " ");
    let serre: String = source
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '.' | '-' | '/' | '(' | ')' | '\u{2010}'..='\u{2015}'))
        .collect();
    serre.match_indices(neuf_chiffres).any(|(i, _)| {
        let avant = serre[..i].chars().next_back();
        let apres = serre[i + 9..].chars().next();
        // `0…`, `33…` ou `330…` devant, et pas un nombre plus long.
        matches!(avant, Some('0' | '3')) && !apres.is_some_and(|c| c.is_ascii_digit())
    })
}

/// `12 rue Jacquard`, `12 bis, rue Jacquard` ou `12-14 rue Jacquard`.
fn contient_l_adresse(page: &[String], numero: &str, rue: &[String]) -> bool {
    if numero.is_empty() || rue.is_empty() {
        return false;
    }
    let est_le_numero =
        |m: &str| m.strip_prefix(numero).is_some_and(|reste| ["", "bis", "ter", "b", "c"].contains(&reste));
    let est_un_ajout = |m: &str| ["bis", "ter", "quater", "b", "c"].contains(&m) || m.parse::<u32>().is_ok();
    page.iter().enumerate().any(|(i, mot)| {
        let suite = &page[i + 1..];
        est_le_numero(mot)
            && (suite.starts_with(rue)
                || (suite.first().is_some_and(|m| est_un_ajout(m)) && suite[1..].starts_with(rue)))
    })
}

/// Page d'accueil d'un domaine : `https://`, `https://www.`, puis `http://`.
async fn lire_accueil<L: Lecteur>(lecteur: &L, domaine: &str) -> Result<Option<(Url, Faits)>, Echec> {
    let (mut manquee, mut illisible) = (false, false);
    for adresse in [format!("https://{domaine}/"), format!("https://www.{domaine}/"), format!("http://{domaine}/")] {
        let nu = !adresse.contains("//www.");
        let Some(url) = lire_adresse(&adresse) else { continue };
        let (url, mut reponse) = match suivre(lecteur, &url, true).await {
            Ok(Arrivee { url, reponse: Some(reponse) }) if reponse.statut < 400 => (url, reponse),
            Ok(a) => {
                // Un site existe peut-être ici, mais il est en panne ou refuse les robots : ne pas conclure.
                illisible |= a.reponse.is_some_and(|r| r.statut >= 500 || regles::est_un_blocage(r.statut, &r.serveur));
                continue;
            }
            // Un nom sans adresse n'en a pas plus en `http`, et `www.` n'existe presque jamais seul.
            Err(Echec::Introuvable) if nu => return Ok(None),
            // Un serveur muet le reste, avec ou sans `www.`.
            Err(Echec::Delai) => return Err(Echec::Delai),
            Err(e) => {
                manquee |= e == Echec::DnsPassager;
                continue;
            }
        };
        if let Ok(Some(faits)) = lire_faits(&mut reponse).await {
            return Ok(Some((url, faits)));
        }
    }
    match (manquee, illisible) {
        (true, _) => Err(Echec::DnsPassager),
        (_, true) => Err(Echec::Connexion),
        _ => Ok(None),
    }
}

/// L'adresse à garder pour un site trouvé : sans paramètres ni ancre.
fn adresse_gardee(mut url: Url) -> String {
    url.set_query(None);
    url.set_fragment(None);
    url.to_string()
}

async fn chercher<L: Lecteur>(
    lecteur: &L,
    reseau: &Reseau,
    reglages: &Reglages,
    fiche: Fiche,
    pause: Duration,
) -> Recherche {
    let mut probable: Option<Proposition> = None;
    let mut incomplete = false;
    for domaine in &fiche.candidats {
        let _tour = analyse::tour(reseau, reglages, domaine).await;
        let mut lue = lire_accueil(lecteur, domaine).await;
        // Le service de noms rate parfois une réponse : deux autres essais avant d'abandonner.
        for _ in 0..2 {
            if !matches!(lue, Err(Echec::DnsPassager)) {
                break;
            }
            tokio::time::sleep(pause).await;
            lue = lire_accueil(lecteur, domaine).await;
        }
        let (url, faits) = match lue {
            Ok(Some(page)) => page,
            Ok(None) => continue,
            Err(_) => {
                incomplete = true;
                continue;
            }
        };
        let arrivee = url.host_str().map(sans_www).unwrap_or_default();
        if fiche.rejetes.iter().any(|r| r == arrivee) || est_dans(arrivee, &ANNUAIRES) {
            continue;
        }
        let (copie, candidat, ici) = (fiche.clone(), domaine.clone(), arrivee.to_string());
        let jugement = tokio::task::spawn_blocking(move || {
            if regles::n_affiche_plus_de_site(&faits) {
                return (None, false);
            }
            // `entropia-vl.com` n'affiche qu'une demande de mot de passe : trop peu pour dire à qui il est.
            let muette = copie.voisines.contains(&candidat) && faits.longueur() < TROP_COURT;
            (reconnaitre(&copie, &faits, &candidat, &ici), muette)
        });
        let Ok((preuve, muette)) = jugement.await else { continue };
        let Some(preuve) = preuve else {
            incomplete |= muette;
            continue;
        };
        let proposition = Proposition { url: adresse_gardee(url), preuve };
        if preuve.est_sure() {
            return Recherche::Trouve(proposition);
        }
        probable.get_or_insert(proposition);
    }
    match probable {
        Some(proposition) => Recherche::Trouve(proposition),
        // « Rien trouvé » vaut 180 jours : ne pas le conclure d'une panne du poste.
        None if !fiche.candidats.is_empty() && !lecteur.en_ligne().await => Recherche::HorsLigne,
        None if incomplete => Recherche::Incomplete,
        None => Recherche::Rien,
    }
}

/// Écrit le résultat d'une recherche. Rend vrai si le site a été adopté.
///
/// Rien n'est écrit si l'utilisateur a renseigné, écarté ou vérifié le site pendant la recherche.
pub fn enregistrer(tx: &Transaction<'_>, osm_id: &str, r: &Recherche) -> Res<bool> {
    let Some(c) = commerces::lire(tx, osm_id)? else { return Ok(false) };
    if situation(&c) != SituationSite::AVerifier || *r == Recherche::HorsLigne {
        return Ok(false);
    }
    // Une recherche incomplète est datée de façon à être refaite dans quelques jours.
    let recul = if *r == Recherche::Incomplete { DUREE_VERIFICATION - REESSAI } else { 0.0 };
    let date = temps::ecrire(Utc::now() - TimeDelta::hours((recul * 24.0) as i64));
    tx.execute("UPDATE businesses SET site_cherche_le=? WHERE osm_id=?", [&date, osm_id])?;
    let Recherche::Trouve(p) = r else { return Ok(false) };
    if c.sites_rejetes.iter().any(|s| domaine_du_site(s) == domaine_du_site(&p.url)) {
        return Ok(false);
    }
    if p.preuve.est_sure() {
        changer_site(tx, osm_id, &p.url, "app")?;
        tx.execute("UPDATE businesses SET site_possible_preuve=? WHERE osm_id=?", [p.preuve.phrase(), osm_id])?;
    } else {
        proposer(tx, osm_id, p)?;
    }
    potentiel::recalculer(tx, Some(osm_id))?;
    Ok(p.preuve.est_sure())
}

/// Ce qu'a donné un lot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Bilan {
    pub cherches: usize,
    /// Commerces dont le site a été trouvé avec une preuve sûre. Il reste à l'analyser.
    pub adoptes: Vec<String>,
    /// Nombre de sites à confirmer par l'utilisateur.
    pub possibles: usize,
}

/// Cherche le site de ces commerces, plusieurs à la fois. Les résultats sont enregistrés au fil de l'eau.
///
/// Ne fait rien si la recherche est coupée dans les réglages. S'arrête avec une erreur si le poste perd sa connexion.
pub async fn lot(base: &Base, reseau: &Reseau, reglages: &Reglages, tache: &Tache, ids: &[String]) -> Res<Bilan> {
    let mut presses = reglages.clone();
    presses.analyse.timeout_site_s = presses.analyse.timeout_site_s.min(DELAI_MAX_S);
    let lecteur = LecteurWeb::nouveau(reseau, &presses);
    lot_avec(&lecteur, base, reseau, reglages, tache, ids, Duration::from_secs(1)).await
}

async fn lot_avec<L: Lecteur>(
    lecteur: &L,
    base: &Base,
    reseau: &Reseau,
    reglages: &Reglages,
    tache: &Tache,
    ids: &[String],
    pause: Duration,
) -> Res<Bilan> {
    if !reglages.analyse.chercher_sites {
        return Ok(Bilan::default());
    }
    let fiches = base.lire(|c| preparer(c, ids))?;
    let total = fiches.len();
    tache.phase("sites");
    tache.progres(0, total);
    if total == 0 {
        return Ok(Bilan::default());
    }
    tache.noter(format!("Recherche du site de {}…", pluriel(total, "commerce")));
    let (envoi, mut reception) = mpsc::unbounded_channel::<(String, Recherche)>();
    let recherches = futures::stream::iter(fiches.into_iter().map(move |fiche| {
        let envoi = envoi.clone();
        async move {
            let (id, nom) = (fiche.osm_id.clone(), fiche.nom.clone());
            if !fiche.candidats.is_empty() {
                tache.dire(format!("Recherche du site de {nom}"));
            }
            // L'autre bout n'est fermé que si le lot s'arrête.
            let _ = envoi.send((id, chercher(lecteur, reseau, reglages, fiche, pause).await));
        }
    }))
    .buffer_unordered(reglages.analyse.concurrence.max(1) * 2);
    let lecture = async {
        recherches.for_each(|()| async {}).await;
        Ok(())
    };
    let ecriture = async {
        let mut bilan = Bilan::default();
        let mut recues = Vec::new();
        while reception.recv_many(&mut recues, 100).await > 0 {
            base.ecrire(|tx| {
                for (id, recherche) in &recues {
                    if enregistrer(tx, id, recherche)? {
                        bilan.adoptes.push(id.clone());
                    } else if matches!(recherche, Recherche::Trouve(_)) {
                        bilan.possibles += 1;
                    }
                }
                Ok(())
            })?;
            bilan.cherches += recues.len();
            tache.progres(bilan.cherches, total);
            if recues.iter().any(|(_, r)| *r == Recherche::HorsLigne) {
                return Err(Erreur::service(
                    "La connexion internet de ce poste ne répond plus : la recherche des sites s'est arrêtée. \
                     Relancez-la quand la connexion est revenue.",
                ));
            }
            recues.clear();
        }
        Ok(bilan)
    };
    let (bilan, ()) = tache.ou_annuler(async { tokio::try_join!(ecriture, lecture) }).await??;
    Ok(bilan)
}

/// Remet l'état d'un commerce en accord avec ce qu'on sait de son site.
fn rafraichir(tx: &Transaction<'_>, osm_id: &str) -> Res<()> {
    if !analyse::deriver(tx, osm_id)? {
        potentiel::recalculer(tx, Some(osm_id))?;
    }
    Ok(())
}

/// Ajoute un site à la liste de ceux qui ne seront plus proposés.
fn rejeter(tx: &Transaction<'_>, c: &Commerce, site: &str) -> Res<()> {
    let mut rejetes = c.sites_rejetes.clone();
    if !rejetes.iter().any(|s| s == site) {
        rejetes.push(site.into());
    }
    tx.execute(
        "UPDATE businesses SET sites_rejetes=? WHERE osm_id=?",
        params![serde_json::to_string(&rejetes)?, c.osm_id],
    )?;
    Ok(())
}

/// « C'est le bon » : le site proposé devient celui du commerce. Il reste à l'analyser.
pub fn confirmer(tx: &Transaction<'_>, osm_id: &str) -> Res<String> {
    let c = commerces::exiger(tx, osm_id)?;
    if c.site_possible.is_empty() {
        return Err(Erreur::saisie("Aucun site n'est proposé pour ce commerce."));
    }
    changer_site(tx, osm_id, &c.site_possible, "manuel")?;
    rafraichir(tx, osm_id)?;
    Ok(c.site_possible)
}

/// « Ce n'est pas lui » : le site proposé, ou celui que l'app a adopté, est retiré et ne sera plus proposé.
pub fn ecarter(tx: &Transaction<'_>, osm_id: &str) -> Res<()> {
    let c = commerces::exiger(tx, osm_id)?;
    let site = match (c.site_possible.as_str(), c.website_source.as_str()) {
        ("", "app") => c.website.as_str(),
        ("", _) => return Err(Erreur::saisie("Ce site n'a pas été trouvé par l'app.")),
        (possible, _) => possible,
    };
    rejeter(tx, &c, site)?;
    if c.site_possible.is_empty() {
        changer_site(tx, osm_id, "", "osm")?;
    } else {
        // Si le commerce a une adresse, son état annonçait ce site : il est à refaire.
        tx.execute(
            "UPDATE businesses SET site_possible='', site_possible_preuve='',
                site_state=CASE WHEN website='' THEN site_state END,
                problems=CASE WHEN website='' THEN problems ELSE '[]' END WHERE osm_id=?",
            [osm_id],
        )?;
    }
    rafraichir(tx, osm_id)
}

/// « Pas de site, vérifié » (P2). Vaut 180 jours. Une proposition en attente est écartée.
pub fn verifier_sans_site(tx: &Transaction<'_>, osm_id: &str) -> Res<()> {
    let c = commerces::exiger(tx, osm_id)?;
    if !c.website.is_empty() {
        return Err(Erreur::saisie("Ce commerce a déjà un site. Retirez-le d'abord s'il n'est pas à lui."));
    }
    if !c.site_possible.is_empty() {
        ecarter(tx, osm_id)?;
    }
    tx.execute("UPDATE businesses SET sans_site_verifie_le=? WHERE osm_id=?", [&temps::maintenant(), osm_id])?;
    rafraichir(tx, osm_id)
}

/// « Ajouter son site » (P2). Rend l'adresse gardée. Il reste à l'analyser.
pub fn ajouter(tx: &Transaction<'_>, osm_id: &str, adresse: &str) -> Res<String> {
    let c = commerces::exiger(tx, osm_id)?;
    let adresse = adresse.trim();
    let complete = if adresse.contains("://") { adresse.to_string() } else { format!("https://{adresse}") };
    let url = lire_adresse(&complete)
        .filter(|u| u.host_str().is_some_and(|h| h.contains('.')) && !adresse.contains(char::is_whitespace))
        .ok_or_else(|| Erreur::saisie("Cette adresse de site n'est pas valable. Exemple : www.exemple.fr"))?;
    if est_reseau_social(url.as_str()) {
        return Err(Erreur::saisie("C'est une page de réseau social, pas un site."));
    }
    let site = url.to_string();
    if site != c.website {
        changer_site(tx, osm_id, &site, "manuel")?;
    }
    tx.execute("UPDATE businesses SET website_source='manuel', sans_site_verifie_le=NULL WHERE osm_id=?", [osm_id])?;
    rafraichir(tx, osm_id)?;
    Ok(site)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use tempfile::TempDir;

    use super::*;
    use crate::analyse::EtatSite;
    use crate::base::commerces::DonneesOsm;
    use crate::base::commerces::tests::{ajouter as ajouter_commerce, donnees, relire};
    use crate::essais::{Reponse, Serveur};

    fn bistrot(id: &str) -> DonneesOsm {
        DonneesOsm {
            street: "Rue du Docteur Jacquard".into(),
            housenumber: "12".into(),
            postcode: "42000".into(),
            city: "Saint-Étienne".into(),
            phone: "+33 4 77 11 22 33".into(),
            ..donnees(id, "Le Bistrot de Zoé")
        }
    }

    fn fiche(d: &DonneesOsm) -> Fiche {
        let (_d, base) = Base::d_essai();
        ajouter_commerce(&base, d, "Saint-Étienne");
        base.lire(|c| preparer(c, std::slice::from_ref(&d.osm_id))).unwrap().remove(0)
    }

    #[test]
    fn p1_candidats_dans_l_ordre() {
        let c = |name: &str, email: &str| Commerce { name: name.into(), email: email.into(), ..Commerce::default() };
        assert_eq!(
            candidats(&c("Le Bistrot de Zoé", "contact@bistrot-zoe.test"), &["https://www.zoe.test/lyon".into()]),
            [
                "bistrot-zoe.test",
                "zoe.test",
                "lebistrotdezoe.fr",
                "lebistrotdezoe.com",
                "le-bistrot-de-zoe.fr",
                "le-bistrot-de-zoe.com",
                "bistrotzoe.fr",
                "bistrotzoe.com",
            ]
        );
        assert_eq!(candidats(&c("Fil & Co", "a@gmail.com"), &[])[0], "filetco.fr");
        for sans in ["Zoé", "Boulangerie", "La Pharmacie", "Boucherie Charcuterie", "北京饭店", ""] {
            assert!(candidats(&c(sans, "a@orange.fr"), &[]).is_empty(), "{sans}");
        }
        let rejete = Commerce { sites_rejetes: vec!["https://www.maisonzoe.fr/".into()], ..c("Maison Zoé", "") };
        assert_eq!(candidats(&rejete, &[]), ["maisonzoe.com", "maison-zoe.fr", "maison-zoe.com"]);
    }

    #[test]
    fn p1_preuves_sures_et_probables() {
        let f = fiche(&bistrot("node/1"));
        let preuve = |html: &str| prouver(&f, &Faits::lire(html), "zoe.test");
        for html in [
            "<p>Tél. 04.77.11.22.33</p>",
            "<p>04&nbsp;77&nbsp;11&nbsp;22&nbsp;33</p>",
            "<a href='tel:+33477112233'>Appeler</a>",
            "<p>+33 (0)4 77 11 22 33</p>",
        ] {
            assert_eq!(preuve(html), Some(Preuve::Telephone), "{html}");
        }
        for html in [
            "<p>12 rue du Docteur Jacquard, 42000 Saint-Etienne</p>",
            "<p>12 bis, rue du Dr. Jacquard</p><p>ST ETIENNE</p>",
            "<p>10-12 rue du docteur jacquard 42000</p>",
        ] {
            assert_eq!(preuve(html), Some(Preuve::Adresse), "{html}");
        }
        for html in ["<h1>Bistrot Zoé</h1><p>à St-Étienne</p>", "<title>Le bistrot de Zoe</title><p>42100</p>"] {
            assert_eq!(preuve(html), Some(Preuve::NomEtVille), "{html}");
        }
        for html in [
            "<h1>Bistrot Zoé</h1><p>Bordeaux</p>",
            "<p>12 rue du Docteur Jacquard, Lyon</p>",
            "<p>112 rue du Docteur Jacquard, Saint-Étienne</p>",
            "<p>Saint-Étienne, 42000</p>",
            "<p>réf. 15477112233</p>",
            "<p>04771122334</p>",
            "",
        ] {
            assert_eq!(preuve(html), None, "{html}");
        }
        assert!(Preuve::Adresse.est_sure() && Preuve::Telephone.est_sure() && !Preuve::NomEtVille.est_sure());
    }

    #[test]
    fn p1_sans_adresse_la_zone_donne_la_ville_et_le_departement() {
        let (_d, base) = Base::d_essai();
        ajouter_commerce(&base, &bistrot("node/1"), "Saint-Étienne (5 km)");
        ajouter_commerce(&base, &donnees("node/2", "Maison Léa"), "Saint-Étienne (5 km)");
        let f = base.lire(|c| preparer(c, &["node/2".into()])).unwrap().remove(0);
        assert_eq!((f.villes, f.departement.as_str()), (vec![vec!["saint".to_string(), "etienne".into()]], "42"));
        assert_eq!(mots_de_ville("Lyon 7e Arrondissement"), ["lyon"]);
    }

    struct Essai {
        _dossier: TempDir,
        base: Base,
        reseau: Reseau,
        reglages: Reglages,
    }

    impl Essai {
        fn nouveau(serveur: &Serveur, noms: &[&str]) -> Self {
            let (dossier, base) = Base::d_essai();
            let tous = noms.iter().chain(&["nominatim.openstreetmap.org"]);
            let reseau = Reseau::d_essai(&tous.map(|n| (*n, serveur.adresse)).collect::<Vec<_>>());
            Self { _dossier: dossier, base, reseau, reglages: Reglages::default() }
        }

        async fn lancer(&self, tache: &Tache, ids: &[&str]) -> Res<Bilan> {
            let lecteur = LecteurWeb::nouveau(&self.reseau, &self.reglages);
            let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
            lot_avec(&lecteur, &self.base, &self.reseau, &self.reglages, tache, &ids, Duration::ZERO).await
        }
    }

    #[tokio::test]
    async fn p1_seule_une_preuve_sure_fait_adopter_le_site() {
        let serveur = Serveur::nouveau(|q| match q.hote() {
            "lebistrotdezoe.fr" => Reponse::html("<h1>Bistrot Zoé</h1><p>Saint-Étienne</p>"),
            "bistrotzoe.com" => Reponse::html("<p>Tél. 04 77 11 22 33</p>"),
            "maisonlea.fr" => Reponse::html("<h1>Maison Léa</h1><p>Saint-Étienne</p>"),
            "atelierjean.fr" => Reponse::html("<h1>Atelier Jean, Saint-Étienne : domaine à vendre</h1>"),
            _ => Reponse::nouvelle(500, ""),
        })
        .await;
        let noms = ["lebistrotdezoe.fr", "bistrotzoe.com", "maisonlea.fr", "atelierjean.fr"];
        let e = Essai::nouveau(&serveur, &noms);
        ajouter_commerce(&e.base, &bistrot("node/1"), "Saint-Étienne");
        ajouter_commerce(
            &e.base,
            &DonneesOsm { name: "Maison Léa".into(), phone: String::new(), ..bistrot("node/2") },
            "L",
        );
        ajouter_commerce(&e.base, &DonneesOsm { name: "Atelier Jean".into(), ..bistrot("node/3") }, "L");
        let bilan = e.lancer(&Tache::d_essai(), &["node/1", "node/2", "node/3"]).await.unwrap();
        assert_eq!(bilan, Bilan { cherches: 3, adoptes: vec!["node/1".into()], possibles: 1 });

        let c = relire(&e.base, "node/1");
        assert_eq!((c.website.as_str(), c.website_source.as_str()), ("http://bistrotzoe.com/", "app"));
        assert_eq!(c.site_possible_preuve, "Son numéro de téléphone est sur la page d'accueil.");
        let c = relire(&e.base, "node/2");
        assert_eq!((c.website.as_str(), c.site_possible.as_str()), ("", "http://maisonlea.fr/"));
        assert_eq!(situation(&c), SituationSite::Possible);
        assert_eq!(c.site_possible_preuve, "Son nom et sa ville sont sur la page d'accueil.");
        // Une page à vendre ne prouve rien.
        let c = relire(&e.base, "node/3");
        assert_eq!((c.website.as_str(), c.site_possible.as_str()), ("", ""));
        assert!(c.site_cherche_le.is_some() && !est_a_chercher(&c));
    }

    #[tokio::test]
    async fn p1_un_site_ecarte_n_est_plus_propose() {
        let serveur = Serveur::nouveau(|_| Reponse::html("<h1>Maison Léa</h1><p>Saint-Étienne</p>")).await;
        let e = Essai::nouveau(&serveur, &["maisonlea.fr", "maisonlea.com"]);
        ajouter_commerce(&e.base, &DonneesOsm { name: "Maison Léa".into(), ..bistrot("node/1") }, "Saint-Étienne");
        e.lancer(&Tache::d_essai(), &["node/1"]).await.unwrap();
        e.base.ecrire(|tx| ecarter(tx, "node/1")).unwrap();
        let c = relire(&e.base, "node/1");
        assert_eq!(
            (c.site_possible.as_str(), c.sites_rejetes.as_slice()),
            ("", &["http://maisonlea.fr/".to_string()][..])
        );
        assert_eq!(c.site_state, Some(EtatSite::NonTrouve));
        serveur.vider();
        e.lancer(&Tache::d_essai(), &["node/1"]).await.unwrap();
        assert_eq!(relire(&e.base, "node/1").site_possible, "http://maisonlea.com/");
        assert!(serveur.recues().iter().all(|q| q.hote() != "maisonlea.fr"));
        assert!(e.base.ecrire(|tx| confirmer(tx, "node/1")).is_ok());
        let c = relire(&e.base, "node/1");
        assert_eq!((c.website.as_str(), c.website_source.as_str()), ("http://maisonlea.com/", "manuel"));
    }

    #[test]
    fn p1_un_site_adopte_par_l_app_peut_etre_retire() {
        let (_d, base) = Base::d_essai();
        ajouter_commerce(&base, &bistrot("node/1"), "Lyon");
        let trouve = Proposition { url: "https://zoe.test/".into(), preuve: Preuve::Telephone };
        assert!(base.ecrire(|tx| enregistrer(tx, "node/1", &Recherche::Trouve(trouve.clone()))).unwrap());
        base.ecrire(|tx| ecarter(tx, "node/1")).unwrap();
        let c = relire(&base, "node/1");
        assert_eq!((c.website.as_str(), c.sites_rejetes.len()), ("", 1));
        assert!(!base.ecrire(|tx| enregistrer(tx, "node/1", &Recherche::Trouve(trouve))).unwrap());
        assert!(relire(&base, "node/1").website.is_empty());
        // Un site saisi par l'utilisateur ne se retire pas ainsi.
        base.ecrire(|tx| ajouter(tx, "node/1", "www.exemple.test")).unwrap();
        assert!(base.ecrire(|tx| ecarter(tx, "node/1")).is_err());
    }

    #[test]
    fn p2_verifier_puis_ajouter_un_site() {
        let (_d, base) = Base::d_essai();
        ajouter_commerce(&base, &bistrot("node/1"), "Lyon");
        assert!(est_a_chercher(&relire(&base, "node/1")));
        base.ecrire(|tx| verifier_sans_site(tx, "node/1")).unwrap();
        let c = relire(&base, "node/1");
        assert_eq!(situation(&c), SituationSite::VerifieSansSite);
        assert!(!est_a_chercher(&c) && c.potential_reason.contains("vérifié"));
        for faux in ["", "bonjour", "deux mots.fr", "ftp://a.fr", "https://facebook.com/a"] {
            assert!(base.ecrire(|tx| ajouter(tx, "node/1", faux)).is_err(), "{faux}");
        }
        assert_eq!(base.ecrire(|tx| ajouter(tx, "node/1", " www.zoe.test ")).unwrap(), "https://www.zoe.test/");
        let c = relire(&base, "node/1");
        assert_eq!((c.website_source.as_str(), c.sans_site_verifie_le), ("manuel", None));
        assert!(base.ecrire(|tx| verifier_sans_site(tx, "node/1")).is_err());
    }

    #[tokio::test]
    async fn p1_la_recherche_se_coupe_dans_les_reglages_et_s_annule() {
        let serveur = Serveur::nouveau(|_| Reponse::html("x").apres(Duration::from_secs(30))).await;
        let mut e = Essai::nouveau(&serveur, &["lebistrotdezoe.fr"]);
        ajouter_commerce(&e.base, &bistrot("node/1"), "Lyon");
        let tache = Tache::d_essai();
        let arret = async {
            while serveur.recues().is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            tache.annuler();
            Instant::now()
        };
        let essai = async { tokio::join!(e.lancer(&tache, &["node/1"]), arret) };
        let (resultat, demande) = tokio::time::timeout(Duration::from_secs(10), essai).await.unwrap();
        assert!(matches!(resultat, Err(Erreur::Annule)) && demande.elapsed() < Duration::from_secs(1));
        assert!(relire(&e.base, "node/1").site_cherche_le.is_none());
        serveur.vider();
        e.reglages.analyse.chercher_sites = false;
        assert_eq!(e.lancer(&Tache::d_essai(), &["node/1"]).await.unwrap(), Bilan::default());
        assert!(serveur.recues().is_empty());
    }

    #[tokio::test]
    async fn b44_sans_connexion_la_recherche_ne_conclut_rien() {
        let serveur = Serveur::nouveau(|_| Reponse::coupure()).await;
        let mut e = Essai::nouveau(&serveur, &[]);
        e.reseau = Reseau::d_essai(&[]);
        ajouter_commerce(&e.base, &bistrot("node/1"), "Lyon");
        assert!(matches!(e.lancer(&Tache::d_essai(), &["node/1"]).await, Err(Erreur::Service(_))));
        assert!(relire(&e.base, "node/1").site_cherche_le.is_none());
    }

    #[test]
    fn p1_un_restaurant_est_aussi_cherche_avec_son_metier() {
        let c = |name: &str, groupe: &str| Commerce {
            name: name.into(),
            category_group: groupe.into(),
            ..Commerce::default()
        };
        let attendus = ["alebrije.fr", "alebrije.com", "restaurant-alebrije.fr", "restaurantalebrije.fr"];
        assert_eq!(candidats(&c("Alebrije", "restaurants"), &[]), attendus);
        assert_eq!(candidats(&c("Alebrije", "boutiques"), &[]).len(), 2);
        assert!(candidats(&c("Restaurant Alebrije", "restaurants"), &[]).iter().all(|d| !d.contains("tt")));
        assert_eq!(candidats(&c("Restaurant Alebrije", "restaurants"), &[]).len(), 4);
    }

    #[test]
    fn p1_une_ville_citee_pour_un_autre_ne_prouve_rien() {
        let f = Fiche {
            nom_utile: vec!["theatre".into(), "guignol".into()],
            villes: vec![vec!["lyon".into()]],
            departement: "69".into(),
            ..Fiche::default()
        };
        // Relevé sur le site d'un marionnettiste itinérant, proposé à tort pour le théâtre du parc.
        let page = |suite: &str| {
            let html = format!(
                "<h1>Théâtre de guignol</h1><a href='https://www.magicien.test/lyon'>un magicien à Lyon</a>{suite}"
            );
            prouver(&f, &Faits::lire(&html), "theatre-guignol.test")
        };
        assert_eq!(page(""), None);
        assert_eq!(page("<p>Parc de la Tête d'Or, Lyon</p>"), Some(Preuve::NomEtVille));
        assert_eq!(page("<a href='/lyon'>Notre salle à Lyon</a>"), Some(Preuve::NomEtVille));
    }

    #[tokio::test]
    async fn p1_un_serveur_trop_lent_est_revu_quelques_jours_plus_tard() {
        let serveur = Serveur::nouveau(|q| match q.hote() {
            "nominatim.openstreetmap.org" => Reponse::html(""),
            _ => Reponse::html("x").apres(Duration::from_secs(30)),
        })
        .await;
        let mut e = Essai::nouveau(&serveur, &["lebistrotdezoe.fr"]);
        e.reglages.analyse.timeout_site_s = 0.3;
        ajouter_commerce(&e.base, &bistrot("node/1"), "Lyon");
        let bilan = e.lancer(&Tache::d_essai(), &["node/1"]).await.unwrap();
        assert_eq!((bilan.cherches, bilan.possibles, bilan.adoptes.len()), (1, 0, 0));
        // Une adresse muette est essayée une fois, sans insister.
        assert_eq!(serveur.recues().iter().filter(|q| q.hote() == "lebistrotdezoe.fr").count(), 1);
        let mut c = relire(&e.base, "node/1");
        assert!(!est_a_chercher(&c));
        let plus_tot = |c: &Commerce, jours: i64| {
            let date = temps::lire(c.site_cherche_le.as_deref().unwrap()).unwrap() - TimeDelta::days(jours);
            Some(temps::ecrire(date))
        };
        c.site_cherche_le = plus_tot(&c, 6);
        assert!(!est_a_chercher(&c));
        c.site_cherche_le = plus_tot(&c, 1);
        assert!(est_a_chercher(&c));
    }
}
