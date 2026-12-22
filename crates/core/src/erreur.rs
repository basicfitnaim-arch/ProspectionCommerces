//! Une seule erreur pour toute l'app. Son message est toujours une phrase affichable.

use serde::ser::{Serialize, SerializeStruct, Serializer};

#[derive(Debug, Clone, thiserror::Error)]
pub enum Erreur {
    /// Une valeur saisie ou reçue ne convient pas.
    #[error("{0}")]
    Saisie(String),
    /// Le commerce, le brouillon ou la région demandés n'existent pas.
    #[error("{0}")]
    Introuvable(String),
    /// Une tâche tourne déjà.
    #[error("Une tâche est déjà en cours. Attendez la fin ou annulez-la.")]
    Occupe,
    /// L'utilisateur a annulé.
    #[error("Annulé.")]
    Annule,
    /// Un service extérieur a refusé ou n'a pas répondu.
    #[error("{0}")]
    Service(String),
    /// Il faut l'accord de l'utilisateur ou un réglage avant de continuer.
    #[error("{message}")]
    Accord { code: String, message: String },
    /// Problème du poste : disque, base, bug.
    #[error("{0}")]
    Interne(String),
}

pub type Res<T> = Result<T, Erreur>;

impl Erreur {
    pub fn saisie(message: impl Into<String>) -> Self {
        Self::Saisie(message.into())
    }

    pub fn service(message: impl Into<String>) -> Self {
        Self::Service(message.into())
    }

    pub fn interne(message: impl Into<String>) -> Self {
        Self::Interne(message.into())
    }

    /// Code stable, lu par l'interface.
    pub fn code(&self) -> &str {
        match self {
            Self::Saisie(_) => "saisie",
            Self::Introuvable(_) => "introuvable",
            Self::Occupe => "occupe",
            Self::Annule => "annule",
            Self::Service(_) => "service",
            Self::Accord { code, .. } => code,
            Self::Interne(_) => "interne",
        }
    }
}

impl Serialize for Erreur {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut objet = s.serialize_struct("Erreur", 2)?;
        objet.serialize_field("code", self.code())?;
        objet.serialize_field("error", &self.to_string())?;
        objet.end()
    }
}

impl From<rusqlite::Error> for Erreur {
    fn from(e: rusqlite::Error) -> Self {
        Self::Interne(format!("Erreur de la base locale : {e}"))
    }
}

impl From<std::io::Error> for Erreur {
    fn from(e: std::io::Error) -> Self {
        Self::Interne(format!("Erreur de lecture ou d'écriture sur le disque : {e}"))
    }
}

impl From<serde_json::Error> for Erreur {
    fn from(e: serde_json::Error) -> Self {
        Self::Interne(format!("Données illisibles : {e}"))
    }
}
