//! Suivi commercial : statut, rappels, résultats d'appel et de visite, rendez-vous (P6).

use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::base::commerces;
use crate::potentiel::Potentiel;
use crate::{Erreur, Res, temps};

/// Les sept rôles d'un statut. Leur libellé est un réglage, le code ne lit que le rôle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Statut {
    #[default]
    AContacter,
    Contacte,
    Relance,
    Interesse,
    Client,
    PasInteresse,
    NePasContacter,
}

impl Statut {
    pub const TOUS: [Self; 7] = [
        Self::AContacter,
        Self::Contacte,
        Self::Relance,
        Self::Interesse,
        Self::Client,
        Self::PasInteresse,
        Self::NePasContacter,
    ];

    pub fn cle(self) -> &'static str {
        match self {
            Self::AContacter => "a_contacter",
            Self::Contacte => "contacte",
            Self::Relance => "relance",
            Self::Interesse => "interesse",
            Self::Client => "client",
            Self::PasInteresse => "pas_interesse",
            Self::NePasContacter => "ne_pas_contacter",
        }
    }

    pub fn lire(cle: &str) -> Option<Self> {
        Self::TOUS.into_iter().find(|s| s.cle() == cle)
    }

    /// Plus rien à vendre pour l'instant : ni appel, ni email.
    pub fn est_ferme(self) -> bool {
        matches!(self, Self::Client | Self::PasInteresse | Self::NePasContacter)
    }
}

/// Par où le commerce a été contacté.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Canal {
    Appel,
    Visite,
    Email,
}

/// Résultat d'un contact, noté en un clic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resultat {
    PasDeReponse,
    ARappeler,
    RendezVous,
    Interesse,
    PasInteresse,
    NePlusContacter,
    /// Premier email envoyé par l'app.
    EmailEnvoye,
    /// Email de relance envoyé par l'app.
    RelanceEnvoyee,
}

/// Nom écrit en base, le même que dans l'interface.
fn cle_de(valeur: impl Serialize) -> String {
    serde_json::to_value(valeur).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

impl Resultat {
    /// Statut après ce résultat. Un statut ne recule jamais seul, et « Ne pas contacter » ne se lève qu'à la main.
    fn statut_apres(self, avant: Statut) -> Statut {
        use Statut::{AContacter, Client, Contacte, Interesse, NePasContacter, PasInteresse, Relance};
        match (self, avant) {
            (_, NePasContacter) | (Self::NePlusContacter, _) => NePasContacter,
            (_, Client) => Client,
            (Self::PasInteresse, _) => PasInteresse,
            (Self::RendezVous | Self::Interesse, _) => Interesse,
            (_, AContacter) => Contacte,
            (Self::ARappeler, Contacte | PasInteresse) | (Self::RelanceEnvoyee, Contacte) => Relance,
            (_, autre) => autre,
        }
    }
}

/// Résultat à noter.
#[derive(Debug, Clone, Deserialize)]
pub struct NouveauResultat {
    pub osm_id: String,
    pub canal: Canal,
    pub resultat: Resultat,
    #[serde(default)]
    pub note: String,
    /// Jour du rappel choisi, `AAAA-MM-JJ`.
    #[serde(default)]
    pub relance: Option<String>,
    /// Date et heure du rendez-vous.
    #[serde(default)]
    pub rdv_at: Option<String>,
}

/// Une ligne de l'historique d'un commerce.
#[derive(Debug, Clone, Serialize)]
pub struct Interaction {
    pub id: i64,
    pub osm_id: String,
    pub at: String,
    pub canal: String,
    pub resultat: String,
    pub note: String,
    pub annulee: bool,
}

/// Partie du suivi qu'un résultat change.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Etat {
    status: Statut,
    relance: Option<String>,
    rdv_at: Option<String>,
    last_contact_at: Option<String>,
    email_sent_at: Option<String>,
}

/// Gardé avec chaque ligne, pour pouvoir l'annuler.
#[derive(Serialize, Deserialize)]
struct Trace {
    avant: Etat,
    apres: Etat,
    /// Adresse ajoutée à la liste d'exclusion par ce résultat.
    exclue: Option<String>,
}

fn etat(c: &Connection, osm_id: &str) -> Res<Etat> {
    let lu = c
        .prepare_cached("SELECT status, relance, rdv_at, last_contact_at, email_sent_at FROM followups WHERE osm_id=?")?
        .query_row([osm_id], |l| {
            Ok(Etat {
                status: Statut::lire(&l.get::<_, String>(0)?).unwrap_or_default(),
                relance: l.get(1)?,
                rdv_at: l.get(2)?,
                last_contact_at: l.get(3)?,
                email_sent_at: l.get(4)?,
            })
        })
        .optional()?;
    Ok(lu.unwrap_or_default())
}

fn ecrire_etat(tx: &Transaction<'_>, osm_id: &str, e: &Etat) -> Res<()> {
    tx.prepare_cached(
        "INSERT INTO followups (osm_id, status, relance, rdv_at, last_contact_at, email_sent_at, updated_at, dirty)
         VALUES (?1,?2,?3,?4,?5,?6,?7,1)
         ON CONFLICT(osm_id) DO UPDATE SET status=excluded.status, relance=excluded.relance, rdv_at=excluded.rdv_at,
            last_contact_at=excluded.last_contact_at, email_sent_at=excluded.email_sent_at,
            updated_at=excluded.updated_at, dirty=1",
    )?
    .execute(params![
        osm_id,
        e.status.cle(),
        e.relance,
        e.rdv_at,
        e.last_contact_at,
        e.email_sent_at,
        temps::maintenant()
    ])?;
    Ok(())
}

fn jour(texte: &str) -> Res<NaiveDate> {
    temps::jour_local(texte.trim()).ok_or_else(|| Erreur::saisie("Cette date n'est pas valable."))
}

/// Jour d'un rendez-vous, tel qu'il est écrit : son heure est celle du poste, même sans fuseau.
fn jour_du_rdv(rdv: &str) -> Res<NaiveDate> {
    jour(rdv)?;
    jour(rdv.get(..10).unwrap_or(rdv))
}

/// Note un résultat : met à jour le statut et le rappel, et ajoute une ligne à l'historique. Rend son numéro.
pub fn noter(tx: &Transaction<'_>, n: &NouveauResultat) -> Res<i64> {
    let commerce = commerces::exiger(tx, &n.osm_id)?;
    let maintenant = temps::maintenant();
    let dans = |jours| Some(temps::plus_jours_ouvres(temps::aujourdhui(), jours).to_string());
    let choisie = n.relance.as_deref().filter(|r| !r.trim().is_empty()).map(jour).transpose()?.map(|j| j.to_string());
    let avant = etat(tx, &n.osm_id)?;
    let mut apres = Etat { status: n.resultat.statut_apres(avant.status), ..avant.clone() };
    apres.last_contact_at = Some(maintenant.clone());
    match n.resultat {
        Resultat::PasDeReponse => apres.relance = choisie.or_else(|| dans(2)),
        Resultat::Interesse => apres.relance = choisie.or_else(|| dans(3)),
        Resultat::ARappeler => {
            apres.relance = Some(choisie.ok_or_else(|| Erreur::saisie("Choisissez la date du rappel."))?);
        }
        Resultat::RendezVous => {
            let rdv = n.rdv_at.as_deref().map(str::trim).filter(|r| !r.is_empty());
            let rdv = rdv.ok_or_else(|| Erreur::saisie("Choisissez la date du rendez-vous."))?;
            apres.relance = Some(jour_du_rdv(rdv)?.to_string());
            apres.rdv_at = Some(rdv.to_string());
        }
        Resultat::EmailEnvoye | Resultat::RelanceEnvoyee => {
            apres.email_sent_at = Some(maintenant.clone());
            apres.relance = choisie.or(apres.relance);
        }
        Resultat::PasInteresse | Resultat::NePlusContacter => {}
    }
    if matches!(apres.status, Statut::PasInteresse | Statut::NePasContacter) {
        apres.relance = None;
    }
    let exclue = match n.resultat {
        Resultat::NePlusContacter => exclure(tx, &commerce.email, NE_PLUS_CONTACTER)?.then_some(commerce.email),
        _ => None,
    };
    ecrire_etat(tx, &n.osm_id, &apres)?;
    tx.execute(
        "INSERT INTO interactions (osm_id, at, canal, resultat, note, avant) VALUES (?,?,?,?,?,?)",
        params![
            n.osm_id,
            maintenant,
            cle_de(n.canal),
            cle_de(n.resultat),
            n.note.trim(),
            serde_json::to_string(&Trace { avant, apres, exclue })?
        ],
    )?;
    Ok(tx.last_insert_rowid())
}

/// Annule le dernier résultat noté. Ce que l'utilisateur a changé depuis reste.
pub fn annuler(tx: &Transaction<'_>, id: i64) -> Res<String> {
    let (osm_id, trace, dernier): (String, String, bool) = tx
        .query_row(
            "SELECT osm_id, avant, NOT EXISTS (SELECT 1 FROM interactions s
                WHERE s.osm_id=i.osm_id AND s.id>i.id AND s.annulee_le IS NULL)
             FROM interactions i WHERE id=? AND annulee_le IS NULL",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| Erreur::Introuvable("Ce résultat est déjà annulé.".into()))?;
    if !dernier {
        return Err(Erreur::saisie("Annulez d'abord le résultat noté après celui-ci."));
    }
    let trace: Trace = serde_json::from_str(&trace)?;
    let mut e = etat(tx, &osm_id)?;
    if e.status == trace.apres.status {
        e.status = trace.avant.status;
    }
    for (actuel, apres, avant) in [
        (&mut e.relance, &trace.apres.relance, &trace.avant.relance),
        (&mut e.rdv_at, &trace.apres.rdv_at, &trace.avant.rdv_at),
        (&mut e.last_contact_at, &trace.apres.last_contact_at, &trace.avant.last_contact_at),
        (&mut e.email_sent_at, &trace.apres.email_sent_at, &trace.avant.email_sent_at),
    ] {
        if actuel == apres {
            actuel.clone_from(avant);
        }
    }
    ecrire_etat(tx, &osm_id, &e)?;
    if let Some(email) = trace.exclue {
        tx.execute("DELETE FROM exclusions WHERE email=?", [email.trim().to_lowercase()])?;
    }
    tx.execute("UPDATE interactions SET annulee_le=? WHERE id=?", params![temps::maintenant(), id])?;
    Ok(osm_id)
}

/// Historique d'un commerce, du plus récent au plus ancien.
pub fn historique(c: &Connection, osm_id: &str) -> Res<Vec<Interaction>> {
    let mut requete = c.prepare_cached(
        "SELECT id, osm_id, at, canal, resultat, note, annulee_le IS NOT NULL FROM interactions
         WHERE osm_id=? ORDER BY id DESC",
    )?;
    let lignes = requete.query_map([osm_id], |l| {
        Ok(Interaction {
            id: l.get(0)?,
            osm_id: l.get(1)?,
            at: l.get(2)?,
            canal: l.get(3)?,
            resultat: l.get(4)?,
            note: l.get(5)?,
            annulee: l.get(6)?,
        })
    })?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

/// Changements faits à la main dans la fiche. Un champ absent ne change pas, un texte vide efface.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Changements {
    pub status: Option<Statut>,
    pub relance: Option<String>,
    pub rdv_at: Option<String>,
    pub note: Option<String>,
    /// Vide : revenir au potentiel calculé.
    pub potential: Option<String>,
    pub contact_name: Option<String>,
    pub assigned: Option<String>,
}

/// Enregistre des changements faits à la main.
pub fn modifier(tx: &Transaction<'_>, osm_id: &str, ch: &Changements) -> Res<()> {
    let commerce = commerces::exiger(tx, osm_id)?;
    let mut e = etat(tx, osm_id)?;
    let plein = |t: &str| Some(t.trim().to_string()).filter(|t| !t.is_empty());
    if let Some(relance) = &ch.relance {
        e.relance = plein(relance).map(|r| jour(&r)).transpose()?.map(|j| j.to_string());
    }
    if let Some(rdv) = &ch.rdv_at {
        if let Some(rdv) = plein(rdv) {
            jour(&rdv)?;
        }
        e.rdv_at = plein(rdv);
    }
    if let Some(statut) = ch.status {
        if e.status == Statut::NePasContacter && statut != e.status {
            rendre_joignable(tx, osm_id, &commerce.email)?;
        }
        e.status = statut;
        if matches!(statut, Statut::PasInteresse | Statut::NePasContacter) {
            e.relance = None;
        }
        if statut == Statut::NePasContacter {
            exclure(tx, &commerce.email, NE_PLUS_CONTACTER)?;
        }
    }
    ecrire_etat(tx, osm_id, &e)?;
    if let Some(potentiel) = &ch.potential {
        let choix = plein(potentiel)
            .map(|p| Potentiel::lire(&p).ok_or_else(|| Erreur::saisie("Ce potentiel n'existe pas.")))
            .transpose()?
            .map(Potentiel::texte);
        tx.execute("UPDATE followups SET potential=? WHERE osm_id=?", params![choix, osm_id])?;
    }
    for (colonne, valeur) in [("note", &ch.note), ("contact_name", &ch.contact_name), ("assigned", &ch.assigned)] {
        if let Some(valeur) = valeur {
            tx.execute(&format!("UPDATE followups SET {colonne}=? WHERE osm_id=?"), [valeur.trim(), osm_id])?;
        }
    }
    Ok(())
}

/// Une adresse à ne plus contacter.
#[derive(Debug, Clone, Serialize)]
pub struct Exclusion {
    pub email: String,
    pub raison: String,
    pub ajoutee_le: String,
}

/// Raison d'une exclusion posée par le statut, et non par une demande du commerçant.
const NE_PLUS_CONTACTER: &str = "Ne plus contacter";

/// L'utilisateur revient sur « Ne pas contacter » : l'exclusion que ce statut avait posée est retirée. Une demande
/// du commerçant (« STOP ») reste, comme l'exclusion d'un autre commerce à la même adresse.
fn rendre_joignable(tx: &Transaction<'_>, osm_id: &str, email: &str) -> Res<()> {
    tx.execute(
        "DELETE FROM exclusions WHERE email=?1 AND raison=?2 AND NOT EXISTS (
            SELECT 1 FROM businesses b JOIN followups f ON f.osm_id=b.osm_id
            WHERE f.status='ne_pas_contacter' AND b.osm_id<>?3 AND lower(trim(b.email))=?1)",
        params![email.trim().to_lowercase(), NE_PLUS_CONTACTER, osm_id],
    )?;
    Ok(())
}

/// Ajoute une adresse à la liste d'exclusion. Rend vrai si elle n'y était pas.
pub fn exclure(tx: &Transaction<'_>, email: &str, raison: &str) -> Res<bool> {
    let email = email.trim().to_lowercase();
    if email.is_empty() {
        return Ok(false);
    }
    Ok(tx.execute(
        "INSERT OR IGNORE INTO exclusions (email, raison, ajoutee_le) VALUES (?,?,?)",
        params![email, raison, temps::maintenant()],
    )? > 0)
}

pub fn est_exclue(c: &Connection, email: &str) -> Res<bool> {
    let mut requete = c.prepare_cached("SELECT 1 FROM exclusions WHERE email=?")?;
    Ok(requete.exists([email.trim().to_lowercase()])?)
}

pub fn retirer_exclusion(tx: &Transaction<'_>, email: &str) -> Res<()> {
    tx.execute("DELETE FROM exclusions WHERE email=?", [email.trim().to_lowercase()])?;
    Ok(())
}

pub fn exclusions(c: &Connection) -> Res<Vec<Exclusion>> {
    let mut requete = c.prepare_cached("SELECT email, raison, ajoutee_le FROM exclusions ORDER BY email")?;
    let lignes =
        requete.query_map([], |l| Ok(Exclusion { email: l.get(0)?, raison: l.get(1)?, ajoutee_le: l.get(2)? }))?;
    Ok(lignes.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::Base;
    use crate::base::commerces::tests::{ajouter, donnees, relire};
    use crate::base::commerces::{Commerce, DonneesOsm};

    const ID: &str = "node/1";

    fn base() -> (tempfile::TempDir, Base) {
        let (d, base) = Base::d_essai();
        ajouter(&base, &DonneesOsm { email: "Patron@Exemple.test".into(), ..donnees(ID, "Le Fournil") }, "Lyon");
        (d, base)
    }

    fn resultat(r: Resultat) -> NouveauResultat {
        NouveauResultat {
            osm_id: ID.into(),
            canal: Canal::Appel,
            resultat: r,
            note: String::new(),
            relance: None,
            rdv_at: None,
        }
    }

    fn poser(base: &Base, statut: Statut) {
        base.ecrire(|tx| modifier(tx, ID, &Changements { status: Some(statut), ..Default::default() })).unwrap();
    }

    fn apres(base: &Base, n: &NouveauResultat) -> (i64, Commerce) {
        let id = base.ecrire(|tx| noter(tx, n)).unwrap();
        (id, relire(base, ID))
    }

    #[test]
    fn p6_chaque_resultat_pose_le_statut_et_le_rappel() {
        let ouvres = |n| Some(temps::plus_jours_ouvres(temps::aujourdhui(), n).to_string());
        for (r, statut, relance) in [
            (Resultat::PasDeReponse, Statut::Contacte, ouvres(2)),
            (Resultat::Interesse, Statut::Interesse, ouvres(3)),
            (Resultat::PasInteresse, Statut::PasInteresse, None),
            (Resultat::NePlusContacter, Statut::NePasContacter, None),
        ] {
            let (_d, base) = base();
            let (_, c) = apres(&base, &resultat(r));
            assert_eq!((c.status, c.relance), (statut, relance), "{r:?}");
            assert!(c.last_contact_at.is_some());
        }
        let (_d, base) = base();
        let rappel = NouveauResultat { relance: Some("2027-02-03".into()), ..resultat(Resultat::ARappeler) };
        assert_eq!(apres(&base, &rappel).1.status, Statut::Contacte);
        let c = apres(&base, &rappel).1;
        assert_eq!((c.status, c.relance.as_deref()), (Statut::Relance, Some("2027-02-03")));
        let rdv = NouveauResultat { rdv_at: Some("2027-02-05T14:30".into()), ..resultat(Resultat::RendezVous) };
        let c = apres(&base, &rdv).1;
        assert_eq!((c.status, c.relance.as_deref()), (Statut::Interesse, Some("2027-02-05")));
        assert_eq!(c.rdv_at.as_deref(), Some("2027-02-05T14:30"));
    }

    #[test]
    fn p6_un_statut_ne_recule_jamais_seul() {
        let (_d, base) = base();
        poser(&base, Statut::Client);
        for r in [Resultat::PasDeReponse, Resultat::Interesse, Resultat::PasInteresse, Resultat::EmailEnvoye] {
            assert_eq!(apres(&base, &resultat(r)).1.status, Statut::Client, "{r:?}");
        }
        poser(&base, Statut::NePasContacter);
        for r in [Resultat::PasDeReponse, Resultat::Interesse, Resultat::RelanceEnvoyee] {
            let c = apres(&base, &resultat(r)).1;
            assert_eq!((c.status, c.relance), (Statut::NePasContacter, None), "{r:?}");
        }
    }

    #[test]
    fn p6_une_date_est_demandee_pour_un_rappel_ou_un_rendez_vous() {
        let (_d, base) = base();
        for n in [
            resultat(Resultat::ARappeler),
            resultat(Resultat::RendezVous),
            NouveauResultat { relance: Some("demain".into()), ..resultat(Resultat::ARappeler) },
        ] {
            assert!(matches!(base.ecrire(|tx| noter(tx, &n)), Err(Erreur::Saisie(_))));
        }
        assert!(base.lire(|c| historique(c, ID)).unwrap().is_empty());
    }

    #[test]
    fn p6_annuler_rend_le_suivi_d_avant() {
        let (_d, base) = base();
        poser(&base, Statut::Contacte);
        let avant = relire(&base, ID);
        let (premier, _) = apres(&base, &resultat(Resultat::Interesse));
        let (second, _) = apres(&base, &resultat(Resultat::NePlusContacter));
        assert!(base.lire(|c| est_exclue(c, "patron@exemple.test ")).unwrap());
        assert!(base.ecrire(|tx| annuler(tx, premier)).is_err(), "le dernier d'abord");
        base.ecrire(|tx| annuler(tx, second)).unwrap();
        assert!(!base.lire(|c| est_exclue(c, "patron@exemple.test")).unwrap());
        // Une note prise entre-temps reste.
        let note = Changements { note: Some("Voir Paul".into()), ..Default::default() };
        base.ecrire(|tx| modifier(tx, ID, &note)).unwrap();
        base.ecrire(|tx| annuler(tx, premier)).unwrap();
        assert!(base.ecrire(|tx| annuler(tx, premier)).is_err(), "déjà annulé");
        let c = relire(&base, ID);
        assert_eq!(
            (c.status, &c.relance, &c.last_contact_at),
            (Statut::Contacte, &avant.relance, &avant.last_contact_at)
        );
        assert_eq!(c.note, "Voir Paul");
        assert!(base.lire(|c| historique(c, ID)).unwrap().iter().all(|i| i.annulee));
    }

    #[test]
    fn revenir_de_ne_pas_contacter_rend_l_adresse_mais_jamais_apres_un_stop() {
        let (_d, base) = base();
        let exclue = || base.lire(|c| est_exclue(c, "patron@exemple.test")).unwrap();
        poser(&base, Statut::NePasContacter);
        assert!(exclue());
        poser(&base, Statut::AContacter);
        assert!(!exclue(), "« Vous pourrez revenir en arrière »");

        // La même adresse sert à un autre commerce, lui aussi à ne pas contacter.
        ajouter(&base, &DonneesOsm { email: "patron@exemple.test".into(), ..donnees("node/2", "Annexe") }, "Lyon");
        let refus = Changements { status: Some(Statut::NePasContacter), ..Default::default() };
        base.ecrire(|tx| modifier(tx, "node/2", &refus)).unwrap();
        poser(&base, Statut::NePasContacter);
        poser(&base, Statut::AContacter);
        assert!(exclue());

        base.ecrire(|tx| retirer_exclusion(tx, "patron@exemple.test")).unwrap();
        base.ecrire(|tx| exclure(tx, "patron@exemple.test", "Demande reçue")).unwrap();
        poser(&base, Statut::NePasContacter);
        poser(&base, Statut::AContacter);
        assert!(exclue(), "une demande du commerçant reste");
    }

    #[test]
    fn le_rappel_d_un_rendez_vous_tardif_tombe_le_bon_jour() {
        let (_d, base) = base();
        for heure in ["00:15", "12:00", "23:45"] {
            let rdv = NouveauResultat { rdv_at: Some(format!("2027-07-10T{heure}")), ..resultat(Resultat::RendezVous) };
            assert_eq!(apres(&base, &rdv).1.relance.as_deref(), Some("2027-07-10"), "{heure}");
        }
    }

    #[test]
    fn b04_un_statut_choisi_a_la_main_est_garde_et_part_vers_notion() {
        let (_d, base) = base();
        let ch = Changements {
            status: Some(Statut::NePasContacter),
            potential: Some("Fort".into()),
            contact_name: Some(" Mme Roche ".into()),
            ..Default::default()
        };
        base.ecrire(|tx| modifier(tx, ID, &ch)).unwrap();
        let c = relire(&base, ID);
        assert_eq!((c.potentiel(), c.contact_name.as_str()), (Potentiel::Fort, "Mme Roche"));
        assert!(base.lire(|c| est_exclue(c, "patron@exemple.test")).unwrap());
        let dirty: i64 = base.lire(|c| Ok(c.query_row("SELECT dirty FROM followups", [], |l| l.get(0))?)).unwrap();
        assert_eq!(dirty, 1);
        let auto = Changements { potential: Some(String::new()), ..Default::default() };
        base.ecrire(|tx| modifier(tx, ID, &auto)).unwrap();
        assert_eq!(relire(&base, ID).potential_manuel, None);
        let faux = Changements { potential: Some("Énorme".into()), ..Default::default() };
        assert!(base.ecrire(|tx| modifier(tx, ID, &faux)).is_err());
    }
}
