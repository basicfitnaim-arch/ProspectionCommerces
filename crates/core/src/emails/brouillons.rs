//! Brouillons et historique des envois.

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use serde::{Deserialize, Serialize};

use super::controles::{Avertissement, controler};
use super::redaction::LONGUEUR_OBJET;
use crate::analyse::EtatSite;
use crate::base::commerces::Commerce;
use crate::base::{Base, commerces};
use crate::reglages::Reglages;
use crate::suivi::{self, Canal, NouveauResultat, Resultat, Statut};
use crate::texte::couper;
use crate::{Erreur, Res, temps};

/// Envois montrés dans l'historique.
const HISTORIQUE: usize = 200;

/// Où en est un brouillon. Le texte est celui gardé en base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Etat {
    #[serde(rename = "brouillon")]
    Brouillon,
    #[serde(rename = "retiré")]
    Retire,
    #[serde(rename = "en cours")]
    EnCours,
    #[serde(rename = "envoyé")]
    Envoye,
    /// La connexion a été coupée au pire moment : l'email est peut-être arrivé (B30).
    #[serde(rename = "incertain")]
    Incertain,
}

impl Etat {
    fn lire(texte: &str) -> Self {
        match texte {
            "brouillon" => Self::Brouillon,
            "en cours" => Self::EnCours,
            "envoyé" => Self::Envoye,
            "incertain" => Self::Incertain,
            _ => Self::Retire,
        }
    }
}

/// Qui a rédigé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origine {
    Claude,
    Modele,
}

impl Origine {
    pub fn cle(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Modele => "modele",
        }
    }
}

/// Un email, avant ou après son envoi.
#[derive(Debug, Clone, Serialize)]
pub struct Brouillon {
    pub id: i64,
    pub batch: i64,
    pub osm_id: String,
    pub name: String,
    pub category: String,
    pub city: String,
    pub site_state: Option<EtatSite>,
    /// Statut actuel du commerce. Vide si le commerce a été supprimé.
    pub commerce_status: Option<Statut>,
    pub to_email: String,
    pub subject: String,
    pub body: String,
    pub warnings: Vec<Avertissement>,
    pub origine: Origine,
    pub status: Etat,
    pub created_at: String,
    pub sent_at: Option<String>,
    pub sent_from: Option<String>,
    pub sent_to: Option<String>,
    pub sent_text: Option<String>,
    pub test_mode: bool,
    /// Pourquoi le dernier envoi a échoué.
    pub error: String,
    /// [`site_vu`] au moment de la rédaction. Vide : inconnu.
    #[serde(skip)]
    pub site_vu: String,
}

const REQUETE: &str =
    "SELECT d.id, d.batch, d.osm_id, COALESCE(b.name,'') AS name, COALESCE(b.category,'') AS category,
    COALESCE(b.city,'') AS city, b.site_state, CASE WHEN b.osm_id IS NULL THEN NULL
    ELSE COALESCE(f.status,'a_contacter') END AS commerce_status, d.to_email, d.subject, d.body, d.warnings, d.origine,
    d.status, d.created_at, d.sent_at, d.sent_from, d.sent_to, d.sent_text, d.test_mode, d.error, d.site_vu
    FROM email_drafts d LEFT JOIN businesses b ON b.osm_id=d.osm_id LEFT JOIN followups f ON f.osm_id=d.osm_id";

fn brouillon(l: &Row<'_>) -> rusqlite::Result<Brouillon> {
    let etat: Option<String> = l.get("site_state")?;
    let statut: Option<String> = l.get("commerce_status")?;
    Ok(Brouillon {
        id: l.get("id")?,
        batch: l.get("batch")?,
        osm_id: l.get("osm_id")?,
        name: l.get("name")?,
        category: l.get("category")?,
        city: l.get("city")?,
        site_state: etat.as_deref().and_then(EtatSite::lire),
        commerce_status: statut.as_deref().and_then(Statut::lire),
        to_email: l.get("to_email")?,
        subject: l.get("subject")?,
        body: l.get("body")?,
        warnings: serde_json::from_str(&l.get::<_, String>("warnings")?).unwrap_or_default(),
        origine: if l.get::<_, String>("origine")? == "claude" { Origine::Claude } else { Origine::Modele },
        status: Etat::lire(&l.get::<_, String>("status")?),
        created_at: l.get("created_at")?,
        sent_at: l.get("sent_at")?,
        sent_from: l.get("sent_from")?,
        sent_to: l.get("sent_to")?,
        sent_text: l.get("sent_text")?,
        test_mode: l.get("test_mode")?,
        error: l.get("error")?,
        site_vu: l.get("site_vu")?,
    })
}

/// Ce que l'app sait du site d'un commerce. Un email qui en parle n'est vrai que tant que ce texte ne change pas.
pub fn site_vu(c: &Commerce) -> String {
    let etat = if c.website.is_empty() { None } else { c.site_state };
    let phrases: Vec<&str> = c.problems.iter().filter(|_| etat.is_some()).map(|p| p.phrase.as_str()).collect();
    serde_json::json!([c.website, c.social, etat, phrases]).to_string()
}

fn choisir(c: &Connection, suite: &str) -> Res<Vec<Brouillon>> {
    let mut requete = c.prepare_cached(&format!("{REQUETE} {suite}"))?;
    let lignes = requete.query_map([], brouillon)?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

pub fn lire(c: &Connection, id: i64) -> Res<Option<Brouillon>> {
    let mut requete = c.prepare_cached(&format!("{REQUETE} WHERE d.id=?"))?;
    Ok(requete.query_row([id], brouillon).optional()?)
}

/// Brouillons à relire, plus les emails dont l'envoi est en cours ou au résultat inconnu.
pub fn lister(c: &Connection) -> Res<Vec<Brouillon>> {
    choisir(
        c,
        "WHERE d.status IN ('brouillon','en cours','incertain') AND d.test_mode=0 OR d.status='en cours' ORDER BY d.id",
    )
}

/// Derniers envois, essais compris, du plus récent au plus ancien.
pub fn historique(c: &Connection) -> Res<Vec<Brouillon>> {
    let suite = format!(
        "WHERE d.status IN ('envoyé','incertain') ORDER BY julianday(d.sent_at) DESC, d.id DESC LIMIT {HISTORIQUE}"
    );
    choisir(c, &suite)
}

/// Le brouillon, s'il peut encore changer (B99).
pub fn exiger_modifiable(c: &Connection, id: i64) -> Res<Brouillon> {
    let deja = |message: &str| Err(Erreur::Accord { code: "deja_parti".into(), message: message.into() });
    match lire(c, id)? {
        Some(b) => match b.status {
            Etat::Brouillon => Ok(b),
            Etat::Envoye => deja("Cet email est déjà parti : il ne peut plus changer."),
            Etat::EnCours => deja("Cet email est en train de partir : il ne peut plus changer."),
            Etat::Incertain => deja("Cet email est peut-être déjà parti. Dites d'abord s'il est arrivé."),
            Etat::Retire => Err(Erreur::Introuvable("Brouillon introuvable.".into())),
        },
        None => Err(Erreur::Introuvable("Brouillon introuvable.".into())),
    }
}

/// Texte à enregistrer dans un brouillon.
#[derive(Debug, Clone)]
pub struct Texte<'a> {
    pub objet: &'a str,
    pub corps: &'a str,
    pub origine: Option<Origine>,
    /// Le site connu du rédacteur. Absent : texte corrigé à la main, qui ne dit rien de plus sur le site.
    pub site_vu: Option<String>,
}

/// Change le texte, et refait les contrôles.
pub fn modifier(tx: &Transaction<'_>, id: i64, texte: &Texte<'_>) -> Res<Brouillon> {
    let b = exiger_modifiable(tx, id)?;
    let objet = couper(&texte.objet.split_whitespace().collect::<Vec<_>>().join(" "), LONGUEUR_OBJET);
    let corps = texte.corps.replace("\r\n", "\n");
    let corps = corps.trim();
    if objet.is_empty() || corps.is_empty() {
        return Err(Erreur::saisie("L'objet et le texte ne peuvent pas être vides."));
    }
    let commerce = commerces::exiger(tx, &b.osm_id)?;
    let avertissements = serde_json::to_string(&controler(&objet, corps, &commerce))?;
    let origine = texte.origine.unwrap_or(b.origine).cle();
    tx.execute(
        "UPDATE email_drafts SET subject=?, body=?, warnings=?, origine=?, site_vu=COALESCE(?,site_vu), error=''
         WHERE id=? AND status='brouillon'",
        params![objet, corps, avertissements, origine, texte.site_vu, id],
    )?;
    exiger_modifiable(tx, id)
}

pub fn retirer(tx: &Transaction<'_>, id: i64) -> Res<()> {
    exiger_modifiable(tx, id)?;
    tx.execute("UPDATE email_drafts SET status='retiré' WHERE id=? AND status='brouillon'", [id])?;
    Ok(())
}

/// Ajoute un brouillon au lot. Le premier d'un lot retire les brouillons du lot précédent (B32).
pub(super) fn ajouter(
    tx: &Transaction<'_>,
    lot: Option<i64>,
    commerce: &Commerce,
    adresse: &str,
    texte: &Texte<'_>,
) -> Res<i64> {
    let lot = match lot {
        Some(lot) => lot,
        None => {
            tx.execute("UPDATE email_drafts SET status='retiré' WHERE status='brouillon'", [])?;
            tx.query_row("SELECT COALESCE(max(batch),0)+1 FROM email_drafts", [], |l| l.get(0))?
        }
    };
    let avertissements = controler(texte.objet, texte.corps, commerce);
    tx.prepare_cached(
        "INSERT INTO email_drafts (batch, osm_id, to_email, subject, body, warnings, origine, status, created_at, site_vu)
         VALUES (?,?,?,?,?,?,?,'brouillon',?,?)",
    )?
    .execute(params![
        lot,
        commerce.osm_id,
        adresse,
        texte.objet,
        texte.corps,
        serde_json::to_string(&avertissements)?,
        texte.origine.unwrap_or(Origine::Modele).cle(),
        temps::maintenant(),
        texte.site_vu.clone().unwrap_or_else(|| site_vu(commerce))
    ])?;
    Ok(lot)
}

/// Note un email réel dans le suivi : statut, date, rappel et historique (P8).
pub(super) fn noter_envoi(tx: &Transaction<'_>, r: &Reglages, osm_id: &str, objet: &str) -> Res<()> {
    let commerce = commerces::exiger(tx, osm_id)?;
    let relance = matches!(commerce.status, Statut::Contacte | Statut::Relance);
    let rappel = temps::aujourdhui() + chrono::Duration::days(r.emails.rappel_jours.into());
    let resultat = NouveauResultat {
        osm_id: osm_id.into(),
        canal: Canal::Email,
        resultat: if relance { Resultat::RelanceEnvoyee } else { Resultat::EmailEnvoye },
        note: objet.into(),
        relance: (r.emails.rappel_jours > 0).then(|| rappel.to_string()),
        rdv_at: None,
    };
    suivi::noter(tx, &resultat).map(|_| ())
}

/// À appeler au démarrage : un envoi interrompu par la fermeture de l'app a un résultat inconnu (B30).
/// Rend le nombre d'emails à vérifier.
pub fn reprendre_apres_arret(base: &Base) -> Res<usize> {
    base.ecrire(|tx| {
        // Un essai n'est allé que chez l'utilisateur : le brouillon redevient disponible.
        tx.execute(
            "UPDATE email_drafts SET status='brouillon', test_mode=0, sent_at=NULL, sent_from=NULL, sent_to=NULL,
                sent_text=NULL, message_id='' WHERE status='en cours' AND test_mode=1",
            [],
        )?;
        Ok(tx.execute(
            "UPDATE email_drafts SET status='incertain', error='L''app s''est fermée pendant l''envoi.'
             WHERE status='en cours'",
            [],
        )?)
    })
}

/// L'utilisateur dit si un email au résultat inconnu est parti. Sinon, il redevient un brouillon.
pub fn trancher(tx: &Transaction<'_>, r: &Reglages, id: i64, parti: bool) -> Res<()> {
    let b = lire(tx, id)?.filter(|b| b.status == Etat::Incertain && !b.test_mode);
    let b = b.ok_or_else(|| Erreur::Introuvable("Cet email n'attend pas de réponse.".into()))?;
    if parti {
        tx.execute("UPDATE email_drafts SET status='envoyé', error='' WHERE id=?", [id])?;
        // Le commerce a pu être supprimé depuis : l'email reste dans l'historique.
        if b.commerce_status.is_some() {
            noter_envoi(tx, r, &b.osm_id, &b.subject)?;
        }
    } else {
        liberer(tx, id, "")?;
    }
    Ok(())
}

/// Remet un email non parti parmi les brouillons, et rend sa place dans la limite du jour.
pub(super) fn liberer(tx: &Transaction<'_>, id: i64, erreur: &str) -> Res<()> {
    tx.execute(
        "UPDATE email_drafts SET status='brouillon', test_mode=0, sent_at=NULL, sent_from=NULL, sent_to=NULL,
            sent_text=NULL, message_id='', error=? WHERE id=? AND status IN ('en cours','incertain')",
        params![erreur, id],
    )?;
    tx.execute("DELETE FROM envois WHERE id=(SELECT max(id) FROM envois WHERE draft_id=?)", [id])?;
    Ok(())
}
