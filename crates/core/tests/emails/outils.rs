//! Un poste d'essai : base, réglages, clés et serveur SMTP simulé. Tous les noms sont inventés.

use std::sync::Mutex;
use std::time::Duration;

use futures::future::BoxFuture;
use prospection_core::base::Base;
use prospection_core::base::commerces::{self, Commerce, DonneesOsm};
use prospection_core::emails::brouillons::{self, Brouillon};
use prospection_core::emails::envoi::{Demande, Postier};
use prospection_core::emails::fiches::{Fiche, Fiches, Lues};
use prospection_core::emails::smtp::Courrier;
use prospection_core::reglages::{Emails, Magasin, Reglages};
use prospection_core::secrets::{Cle, Secrets};
use prospection_core::suivi::{self, Changements, Statut};
use prospection_core::taches::Tache;
use prospection_core::{Erreur, Res, temps};
use serde_json::Value;
use tempfile::TempDir;

use crate::smtp::{Chiffrement, HOTE, MOT_DE_PASSE, Smtp, Sort};

pub const ENVOI: &str = "camille@atelier.test";
pub const ESSAI: &str = "essai@atelier.test";

pub fn reglages() -> Reglages {
    Reglages {
        nom: "Camille Exemple".into(),
        entreprise: "Atelier Exemple".into(),
        activite: "Je crée des sites pour les commerces de quartier.".into(),
        telephone: "01 23 45 67 89".into(),
        emails: Emails {
            hote: HOTE.into(),
            adresse: ENVOI.into(),
            adresse_test: ESSAI.into(),
            mode_test: false,
            delai_s: 0.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn regler(magasin: &Magasin, changer: impl FnOnce(&mut Reglages)) {
    magasin
        .modifier(|r| {
            changer(r);
            Ok(())
        })
        .unwrap();
}

pub struct Poste {
    pub dossier: TempDir,
    pub base: Base,
    pub magasin: Magasin,
    pub secrets: Secrets,
}

impl Poste {
    pub fn nouveau() -> Self {
        let (dossier, base) = Base::d_essai();
        let magasin = Magasin::ouvrir(&dossier.path().join("reglages.json"));
        regler(&magasin, |r| *r = reglages());
        let secrets = Secrets::d_essai();
        secrets.ecrire(Cle::Smtp, MOT_DE_PASSE).unwrap();
        Self { dossier, base, magasin, secrets }
    }

    pub fn regler(&self, changer: impl FnOnce(&mut Reglages)) {
        regler(&self.magasin, changer);
    }

    /// Un commerce sans site, vérifié par l'utilisateur, au potentiel « Fort ».
    pub fn commerce(&self, numero: i64, nom: &str, email: &str) -> String {
        let osm_id = format!("node/{numero}");
        let donnees = DonneesOsm {
            osm_id: osm_id.clone(),
            name: nom.into(),
            category: "Boulangerie".into(),
            city: "Lyon".into(),
            phone: "0102030405".into(),
            email: email.into(),
            ..Default::default()
        };
        self.base
            .ecrire(|tx| {
                let zone = commerces::zone(tx, "Lyon")?;
                commerces::enregistrer(tx, &donnees, &zone, &temps::maintenant())?;
                tx.execute(
                    "UPDATE businesses SET sans_site_verifie_le=?, priority=?, potential_auto='Fort' WHERE osm_id=?",
                    (temps::maintenant(), 100 - numero, &osm_id),
                )?;
                Ok(())
            })
            .unwrap();
        osm_id
    }

    pub fn sql(&self, requete: &str) {
        self.base.ecrire(|tx| Ok(tx.execute_batch(requete)?)).unwrap();
    }

    pub fn nombre(&self, requete: &str) -> i64 {
        self.base.lire(|c| Ok(c.query_row(requete, [], |l| l.get(0))?)).unwrap()
    }

    pub fn relire(&self, osm_id: &str) -> Commerce {
        self.base.lire(|c| commerces::exiger(c, osm_id)).unwrap()
    }

    pub fn statut(&self, osm_id: &str, statut: Statut) {
        let changements = Changements { status: Some(statut), ..Default::default() };
        self.base.ecrire(|tx| suivi::modifier(tx, osm_id, &changements)).unwrap();
    }

    /// Un brouillon sans défaut pour ce commerce.
    pub fn brouillon(&self, osm_id: &str) -> i64 {
        let site_vu = brouillons::site_vu(&self.relire(osm_id));
        self.base
            .ecrire(|tx| {
                tx.execute(
                    "INSERT INTO email_drafts (batch, osm_id, to_email, subject, body, created_at, site_vu)
                     SELECT 1, osm_id, lower(email), 'Une question', 'Bonjour,

Je n''ai pas trouvé de site à votre nom.', ?, ? FROM businesses WHERE osm_id=?",
                    (temps::maintenant(), site_vu, osm_id),
                )?;
                Ok(tx.last_insert_rowid())
            })
            .unwrap()
    }

    /// Autant de commerces que demandé, avec un brouillon chacun.
    pub fn lot(&self, nombre: i64) -> Vec<i64> {
        (1..=nombre)
            .map(|n| self.brouillon(&self.commerce(n, &format!("Commerce {n}"), &format!("contact@c{n}.test"))))
            .collect()
    }

    pub fn lire(&self, id: i64) -> Brouillon {
        self.base.lire(|c| brouillons::lire(c, id)).unwrap().unwrap()
    }

    pub fn etats(&self, ids: &[i64]) -> Vec<String> {
        ids.iter().map(|id| serde_json::to_value(self.lire(*id).status).unwrap().as_str().unwrap().into()).collect()
    }

    pub fn postier(&self, smtp: &Smtp) -> Postier {
        Postier {
            base: self.base.clone(),
            magasin: self.magasin.clone(),
            secrets: self.secrets.clone(),
            courrier: Courrier::d_essai(&[(HOTE, smtp.adresse)], smtp.racine.clone(), Duration::from_secs(2)),
            fiches: None,
        }
    }
}

pub fn confirme(ids: &[i64], test_mode: bool) -> Demande {
    Demande { ids: ids.into(), confirmed: true, test_mode: Some(test_mode), relance: false }
}

/// Envoie et rend le résultat de la tâche.
pub async fn envoyer(postier: &Postier, demande: &Demande) -> (Res<()>, Value) {
    let tache = Tache::d_essai();
    let resultat = postier.envoyer(&tache, demande).await;
    (resultat, tache.instantane().result)
}

pub async fn accepter() -> Smtp {
    Smtp::nouveau(Chiffrement::Starttls, |_| Sort::Accepter).await
}

pub fn code(erreur: &Erreur) -> &str {
    erreur.code()
}

pub fn liste<'a>(valeur: &'a Value, cle: &str, champ: &str) -> Vec<&'a str> {
    valeur[cle].as_array().unwrap().iter().map(|v| v[champ].as_str().unwrap_or_default()).collect()
}

/// Notion simulé. Un commerce sans réponse n'a pas de fiche.
#[derive(Default)]
pub struct FauxNotion {
    pub reponses: Mutex<Lues>,
    /// Notion ne répond pas.
    pub panne: Option<String>,
    /// Refuse d'écrire la date d'envoi.
    pub lecture_seule: bool,
    pub lectures: Mutex<usize>,
    /// Dates écrites, dans l'ordre : commerce, puis date ou rien.
    pub dates: Mutex<Vec<(String, Option<String>)>>,
    pub blocage: Option<String>,
}

impl FauxNotion {
    pub fn repond(&self, osm_id: &str, reponse: Result<Fiche, String>) {
        self.reponses.lock().unwrap().insert(osm_id.into(), reponse);
    }

    pub fn statut(&self, osm_id: &str, statut: Statut) {
        self.repond(osm_id, Ok(Fiche { statut, email_envoye_le: None }));
    }

    pub fn dates(&self) -> Vec<(String, bool)> {
        self.dates.lock().unwrap().iter().map(|(id, date)| (id.clone(), date.is_some())).collect()
    }

    fn dater(&self, osm_id: &str, date: Option<&str>) -> Result<(), String> {
        if self.lecture_seule {
            return Err("écriture refusée".into());
        }
        self.dates.lock().unwrap().push((osm_id.into(), date.map(String::from)));
        Ok(())
    }
}

impl Fiches for FauxNotion {
    fn relire<'a>(&'a self, osm_ids: &'a [String]) -> BoxFuture<'a, Result<Lues, String>> {
        Box::pin(async move {
            *self.lectures.lock().unwrap() += 1;
            if let Some(raison) = &self.panne {
                return Err(raison.clone());
            }
            let reponses = self.reponses.lock().unwrap();
            Ok(osm_ids.iter().filter_map(|id| Some((id.clone(), reponses.get(id)?.clone()))).collect())
        })
    }

    fn reserver<'a>(&'a self, osm_id: &'a str, date: &'a str) -> BoxFuture<'a, Result<(), String>> {
        Box::pin(async move { self.dater(osm_id, Some(date)) })
    }

    fn liberer<'a>(&'a self, osm_id: &'a str, avant: Option<&'a str>) -> BoxFuture<'a, Result<(), String>> {
        Box::pin(async move { self.dater(osm_id, avant) })
    }

    fn blocage(&self) -> Option<String> {
        self.blocage.clone()
    }
}
