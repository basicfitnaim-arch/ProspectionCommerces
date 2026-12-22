//! Clés et mots de passe, gardés dans le trousseau du système et jamais ailleurs.
//!
//! Si le trousseau ne répond pas, la clé reste en mémoire jusqu'à la fermeture de l'app.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::{Erreur, NOM_APP, Res};

/// Valeur secrète : ne s'affiche jamais, même dans un message de débogage.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn nouveau(valeur: impl Into<String>) -> Self {
        Self(valeur.into())
    }

    /// La valeur en clair, à ne passer qu'au service concerné.
    pub fn reveler(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(•••)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cle {
    Notion,
    Anthropic,
    Smtp,
    Overpass,
    PageSpeed,
}

impl Cle {
    pub const TOUTES: [Self; 5] = [Self::Notion, Self::Anthropic, Self::Smtp, Self::Overpass, Self::PageSpeed];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Notion => "Token Notion",
            Self::Anthropic => "Clé API Anthropic",
            Self::Smtp => "Mot de passe SMTP",
            Self::Overpass => "Serveur Overpass",
            Self::PageSpeed => "Clé Google PageSpeed",
        }
    }

    /// Contrôle de forme, avant d'enregistrer.
    fn verifier(self, valeur: &str) -> Res<()> {
        let refuse = |message: &str| Err(Erreur::saisie(message));
        if valeur.is_empty() {
            return refuse("La clé est vide.");
        }
        if crate::texte::a_un_caractere_de_controle(valeur) {
            return refuse("La clé contient un retour à la ligne ou un caractère invisible. Recopiez-la.");
        }
        match self {
            Self::Notion if !(valeur.starts_with("ntn_") || valeur.starts_with("secret_")) || valeur.len() < 30 => {
                refuse("Ce token ne ressemble pas à un token Notion (il commence par « ntn_ » ou « secret_ »).")
            }
            Self::Anthropic if !valeur.starts_with("sk-ant-") => {
                refuse("Cette clé ne ressemble pas à une clé API Anthropic (elle commence par « sk-ant- »).")
            }
            Self::Overpass if !(valeur.starts_with("https://") || valeur.starts_with("http://")) => {
                refuse("L'adresse du serveur Overpass doit commencer par « https:// ».")
            }
            _ => Ok(()),
        }
    }
}

/// Le trousseau du système, ou un faux pour les tests.
pub trait Trousseau: Send + Sync {
    fn lire(&self, nom: &str) -> Result<Option<String>, String>;
    fn ecrire(&self, nom: &str, valeur: &str) -> Result<(), String>;
    fn effacer(&self, nom: &str) -> Result<(), String>;
}

/// Gestionnaire d'identification sous Windows, Trousseau sous macOS.
pub struct TrousseauSysteme {
    service: String,
}

impl Default for TrousseauSysteme {
    fn default() -> Self {
        Self { service: NOM_APP.into() }
    }
}

impl TrousseauSysteme {
    /// Entrées rangées sous un autre nom, pour ne pas toucher à celles de l'utilisateur.
    pub fn separe(service: impl Into<String>) -> Self {
        Self { service: service.into() }
    }

    fn entree(&self, nom: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(&self.service, nom).map_err(|e| e.to_string())
    }
}

impl Trousseau for TrousseauSysteme {
    fn lire(&self, nom: &str) -> Result<Option<String>, String> {
        match self.entree(nom)?.get_password() {
            Ok(valeur) => Ok(Some(valeur)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn ecrire(&self, nom: &str, valeur: &str) -> Result<(), String> {
        self.entree(nom)?.set_password(valeur).map_err(|e| e.to_string())
    }

    fn effacer(&self, nom: &str) -> Result<(), String> {
        match self.entree(nom)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// Trousseau en mémoire, pour les tests. `en_panne` simule un trousseau indisponible (SEC-3).
#[derive(Default)]
pub struct TrousseauMemoire {
    valeurs: Mutex<HashMap<String, String>>,
    pub en_panne: bool,
}

impl TrousseauMemoire {
    fn valeurs(&self) -> Result<MutexGuard<'_, HashMap<String, String>>, String> {
        if self.en_panne {
            return Err("trousseau indisponible".into());
        }
        Ok(self.valeurs.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Trousseau for TrousseauMemoire {
    fn lire(&self, nom: &str) -> Result<Option<String>, String> {
        Ok(self.valeurs()?.get(nom).cloned())
    }

    fn ecrire(&self, nom: &str, valeur: &str) -> Result<(), String> {
        self.valeurs()?.insert(nom.into(), valeur.into());
        Ok(())
    }

    fn effacer(&self, nom: &str) -> Result<(), String> {
        self.valeurs()?.remove(nom);
        Ok(())
    }
}

/// Où une clé est rangée. L'interface n'en sait jamais plus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Etat {
    Absent,
    Enregistre,
    /// Trousseau indisponible : la clé sera oubliée à la fermeture.
    EnMemoire,
}

type Memoire = HashMap<Cle, (Secret, Etat)>;

#[derive(Clone)]
pub struct Secrets {
    trousseau: Arc<dyn Trousseau>,
    memoire: Arc<Mutex<Memoire>>,
}

impl Secrets {
    /// Lit une fois toutes les clés du trousseau.
    pub fn ouvrir(trousseau: Arc<dyn Trousseau>) -> Self {
        let mut memoire = HashMap::new();
        for cle in Cle::TOUTES {
            if let Ok(Some(valeur)) = trousseau.lire(cle.nom()) {
                memoire.insert(cle, (Secret::nouveau(valeur), Etat::Enregistre));
            }
        }
        Self { trousseau, memoire: Arc::new(Mutex::new(memoire)) }
    }

    /// Clés en mémoire seulement, pour les tests.
    pub fn d_essai() -> Self {
        Self::ouvrir(Arc::new(TrousseauMemoire::default()))
    }

    fn memoire(&self) -> MutexGuard<'_, Memoire> {
        self.memoire.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn lire(&self, cle: Cle) -> Option<Secret> {
        self.memoire().get(&cle).map(|(s, _)| s.clone())
    }

    pub fn etat(&self, cle: Cle) -> Etat {
        self.memoire().get(&cle).map_or(Etat::Absent, |(_, e)| *e)
    }

    pub fn present(&self, cle: Cle) -> bool {
        self.etat(cle) != Etat::Absent
    }

    /// Contrôle la forme d'une clé sans rien enregistrer.
    pub fn verifier(cle: Cle, valeur: &str) -> Res<()> {
        cle.verifier(valeur.trim())
    }

    /// Enregistre une clé. Rend `EnMemoire` si le trousseau est indisponible.
    pub fn ecrire(&self, cle: Cle, valeur: &str) -> Res<Etat> {
        let valeur = valeur.trim();
        cle.verifier(valeur)?;
        let etat = if self.trousseau.ecrire(cle.nom(), valeur).is_ok() { Etat::Enregistre } else { Etat::EnMemoire };
        self.memoire().insert(cle, (Secret::nouveau(valeur), etat));
        Ok(etat)
    }

    pub fn effacer(&self, cle: Cle) -> Res<()> {
        let ancien = self.memoire().remove(&cle);
        match self.trousseau.effacer(cle.nom()) {
            Err(e) if ancien.is_some_and(|(_, etat)| etat == Etat::Enregistre) => {
                Err(Erreur::interne(format!("Le trousseau du système n'a pas effacé « {} » : {e}", cle.nom())))
            }
            _ => Ok(()),
        }
    }

    pub fn tout_effacer(&self) -> Res<()> {
        Cle::TOUTES.into_iter().try_for_each(|cle| self.effacer(cle))
    }

    /// Valeurs à masquer dans le journal et le diagnostic.
    pub fn valeurs(&self) -> Vec<Secret> {
        self.memoire().values().map(|(s, _)| s.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTION: &str = "ntn_FAUX00000000000000000000000000001";

    #[test]
    fn sec3_trousseau_en_panne_garde_la_cle_en_memoire() {
        let secrets = Secrets::ouvrir(Arc::new(TrousseauMemoire { en_panne: true, ..Default::default() }));
        assert_eq!(secrets.ecrire(Cle::Notion, NOTION).unwrap(), Etat::EnMemoire);
        assert_eq!(secrets.lire(Cle::Notion).unwrap().reveler(), NOTION);
        secrets.effacer(Cle::Notion).unwrap();
        assert_eq!(secrets.etat(Cle::Notion), Etat::Absent);
    }

    #[test]
    fn sec4_un_secret_ne_s_affiche_jamais() {
        let secret = Secret::nouveau(NOTION);
        assert!(!format!("{secret:?}").contains("FAUX"));
        assert_eq!(serde_json::to_string(&Etat::Enregistre).unwrap(), "\"enregistre\"");
    }

    #[test]
    fn b159_une_cle_avec_un_saut_de_ligne_est_refusee() {
        let secrets = Secrets::d_essai();
        for valeur in ["mot\nSMTP=x", "mot\u{2028}x"] {
            assert!(secrets.ecrire(Cle::Smtp, valeur).is_err());
        }
        assert!(secrets.ecrire(Cle::Notion, "autre chose").is_err());
        assert!(secrets.ecrire(Cle::Anthropic, "sk-autre").is_err());
        assert_eq!(secrets.etat(Cle::Smtp), Etat::Absent);
    }

    #[test]
    fn b158_les_guillemets_d_un_mot_de_passe_sont_gardes() {
        let secrets = Secrets::d_essai();
        secrets.ecrire(Cle::Smtp, "\"abc'").unwrap();
        assert_eq!(secrets.lire(Cle::Smtp).unwrap().reveler(), "\"abc'");
    }

    #[test]
    fn sec1_le_trousseau_du_systeme_garde_puis_efface() {
        let nom = format!("ProspectionCommerces-essai-{}", std::process::id());
        let ouvrir = || Secrets::ouvrir(Arc::new(TrousseauSysteme::separe(&nom)));
        if ouvrir().ecrire(Cle::Notion, NOTION).unwrap() == Etat::EnMemoire {
            return; // Pas de trousseau sur cette machine : le cas est couvert par sec3.
        }
        let relu = ouvrir();
        assert_eq!(relu.lire(Cle::Notion).unwrap().reveler(), NOTION);
        relu.tout_effacer().unwrap();
        assert_eq!(ouvrir().etat(Cle::Notion), Etat::Absent);
    }
}
