//! Préparation d'un lot : estimation, puis un brouillon par commerce choisi.

use serde::{Deserialize, Serialize};

use super::brouillons::{self, Brouillon, Origine, Texte};
use super::choix::{self, Destinataire, Refus, Regles, Selection};
use super::claude::{self, Claude, Jetons, Suite};
use super::redaction::{Faits, selon_le_modele};
use crate::base::{Base, commerces};
use crate::reglages::Reglages;
use crate::reseau::Reseau;
use crate::secrets::{Cle, Secrets};
use crate::suivi::Statut;
use crate::taches::Tache;
use crate::texte::pluriel;
use crate::{Erreur, Res, temps};

/// Pannes de l'API à la suite avant d'abandonner le lot.
const PANNES: u32 = 3;

/// Ce que l'utilisateur demande : quels commerces, et rédigés par qui.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Demande {
    #[serde(flatten)]
    pub selection: Selection,
    /// Absent : Claude si une clé est enregistrée, sinon le modèle local (OPT-2).
    pub origine: Option<Origine>,
}

/// Commerces écartés pour une même raison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Groupe {
    pub code: &'static str,
    pub label: &'static str,
    pub count: usize,
}

/// Ce que donnerait la préparation.
#[derive(Debug, Clone, Serialize)]
pub struct Estimation {
    pub emails: usize,
    pub max: usize,
    pub excluded: Vec<Groupe>,
    pub origine: Origine,
    pub model: String,
    /// Ordre de grandeur en dollars. `null` : coût inconnu (OPT-8).
    pub usd: Option<f64>,
    pub per_email_usd: Option<f64>,
}

/// Rédige les brouillons.
#[derive(Clone)]
pub struct Redaction {
    pub base: Base,
    pub reglages: Reglages,
    pub secrets: Secrets,
    pub reseau: Reseau,
    /// [`claude::ADRESSE`], sauf dans les tests.
    pub adresse_claude: String,
}

/// Un brouillon rédigé, et ce qu'il a coûté.
struct Ecrit {
    objet: String,
    corps: String,
    jetons: Jetons,
}

/// Brouillon qui n'a pas pu être rédigé (B69).
#[derive(Debug, Clone, Serialize)]
struct Echoue {
    osm_id: String,
    name: String,
    error: String,
}

enum Redacteur {
    Claude(Box<Claude>),
    Modele,
}

impl Redacteur {
    fn origine(&self) -> Origine {
        match self {
            Self::Claude(_) => Origine::Claude,
            Self::Modele => Origine::Modele,
        }
    }

    async fn rediger(&self, r: &Reglages, faits: &Faits) -> Result<Ecrit, claude::Echec> {
        match self {
            Self::Claude(claude) => {
                claude.rediger(faits).await.map(|e| Ecrit { objet: e.objet, corps: e.corps, jetons: e.jetons })
            }
            Self::Modele => {
                let (objet, corps) = selon_le_modele(r, faits);
                if objet.is_empty() || corps.is_empty() {
                    let message = "Le modèle d'email est vide : complétez-le dans Réglages, Emails.".into();
                    return Err(claude::Echec { message, suite: Suite::Arreter });
                }
                Ok(Ecrit { objet, corps, jetons: Jetons::default() })
            }
        }
    }
}

impl Redaction {
    fn origine(&self, choix: Option<Origine>) -> Origine {
        let defaut = if self.secrets.present(Cle::Anthropic) { Origine::Claude } else { Origine::Modele };
        choix.unwrap_or(defaut)
    }

    fn redacteur(&self, choix: Option<Origine>) -> Res<Redacteur> {
        if self.origine(choix) == Origine::Modele {
            return Ok(Redacteur::Modele);
        }
        let cle = self.secrets.lire(Cle::Anthropic).ok_or_else(|| {
            Erreur::saisie("Aucune clé API Anthropic : ajoutez-la dans Réglages, Emails, ou utilisez votre modèle.")
        })?;
        let claude = Claude::nouveau(&self.reseau, &self.adresse_claude, cle, &self.reglages.claude_modele);
        Ok(Redacteur::Claude(Box::new(claude)))
    }

    /// Même sélection et mêmes exclusions que la préparation (B104).
    pub fn estimer(&self, demande: &Demande) -> Res<Estimation> {
        let choix = self.base.lire(|c| choix::choisir(c, &self.reglages.statuts, &demande.selection))?;
        let mut excluded: Vec<Groupe> = Vec::new();
        for ecarte in &choix.ecartes {
            let code = ecarte.refus.code;
            match excluded.iter_mut().find(|g| g.code == code) {
                Some(groupe) => groupe.count += 1,
                None => excluded.push(Groupe { code, label: Refus::libelle(code), count: 1 }),
            }
        }
        let origine = self.origine(demande.origine);
        let model = self.reglages.claude_modele.clone();
        let par_email = if origine == Origine::Claude { claude::cout_estime(&model) } else { Some(0.0) };
        let emails = choix.retenus.len();
        Ok(Estimation {
            emails,
            max: choix::MAX_PAR_LOT,
            excluded,
            origine,
            model,
            usd: par_email.map(|p| p * emails as f64),
            per_email_usd: par_email,
        })
    }

    /// Refuse tout de suite une demande impossible, avant de lancer la tâche. Rend le nombre d'emails.
    pub fn verifier(&self, demande: &Demande) -> Res<usize> {
        self.redacteur(demande.origine)?;
        self.base.lire(|c| choix::exiger(c, &self.reglages.statuts, &demande.selection)).map(|d| d.len())
    }

    /// Rédige un brouillon par commerce. Les brouillons précédents restent tant qu'aucun nouveau n'est prêt (B32).
    pub async fn preparer(&self, tache: &Tache, demande: &Demande) -> Res<()> {
        let redacteur = self.redacteur(demande.origine)?;
        let r = &self.reglages;
        let destinataires = self.base.lire(|c| choix::exiger(c, &r.statuts, &demande.selection))?;
        let total = destinataires.len();
        tache.phase("redaction");
        tache.resultat("origine", redacteur.origine());
        let (mut lot, mut prets, mut pannes) = (None, 0, 0);
        let mut jetons = Jetons::default();
        let mut echecs: Vec<Echoue> = Vec::new();
        let mut arret = None;
        for (rang, Destinataire { commerce, adresse }) in destinataires.iter().enumerate() {
            tache.continuer()?;
            tache.progres(rang, total);
            tache.dire(format!("Rédaction pour {}…", commerce.name));
            let faits = self.base.lire(|c| {
                let dernier = if commerce.status == Statut::AContacter { None } else { commerce.email_sent_at.clone() };
                Faits::lire(c, commerce, r, dernier)
            })?;
            match tache.ou_annuler(redacteur.rediger(r, &faits)).await? {
                Ok(ecrit) => {
                    let texte = Texte {
                        objet: &ecrit.objet,
                        corps: &ecrit.corps,
                        origine: Some(redacteur.origine()),
                        site_vu: Some(brouillons::site_vu(commerce)),
                    };
                    lot = Some(self.base.ecrire(|tx| brouillons::ajouter(tx, lot, commerce, adresse, &texte))?);
                    prets += 1;
                    pannes = 0;
                    jetons.ajouter(ecrit.jetons);
                    tache.resultat("batch", lot);
                    tache.resultat("drafts", prets);
                    if redacteur.origine() == Origine::Claude {
                        tache.resultat("tokens", jetons);
                        tache.resultat("cost_usd", jetons.cout(&r.claude_modele));
                    }
                }
                Err(e) => {
                    tache.noter(format!("{} : {}", commerce.name, e.message));
                    let (osm_id, name) = (commerce.osm_id.clone(), commerce.name.clone());
                    echecs.push(Echoue { osm_id, name, error: e.message.clone() });
                    tache.resultat("errors", &echecs);
                    pannes = if e.suite == Suite::Passager { pannes + 1 } else { 0 };
                    if e.suite == Suite::Arreter || pannes >= PANNES {
                        arret = Some(e.message);
                        break;
                    }
                }
            }
        }
        if let Some(raison) = arret {
            let faits = if prets > 0 { format!(" {} à relire.", pluriel(prets, "brouillon")) } else { String::new() };
            return Err(Erreur::Service(format!("Rédaction arrêtée. {raison}{faits}")));
        }
        tache.progres(total, total);
        let mut message = format!("{} à relire", pluriel(prets, "brouillon"));
        if !echecs.is_empty() {
            message.push_str(&format!(", {} en échec", echecs.len()));
        }
        tache.noter(format!("{message}."));
        Ok(())
    }

    /// Réécrit un brouillon, par le même rédacteur sauf demande contraire.
    pub async fn regenerer(&self, id: i64, origine: Option<Origine>) -> Res<Brouillon> {
        let r = &self.reglages;
        let (faits, redacteur, site_vu) = self.base.lire(|c| {
            let b = brouillons::exiger_modifiable(c, id)?;
            let commerce = commerces::exiger(c, &b.osm_id)?;
            let relance = matches!(commerce.status, Statut::Contacte | Statut::Relance);
            let dernier = Regles::lire(c, &r.statuts, relance)?.derniers.au_commerce(&b.osm_id);
            let faits = Faits::lire(c, &commerce, r, dernier.filter(|_| relance).map(temps::ecrire))?;
            Ok((faits, self.redacteur(origine)?, brouillons::site_vu(&commerce)))
        })?;
        let ecrit = redacteur.rediger(r, &faits).await.map_err(|e| Erreur::Service(e.message))?;
        let texte = Texte {
            objet: &ecrit.objet,
            corps: &ecrit.corps,
            origine: Some(redacteur.origine()),
            site_vu: Some(site_vu),
        };
        // L'email a pu partir ou être retiré pendant la rédaction : `modifier` le vérifie.
        self.base.ecrire(|tx| brouillons::modifier(tx, id, &texte))
    }
}
