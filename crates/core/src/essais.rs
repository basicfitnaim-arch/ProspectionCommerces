//! Serveur HTTP simulé pour les tests et les mesures. Il n'écoute que sur `127.0.0.1`.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio::time::Instant;

#[derive(Debug, Clone)]
pub struct Requete {
    pub methode: String,
    /// Chemin et paramètres, par exemple `/search?q=lyon`.
    pub chemin: String,
    /// Noms en minuscules.
    pub entetes: BTreeMap<String, String>,
    pub corps: Vec<u8>,
    pub recue_a: Instant,
}

impl Requete {
    pub fn hote(&self) -> &str {
        self.entetes.get("host").map_or("", String::as_str)
    }

    pub fn texte(&self) -> String {
        String::from_utf8_lossy(&self.corps).into_owned()
    }

    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.corps).unwrap_or(serde_json::Value::Null)
    }
}

#[derive(Debug, Clone)]
pub struct Reponse {
    pub statut: u16,
    pub entetes: Vec<(String, String)>,
    pub corps: Vec<u8>,
    /// Attente avant de répondre.
    pub delai: Duration,
    /// Ferme la connexion sans répondre.
    pub couper: bool,
    /// N'envoie que ces premiers octets du corps, puis ferme la connexion.
    pub tronquer: Option<usize>,
}

impl Reponse {
    pub fn nouvelle(statut: u16, corps: impl Into<Vec<u8>>) -> Self {
        Self { statut, entetes: Vec::new(), corps: corps.into(), delai: Duration::ZERO, couper: false, tronquer: None }
    }

    pub fn html(corps: impl Into<Vec<u8>>) -> Self {
        Self::nouvelle(200, corps).entete("Content-Type", "text/html; charset=utf-8")
    }

    pub fn json(statut: u16, corps: &serde_json::Value) -> Self {
        Self::nouvelle(statut, corps.to_string()).entete("Content-Type", "application/json")
    }

    pub fn redirection(statut: u16, vers: &str) -> Self {
        Self::nouvelle(statut, "").entete("Location", vers)
    }

    pub fn coupure() -> Self {
        Self { couper: true, ..Self::nouvelle(0, "") }
    }

    #[must_use]
    pub fn entete(mut self, nom: &str, valeur: &str) -> Self {
        self.entetes.push((nom.into(), valeur.into()));
        self
    }

    #[must_use]
    pub fn apres(mut self, delai: Duration) -> Self {
        self.delai = delai;
        self
    }
}

type Repondre = Arc<dyn Fn(&Requete) -> Reponse + Send + Sync>;

/// Serveur qui répond selon une fonction et garde toutes les requêtes reçues.
pub struct Serveur {
    pub adresse: SocketAddr,
    recues: Arc<Mutex<Vec<Requete>>>,
    ecoute: JoinHandle<()>,
}

impl Drop for Serveur {
    fn drop(&mut self) {
        self.ecoute.abort();
    }
}

impl Serveur {
    pub async fn nouveau(repondre: impl Fn(&Requete) -> Reponse + Send + Sync + 'static) -> Self {
        let repondre: Repondre = Arc::new(repondre);
        let recues: Arc<Mutex<Vec<Requete>>> = Arc::default();
        let prise = TcpListener::bind("127.0.0.1:0").await.expect("port libre");
        let adresse = prise.local_addr().expect("adresse");
        let registre = recues.clone();
        let ecoute = tokio::spawn(async move {
            while let Ok((flux, _)) = prise.accept().await {
                tokio::spawn(servir(flux, repondre.clone(), registre.clone()));
            }
        });
        Self { adresse, recues, ecoute }
    }

    /// `http://127.0.0.1:port`, sans barre finale.
    pub fn url(&self) -> String {
        format!("http://{}", self.adresse)
    }

    pub fn recues(&self) -> Vec<Requete> {
        self.recues.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn vider(&self) {
        self.recues.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }
}

async fn servir(flux: TcpStream, repondre: Repondre, registre: Arc<Mutex<Vec<Requete>>>) {
    let mut flux = BufReader::new(flux);
    while let Some(requete) = lire(&mut flux).await {
        registre.lock().unwrap_or_else(PoisonError::into_inner).push(requete.clone());
        let reponse = repondre(&requete);
        tokio::time::sleep(reponse.delai).await;
        if reponse.couper {
            return;
        }
        let mut tete = format!("HTTP/1.1 {} Essai\r\nContent-Length: {}\r\n", reponse.statut, reponse.corps.len());
        for (nom, valeur) in &reponse.entetes {
            tete.push_str(&format!("{nom}: {valeur}\r\n"));
        }
        tete.push_str("\r\n");
        let corps: &[u8] = if requete.methode == "HEAD" { &[] } else { &reponse.corps };
        let corps = &corps[..reponse.tronquer.unwrap_or(corps.len()).min(corps.len())];
        let envoye = flux.write_all(tete.as_bytes()).await.is_ok() && flux.write_all(corps).await.is_ok();
        if !envoye || reponse.tronquer.is_some() {
            return;
        }
    }
}

async fn lire(flux: &mut BufReader<TcpStream>) -> Option<Requete> {
    // Une connexion TLS n'a pas de fin de ligne : elle est fermée tout de suite.
    if !flux.fill_buf().await.ok()?.first()?.is_ascii_uppercase() {
        return None;
    }
    let mut premiere = String::new();
    if flux.read_line(&mut premiere).await.ok()? == 0 {
        return None;
    }
    let mut parties = premiere.split_whitespace();
    let (methode, chemin) = (parties.next()?.to_string(), parties.next()?.to_string());
    let mut entetes = BTreeMap::new();
    loop {
        let mut ligne = String::new();
        flux.read_line(&mut ligne).await.ok()?;
        let ligne = ligne.trim_end();
        if ligne.is_empty() {
            break;
        }
        if let Some((nom, valeur)) = ligne.split_once(':') {
            entetes.insert(nom.to_lowercase(), valeur.trim().to_string());
        }
    }
    let taille: usize = entetes.get("content-length").and_then(|t| t.parse().ok()).unwrap_or(0);
    let mut corps = vec![0; taille];
    flux.read_exact(&mut corps).await.ok()?;
    Some(Requete { methode, chemin, entetes, corps, recue_a: Instant::now() })
}
