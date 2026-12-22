//! Accès au réseau : en-tête User-Agent, résolution des noms, politesse par hébergeur.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use tokio::sync::{OwnedMutexGuard, Semaphore};
use tokio::time::Instant;

use crate::{Erreur, NOM_APP, Res, VERSION};

/// Plus de 8 résolutions à la fois donnent de faux « serveur introuvable » sous Windows (P4).
const RESOLUTIONS: usize = 8;

/// `ProspectionCommerces/2.0`, avec le contact de l'utilisateur pour Nominatim et Overpass seulement (OSM-1).
pub fn user_agent(contact: Option<&str>) -> String {
    let courte = VERSION.rsplit_once('.').map_or(VERSION, |(v, _)| v);
    let base = format!("{NOM_APP}/{courte}");
    // Un en-tête est en ASCII : les accents sont retirés, le reste est ignoré (B117).
    let propre: String = contact
        .map(|c| c.nfd_ascii())
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii() && !c.is_ascii_control() && !matches!(c, '(' | ')'))
        .collect();
    if propre.trim().is_empty() { base } else { format!("{base} (contact: {})", propre.trim()) }
}

trait SansAccent {
    fn nfd_ascii(&self) -> String;
}

impl SansAccent for str {
    fn nfd_ascii(&self) -> String {
        use unicode_normalization::UnicodeNormalization;
        self.nfd().filter(char::is_ascii).collect()
    }
}

/// Résout les noms, peu à la fois. Peut refuser les adresses du réseau local (B137).
pub struct Resolveur {
    places: Semaphore,
    /// Noms fixés, pour les tests.
    fixes: Mutex<HashMap<String, SocketAddr>>,
    refuser_local: bool,
}

/// Pourquoi un nom n'a pas donné d'adresse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EchecNom {
    /// Le nom n'existe pas.
    #[error("nom introuvable")]
    Introuvable,
    /// Le service de noms n'a pas répondu : cela ne dit rien du site.
    #[error("résolution impossible pour le moment")]
    Passager,
    /// L'adresse est celle d'un appareil du réseau local.
    #[error("adresse du réseau local")]
    Local,
}

impl Resolveur {
    pub fn nouveau(refuser_local: bool) -> Self {
        Self { places: Semaphore::new(RESOLUTIONS), fixes: Mutex::new(HashMap::new()), refuser_local }
    }

    /// Vrai si les adresses du réseau local sont refusées. Une adresse IP écrite dans un lien ne passe pas par ici :
    /// c'est à l'appelant de la vérifier avec [`est_locale`].
    pub fn refuse_local(&self) -> bool {
        self.refuser_local
    }

    /// Fait répondre un serveur de test à ce nom, quel que soit le port demandé.
    pub fn fixer(&self, nom: &str, adresse: SocketAddr) {
        self.fixes.lock().unwrap_or_else(PoisonError::into_inner).insert(nom.to_lowercase(), adresse);
    }

    /// En test, un nom non fixé n'existe pas : aucune requête ne sort du poste.
    fn fixe(&self, nom: &str) -> Option<Result<SocketAddr, EchecNom>> {
        let fixes = self.fixes.lock().unwrap_or_else(PoisonError::into_inner);
        if fixes.is_empty() {
            return None;
        }
        Some(fixes.get(&nom.to_lowercase()).copied().ok_or(EchecNom::Introuvable))
    }

    pub async fn resoudre(&self, nom: &str) -> Result<Vec<SocketAddr>, EchecNom> {
        if let Some(fixe) = self.fixe(nom) {
            return fixe.map(|a| vec![a]);
        }
        let _place = self.places.acquire().await.map_err(|_| EchecNom::Passager)?;
        let adresses: Vec<SocketAddr> = match tokio::net::lookup_host((nom, 0)).await {
            Ok(liste) => liste.collect(),
            // 11001 : le nom n'existe pas ; 11004 : il existe, sans adresse. Les autres codes sont passagers.
            Err(e) if matches!(e.raw_os_error(), Some(11001 | 11004 | 8 | -2 | -5)) => {
                return Err(EchecNom::Introuvable);
            }
            Err(e) if e.to_string().contains("not known") || e.to_string().contains("No such host") => {
                return Err(EchecNom::Introuvable);
            }
            Err(_) => return Err(EchecNom::Passager),
        };
        if adresses.is_empty() {
            return Err(EchecNom::Introuvable);
        }
        if self.refuser_local && adresses.iter().any(|a| est_locale(a.ip())) {
            return Err(EchecNom::Local);
        }
        Ok(adresses)
    }
}

/// Adresses du poste, du réseau local ou réservées : aucun site de commerce n'y est.
pub fn est_locale(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_multicast()
                || a == 0
                || a >= 240
                || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => est_locale(IpAddr::V4(v4)),
            None => {
                let debut = v6.segments()[0];
                v6.is_loopback()
                    || v6.is_unspecified()
                    || v6.is_multicast()
                    || (debut & 0xfe00) == 0xfc00
                    || (debut & 0xffc0) == 0xfe80
            }
        },
    }
}

/// Le même résolveur, vu par `reqwest`.
#[derive(Clone)]
struct PourReqwest(Arc<Resolveur>);

impl Resolve for PourReqwest {
    fn resolve(&self, nom: Name) -> Resolving {
        let resolveur = self.0.clone();
        Box::pin(async move {
            let adresses = resolveur.resoudre(nom.as_str()).await?;
            Ok(Box::new(adresses.into_iter()) as Addrs)
        })
    }
}

/// Fin de la dernière requête chez un hébergeur.
type Dernier = Arc<tokio::sync::Mutex<Option<Instant>>>;

/// Une requête à la fois par hébergeur, avec une pause entre deux. Les autres hébergeurs n'attendent pas.
#[derive(Clone, Default)]
pub struct Politesse {
    hotes: Arc<Mutex<HashMap<String, Dernier>>>,
}

/// Tour de parole chez un hébergeur. La pause commence quand il est rendu.
pub struct Tour(OwnedMutexGuard<Option<Instant>>);

impl Drop for Tour {
    fn drop(&mut self) {
        *self.0 = Some(Instant::now());
    }
}

impl Politesse {
    pub async fn tour(&self, hote: &str, pause: Duration) -> Tour {
        let verrou = {
            let mut hotes = self.hotes.lock().unwrap_or_else(PoisonError::into_inner);
            hotes.entry(domaine_enregistrable(hote)).or_default().clone()
        };
        let garde = verrou.lock_owned().await;
        if let Some(dernier) = *garde {
            tokio::time::sleep_until(dernier + pause).await;
        }
        Tour(garde)
    }
}

/// `www.boutique.exemple.co.uk` donne `exemple.co.uk`. Liste courte des suffixes à deux étages courants :
/// une erreur fait seulement attendre un peu trop, ou pas assez, entre deux requêtes.
pub fn domaine_enregistrable(hote: &str) -> String {
    const DOUBLES: [&str; 14] = [
        "co.uk", "org.uk", "com.au", "co.nz", "com.br", "co.jp", "asso.fr", "com.fr", "gouv.fr", "nom.fr", "tm.fr",
        "co.za", "com.tr", "com.mx",
    ];
    let hote = hote.trim_end_matches('.').to_lowercase();
    if hote.parse::<IpAddr>().is_ok() {
        return hote;
    }
    let parties: Vec<&str> = hote.split('.').collect();
    let double = parties.len() >= 2 && DOUBLES.contains(&parties[parties.len() - 2..].join(".").as_str());
    let garde = if double { 3 } else { 2 };
    parties[parties.len().saturating_sub(garde)..].join(".")
}

/// Clients HTTP de l'app.
#[derive(Clone)]
pub struct Reseau {
    pub resolveur: Arc<Resolveur>,
    /// Sites des commerces : pas de redirection automatique, pas de réseau local.
    pub sites: reqwest::Client,
    /// Les mêmes sites, sans vérifier leur certificat : pour juger une page que les navigateurs signalent.
    pub sites_sans_certificat: reqwest::Client,
    /// Services : Notion, Anthropic, Nominatim, Geofabrik, tuiles.
    pub services: reqwest::Client,
    pub politesse: Politesse,
}

impl Reseau {
    pub fn nouveau() -> Res<Self> {
        Self::construire(Resolveur::nouveau(true))
    }

    /// Réseau fermé : seuls les noms fixés répondent, `127.0.0.1` est permis.
    #[cfg(any(test, feature = "essais"))]
    pub fn d_essai(noms: &[(&str, SocketAddr)]) -> Self {
        let resolveur = Resolveur::nouveau(false);
        resolveur.fixer("rien.invalid", SocketAddr::from(([127, 0, 0, 1], 9)));
        for (nom, adresse) in noms {
            resolveur.fixer(nom, *adresse);
        }
        Self::construire(resolveur).expect("client HTTP")
    }

    fn construire(resolveur: Resolveur) -> Res<Self> {
        let resolveur = Arc::new(resolveur);
        let commun = || {
            reqwest::Client::builder()
                .user_agent(user_agent(None))
                .dns_resolver(PourReqwest(resolveur.clone()))
                .no_proxy_en_essai()
                .connect_timeout(Duration::from_secs(10))
        };
        let erreur = |e: reqwest::Error| Erreur::interne(format!("Le réseau n'a pas pu être préparé : {e}"));
        let sites = || commun().redirect(reqwest::redirect::Policy::none()).pool_max_idle_per_host(1);
        Ok(Self {
            sites: sites().build().map_err(erreur)?,
            sites_sans_certificat: sites().tls_danger_accept_invalid_certs(true).build().map_err(erreur)?,
            services: commun().redirect(reqwest::redirect::Policy::limited(5)).build().map_err(erreur)?,
            resolveur,
            politesse: Politesse::default(),
        })
    }
}

trait SansMandataire {
    fn no_proxy_en_essai(self) -> Self;
}

impl SansMandataire for reqwest::ClientBuilder {
    /// En test, un mandataire du poste détournerait les requêtes vers `127.0.0.1`.
    fn no_proxy_en_essai(self) -> Self {
        if cfg!(any(test, feature = "essais")) { self.no_proxy() } else { self }
    }
}

/// Cause d'un échec réseau, en français, sans l'adresse complète (elle peut contenir une clé).
pub fn cause(e: &reqwest::Error) -> String {
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(e);
    while let Some(s) = source {
        if let Some(nom) = s.downcast_ref::<EchecNom>() {
            return nom.to_string();
        }
        source = s.source();
    }
    if e.is_timeout() {
        "délai dépassé".into()
    } else if e.is_connect() {
        "connexion impossible".into()
    } else if e.is_decode() || e.is_body() {
        "réponse illisible".into()
    } else {
        "échange interrompu".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b117_b118_osm1_user_agent() {
        assert_eq!(user_agent(None), "ProspectionCommerces/2.0");
        assert_eq!(user_agent(Some("a@exemple.test")), "ProspectionCommerces/2.0 (contact: a@exemple.test)");
        assert_eq!(user_agent(Some("Éric\n→ a@b.test")), "ProspectionCommerces/2.0 (contact: Eric a@b.test)");
        assert_eq!(user_agent(Some("→")), "ProspectionCommerces/2.0");
    }

    #[test]
    fn b137_adresses_du_reseau_local() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "192.168.1.1",
            "172.16.0.1",
            "169.254.169.254",
            "0.0.0.0",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:10.0.0.1",
            "100.64.0.1",
        ] {
            assert!(est_locale(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "93.184.215.14", "2606:4700::1111"] {
            assert!(!est_locale(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn domaines() {
        for (hote, attendu) in
            [("www.a.fr", "a.fr"), ("a.b.co.uk", "b.co.uk"), ("a.fr", "a.fr"), ("10.0.0.1", "10.0.0.1")]
        {
            assert_eq!(domaine_enregistrable(hote), attendu);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn la_politesse_vaut_par_hebergeur() {
        let politesse = Politesse::default();
        let pause = Duration::from_secs(2);
        let debut = Instant::now();
        drop(politesse.tour("www.a.fr", pause).await);
        drop(politesse.tour("b.fr", pause).await);
        assert_eq!(debut.elapsed(), Duration::ZERO);
        drop(politesse.tour("a.fr", pause).await);
        assert_eq!(debut.elapsed(), pause);
    }
}
