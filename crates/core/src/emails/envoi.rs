//! Envoi des brouillons confirmés, un par un, avec tous les contrôles refaits avant chacun.
//!
//! Un email est marqué « en cours » dans la base avant de partir. Quoi qu'il arrive ensuite, il ne repart
//! jamais seul : au pire son résultat est inconnu et l'utilisateur tranche (B30).

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

use super::brouillons::{self, Brouillon, Etat};
use super::choix::{Refus, Regles};
use super::controles::{Avertissement, controler};
use super::fiches::{Fiche, Fiches, Lues};
use super::message::{self, Contenu, Courriel};
use super::smtp::{Compte, Connexion, Courrier, Echec, Issue};
use crate::base::{Base, commerces};
use crate::reglages::{Emails, Magasin, Reglages};
use crate::secrets::{Cle, Secrets};
use crate::taches::Tache;
use crate::texte::pluriel;
use crate::{Erreur, Res, temps};

/// Demande d'envoi, telle que confirmée.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Demande {
    pub ids: Vec<i64>,
    pub confirmed: bool,
    /// Mode affiché dans la fenêtre de confirmation. S'il a changé, rien ne part (B26).
    pub test_mode: Option<bool>,
    /// Ces brouillons relancent des commerces déjà contactés.
    pub relance: bool,
}

/// Un email prêt, dans la fenêtre de confirmation.
#[derive(Debug, Clone, Serialize)]
pub struct AEnvoyer {
    pub id: i64,
    pub osm_id: String,
    pub name: String,
    /// Adresse du commerce, relue à l'instant.
    pub to: String,
    /// Adresse d'avant, si elle a changé depuis la rédaction.
    pub previous_to: Option<String>,
    /// Qui recevra vraiment l'email.
    pub actual_to: String,
    pub warnings: Vec<Avertissement>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Exclu {
    pub id: i64,
    pub osm_id: String,
    pub name: String,
    #[serde(flatten)]
    pub refus: Refus,
}

/// Contenu de la fenêtre de confirmation.
#[derive(Debug, Clone, Serialize)]
pub struct Controle {
    pub to_send: Vec<AEnvoyer>,
    pub excluded: Vec<Exclu>,
    pub test_mode: bool,
    pub test_address: String,
    pub sender: String,
    pub delay_s: f64,
    pub daily_max: u32,
    pub sent_today: u32,
    /// Ce qui manque dans les Réglages. Vide : l'envoi est possible.
    pub missing: Vec<&'static str>,
    /// Pourquoi l'envoi réel est impossible à cause de Notion (OPT-5).
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct Envoye {
    id: i64,
    osm_id: String,
    name: String,
    to: String,
}

#[derive(Debug, Clone, Serialize)]
struct Echoue {
    id: i64,
    name: String,
    error: String,
}

/// Résultat du lot, mis à jour après chaque email.
#[derive(Debug, Default, Serialize)]
struct Bilan {
    sent: Vec<Envoye>,
    failed: Vec<Echoue>,
    excluded: Vec<Exclu>,
    uncertain: Vec<Envoye>,
    test_mode: bool,
}

impl Bilan {
    fn montrer(&self, tache: &Tache) {
        tache.resultat("sent", &self.sent);
        tache.resultat("failed", &self.failed);
        tache.resultat("excluded", &self.excluded);
        tache.resultat("uncertain", &self.uncertain);
        tache.resultat("test_mode", self.test_mode);
    }

    fn phrase(&self) -> String {
        let accord = if self.sent.len() > 1 { "s" } else { "" };
        let mode = if self.test_mode { " (mode test)" } else { "" };
        let mut phrase = format!(
            "{} envoyé{accord}{mode}, {}, {} en échec",
            pluriel(self.sent.len(), "email"),
            pluriel(self.excluded.len(), "exclu"),
            self.failed.len()
        );
        if !self.uncertain.is_empty() {
            phrase.push_str(&format!(", {} au résultat inconnu", self.uncertain.len()));
        }
        phrase + "."
    }
}

/// Emails partis aujourd'hui depuis cette adresse, essais compris, à l'heure du poste (MAIL-5, B145).
pub fn envoyes_aujourdhui(c: &Connection, adresse: &str) -> Res<u32> {
    let debut = temps::debut_du_jour(temps::aujourdhui());
    Ok(c.prepare_cached("SELECT count(*) FROM envois WHERE lower(sent_from)=lower(?) AND julianday(at)>=julianday(?)")?
        .query_row([adresse.trim(), &debut], |l| l.get(0))?)
}

/// Réglages sans lesquels rien ne peut partir (ID-1).
pub fn manques(r: &Reglages, secrets: &Secrets) -> Vec<&'static str> {
    let e = &r.emails;
    let vide = |t: &str| t.trim().is_empty();
    let sans_contact = [&r.adresse, &r.telephone, &r.site].iter().all(|t| vide(t));
    [
        (vide(&e.hote), "serveur SMTP"),
        (vide(&e.adresse), "adresse d'envoi"),
        (!secrets.present(Cle::Smtp), "mot de passe"),
        (vide(&r.nom), "votre nom"),
        (vide(&r.entreprise), "votre entreprise"),
        (sans_contact, "un moyen de contact (adresse, téléphone ou site)"),
        (e.mode_test && vide(&e.adresse_test), "adresse de test"),
    ]
    .into_iter()
    .filter_map(|(manque, nom)| manque.then_some(nom))
    .collect()
}

/// Vrai si l'adresse affichée a été saisie par l'utilisateur, et non lue dans OpenStreetMap.
fn saisie_a_la_main(c: &Connection, osm_id: &str) -> Res<bool> {
    let mut requete = c.prepare_cached("SELECT email_manuel<>'' FROM businesses WHERE osm_id=?")?;
    Ok(requete.query_row([osm_id], |l| l.get(0)).optional()?.unwrap_or(false))
}

fn sans_doublons(ids: &[i64]) -> Vec<i64> {
    let mut vus = HashSet::new();
    ids.iter().copied().filter(|id| vus.insert(*id)).collect()
}

/// Ce que Notion a dit d'un commerce, ou pourquoi on ne sait pas.
fn injoignable(raison: String) -> Refus {
    Refus::nouveau("notion", format!("Notion ne répond pas : {raison}"))
}

/// La fiche d'un commerce parmi celles relues.
fn fiche_de(lues: &mut Lues, osm_id: &str) -> Result<Option<Fiche>, Refus> {
    let illisible = |raison| Refus::nouveau("notion", format!("Statut Notion illisible : {raison}"));
    lues.remove(osm_id).transpose().map_err(illisible)
}

/// Un email marqué « en cours », prêt à partir.
struct Depart {
    courriel: Courriel,
    envoye: Envoye,
    objet: String,
}

enum Reservation {
    /// Brouillon retiré, déjà parti, ou inconnu.
    Ignore,
    Exclu(Refus),
    /// Message impossible à construire (B94).
    Invalide(String),
    Pret(Box<Depart>),
}

/// Suite donnée à un email.
enum Apres {
    Suivant,
    /// La connexion a été perdue sans que rien ne parte.
    Recommencer,
}

/// Connexion du lot, et pertes à la suite.
#[derive(Default)]
struct Ligne {
    connexion: Option<Connexion>,
    pertes: u32,
}

/// Envoie les emails.
#[derive(Clone)]
pub struct Postier {
    pub base: Base,
    pub magasin: Magasin,
    pub secrets: Secrets,
    pub courrier: Courrier,
    /// Notion, s'il est configuré.
    pub fiches: Option<Arc<dyn Fiches>>,
}

impl Postier {
    /// Contrôle tous les brouillons, sans rien envoyer ni rien écrire.
    pub async fn controler(&self, ids: &[i64], relance: bool) -> Res<Controle> {
        if ids.is_empty() {
            return Err(Erreur::saisie("Aucun brouillon sélectionné."));
        }
        let r = self.magasin.lire();
        let e = &r.emails;
        let mut adresses = HashSet::new();
        let (examens, sent_today) = self.base.lire(|c| {
            let regles = Regles::lire(c, &r.statuts, relance)?;
            let mut examens = Vec::new();
            for id in sans_doublons(ids) {
                let Some((b, commerce)) = lire_brouillon(c, id)? else { continue };
                let examen = examiner(c, &regles, &b, &commerce, None, &mut adresses)?;
                examens.push((b, commerce, examen));
            }
            Ok((examens, envoyes_aujourdhui(c, &e.adresse)?))
        })?;
        let mut places = e.max_par_jour.saturating_sub(sent_today) as usize;
        let mut controle = Controle {
            to_send: Vec::new(),
            excluded: Vec::new(),
            test_mode: e.mode_test,
            test_address: e.adresse_test.clone(),
            sender: e.adresse.clone(),
            delay_s: e.delai_s,
            daily_max: e.max_par_jour,
            sent_today,
            missing: manques(&r, &self.secrets),
            blocked: self.blocage(e),
        };
        let a_relire: Vec<String> =
            examens.iter().filter(|(_, _, examen)| examen.is_ok()).map(|(b, ..)| b.osm_id.clone()).collect();
        let mut lues = match &self.fiches {
            Some(fiches) if places > 0 && !a_relire.is_empty() => fiches.relire(&a_relire).await.map_err(injoignable),
            _ => Ok(Lues::new()),
        };
        self.base.lire(|c| {
            let regles = Regles::lire(c, &r.statuts, relance)?;
            for (b, commerce, examen) in &examens {
                let fiche = match (examen, &mut lues) {
                    (Err(refus), _) => Err(refus.clone()),
                    (Ok(_), _) if places == 0 => Err(plafond(e)),
                    (Ok(_), Err(refus)) => Err(refus.clone()),
                    (Ok(_), Ok(lues)) => fiche_de(lues, &b.osm_id),
                };
                let issue = match fiche {
                    Ok(fiche) => regles.examiner(c, commerce, fiche.as_ref())?,
                    Err(refus) => Err(refus),
                };
                match issue {
                    Ok(to) => {
                        places -= 1;
                        controle.to_send.push(AEnvoyer {
                            id: b.id,
                            osm_id: b.osm_id.clone(),
                            name: commerce.name.clone(),
                            previous_to: Some(b.to_email.clone()).filter(|avant| *avant != to),
                            actual_to: if e.mode_test { e.adresse_test.clone() } else { to.clone() },
                            to,
                            warnings: controler(&b.subject, &b.body, commerce),
                        });
                    }
                    Err(refus) => controle.excluded.push(exclu(b, refus)),
                }
            }
            Ok(())
        })?;
        Ok(controle)
    }

    fn blocage(&self, e: &Emails) -> Option<String> {
        if e.mode_test { None } else { self.fiches.as_ref().and_then(|f| f.blocage()) }
    }

    /// Refuse tout de suite une demande impossible, avant de lancer la tâche.
    pub fn verifier(&self, demande: &Demande) -> Res<()> {
        self.exiger_pret(demande).map(|_| ())
    }

    fn exiger_pret(&self, demande: &Demande) -> Res<(Reglages, Compte)> {
        if !demande.confirmed {
            return Err(Erreur::saisie("Envoi non confirmé."));
        }
        if demande.ids.is_empty() {
            return Err(Erreur::saisie("Aucun brouillon sélectionné."));
        }
        let r = self.magasin.lire();
        let manques = manques(&r, &self.secrets);
        let mot_de_passe = self.secrets.lire(Cle::Smtp).filter(|_| manques.is_empty());
        let Some(mot_de_passe) = mot_de_passe else {
            return Err(Erreur::Saisie(format!("Réglages incomplets : {}.", manques.join(", "))));
        };
        if demande.test_mode != Some(r.emails.mode_test) {
            return Err(Erreur::Accord {
                code: "mode_change".into(),
                message:
                    "Le mode d'envoi a changé depuis la confirmation. Relisez la liste, puis confirmez de nouveau."
                        .into(),
            });
        }
        if let Some(message) = self.blocage(&r.emails) {
            return Err(Erreur::Accord { code: "notion_incomplet".into(), message });
        }
        let compte = Compte::nouveau(&r, mot_de_passe);
        Ok((r, compte))
    }

    /// Envoie les brouillons confirmés. Le résultat de la tâche dit ce qu'est devenu chacun (B69).
    pub async fn envoyer(&self, tache: &Tache, demande: &Demande) -> Res<()> {
        let (r, compte) = self.exiger_pret(demande)?;
        let mut bilan = Bilan { test_mode: r.emails.mode_test, ..Default::default() };
        let mut ligne = Ligne::default();
        tache.phase("envoi");
        let fin = self.boucle(tache, demande, &r, &compte, &mut bilan, &mut ligne).await;
        if let Some(connexion) = ligne.connexion {
            connexion.fermer().await;
        }
        bilan.montrer(tache);
        tache.noter(bilan.phrase());
        fin
    }

    async fn boucle(
        &self,
        tache: &Tache,
        demande: &Demande,
        r: &Reglages,
        compte: &Compte,
        bilan: &mut Bilan,
        ligne: &mut Ligne,
    ) -> Res<()> {
        let ids = sans_doublons(&demande.ids);
        let mut adresses = HashSet::new();
        let mut notion: Option<Refus> = None;
        let mut pause = false;
        for (rang, id) in ids.iter().enumerate() {
            tache.progres(rang, ids.len());
            if pause {
                self.attendre(tache, r.emails.delai_s).await?;
                pause = false;
            }
            loop {
                tache.continuer()?;
                self.exiger_memes_reglages(&r.emails)?;
                // Premier contrôle local : inutile de déranger Notion ou le serveur pour un brouillon écarté.
                let lu = self.base.lire(|c| {
                    let Some((b, commerce)) = lire_brouillon(c, *id)? else { return Ok(None) };
                    let regles = Regles::lire(c, &r.statuts, demande.relance)?;
                    let refus = examiner(c, &regles, &b, &commerce, None, &mut adresses.clone())?.err();
                    let plein = envoyes_aujourdhui(c, &r.emails.adresse)? >= r.emails.max_par_jour;
                    Ok(Some((b, commerce, refus.or_else(|| plein.then(|| plafond(&r.emails))))))
                })?;
                let Some((b, commerce, refus)) = lu else { break };
                if let Some(refus) = refus.or_else(|| notion.clone()) {
                    bilan.excluded.push(exclu(&b, refus));
                    bilan.montrer(tache);
                    break;
                }
                let fiche = match &self.fiches {
                    None => Ok(None),
                    Some(fiches) => {
                        match tache.ou_annuler(fiches.relire(std::slice::from_ref(&commerce.osm_id))).await? {
                            Ok(mut lues) => fiche_de(&mut lues, &commerce.osm_id),
                            Err(raison) => {
                                // Notion ne répond plus : les suivants sont écartés sans attendre (B97, OPT-7).
                                notion = Some(injoignable(raison));
                                continue;
                            }
                        }
                    }
                };
                let fiche = match fiche {
                    Ok(fiche) => fiche,
                    Err(refus) => {
                        bilan.excluded.push(exclu(&b, refus));
                        bilan.montrer(tache);
                        break;
                    }
                };
                self.connecter(tache, compte, ligne).await?;
                tache.dire(format!("Envoi à {}…", b.name));
                let reservation =
                    self.base.ecrire(|tx| reserver(tx, r, *id, demande.relance, fiche.as_ref(), &mut adresses))?;
                let depart = match reservation {
                    Reservation::Ignore => break,
                    Reservation::Exclu(refus) => {
                        bilan.excluded.push(exclu(&b, refus));
                        bilan.montrer(tache);
                        break;
                    }
                    Reservation::Invalide(error) => {
                        tache.noter(format!("{} : {error}", b.name));
                        bilan.failed.push(Echoue { id: *id, name: b.name.clone(), error });
                        bilan.montrer(tache);
                        break;
                    }
                    Reservation::Pret(depart) => depart,
                };
                let adresse = depart.envoye.to.clone();
                // Un essai ne va que chez l'utilisateur : il ne réserve rien pour l'équipe.
                let fiches = self.fiches.as_ref().filter(|_| !r.emails.mode_test);
                if let Some(fiches) = fiches
                    && let Err(raison) = fiches.reserver(&commerce.osm_id, &temps::maintenant()).await
                {
                    self.base.ecrire(|tx| brouillons::liberer(tx, *id, ""))?;
                    adresses.remove(&adresse);
                    notion = Some(injoignable(raison));
                    continue;
                }
                let deja_partis = bilan.sent.len() + bilan.uncertain.len();
                let apres = self.remettre(tache, r, *depart, bilan, ligne).await;
                if let Some(fiches) = fiches
                    && bilan.sent.len() + bilan.uncertain.len() == deja_partis
                {
                    let avant = fiche.as_ref().and_then(|f| f.email_envoye_le.as_deref());
                    if let Err(raison) = fiches.liberer(&commerce.osm_id, avant).await {
                        tache.noter(format!("{} : la date d'envoi est restée dans Notion. {raison}", commerce.name));
                    }
                }
                match apres? {
                    Apres::Suivant => {
                        pause = true;
                        break;
                    }
                    Apres::Recommencer => {
                        adresses.remove(&adresse);
                    }
                }
            }
        }
        tache.progres(ids.len(), ids.len());
        Ok(())
    }

    /// Le mode test, l'adresse ou le serveur changés pendant l'envoi arrêtent le lot (B08).
    fn exiger_memes_reglages(&self, depart: &Emails) -> Res<()> {
        let e = self.magasin.lire().emails;
        let cle = |e: &Emails| {
            (e.mode_test, e.adresse_test.clone(), e.adresse.clone(), e.hote.clone(), e.port, e.identifiant.clone())
        };
        if cle(&e) == cle(depart) {
            return Ok(());
        }
        Err(Erreur::Accord {
            code: "mode_change".into(),
            message:
                "Les réglages d'envoi ont changé : l'envoi s'est arrêté. Les emails restants n'ont pas été envoyés."
                    .into(),
        })
    }

    /// Attente au hasard entre 1 et 1,8 fois le délai choisi, après un succès comme après un échec.
    async fn attendre(&self, tache: &Tache, delai_s: f64) -> Res<()> {
        let secondes = delai_s * rand::random_range(1.0..1.8);
        if secondes >= 1.0 {
            tache.dire(format!("Pause de {secondes:.0} s avant le prochain email…"));
        }
        tache.dormir(Duration::from_secs_f64(secondes)).await
    }

    /// Ouvre la connexion, ou vérifie qu'elle tient toujours.
    async fn connecter(&self, tache: &Tache, compte: &Compte, ligne: &mut Ligne) -> Res<()> {
        if let Some(connexion) = &mut ligne.connexion {
            if connexion.vivante().await {
                return Ok(());
            }
            ligne.connexion = None;
        }
        tache.dire(format!("Connexion à {}…", compte.hote));
        ligne.connexion = Some(tache.ou_annuler(self.courrier.connecter(compte)).await??);
        Ok(())
    }

    /// Envoie un email réservé et note ce qu'il est devenu. Ne s'interrompt pas en cours de route.
    async fn remettre(
        &self,
        tache: &Tache,
        r: &Reglages,
        depart: Depart,
        bilan: &mut Bilan,
        ligne: &mut Ligne,
    ) -> Res<Apres> {
        let Depart { courriel, envoye, objet } = depart;
        let id = envoye.id;
        let issue = match &mut ligne.connexion {
            Some(connexion) => connexion.envoyer(&courriel).await,
            None => Issue::Coupe,
        };
        let mut echouer = |echec: &Echec| {
            tache.noter(format!("{} : {}", envoye.name, echec.message));
            bilan.failed.push(Echoue { id, name: envoye.name.clone(), error: echec.message.clone() });
        };
        match issue {
            Issue::Parti => {
                ligne.pertes = 0;
                self.base.ecrire(|tx| conclure(tx, r, &envoye, &objet, Etat::Envoye))?;
                tache.noter(format!("Email envoyé : {}", envoye.name));
                bilan.sent.push(envoye);
            }
            Issue::Refuse(echec) => {
                self.base.ecrire(|tx| brouillons::liberer(tx, id, &echec.message))?;
                echouer(&echec);
            }
            Issue::ExpediteurRefuse(echec) => {
                self.base.ecrire(|tx| brouillons::liberer(tx, id, &echec.message))?;
                echouer(&echec);
                return Err(echec.into());
            }
            Issue::Coupe => {
                ligne.connexion = None;
                ligne.pertes += 1;
                self.base.ecrire(|tx| brouillons::liberer(tx, id, ""))?;
                if ligne.pertes > 1 {
                    let message = "La connexion au serveur d'envoi a été coupée deux fois de suite : l'envoi s'est arrêté. \
                                   Les emails restants sont toujours dans vos brouillons.";
                    return Err(Erreur::service(message));
                }
                tache.noter("Connexion au serveur d'envoi perdue : nouvelle tentative.");
                return Ok(Apres::Recommencer);
            }
            Issue::Incertain => {
                ligne.connexion = None;
                self.base.ecrire(|tx| conclure(tx, r, &envoye, &objet, Etat::Incertain))?;
                tache.noter(format!(
                    "{} : connexion coupée pendant l'envoi, l'email est peut-être arrivé.",
                    envoye.name
                ));
                bilan.uncertain.push(envoye);
            }
        }
        bilan.montrer(tache);
        Ok(Apres::Suivant)
    }

    /// « Envoyer un email de test » : écrit à l'utilisateur et dit ce qui bloque (MAIL-3). Rend l'adresse utilisée.
    pub async fn essayer(&self) -> Res<String> {
        let r = self.magasin.lire();
        let e = &r.emails;
        let manque = [(&e.hote, "serveur SMTP"), (&e.adresse, "adresse d'envoi")];
        if let Some((_, nom)) = manque.iter().find(|(valeur, _)| valeur.trim().is_empty()) {
            return Err(Erreur::Saisie(format!("Réglages incomplets : {nom}.")));
        }
        let mot_de_passe =
            self.secrets.lire(Cle::Smtp).ok_or_else(|| Erreur::saisie("Réglages incomplets : mot de passe."))?;
        let vers = if e.adresse_test.trim().is_empty() { &e.adresse } else { &e.adresse_test }.trim().to_string();
        let courriel = message::essai(&r, &vers)?;
        let mut connexion = self.courrier.connecter(&Compte::nouveau(&r, mot_de_passe)).await?;
        let issue = connexion.envoyer(&courriel).await;
        connexion.fermer().await;
        match issue {
            Issue::Parti => {
                self.base.ecrire(|tx| compter(tx, &e.adresse, true, None))?;
                Ok(vers)
            }
            Issue::Refuse(echec) | Issue::ExpediteurRefuse(echec) => Err(echec.into()),
            Issue::Coupe | Issue::Incertain => {
                Err(Erreur::service("La connexion au serveur d'envoi a été coupée pendant l'essai. Réessayez."))
            }
        }
    }
}

fn exclu(b: &Brouillon, refus: Refus) -> Exclu {
    Exclu { id: b.id, osm_id: b.osm_id.clone(), name: b.name.clone(), refus }
}

fn plafond(e: &Emails) -> Refus {
    let texte = format!("limite de {} emails par jour atteinte (anti-spam) : à envoyer demain", e.max_par_jour);
    Refus::nouveau("plafond", texte)
}

/// Un brouillon encore à envoyer, avec son commerce. Un identifiant inconnu ou déjà traité est ignoré.
fn lire_brouillon(c: &Connection, id: i64) -> Res<Option<(Brouillon, commerces::Commerce)>> {
    let Some(b) = brouillons::lire(c, id)?.filter(|b| b.status == Etat::Brouillon) else {
        return Ok(None);
    };
    Ok(commerces::lire(c, &b.osm_id)?.map(|commerce| (b, commerce)))
}

/// Toutes les règles d'un brouillon, sauf le plafond : celles du commerce, puis le texte, puis les doublons du lot.
fn examiner(
    c: &Connection,
    regles: &Regles<'_>,
    b: &Brouillon,
    commerce: &commerces::Commerce,
    fiche: Option<&Fiche>,
    adresses: &mut HashSet<String>,
) -> Res<Result<String, Refus>> {
    let adresse = match regles.examiner(c, commerce, fiche)? {
        Ok(adresse) => adresse,
        Err(refus) => return Ok(Err(refus)),
    };
    if b.site_vu != brouillons::site_vu(commerce) {
        return Ok(Err(Refus::nouveau("redaction", "Le site a changé depuis la rédaction : régénérez le texte")));
    }
    if let Some(bloquant) = controler(&b.subject, &b.body, commerce).into_iter().find(|a| a.bloquant) {
        return Ok(Err(Refus::nouveau("texte", format!("Texte à corriger : {}", bloquant.texte))));
    }
    if !adresses.insert(adresse.clone()) {
        return Ok(Err(Refus::nouveau("doublon", "même adresse qu'un autre email du lot")));
    }
    Ok(Ok(adresse))
}

/// Refait tous les contrôles et marque l'email « en cours », dans une seule transaction (B09, B11, B30).
fn reserver(
    tx: &Transaction<'_>,
    r: &Reglages,
    id: i64,
    relance: bool,
    fiche: Option<&Fiche>,
    adresses: &mut HashSet<String>,
) -> Res<Reservation> {
    let Some((b, commerce)) = lire_brouillon(tx, id)? else {
        return Ok(Reservation::Ignore);
    };
    let e = &r.emails;
    if envoyes_aujourdhui(tx, &e.adresse)? >= e.max_par_jour {
        return Ok(Reservation::Exclu(plafond(e)));
    }
    let regles = Regles::lire(tx, &r.statuts, relance)?;
    let adresse = match examiner(tx, &regles, &b, &commerce, fiche, adresses)? {
        Ok(adresse) => adresse,
        Err(refus) => return Ok(Reservation::Exclu(refus)),
    };
    let test = e.mode_test.then(|| e.adresse_test.trim());
    let contenu =
        Contenu { objet: &b.subject, corps: &b.body, commerce: &adresse, osm: !saisie_a_la_main(tx, &b.osm_id)?, test };
    let courriel = match message::construire(r, &contenu) {
        Ok(courriel) => courriel,
        Err(erreur) => return Ok(Reservation::Invalide(erreur.to_string())),
    };
    let to = test.unwrap_or(&adresse).to_string();
    let marque = tx.execute(
        "UPDATE email_drafts SET status='en cours', to_email=?, sent_at=?, sent_from=?, sent_to=?, sent_text=?,
            test_mode=?, message_id=?, error='' WHERE id=? AND status='brouillon'",
        params![
            adresse,
            temps::maintenant(),
            e.adresse.trim(),
            to,
            courriel.texte,
            e.mode_test,
            courriel.message_id,
            id
        ],
    )?;
    if marque == 0 {
        return Ok(Reservation::Ignore);
    }
    compter(tx, &e.adresse, e.mode_test, Some(id))?;
    let envoye = Envoye { id, osm_id: b.osm_id, name: commerce.name, to: adresse };
    Ok(Reservation::Pret(Box::new(Depart { courriel, envoye, objet: b.subject })))
}

/// Ajoute un envoi au compte du jour.
fn compter(tx: &Transaction<'_>, adresse: &str, test: bool, id: Option<i64>) -> Res<()> {
    tx.execute(
        "INSERT INTO envois (at, sent_from, test_mode, draft_id) VALUES (?,?,?,?)",
        params![temps::maintenant(), adresse.trim(), test, id],
    )?;
    Ok(())
}

/// Note un email parti, ou peut-être parti.
fn conclure(tx: &Transaction<'_>, r: &Reglages, envoye: &Envoye, objet: &str, etat: Etat) -> Res<()> {
    let (texte, erreur) = match etat {
        Etat::Incertain => ("incertain", "La connexion a été coupée pendant l'envoi."),
        _ => ("envoyé", ""),
    };
    if r.emails.mode_test {
        // L'essai reste dans l'historique, et le brouillon redevient disponible pour l'envoi réel (P8).
        tx.execute(
            "INSERT INTO email_drafts (batch, osm_id, to_email, subject, body, warnings, origine, status, created_at,
                sent_at, sent_from, sent_to, sent_text, test_mode, message_id, error)
             SELECT batch, osm_id, to_email, subject, body, warnings, origine, ?1, created_at,
                sent_at, sent_from, sent_to, sent_text, test_mode, message_id, ?2 FROM email_drafts WHERE id=?3",
            params![texte, erreur, envoye.id],
        )?;
        let essai = tx.last_insert_rowid();
        // L'essai garde sa place dans le compte du jour, sous son propre numéro.
        tx.execute("UPDATE envois SET draft_id=? WHERE draft_id=?", [essai, envoye.id])?;
        return brouillons::liberer(tx, envoye.id, "");
    }
    tx.execute("UPDATE email_drafts SET status=?, error=? WHERE id=?", params![texte, erreur, envoye.id])?;
    if etat == Etat::Envoye {
        brouillons::noter_envoi(tx, r, &envoye.osm_id, objet)?;
    }
    Ok(())
}
