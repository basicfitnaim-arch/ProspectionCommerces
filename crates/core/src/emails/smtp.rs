//! Connexion au serveur d'envoi. Toujours chiffrée, certificat toujours vérifié (MAIL-1 à MAIL-4).
//!
//! Chaque étape est faite à part, pour savoir avec certitude si un email est parti.

use std::error::Error as _;
use std::fmt::Display;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use lettre::transport::smtp::authentication::{Credentials, Mechanism};
use lettre::transport::smtp::client::{AsyncSmtpConnection, TlsParameters, TlsParametersBuilder};
use lettre::transport::smtp::commands::{Data, Mail, Rcpt, Rset};
use lettre::transport::smtp::extension::ClientId;
use lettre::transport::smtp::response::{Response, Severity};
use serde::Serialize;
use tokio::net::TcpStream;
use tokio::time::timeout;

use super::message::Courriel;
use crate::Erreur;
use crate::reglages::{Reglages, Securite};
use crate::reseau::{EchecNom, Resolveur};
use crate::secrets::Secret;

/// Étape qui a échoué. Les quatre premières sont celles que l'utilisateur peut corriger (MAIL-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    Serveur,
    Chiffrement,
    Identifiants,
    Adresse,
    /// Le serveur a lu l'email et n'en veut pas.
    Message,
    Coupure,
}

/// Échec expliqué. Le message ne contient jamais le mot de passe ni la réponse brute du serveur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[error("{message}")]
pub struct Echec {
    pub cause: Cause,
    pub message: String,
}

impl Echec {
    fn nouveau(cause: Cause, message: impl Into<String>) -> Self {
        Self { cause, message: message.into() }
    }

    fn coupure() -> Self {
        Self::nouveau(Cause::Coupure, "La connexion au serveur d'envoi a été coupée.")
    }
}

impl From<Echec> for Erreur {
    fn from(e: Echec) -> Self {
        Self::Service(e.message)
    }
}

/// Compte d'envoi de l'utilisateur.
#[derive(Debug, Clone)]
pub struct Compte {
    pub hote: String,
    pub port: u16,
    pub securite: Securite,
    pub identifiant: String,
    pub mot_de_passe: Secret,
}

impl Compte {
    /// Sans identifiant, l'adresse d'envoi en tient lieu.
    pub fn nouveau(r: &Reglages, mot_de_passe: Secret) -> Self {
        let e = &r.emails;
        let identifiant = if e.identifiant.trim().is_empty() { &e.adresse } else { &e.identifiant };
        Self {
            hote: e.hote.trim().into(),
            port: e.port,
            securite: e.securite,
            identifiant: identifiant.trim().into(),
            mot_de_passe,
        }
    }
}

/// Ce qu'il faut savoir avant d'essayer avec ce serveur (MAIL-4).
pub fn aide(hote: &str) -> Option<&'static str> {
    let hote = hote.trim().trim_end_matches('.').to_lowercase();
    let chez = |domaines: &[&str]| domaines.iter().any(|d| hote == *d || hote.ends_with(&format!(".{d}")));
    if chez(&["gmail.com", "googlemail.com"]) {
        Some(
            "Gmail refuse votre mot de passe habituel. Activez la validation en deux étapes de votre compte Google, puis \
             créez un mot de passe d'application et collez-le ici.",
        )
    } else if chez(&["outlook.com", "hotmail.com", "live.com"]) {
        Some(
            "Outlook.com et Hotmail n'acceptent plus l'envoi avec un simple mot de passe (ils exigent OAuth), et l'app ne \
             sait pas s'y connecter. Utilisez une autre adresse d'envoi.",
        )
    } else if chez(&["office365.com"]) {
        Some(
            "Microsoft 365 peut refuser l'envoi par mot de passe. Si l'essai échoue, demandez à l'administrateur \
             d'autoriser « SMTP authentifié » pour votre boîte, ou utilisez une autre adresse d'envoi.",
        )
    } else {
        None
    }
}

/// Ouvre les connexions d'envoi.
#[derive(Clone)]
pub struct Courrier {
    resolveur: Arc<Resolveur>,
    /// Attente la plus longue pour une réponse du serveur.
    delai: Duration,
    /// Seul certificat accepté pendant les tests. N'existe pas dans l'app livrée (MAIL-2).
    #[cfg(any(test, feature = "essais"))]
    racine: Option<Vec<u8>>,
}

impl Default for Courrier {
    fn default() -> Self {
        Self {
            // Un serveur d'envoi peut être sur le réseau de l'entreprise.
            resolveur: Arc::new(Resolveur::nouveau(false)),
            delai: Duration::from_secs(30),
            #[cfg(any(test, feature = "essais"))]
            racine: None,
        }
    }
}

fn est_parti(reponse: &Response) -> bool {
    reponse.code().severity == Severity::PositiveCompletion
}

/// Vrai si le nom a répondu et que la suite, chiffrée, a échoué.
fn echec_de_chiffrement(e: &lettre::transport::smtp::Error) -> bool {
    let mut source = e.source();
    while let Some(cause) = source {
        if let Some(io) = cause.downcast_ref::<io::Error>() {
            use io::ErrorKind::{ConnectionReset, InvalidData, UnexpectedEof};
            return matches!(io.kind(), InvalidData | UnexpectedEof | ConnectionReset);
        }
        source = cause.source();
    }
    false
}

fn erreur_de_certificat(e: &lettre::transport::smtp::Error) -> bool {
    let mut texte = String::new();
    let mut source = e.source();
    while let Some(cause) = source {
        texte.push_str(&cause.to_string().to_lowercase());
        source = cause.source();
    }
    texte.contains("certificate") && !texte.contains("corrupt message")
}

impl Courrier {
    /// Serveurs de test : aucun autre nom ne répond, seul ce certificat est accepté.
    #[cfg(any(test, feature = "essais"))]
    pub fn d_essai(noms: &[(&str, std::net::SocketAddr)], racine: Vec<u8>, delai: Duration) -> Self {
        let resolveur = Resolveur::nouveau(false);
        resolveur.fixer("rien.invalid", std::net::SocketAddr::from(([127, 0, 0, 1], 9)));
        for (nom, adresse) in noms {
            resolveur.fixer(nom, *adresse);
        }
        Self { resolveur: Arc::new(resolveur), delai, racine: Some(racine) }
    }

    #[cfg(any(test, feature = "essais"))]
    fn racines(&self, t: TlsParametersBuilder) -> TlsParametersBuilder {
        use lettre::transport::smtp::client::{Certificate, CertificateStore};
        match self.racine.clone().and_then(|der| Certificate::from_der(der).ok()) {
            Some(racine) => t.certificate_store(CertificateStore::None).add_root_certificate(racine),
            None => t,
        }
    }

    #[cfg(not(any(test, feature = "essais")))]
    fn racines(&self, t: TlsParametersBuilder) -> TlsParametersBuilder {
        t
    }

    fn tls(&self, hote: &str) -> Result<TlsParameters, Echec> {
        self.racines(TlsParameters::builder(hote.into()))
            .build()
            .map_err(|_| Echec::nouveau(Cause::Chiffrement, "Le chiffrement n'a pas pu être préparé sur ce poste."))
    }

    /// Se connecte, chiffre, puis s'identifie. Le mot de passe ne part jamais en clair.
    pub async fn connecter(&self, compte: &Compte) -> Result<Connexion, Echec> {
        let hote = compte.hote.as_str();
        let port = compte.port;
        let serveur = |message: String| Echec::nouveau(Cause::Serveur, message);
        let muet = || {
            serveur(format!(
                "Le serveur « {hote} » ne répond pas sur le port {port} : vérifiez le port, ou votre connexion Internet."
            ))
        };
        let mut adresses = self.resolveur.resoudre(hote).await.map_err(|e| match e {
            EchecNom::Passager => serveur(
                "Le nom du serveur d'envoi n'a pas pu être cherché : vérifiez votre \
                                           connexion Internet."
                    .into(),
            ),
            EchecNom::Introuvable | EchecNom::Local => {
                serveur(format!("Serveur d'envoi introuvable : « {hote} ». Vérifiez son nom dans Réglages, Emails."))
            }
        })?;
        // Un serveur de test a déjà son port.
        adresses.iter_mut().filter(|a| a.port() == 0).for_each(|a| a.set_port(port));
        let nom = ClientId::default();
        let mut smtp = match compte.securite {
            Securite::Tls => {
                let tls = self.tls(hote)?;
                let ouverture =
                    AsyncSmtpConnection::connect_tokio1(&adresses[..], Some(self.delai), &nom, Some(tls), None);
                match timeout(self.delai, ouverture).await {
                    Err(_) => return Err(muet()),
                    Ok(Err(e)) => return Err(self.echec_d_ouverture(&e, compte).unwrap_or_else(muet)),
                    Ok(Ok(smtp)) => smtp,
                }
            }
            Securite::Starttls => self.ouvrir_puis_chiffrer(compte, &adresses, &nom).await?,
        };
        self.identifier(&mut smtp, compte).await?;
        Ok(Connexion { smtp, delai: self.delai })
    }

    /// Cause d'un échec survenu une fois le serveur joint.
    fn echec_d_ouverture(&self, e: &lettre::transport::smtp::Error, compte: &Compte) -> Option<Echec> {
        let hote = &compte.hote;
        if let Some(code) = e.status() {
            return Some(Echec::nouveau(
                Cause::Serveur,
                format!("Le serveur « {hote} » refuse la connexion pour l'instant (code {code}). Réessayez plus tard."),
            ));
        }
        if erreur_de_certificat(e) {
            return Some(Echec::nouveau(
                Cause::Chiffrement,
                format!(
                    "Chiffrement refusé : le certificat du serveur « {hote} » n'est pas valable. Vérifiez le nom du \
                     serveur dans Réglages, Emails. Le mot de passe n'a pas été envoyé."
                ),
            ));
        }
        let conseil = match compte.securite {
            Securite::Tls => "Essayez « STARTTLS », avec le port 587 en général.",
            Securite::Starttls => "Essayez « TLS », avec le port 465 en général.",
        };
        let message = format!(
            "Chiffrement refusé par « {hote} » sur le port {}. {conseil} Le mot de passe n'a pas été envoyé.",
            compte.port
        );
        echec_de_chiffrement(e).then(|| Echec::nouveau(Cause::Chiffrement, message))
    }

    async fn ouvrir_puis_chiffrer(
        &self,
        compte: &Compte,
        adresses: &[std::net::SocketAddr],
        nom: &ClientId,
    ) -> Result<AsyncSmtpConnection, Echec> {
        let (hote, port) = (&compte.hote, compte.port);
        let Ok(Ok(flux)) = timeout(self.delai, TcpStream::connect(adresses)).await else {
            return Err(Echec::nouveau(
                Cause::Serveur,
                format!(
                    "Le serveur « {hote} » ne répond pas sur le port {port} : vérifiez le port, ou votre connexion Internet."
                ),
            ));
        };
        // Un serveur en TLS direct attend sans rien dire, ou coupe.
        let silence = || {
            Echec::nouveau(
                Cause::Chiffrement,
                format!(
                    "Le serveur « {hote} » n'a pas répondu comme prévu sur le port {port}. Essayez « TLS », avec le port \
                     465 en général. Le mot de passe n'a pas été envoyé."
                ),
            )
        };
        let ouverture = AsyncSmtpConnection::connect_with_transport(Box::new(flux), nom);
        let mut smtp = match timeout(self.delai, ouverture).await {
            Ok(Ok(smtp)) => smtp,
            Ok(Err(e)) => return Err(self.echec_d_ouverture(&e, compte).unwrap_or_else(silence)),
            Err(_) => return Err(silence()),
        };
        if !smtp.can_starttls() {
            smtp.abort().await;
            return Err(Echec::nouveau(
                Cause::Chiffrement,
                format!(
                    "Le serveur « {hote} » ne propose pas de chiffrement sur le port {port}. Essayez « TLS », avec le \
                     port 465 en général. Le mot de passe n'a pas été envoyé."
                ),
            ));
        }
        match timeout(self.delai, smtp.starttls(self.tls(hote)?, nom)).await {
            Ok(Ok(())) => Ok(smtp),
            Ok(Err(e)) => Err(self.echec_d_ouverture(&e, compte).unwrap_or_else(silence)),
            Err(_) => Err(silence()),
        }
    }

    async fn identifier(&self, smtp: &mut AsyncSmtpConnection, compte: &Compte) -> Result<(), Echec> {
        let acces = Credentials::new(compte.identifiant.clone(), compte.mot_de_passe.reveler().into());
        let aide = aide(&compte.hote).map(|a| format!(" {a}")).unwrap_or_default();
        let refus = |message: String| Echec::nouveau(Cause::Identifiants, message);
        match timeout(self.delai, smtp.auth(&[Mechanism::Plain, Mechanism::Login], &acces)).await {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(e)) if e.is_transient() => Err(refus(format!(
                "Le serveur d'envoi refuse l'identification pour l'instant (code {}). Réessayez plus tard.",
                e.status().map(|c| c.to_string()).unwrap_or_default()
            ))),
            Ok(Err(e)) if e.is_permanent() => Err(refus(format!(
                "Identifiants refusés par « {} » (code {}) : vérifiez l'identifiant et le mot de passe dans Réglages, \
                 Emails.{aide}",
                compte.hote,
                e.status().map(|c| c.to_string()).unwrap_or_default()
            ))),
            Ok(Err(e)) if e.is_client() => {
                Err(refus(format!("Le serveur « {} » n'accepte pas l'envoi par mot de passe.{aide}", compte.hote)))
            }
            Ok(Err(_)) | Err(_) => Err(Echec::coupure()),
        }
    }
}

/// Ce qu'est devenu un email.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    Parti,
    /// Rien n'est parti : ce destinataire ou ce message est refusé.
    Refuse(Echec),
    /// Rien n'est parti : le serveur refuse l'expéditeur, donc tous les emails suivants.
    ExpediteurRefuse(Echec),
    /// Connexion perdue avant l'envoi du texte : rien n'est parti.
    Coupe,
    /// Connexion perdue après l'envoi du texte : l'email est peut-être arrivé (B30).
    Incertain,
}

/// Connexion ouverte et identifiée.
pub struct Connexion {
    smtp: AsyncSmtpConnection,
    delai: Duration,
}

impl Connexion {
    /// `Err(None)` : coupure. `Err(Some(code))` : refus du serveur.
    async fn commande(&mut self, commande: impl Display) -> Result<Response, Option<String>> {
        match timeout(self.delai, self.smtp.command(commande)).await {
            Ok(Ok(reponse)) => Ok(reponse),
            Ok(Err(e)) => Err(e.status().map(|c| c.to_string())),
            Err(_) => Err(None),
        }
    }

    /// Faux si le serveur a fermé la connexion pendant une pause.
    pub async fn vivante(&mut self) -> bool {
        !self.smtp.has_broken() && timeout(self.delai, self.smtp.test_connected()).await.unwrap_or(false)
    }

    /// Envoie un email. À mener à son terme : l'abandonner en route laisserait un doute.
    pub async fn envoyer(&mut self, c: &Courriel) -> Issue {
        let essai_plus_tard = |code: &str| {
            if code.starts_with('4') {
                "Réessayez plus tard."
            } else {
                "Vérifiez cette adresse dans Réglages, Emails."
            }
        };
        match self.commande(Mail::new(Some(c.de.clone()), Vec::new())).await {
            Ok(_) => {}
            Err(None) => return Issue::Coupe,
            Err(Some(code)) => {
                let message = format!(
                    "Le serveur refuse l'adresse d'envoi « {} » (code {code}). {}",
                    c.de,
                    essai_plus_tard(&code)
                );
                return Issue::ExpediteurRefuse(Echec::nouveau(Cause::Adresse, message));
            }
        }
        match self.commande(Rcpt::new(c.a.clone(), Vec::new())).await {
            Ok(_) => {}
            Err(None) => return Issue::Coupe,
            Err(Some(code)) => {
                let raison = match code.as_str() {
                    "552" | "452" => "la boîte est pleine",
                    c if c.starts_with('4') => "le serveur demande de réessayer plus tard",
                    _ => "elle n'existe plus ou refuse ce message",
                };
                let echec = Echec::nouveau(Cause::Adresse, format!("Adresse refusée (code {code}) : {raison}."));
                return self.abandonner(echec).await;
            }
        }
        match self.commande(Data).await {
            Ok(reponse) if reponse.has_code(354) => {}
            Ok(_) | Err(None) => return Issue::Coupe,
            Err(Some(code)) => {
                let echec = Echec::nouveau(Cause::Message, format!("Le serveur refuse l'email (code {code})."));
                return self.abandonner(echec).await;
            }
        }
        // Après le texte, un serveur chargé peut mettre longtemps à répondre.
        match timeout(self.delai * 4, self.smtp.message(&c.octets)).await {
            Ok(Ok(reponse)) if est_parti(&reponse) => Issue::Parti,
            Ok(Err(e)) if e.status().is_some() => {
                let code = e.status().map(|c| c.to_string()).unwrap_or_default();
                Issue::Refuse(Echec::nouveau(
                    Cause::Message,
                    format!(
                        "Le serveur a refusé l'email après l'avoir lu (code {code}) : limite d'envoi atteinte ou texte \
                             jugé indésirable."
                    ),
                ))
            }
            _ => Issue::Incertain,
        }
    }

    /// Oublie l'email refusé, pour garder la connexion.
    async fn abandonner(&mut self, echec: Echec) -> Issue {
        let _ = self.commande(Rset).await;
        Issue::Refuse(echec)
    }

    pub async fn fermer(mut self) {
        let _ = timeout(Duration::from_secs(5), self.smtp.quit()).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail4_cas_connus_ou_un_mot_de_passe_ne_suffit_pas() {
        assert!(aide("smtp.gmail.com").unwrap().contains("mot de passe d'application"));
        assert!(aide("smtp-mail.outlook.com").unwrap().contains("OAuth"));
        assert!(aide("smtp.office365.com").is_some());
        assert_eq!(aide("mail.atelier.test"), None);
        assert_eq!(aide("pasgmail.com"), None);
    }
}
