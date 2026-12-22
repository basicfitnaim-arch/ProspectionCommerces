//! Téléchargement d'un site : redirections, variantes d'adresse, certificat, page d'accueil de repli.

use std::collections::HashSet;
use std::future::Future;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::Semaphore;
use tokio::time::Instant;
use url::{Host, Url};

use crate::analyse::page::{Faits, decoder};
use crate::analyse::regles;
use crate::osm::{est_reseau_social, hote};
use crate::reglages::Reglages;
use crate::reseau::{EchecNom, Reseau, est_locale};

/// Octets lus au plus, une fois décompressés.
pub const LECTURE_MAX: usize = 3_000_000;
const REDIRECTIONS_MAX: usize = 30;
/// Temps passé au plus à suivre les redirections d'une adresse.
const SUITE_MAX: Duration = Duration::from_secs(45);

/// Pourquoi une adresse n'a rien donné.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Echec {
    /// Le nom de domaine n'existe pas.
    Introuvable,
    /// Le service de noms n'a pas répondu : cela ne dit rien du site.
    DnsPassager,
    /// L'adresse est celle d'un appareil du réseau local (B137).
    Local,
    Delai,
    /// Certificat refusé : la page peut encore être lue sans le vérifier.
    Certificat,
    Tls,
    Boucle,
    Connexion,
}

/// Réponse d'un serveur à une seule requête.
#[derive(Debug, Clone, Default)]
pub struct Reponse {
    pub statut: u16,
    pub type_contenu: Option<String>,
    pub serveur: String,
    /// En-tête `Location`, tel que reçu.
    pub emplacement: Option<Vec<u8>>,
    pub cookies: Vec<String>,
    pub corps: Vec<u8>,
    /// Vrai si la page dépasse la lecture maximale.
    pub coupee: bool,
    pub duree: Duration,
}

impl Reponse {
    /// Un type absent est traité comme du HTML.
    pub fn est_html(&self) -> bool {
        self.type_contenu.as_deref().is_none_or(|t| t.trim().is_empty() || t.to_lowercase().contains("html"))
    }
}

/// Façon de lire une adresse : le vrai réseau, ou une simulation en test.
pub trait Lecteur: Sync {
    /// Lit une adresse, sans suivre de redirection.
    fn lire(&self, url: &Url, cookies: &str, certificat: bool) -> impl Future<Output = Result<Reponse, Echec>> + Send;
    /// Vrai si la connexion du poste marche (B44).
    fn en_ligne(&self) -> impl Future<Output = bool> + Send;
}

/// Une page téléchargée, prête à être jugée.
#[derive(Debug, Clone)]
pub struct Page {
    pub url: Url,
    pub statut: u16,
    pub serveur: String,
    pub type_contenu: Option<String>,
    /// Vide si l'adresse ne mène pas à du HTML.
    pub faits: Option<Faits>,
    pub octets: usize,
    pub coupee: bool,
    pub duree: Duration,
    /// La durée est la meilleure de deux mesures (P3). Sans cela, rien n'est dit de la lenteur.
    pub mesuree_deux_fois: bool,
    /// La page n'a pu être lue qu'en ignorant son certificat.
    pub certificat_refuse: bool,
    /// L'adresse demandée n'existe plus, l'accueil a été lu à la place.
    pub lien_mort: bool,
    /// Le site répond aussi en `https`, sans y envoyer ses visiteurs (P3).
    pub https_possible: bool,
}

#[derive(Debug, Clone)]
pub enum Telechargement {
    SansAdresse,
    Invalide,
    /// L'adresse indiquée est une page de réseau social.
    Social,
    /// Le site renvoie vers un réseau social.
    VersSocial(Url),
    Echec(Echec),
    /// La connexion du poste ne permet pas de conclure.
    Poste {
        hors_ligne: bool,
    },
    /// La page a été reçue, mais l'app n'a pas su la lire.
    Illisible,
    Page(Box<Page>),
}

/// Où mène une adresse, redirections suivies.
pub(crate) struct Arrivee {
    pub url: Url,
    /// Vide : l'arrivée est un réseau social, qui n'est pas appelé.
    pub reponse: Option<Reponse>,
}

fn emplacement(ici: &Url, brut: &[u8]) -> Option<Url> {
    match std::str::from_utf8(brut) {
        Ok(texte) => ici.join(texte.trim()).ok(),
        // Vieux serveurs : octets latin-1, gardés tels quels (B35).
        Err(_) => {
            let octet = |o: &u8| if o.is_ascii() { char::from(*o).to_string() } else { format!("%{o:02X}") };
            ici.join(brut.iter().map(octet).collect::<String>().trim()).ok()
        }
    }
}

/// Suit les redirections, une requête à la fois.
pub(crate) async fn suivre<L: Lecteur>(lecteur: &L, depart: &Url, certificat: bool) -> Result<Arrivee, Echec> {
    let mut url = depart.clone();
    let mut duree = Duration::ZERO;
    // Un site peut poser un cookie puis se rediriger vers lui-même : sans cookie, il tournerait en boucle.
    let mut cookies: Vec<(String, String, String)> = Vec::new();
    let mut deja: HashSet<(String, String)> = HashSet::new();
    for etape in 0..=REDIRECTIONS_MAX {
        if etape > 0 && est_reseau_social(url.as_str()) {
            return Ok(Arrivee { url, reponse: None });
        }
        let domaine = url.host_str().unwrap_or_default().to_string();
        let entete = cookies.iter().filter(|(h, ..)| *h == domaine).map(|(_, n, v)| format!("{n}={v}"));
        let entete = entete.collect::<Vec<_>>().join("; ");
        // La même demande a déjà donné une redirection : la suite serait la même.
        if !deja.insert((url.to_string(), entete.clone())) {
            return Err(Echec::Boucle);
        }
        if duree > SUITE_MAX {
            return Err(Echec::Delai);
        }
        let mut reponse = lecteur.lire(&url, &entete, certificat).await.map_err(|e| match e {
            // Le nom demandé existe, c'est la redirection qui ne mène nulle part.
            Echec::Introuvable if Some(domaine.as_str()) != depart.host_str() => Echec::Connexion,
            autre => autre,
        })?;
        duree += reponse.duree;
        for ligne in &reponse.cookies {
            if let Some((nom, valeur)) = ligne.split(';').next().and_then(|c| c.split_once('=')) {
                let (nom, valeur) = (nom.trim(), valeur.trim());
                cookies.retain(|(h, n, _)| (h.as_str(), n.as_str()) != (domaine.as_str(), nom));
                cookies.push((domaine.clone(), nom.into(), valeur.into()));
            }
        }
        let suite = match (reponse.statut, &reponse.emplacement) {
            (301 | 302 | 303 | 307 | 308, Some(brut)) => emplacement(&url, brut),
            _ => {
                reponse.duree = duree;
                return Ok(Arrivee { url, reponse: Some(reponse) });
            }
        };
        url = suite.filter(est_ouvrable).ok_or(Echec::Connexion)?;
    }
    Err(Echec::Boucle)
}

fn est_ouvrable(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https") && url.host_str().is_some_and(|h| !h.is_empty())
}

/// Lit une adresse `http` ou `https`. Le schéma est facultatif.
pub fn lire_adresse(adresse: &str) -> Option<Url> {
    let complete = if adresse.contains("://") { adresse.to_string() } else { format!("http://{adresse}") };
    Url::parse(&complete).ok().filter(est_ouvrable)
}

/// La même adresse avec ou sans `www.` (B132).
pub(crate) fn variante(url: &Url) -> Option<Url> {
    let Some(Host::Domain(nom)) = url.host() else { return None };
    if !nom.contains('.') {
        return None;
    }
    let autre = nom.strip_prefix("www.").map_or_else(|| format!("www.{nom}"), str::to_string);
    let mut url = url.clone();
    url.set_host(Some(&autre)).ok()?;
    Some(url)
}

fn avec_schema(url: &Url, schema: &str) -> Option<Url> {
    let mut url = url.clone();
    url.set_scheme(schema).ok()?;
    Some(url)
}

/// Une adresse qui a répondu.
struct Trouvee {
    depart: Url,
    arrivee: Arrivee,
    certificat_refuse: bool,
}

impl Trouvee {
    fn est_en_erreur(&self) -> bool {
        self.arrivee.reponse.as_ref().is_some_and(|r| r.statut >= 400 && !regles::est_un_blocage(r.statut, &r.serveur))
    }
}

/// Essaie l'adresse, avec et sans `www.`, dans son schéma puis dans l'autre (B48, B132).
///
/// Au premier passage, toute réponse arrête la recherche. Au second, une erreur laisse sa chance aux autres adresses.
async fn essayer<L: Lecteur>(lecteur: &L, url: &Url, second: bool) -> Result<Trouvee, Echec> {
    let autre_schema = if url.scheme() == "https" { "http" } else { "https" };
    let mut echecs = Vec::new();
    let mut en_erreur: Option<Trouvee> = None;
    let mut noms_absents: Vec<String> = Vec::new();
    for base in [Some(url.clone()), avec_schema(url, autre_schema)].into_iter().flatten() {
        let essais = [Some(base.clone()), variante(&base)].into_iter().flatten();
        let mut a_faire: Vec<(Url, bool)> = essais.map(|u| (u, true)).collect();
        let mut i = 0;
        while let Some((depart, certificat)) = a_faire.get(i).cloned() {
            i += 1;
            // Un nom qui n'existe pas en `https` n'existe pas plus en `http`.
            let nom = depart.host_str().unwrap_or_default().to_string();
            if noms_absents.contains(&nom) {
                continue;
            }
            match suivre(lecteur, &depart, certificat).await {
                Ok(arrivee) => {
                    let trouvee = Trouvee { depart, arrivee, certificat_refuse: !certificat };
                    if !(second && trouvee.est_en_erreur()) {
                        return Ok(trouvee);
                    }
                    en_erreur.get_or_insert(trouvee);
                }
                // La page sera relue sans vérifier son certificat, après l'essai de l'autre adresse (P3).
                Err(Echec::Certificat) if certificat => a_faire.push((depart, false)),
                Err(Echec::Certificat) => echecs.push(Echec::Tls),
                Err(Echec::Local) => return Err(Echec::Local),
                Err(e) => {
                    echecs.push(e);
                    if e == Echec::Introuvable {
                        noms_absents.push(nom);
                    }
                }
            }
        }
    }
    if let Some(trouvee) = en_erreur {
        return Ok(trouvee);
    }
    if echecs.contains(&Echec::DnsPassager) {
        return Err(Echec::DnsPassager);
    }
    // Une des adresses n'a pas répondu à temps : rien ne prouve que le site est cassé (P4).
    if echecs.contains(&Echec::Delai) {
        return Err(Echec::Delai);
    }
    // « Le nom n'existe pas » ne se dit que si aucune des adresses n'existe.
    let premier = echecs.iter().copied().find(|e| *e != Echec::Introuvable);
    Err(premier.or(echecs.first().copied()).unwrap_or(Echec::Connexion))
}

/// Une page qui fait échouer la lecture ne doit pas arrêter les autres (B35).
pub(crate) struct Illisible;

/// Lit la page reçue. Rien si ce n'est pas du HTML.
pub(crate) async fn lire_faits(reponse: &mut Reponse) -> Result<Option<Faits>, Illisible> {
    if !reponse.est_html() {
        return Ok(None);
    }
    let (corps, type_contenu) = (std::mem::take(&mut reponse.corps), reponse.type_contenu.clone());
    let lecture = tokio::task::spawn_blocking(move || Faits::lire(&decoder(&corps, type_contenu.as_deref()))).await;
    lecture.map(Some).map_err(|_| Illisible)
}

/// Accueil du site qui a répondu, s'il ne s'agit pas déjà de lui.
fn accueil(url: &Url) -> Option<Url> {
    let mut accueil = url.clone();
    accueil.set_path("/");
    accueil.set_query(None);
    accueil.set_fragment(None);
    (url.path() != "/" || url.query().is_some()).then_some(accueil)
}

/// Télécharge un site en un passage. Une réponse est toujours rendue, jamais une erreur (B35).
pub async fn telecharger<L: Lecteur>(lecteur: &L, adresse: &str, second: bool) -> Telechargement {
    let adresse = adresse.trim();
    if adresse.is_empty() {
        return Telechargement::SansAdresse;
    }
    let Some(url) = lire_adresse(adresse) else {
        // `ftp://…` a un hôte mais ne s'ouvre pas ; `http://` n'en a pas.
        let autre_schema = Url::parse(adresse).is_ok_and(|u| u.host_str().is_some_and(|h| !h.is_empty()));
        return if autre_schema { Telechargement::Echec(Echec::Connexion) } else { Telechargement::Invalide };
    };
    if est_reseau_social(url.as_str()) {
        return Telechargement::Social;
    }
    match essayer(lecteur, &url, second).await {
        Ok(trouvee) => arriver(lecteur, trouvee).await.unwrap_or(Telechargement::Illisible),
        Err(Echec::Local) => Telechargement::Invalide,
        Err(echec) => {
            // Avant de conclure, vérifier que la panne ne vient pas du poste.
            let en_ligne = lecteur.en_ligne().await;
            if en_ligne && echec != Echec::DnsPassager {
                Telechargement::Echec(echec)
            } else {
                Telechargement::Poste { hors_ligne: !en_ligne }
            }
        }
    }
}

async fn arriver<L: Lecteur>(lecteur: &L, trouvee: Trouvee) -> Result<Telechargement, Illisible> {
    let Trouvee { depart, arrivee, certificat_refuse } = trouvee;
    let mut url = arrivee.url;
    let Some(mut reponse) = arrivee.reponse else {
        return Ok(Telechargement::VersSocial(url));
    };
    let mut lien_mort = false;
    // Page morte, ou fichier au lieu d'une page : l'accueil du même site est essayé.
    if (reponse.statut == 404 || (reponse.statut < 400 && !reponse.est_html()))
        && let Some(accueil) = accueil(&url)
        && let Ok(a) = suivre(lecteur, &accueil, !certificat_refuse).await
    {
        match a.reponse {
            None => return Ok(Telechargement::VersSocial(a.url)),
            Some(r) if r.statut < 400 && r.est_html() => {
                lien_mort = reponse.statut == 404;
                (url, reponse) = (a.url, r);
            }
            Some(_) => {}
        }
    }
    let mut octets = reponse.corps.len();
    let mut faits = lire_faits(&mut reponse).await?;
    for _ in 0..3 {
        let lisible = faits.as_ref().filter(|_| reponse.statut < 400);
        let cible = lisible.and_then(|f| f.redirection_vers(&url).or_else(|| f.secours_vers(&url)));
        let Some(cible) = cible else { break };
        let Ok(suite) = suivre(lecteur, &cible, !certificat_refuse).await else { break };
        let Some(mut r) = suite.reponse else { return Ok(Telechargement::VersSocial(suite.url)) };
        r.duree += reponse.duree;
        (url, reponse) = (suite.url, r);
        octets = reponse.corps.len();
        faits = lire_faits(&mut reponse).await?;
    }
    let mut duree = reponse.duree;
    // Une page lente est mesurée deux fois, la meilleure mesure est gardée (P3).
    let mut mesuree_deux_fois = false;
    let a_mesurer = if lien_mort { &url } else { &depart };
    if duree > regles::LENT
        && let Ok(Arrivee { reponse: Some(r), .. }) = suivre(lecteur, a_mesurer, !certificat_refuse).await
        && r.statut < 400
    {
        duree = duree.min(r.duree);
        mesuree_deux_fois = true;
    }
    let https_possible =
        url.scheme() == "http" && reponse.statut < 400 && faits.is_some() && repond_en_https(lecteur, &url).await;
    Ok(Telechargement::Page(Box::new(Page {
        statut: reponse.statut,
        serveur: reponse.serveur,
        type_contenu: reponse.type_contenu,
        faits,
        octets,
        coupee: reponse.coupee,
        duree,
        mesuree_deux_fois,
        certificat_refuse: certificat_refuse && url.scheme() == "https",
        lien_mort,
        https_possible,
        url,
    })))
}

/// Vrai si le site s'affiche aussi en `https`, avec un certificat valide et sans revenir en `http` (B48).
async fn repond_en_https<L: Lecteur>(lecteur: &L, url: &Url) -> bool {
    let Some(sure) = avec_schema(url, "https") else { return false };
    for essai in [Some(sure.clone()), variante(&sure)].into_iter().flatten() {
        if let Ok(Arrivee { url, reponse: Some(mut r) }) = suivre(lecteur, &essai, true).await
            && url.scheme() == "https"
            && r.statut < 400
        {
            let faits = lire_faits(&mut r).await;
            return faits.is_ok_and(|f| f.is_some_and(|f| !f.est_blanche() && !regles::n_affiche_plus_de_site(&f)));
        }
    }
    false
}

/// Lecture par le vrai réseau.
pub struct LecteurWeb<'a> {
    reseau: &'a Reseau,
    delai: Duration,
    places: Semaphore,
    temoins: [String; 2],
    /// Quand la connexion a été vue en marche ou en panne pour la dernière fois.
    connexion: Mutex<Option<(Instant, bool)>>,
}

impl<'a> LecteurWeb<'a> {
    pub fn nouveau(reseau: &'a Reseau, reglages: &Reglages) -> Self {
        let services = &reglages.services;
        Self {
            reseau,
            delai: Duration::from_secs_f64(reglages.analyse.timeout_site_s.clamp(0.1, 120.0)),
            places: Semaphore::new(reglages.analyse.concurrence.max(1)),
            temoins: [services.nominatim(), services.geofabrik()].map(|a| hote(a).unwrap_or_default()),
            connexion: Mutex::new(None),
        }
    }

    fn noter_connexion(&self, marche: bool) {
        *self.connexion.lock().unwrap_or_else(PoisonError::into_inner) = Some((Instant::now(), marche));
    }

    async fn recevoir(&self, url: &Url, cookies: &str, certificat: bool) -> Result<Reponse, Echec> {
        let client = if certificat { &self.reseau.sites } else { &self.reseau.sites_sans_certificat };
        let debut = Instant::now();
        let mut requete = client
            .get(url.clone())
            .header("Accept", "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8")
            .header("Accept-Language", "fr-FR,fr;q=0.9");
        if !cookies.is_empty() {
            requete = requete.header("Cookie", cookies);
        }
        let attente = |_| Echec::Delai;
        let mut recue =
            tokio::time::timeout(self.delai, requete.send()).await.map_err(attente)?.map_err(|e| classer(&e))?;
        let texte = |nom: &str| recue.headers().get(nom).map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned());
        let cookies = recue.headers().get_all("set-cookie").iter();
        let mut reponse = Reponse {
            statut: recue.status().as_u16(),
            type_contenu: texte("content-type"),
            serveur: texte("server").unwrap_or_default(),
            emplacement: recue.headers().get("location").map(|v| v.as_bytes().to_vec()),
            cookies: cookies.map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned()).collect(),
            ..Reponse::default()
        };
        // Le corps d'une redirection ou d'un fichier n'est pas téléchargé (B136).
        let redirige = reponse.emplacement.is_some() && (300..400).contains(&reponse.statut);
        while reponse.est_html() && !redirige {
            let suite = tokio::time::timeout(self.delai, recue.chunk()).await.map_err(attente)?;
            let Some(morceau) = suite.map_err(|e| classer(&e))? else { break };
            reponse.corps.extend_from_slice(&morceau);
            if reponse.corps.len() > LECTURE_MAX {
                reponse.corps.truncate(LECTURE_MAX);
                reponse.coupee = true;
                break;
            }
        }
        reponse.duree = debut.elapsed();
        Ok(reponse)
    }
}

impl Lecteur for LecteurWeb<'_> {
    async fn lire(&self, url: &Url, cookies: &str, certificat: bool) -> Result<Reponse, Echec> {
        // Le nom est résolu avant de prendre une place et de lancer le chronomètre.
        let ip = match url.host() {
            Some(Host::Domain(nom)) => {
                self.reseau.resolveur.resoudre(nom).await?;
                None
            }
            Some(Host::Ipv4(ip)) => Some(ip.into()),
            Some(Host::Ipv6(ip)) => Some(ip.into()),
            None => return Err(Echec::Connexion),
        };
        if self.reseau.resolveur.refuse_local() && ip.is_some_and(est_locale) {
            return Err(Echec::Local);
        }
        let _place = self.places.acquire().await.map_err(|_| Echec::Connexion)?;
        // Un serveur qui répond au compte-gouttes est coupé (B136).
        let lecture = tokio::time::timeout(self.delai * 2, self.recevoir(url, cookies, certificat)).await;
        let resultat = lecture.unwrap_or(Err(Echec::Delai));
        if resultat.is_ok() {
            self.noter_connexion(true);
        }
        resultat
    }

    async fn en_ligne(&self) -> bool {
        let connu = *self.connexion.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((quand, marche)) = connu
            // Moins que la pause entre deux essais : le second est toujours revérifié.
            && quand.elapsed() < Duration::from_secs(2)
        {
            return marche;
        }
        let mut marche = false;
        for nom in &self.temoins {
            // Ouvrir une connexion, sans rien demander : le nom seul peut venir du cache du système.
            let essai = async {
                let mut adresse = *self.reseau.resolveur.resoudre(nom).await.ok()?.first()?;
                if adresse.port() == 0 {
                    adresse.set_port(443);
                }
                tokio::net::TcpStream::connect(adresse).await.ok()
            };
            if tokio::time::timeout(Duration::from_secs(6), essai).await.is_ok_and(|c| c.is_some()) {
                marche = true;
                break;
            }
        }
        self.noter_connexion(marche);
        marche
    }
}

impl From<EchecNom> for Echec {
    fn from(e: EchecNom) -> Self {
        match e {
            EchecNom::Introuvable => Self::Introuvable,
            EchecNom::Passager => Self::DnsPassager,
            EchecNom::Local => Self::Local,
        }
    }
}

/// L'erreur TLS cachée dans une erreur. Une erreur d'entrée-sortie en contient souvent une autre, parfois sur deux
/// étages, sans la donner pour source.
fn erreur_tls<'a>(e: &'a (dyn std::error::Error + 'static)) -> Option<&'a rustls::Error> {
    let mut fond = e;
    while let Some(interne) = fond.downcast_ref::<std::io::Error>().and_then(std::io::Error::get_ref) {
        fond = interne;
    }
    fond.downcast_ref()
}

/// Range une erreur réseau. La cause est au fond de la chaîne d'erreurs.
fn classer(e: &reqwest::Error) -> Echec {
    let mut poignee_de_main = false;
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(e);
    while let Some(s) = source {
        if let Some(nom) = s.downcast_ref::<EchecNom>() {
            return (*nom).into();
        }
        poignee_de_main |= s.to_string().contains("handshake");
        if let Some(tls) = erreur_tls(s) {
            return if matches!(tls, rustls::Error::InvalidCertificate(_)) { Echec::Certificat } else { Echec::Tls };
        }
        source = s.source();
    }
    if e.is_timeout() {
        Echec::Delai
    } else if poignee_de_main {
        Echec::Tls
    } else {
        Echec::Connexion
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::Arc;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;
    use crate::essais::{self, Serveur};

    /// Un réseau écrit par le test : adresse et vérification du certificat donnent une réponse.
    struct Faux<F> {
        repondre: F,
        demandees: Mutex<Vec<String>>,
        en_ligne: bool,
    }

    fn faux<F: Fn(&str, bool) -> Result<Reponse, Echec> + Sync>(repondre: F) -> Faux<F> {
        Faux { repondre, demandees: Mutex::default(), en_ligne: true }
    }

    impl<F> Faux<F> {
        fn demandees(&self) -> Vec<String> {
            self.demandees.lock().unwrap().clone()
        }
    }

    impl<F: Fn(&str, bool) -> Result<Reponse, Echec> + Sync> Lecteur for Faux<F> {
        async fn lire(&self, url: &Url, _cookies: &str, certificat: bool) -> Result<Reponse, Echec> {
            self.demandees.lock().unwrap().push(url.to_string());
            (self.repondre)(url.as_str(), certificat)
        }

        async fn en_ligne(&self) -> bool {
            self.en_ligne
        }
    }

    fn html(texte: &str) -> Result<Reponse, Echec> {
        Ok(Reponse { statut: 200, corps: format!("<title>Essai</title><p>{texte}</p>").into(), ..Reponse::default() })
    }

    fn statut(statut: u16) -> Result<Reponse, Echec> {
        Ok(Reponse { statut, ..Reponse::default() })
    }

    fn vers(adresse: &[u8]) -> Result<Reponse, Echec> {
        Ok(Reponse { statut: 301, emplacement: Some(adresse.into()), ..Reponse::default() })
    }

    fn page(t: Telechargement) -> Page {
        match t {
            Telechargement::Page(page) => *page,
            autre => panic!("{autre:?}"),
        }
    }

    #[tokio::test]
    async fn b35_une_redirection_illisible_n_est_pas_une_panne_de_l_app() {
        let f = faux(|u, _| if u == "https://a.test/" { vers(b"/pr\xe9sentation.html") } else { html("bonjour") });
        assert_eq!(page(telecharger(&f, "https://a.test", false).await).url.path(), "/pr%E9sentation.html");
        for mauvaise in [&b"http://["[..], b"javascript:alert(1)", b"http://", b"\xff\xfe"] {
            let f = faux(|u, _| if u.contains("%FF") { Err(Echec::Connexion) } else { vers(mauvaise) });
            assert!(matches!(telecharger(&f, "https://a.test", false).await, Telechargement::Echec(_)));
        }
    }

    #[tokio::test]
    async fn b44_une_panne_du_poste_n_est_pas_une_panne_du_site() {
        let refus = |_: &str, _| Err(Echec::Connexion);
        assert!(matches!(telecharger(&faux(refus), "a.test", false).await, Telechargement::Echec(Echec::Connexion)));
        let coupe = Faux { en_ligne: false, ..faux(refus) };
        assert!(matches!(telecharger(&coupe, "a.test", false).await, Telechargement::Poste { hors_ligne: true }));
        // Le nom ne se résout pas, mais Internet marche : on ne sait rien de ce site.
        let dns = faux(|_: &str, _| Err(Echec::DnsPassager));
        assert!(matches!(telecharger(&dns, "a.test", false).await, Telechargement::Poste { hors_ligne: false }));
    }

    #[tokio::test]
    async fn b44_l_etat_de_la_connexion_vient_d_une_vraie_connexion() {
        let serveur = Serveur::nouveau(|_| essais::Reponse::html("x")).await;
        let reglages = Reglages::default();
        let seul = Reseau::d_essai(&[]);
        assert!(!LecteurWeb::nouveau(&seul, &reglages).en_ligne().await);
        let relie = Reseau::d_essai(&[("nominatim.openstreetmap.org", serveur.adresse)]);
        assert!(LecteurWeb::nouveau(&relie, &reglages).en_ligne().await);
    }

    #[tokio::test]
    async fn b48_le_site_securise_est_cherche_avant_d_etre_dit_absent() {
        let deux = faux(|_: &str, _| html("bonjour"));
        let p = page(telecharger(&deux, "http://a.test/", false).await);
        assert_eq!((p.url.scheme(), p.https_possible), ("http", true));
        let ramene = faux(|u: &str, _| if u.starts_with("https") { vers(b"http://a.test/") } else { html("x") });
        assert!(!page(telecharger(&ramene, "http://a.test/", false).await).https_possible);
        let sans_certificat =
            faux(|u: &str, _| if u.starts_with("https") { Err(Echec::Certificat) } else { html("x") });
        assert!(!page(telecharger(&sans_certificat, "http://a.test/", false).await).https_possible);
        let ferme = faux(|u: &str, _| if u.starts_with("https") { html("x") } else { Err(Echec::Connexion) });
        assert_eq!(page(telecharger(&ferme, "http://a.test/", false).await).url.as_str(), "https://a.test/");
        // La version sécurisée affiche la page par défaut de l'hébergeur : ce n'est pas le site.
        let defaut = faux(|u: &str, _| html(if u.starts_with("https") { "It works!" } else { "bonjour" }));
        assert!(!page(telecharger(&defaut, "http://a.test/", false).await).https_possible);
    }

    #[tokio::test]
    async fn b131_un_renvoi_vers_un_reseau_social_n_appelle_pas_le_reseau_social() {
        let f = faux(|u: &str, _| if u.contains("facebook") { statut(400) } else { vers(b"https://facebook.com/a") });
        assert!(matches!(telecharger(&f, "https://a.test", false).await, Telechargement::VersSocial(_)));
        assert_eq!(f.demandees(), ["https://a.test/"]);
    }

    #[tokio::test]
    async fn b132_toutes_les_ecritures_de_l_adresse_sont_essayees() {
        let muet = faux(|_: &str, _| Err(Echec::Connexion));
        telecharger(&muet, "HTTP://WWW.A.test/menu", false).await;
        assert_eq!(
            muet.demandees(),
            ["http://www.a.test/menu", "http://a.test/menu", "https://www.a.test/menu", "https://a.test/menu"]
        );
        let ip = faux(|_: &str, _| Err(Echec::Connexion));
        telecharger(&ip, "http://93.184.215.14/", false).await;
        assert_eq!(ip.demandees(), ["http://93.184.215.14/", "https://93.184.215.14/"]);
        // L'accueil essayé est celui de l'adresse qui a répondu.
        let morte = faux(|u: &str, _| match u {
            "https://www.a.test/x" => statut(404),
            "https://www.a.test/" => html("bonjour"),
            _ => Err(Echec::Connexion),
        });
        let p = page(telecharger(&morte, "https://a.test/x", false).await);
        assert_eq!((p.url.as_str(), p.lien_mort), ("https://www.a.test/", true));
    }

    #[tokio::test]
    async fn p3_le_certificat_n_est_mis_en_cause_qu_apres_l_autre_adresse() {
        let www = faux(|u: &str, _| if u.contains("www") { html("x") } else { Err(Echec::Certificat) });
        let p = page(telecharger(&www, "https://a.test", false).await);
        assert_eq!((p.url.host_str(), p.certificat_refuse), (Some("www.a.test"), false));
        let aucun = faux(|_: &str, verifie| if verifie { Err(Echec::Certificat) } else { html("x") });
        let p = page(telecharger(&aucun, "https://a.test", false).await);
        assert_eq!((p.url.host_str(), p.certificat_refuse), (Some("a.test"), true));
    }

    #[tokio::test]
    async fn p4_un_fichier_laisse_place_a_l_accueil() {
        let f = faux(|u: &str, _| {
            let pdf = Reponse { statut: 200, type_contenu: Some("application/pdf".into()), ..Reponse::default() };
            if u.ends_with(".pdf") { Ok(pdf) } else { html("bonjour") }
        });
        let p = page(telecharger(&f, "https://a.test/carte.pdf", false).await);
        assert_eq!((p.url.path(), p.lien_mort, p.faits.is_some()), ("/", false, true));
    }

    #[tokio::test]
    async fn adresses_que_l_app_ne_peut_pas_ouvrir() {
        let f = faux(|_: &str, _| html("x"));
        for (adresse, attendu) in [
            ("", "SansAdresse"),
            ("http://", "Invalide"),
            ("file:///c:/a.html", "Invalide"),
            ("http://a b/", "Invalide"),
            ("ftp://a.test/", "Echec(Connexion)"),
            ("instagram.com/a", "Social"),
        ] {
            assert_eq!(format!("{:?}", telecharger(&f, adresse, false).await), attendu, "{adresse}");
        }
        assert!(f.demandees().is_empty());
    }

    #[tokio::test]
    async fn redirections_par_le_vrai_client() {
        let serveur = Serveur::nouveau(|q| match (q.hote(), q.chemin.as_str()) {
            // Le site pose un cookie, puis renvoie sur la même adresse.
            ("cookie.test", _) if !q.entetes.contains_key("cookie") => {
                essais::Reponse::redirection(302, "/").entete("Set-Cookie", "vu=1; Path=/; HttpOnly")
            }
            ("boucle.test", _) => essais::Reponse::redirection(302, "/"),
            // Celui-ci change de cookie à chaque fois.
            ("compteur.test", _) => essais::Reponse::redirection(302, "/").entete(
                "Set-Cookie",
                &format!("n={}", q.entetes.get("cookie").map_or(0, |c| c[2..].parse::<u32>().unwrap() + 1)),
            ),
            ("relatif.test", "/") => essais::Reponse::redirection(301, "fr/accueil"),
            _ => essais::Reponse::html("<p>bonjour</p>"),
        })
        .await;
        let a = serveur.adresse;
        let noms = ["cookie.test", "boucle.test", "compteur.test", "relatif.test", "nominatim.openstreetmap.org"]
            .map(|n| (n, a));
        let (reseau, reglages) = (Reseau::d_essai(&noms), Reglages::default());
        let lecteur = LecteurWeb::nouveau(&reseau, &reglages);
        assert_eq!(page(telecharger(&lecteur, "http://cookie.test", false).await).statut, 200);
        assert_eq!(page(telecharger(&lecteur, "http://relatif.test", false).await).url.path(), "/fr/accueil");
        for (nom, requetes) in [("boucle.test", 1), ("compteur.test", REDIRECTIONS_MAX + 1)] {
            serveur.vider();
            let boucle = telecharger(&lecteur, &format!("http://{nom}"), false).await;
            assert!(matches!(boucle, Telechargement::Echec(Echec::Boucle)), "{boucle:?}");
            assert_eq!(serveur.recues().len(), requetes, "{nom}");
        }
    }

    #[tokio::test]
    async fn b136_un_serveur_au_compte_gouttes_est_coupe() {
        let prise = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let adresse = prise.local_addr().unwrap();
        let goutte = tokio::spawn(async move {
            while let Ok((mut flux, _)) = prise.accept().await {
                tokio::spawn(async move {
                    let _ = flux.read(&mut [0; 4096]).await;
                    let _ = flux.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\n").await;
                    while flux.write_all(b"a").await.is_ok() {
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                });
            }
        });
        let reseau = Reseau::d_essai(&[("lent.test", adresse)]);
        let mut reglages = Reglages::default();
        reglages.analyse.timeout_site_s = 0.3;
        let lecteur = LecteurWeb::nouveau(&reseau, &reglages);
        let debut = Instant::now();
        let echec = lecteur.lire(&"http://lent.test".parse().unwrap(), "", true).await.unwrap_err();
        assert_eq!(echec, Echec::Delai);
        assert!(debut.elapsed() < Duration::from_secs(2), "{:?}", debut.elapsed());
        goutte.abort();
    }

    #[tokio::test]
    async fn b136_une_page_compressee_enorme_est_coupee() {
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        for _ in 0..40 {
            gzip.write_all(&vec![b' '; 1_000_000]).unwrap();
        }
        let bombe = Arc::new(gzip.finish().unwrap());
        assert!(bombe.len() < 100_000);
        let serveur =
            Serveur::nouveau(move |_| essais::Reponse::html(bombe.as_ref().clone()).entete("Content-Encoding", "gzip"))
                .await;
        let (reseau, reglages) = (Reseau::d_essai(&[("a.test", serveur.adresse)]), Reglages::default());
        let lecteur = LecteurWeb::nouveau(&reseau, &reglages);
        let r = lecteur.lire(&"http://a.test".parse().unwrap(), "", true).await.unwrap();
        assert_eq!((r.corps.len(), r.coupee), (LECTURE_MAX, true));
    }

    #[tokio::test]
    async fn b137_le_reseau_local_est_refuse_a_chaque_saut() {
        let interne = Serveur::nouveau(|_| essais::Reponse::html("box internet")).await;
        let cible = interne.url();
        let public = Serveur::nouveau(move |_| essais::Reponse::redirection(302, &cible)).await;
        // Le vrai réseau de l'app, avec un nom public simulé.
        let (reseau, reglages) = (Reseau::nouveau().unwrap(), Reglages::default());
        reseau.resolveur.fixer("a.test", public.adresse);
        let lecteur = LecteurWeb::nouveau(&reseau, &reglages);
        for adresse in [&interne.url(), "http://192.168.1.1/", "http://[::1]/", "http://2130706433/", "http://a.test/"]
        {
            let recu = telecharger(&lecteur, adresse, false).await;
            assert!(matches!(recu, Telechargement::Invalide), "{adresse} : {recu:?}");
        }
        assert_eq!((interne.recues().len(), public.recues().len()), (0, 1));
    }

    #[test]
    fn l_erreur_de_certificat_est_trouvee_au_fond() {
        use std::io::{Error, ErrorKind};
        let tls = rustls::Error::InvalidCertificate(rustls::CertificateError::Expired);
        let e = Error::other(Error::new(ErrorKind::InvalidData, tls));
        assert!(matches!(erreur_tls(&e), Some(rustls::Error::InvalidCertificate(_))));
        assert!(erreur_tls(&Error::other("autre")).is_none());
    }

    /// À lancer à la main : `cargo test -p prospection-core certificats_reels -- --ignored`.
    #[tokio::test]
    #[ignore = "lit des sites publics"]
    async fn certificats_reels() {
        let (reseau, reglages) = (Reseau::nouveau().unwrap(), Reglages::default());
        let lecteur = LecteurWeb::nouveau(&reseau, &reglages);
        assert!(lecteur.en_ligne().await);
        for (hote, attendu) in [
            ("expired.badssl.com", Err(Echec::Certificat)),
            ("self-signed.badssl.com", Err(Echec::Certificat)),
            ("wrong.host.badssl.com", Err(Echec::Certificat)),
            // Windows va chercher lui-même le certificat intermédiaire, comme Chrome et Edge.
            #[cfg(windows)]
            ("incomplete-chain.badssl.com", Ok(200)),
            ("sha256.badssl.com", Ok(200)),
            ("nom-qui-n-existe-pas.invalid", Err(Echec::Introuvable)),
        ] {
            let url = format!("https://{hote}/").parse().unwrap();
            let recu = lecteur.lire(&url, "", true).await.map(|r| r.statut);
            println!("{hote} : {recu:?}");
            assert_eq!(recu, attendu, "{hote}");
        }
        let sans = lecteur.lire(&"https://expired.badssl.com/".parse().unwrap(), "", false).await;
        assert_eq!(sans.unwrap().statut, 200);
    }

    /// Répond avec les durées données, l'une après l'autre. Une durée nulle est une panne.
    struct Chronometre(Mutex<Vec<u64>>);

    impl Lecteur for Chronometre {
        async fn lire(&self, _: &Url, _: &str, _: bool) -> Result<Reponse, Echec> {
            match self.0.lock().unwrap().remove(0) {
                0 => Err(Echec::Delai),
                s => Ok(Reponse {
                    statut: 200,
                    corps: b"<p>Bonjour</p>".to_vec(),
                    duree: Duration::from_secs(s),
                    ..Reponse::default()
                }),
            }
        }

        async fn en_ligne(&self) -> bool {
            true
        }
    }

    #[tokio::test]
    async fn p3_la_meilleure_de_deux_mesures_compte() {
        for (durees, attendue, deux_fois) in
            [(vec![7, 4], 4, true), (vec![4, 9], 4, true), (vec![7, 0], 7, false), (vec![2], 2, false)]
        {
            let lecteur = Chronometre(Mutex::new(durees.clone()));
            let p = page(telecharger(&lecteur, "https://a.test", false).await);
            assert_eq!((p.duree.as_secs(), p.mesuree_deux_fois), (attendue, deux_fois), "{durees:?}");
        }
    }
}
