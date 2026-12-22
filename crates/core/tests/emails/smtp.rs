//! Serveur SMTP simulé, sur `127.0.0.1` : il garde les emails reçus et n'en transmet aucun.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::crypto::aws_lc_rs;
use tokio_rustls::rustls::pki_types::PrivateKeyDer;

pub const HOTE: &str = "smtp.atelier.test";
pub const MOT_DE_PASSE: &str = "faux-mot-de-passe-42";

/// Ce que fait le serveur du énième email qu'on lui confie, à partir de 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Accepter,
    RefuserExpediteur(u16),
    RefuserAdresse(u16),
    RefuserTexte(u16),
    /// Ferme la connexion avant d'avoir lu le texte.
    CouperAvant,
    /// Lit tout le texte, puis ferme la connexion sans répondre.
    CouperApres,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chiffrement {
    Direct,
    Starttls,
    Aucun,
}

#[derive(Debug, Clone)]
pub struct Recu {
    pub de: String,
    pub a: String,
    pub texte: String,
}

type Choisir = Arc<dyn Fn(usize) -> Sort + Send + Sync>;

struct Etat {
    choisir: Choisir,
    recus: Mutex<Vec<Recu>>,
    /// Commandes reçues, précédées de « clair » ou « chiffré ».
    commandes: Mutex<Vec<String>>,
    emails: AtomicUsize,
    connexions: AtomicUsize,
    starttls: bool,
}

pub struct Smtp {
    pub adresse: SocketAddr,
    /// Certificat du serveur, à donner à `Courrier::d_essai`.
    pub racine: Vec<u8>,
    etat: Arc<Etat>,
}

impl Smtp {
    pub async fn nouveau(chiffrement: Chiffrement, choisir: impl Fn(usize) -> Sort + Send + Sync + 'static) -> Self {
        Self::nomme(HOTE, chiffrement, choisir).await
    }

    pub async fn nomme(
        nom: &str,
        chiffrement: Chiffrement,
        choisir: impl Fn(usize) -> Sort + Send + Sync + 'static,
    ) -> Self {
        let certificat = rcgen::generate_simple_self_signed(vec![nom.to_string()]).unwrap();
        let racine = certificat.cert.der().to_vec();
        let cle = PrivateKeyDer::try_from(certificat.signing_key.serialize_der()).unwrap();
        let config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![certificat.cert.der().clone()], cle)
            .unwrap();
        let tls = TlsAcceptor::from(Arc::new(config));
        let prise = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let adresse = prise.local_addr().unwrap();
        let etat = Arc::new(Etat {
            choisir: Arc::new(choisir),
            recus: Mutex::default(),
            commandes: Mutex::default(),
            emails: AtomicUsize::new(0),
            connexions: AtomicUsize::new(0),
            starttls: chiffrement == Chiffrement::Starttls,
        });
        let commun = etat.clone();
        tokio::spawn(async move {
            while let Ok((flux, _)) = prise.accept().await {
                let (etat, tls) = (commun.clone(), tls.clone());
                etat.connexions.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(async move {
                    if chiffrement == Chiffrement::Direct {
                        if let Ok(flux) = tls.accept(flux).await {
                            servir(flux, &etat, true, true).await;
                        }
                    } else if let Some(flux) = servir(flux, &etat, false, true).await
                        && let Ok(flux) = tls.accept(flux).await
                    {
                        servir(flux, &etat, true, false).await;
                    }
                });
            }
        });
        Self { adresse, racine, etat }
    }

    pub fn recus(&self) -> Vec<Recu> {
        self.etat.recus.lock().unwrap().clone()
    }

    pub fn commandes(&self) -> Vec<String> {
        self.etat.commandes.lock().unwrap().clone()
    }

    pub fn connexions(&self) -> usize {
        self.etat.connexions.load(Ordering::SeqCst)
    }
}

/// Répond aux commandes. Rend le flux quand le client demande à chiffrer.
async fn servir<F: AsyncRead + AsyncWrite + Unpin>(flux: F, etat: &Etat, chiffre: bool, saluer: bool) -> Option<F> {
    let mut flux = BufReader::new(flux);
    if saluer {
        flux.write_all(b"220 essai\r\n").await.ok()?;
    }
    let (mut de, mut a, mut sort) = (String::new(), String::new(), Sort::Accepter);
    loop {
        let mut ligne = String::new();
        if flux.read_line(&mut ligne).await.ok()? == 0 {
            return None;
        }
        let ligne = ligne.trim_end();
        let canal = if chiffre { "chiffré" } else { "clair" };
        etat.commandes.lock().unwrap().push(format!("{canal} {ligne}"));
        let entre = |t: &str| t.split(['<', '>']).nth(1).unwrap_or_default().to_string();
        let reponse = match ligne.split([' ', ':']).next().unwrap_or_default().to_uppercase().as_str() {
            "EHLO" if chiffre => "250-essai\r\n250 AUTH PLAIN LOGIN".to_string(),
            "EHLO" if etat.starttls => "250-essai\r\n250 STARTTLS".into(),
            "EHLO" => "250-essai\r\n250 AUTH PLAIN LOGIN".into(),
            "STARTTLS" if etat.starttls && !chiffre => {
                flux.write_all(b"220 ok\r\n").await.ok()?;
                return Some(flux.into_inner());
            }
            "AUTH" => {
                let attendu = decode_plain(ligne.rsplit(' ').next().unwrap_or_default());
                if attendu.ends_with(&format!("\0{MOT_DE_PASSE}")) {
                    "235 ok".into()
                } else {
                    format!("535 refus de {attendu:?}")
                }
            }
            "MAIL" => {
                sort = (etat.choisir)(etat.emails.fetch_add(1, Ordering::SeqCst));
                de = entre(ligne);
                match sort {
                    Sort::RefuserExpediteur(code) => format!("{code} non"),
                    _ => "250 ok".into(),
                }
            }
            "RCPT" => {
                a = entre(ligne);
                match sort {
                    Sort::RefuserAdresse(code) => format!("{code} non"),
                    Sort::CouperAvant => return None,
                    _ => "250 ok".into(),
                }
            }
            "DATA" => {
                flux.write_all(b"354 allez-y\r\n").await.ok()?;
                let mut texte = Vec::new();
                while !texte.ends_with(b"\r\n.\r\n") {
                    texte.push(flux.read_u8().await.ok()?);
                }
                let texte = String::from_utf8(texte).unwrap();
                let recu = Recu { de: de.clone(), a: a.clone(), texte };
                match sort {
                    Sort::RefuserTexte(code) => format!("{code} non"),
                    Sort::CouperApres => {
                        etat.recus.lock().unwrap().push(recu);
                        return None;
                    }
                    _ => {
                        etat.recus.lock().unwrap().push(recu);
                        "250 ok".into()
                    }
                }
            }
            "QUIT" => {
                let _ = flux.write_all(b"221 au revoir\r\n").await;
                return None;
            }
            _ => "250 ok".into(),
        };
        flux.write_all(format!("{reponse}\r\n").as_bytes()).await.ok()?;
    }
}

/// Décode la base 64 de `AUTH PLAIN`.
fn decode_plain(texte: &str) -> String {
    let valeur = |c: u8| match c {
        b'A'..=b'Z' => Some(u32::from(c - b'A')),
        b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
        b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let mut octets = Vec::new();
    let (mut reste, mut bits) = (0u32, 0);
    for v in texte.bytes().filter_map(valeur) {
        reste = (reste << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            octets.push((reste >> bits) as u8);
            reste &= (1 << bits) - 1;
        }
    }
    String::from_utf8_lossy(&octets).into_owned()
}
