//! L'app ouverte : base, réglages, clés, réseau et tâches, partagés par toutes les commandes.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::base::Base;
use crate::chemins::Chemins;
use crate::emails::brouillons;
use crate::emails::smtp::Courrier;
use crate::journal::Journal;
use crate::osm::overpass::Memoire;
use crate::recherche::{self, Criteres};
use crate::reglages::Magasin;
use crate::reseau::Reseau;
use crate::secrets::{Secrets, Trousseau};
use crate::taches::{self, Genre, Gestionnaire};
use crate::tuiles::Tuiles;
use crate::{Erreur, NOM_APP, Res, VERSION};

/// Adresses des services qui ne se règlent pas. Les tests les remplacent.
#[derive(Debug, Clone)]
pub struct Adresses {
    pub notion: String,
    pub anthropic: String,
    pub pagespeed: String,
    /// Fichier signé des adresses par défaut (OSM-3). Vide : pas encore publié.
    pub services: String,
    /// Clé publique des mises à jour, au format de Tauri.
    pub cle_publique: String,
}

impl Default for Adresses {
    fn default() -> Self {
        Self {
            notion: crate::notion::ADRESSE.into(),
            anthropic: crate::emails::claude::ADRESSE.into(),
            pagespeed: crate::pagespeed::ADRESSE.into(),
            services: String::new(),
            cle_publique: String::new(),
        }
    }
}

/// Tout ce qui sort de l'ordinateur ou touche au système. Les tests en donnent une version simulée.
pub struct Exterieur {
    pub trousseau: Arc<dyn Trousseau>,
    pub reseau: Reseau,
    pub courrier: Courrier,
    pub adresses: Adresses,
}

pub struct App {
    pub chemins: Chemins,
    pub base: Base,
    pub reglages: Magasin,
    pub secrets: Secrets,
    pub reseau: Reseau,
    pub taches: Gestionnaire,
    pub journal: Arc<Journal>,
    pub tuiles: Tuiles,
    pub adresses: Adresses,
    pub courrier: Courrier,
    /// Dernière réponse du serveur Overpass personnel.
    pub memoire: Memoire,
    /// Recherches coupées par la dernière fermeture.
    interrompues: Mutex<Vec<Criteres>>,
    fermeture: AtomicBool,
    /// Ce que l'utilisateur doit savoir après l'ouverture : base restaurée, réglages remis à zéro…
    avertissements: Mutex<Vec<String>>,
}

impl App {
    pub fn ouvrir(dossier: &Path, dehors: Exterieur) -> Res<Arc<Self>> {
        let chemins = Chemins::ouvrir(dossier)?;
        let journal = Arc::new(Journal::ouvrir(&chemins.journal()));
        let secrets = Secrets::ouvrir(dehors.trousseau);
        journal.proteger(secrets.valeurs());
        journal.info(&format!("{NOM_APP} {VERSION} démarre"));
        let (base, restauration) = Base::ouvrir_ou_restaurer(&chemins)?;
        let reglages = Magasin::ouvrir(&chemins.reglages());
        let avertissements: Vec<String> = restauration.into_iter().chain(reglages.avertissement()).collect();
        for message in &avertissements {
            journal.erreur(message);
        }
        // Une seule app tourne à la fois : ce qui était « en cours » ne l'est plus.
        let interrompues = recherche::interrompues(&base)?;
        brouillons::reprendre_apres_arret(&base)?;
        let tuiles = Tuiles::ouvrir(chemins.tuiles());
        Ok(Arc::new(Self {
            chemins,
            base,
            reglages,
            secrets,
            reseau: dehors.reseau,
            taches: Gestionnaire::default(),
            journal,
            tuiles,
            adresses: dehors.adresses,
            courrier: dehors.courrier,
            memoire: Memoire::default(),
            interrompues: Mutex::new(interrompues),
            fermeture: AtomicBool::new(false),
            avertissements: Mutex::new(avertissements),
        }))
    }

    /// Sauvegarde du jour. À lancer hors du démarrage : elle lit toute la base.
    pub fn sauvegarder(&self) {
        if let Err(e) = self.base.sauvegarder(&self.chemins.sauvegardes()) {
            self.journal.erreur(&e.to_string());
            self.avertir(e.to_string());
        }
    }

    pub fn avertir(&self, message: String) {
        self.avertissements.lock().unwrap_or_else(PoisonError::into_inner).push(message);
    }

    /// Avertissements pas encore montrés.
    pub fn prendre_avertissements(&self) -> Vec<String> {
        std::mem::take(&mut *self.avertissements.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn prendre_interrompues(&self) -> Vec<Criteres> {
        std::mem::take(&mut *self.interrompues.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Vrai dès que l'utilisateur a demandé la fermeture.
    pub fn se_ferme(&self) -> bool {
        self.fermeture.load(Ordering::SeqCst)
    }

    /// Arrête la tâche en cours et attend qu'elle ait fini son étape (B13).
    pub async fn arreter(&self) -> bool {
        self.fermeture.store(true, Ordering::SeqCst);
        // Une recherche que l'utilisateur avait déjà annulée n'est pas à reprendre. La mise à jour des zones repart seule.
        let coupee = self
            .taches
            .etat()
            .is_some_and(|t| t.kind == Genre::Search && t.status == taches::Etat::Running && !t.cancelling);
        let ouvertes = if coupee { recherche::ouvertes(&self.base).unwrap_or_default() } else { Vec::new() };
        self.taches.annuler();
        let fini = self.taches.attendre_la_fin(Duration::from_secs(20)).await;
        if let Err(e) = recherche::a_reprendre(&self.base, &ouvertes) {
            self.journal.erreur(&format!("La recherche coupée ne sera pas proposée : {e}"));
        }
        self.journal.info(if fini { "Fermeture" } else { "Fermeture sans attendre la fin de la tâche" });
        fini
    }

    /// Efface la base, les sauvegardes, les réglages, les journaux et les clés (DON-3). L'app se ferme ensuite.
    pub fn tout_effacer(&self) -> Res<()> {
        self.taches.exiger_libre()?;
        self.secrets.tout_effacer()?;
        self.base.fermer()?;
        self.journal.fermer();
        self.reglages.effacer()?;
        let mut restes = Vec::new();
        for entree in std::fs::read_dir(&self.chemins.donnees)?.flatten() {
            let chemin = entree.path();
            let resultat =
                if chemin.is_dir() { std::fs::remove_dir_all(&chemin) } else { std::fs::remove_file(&chemin) };
            if resultat.is_err() {
                restes.push(chemin.display().to_string());
            }
        }
        if restes.is_empty() {
            Ok(())
        } else {
            Err(Erreur::interne(format!("Ces fichiers n'ont pas pu être effacés : {}", restes.join(", "))))
        }
    }

    /// App fermée au réseau, dans un dossier temporaire.
    #[cfg(any(test, feature = "essais"))]
    pub fn d_essai(noms: &[(&str, std::net::SocketAddr)], adresses: Adresses) -> (tempfile::TempDir, Arc<Self>) {
        let dossier = tempfile::tempdir().expect("dossier temporaire");
        let app = Self::ouvrir(&dossier.path().join("donnees"), Exterieur::d_essai(noms, adresses));
        (dossier, app.expect("app d'essai"))
    }
}

#[cfg(any(test, feature = "essais"))]
impl Exterieur {
    /// Seuls ces noms répondent, sur ces adresses. Les clés restent en mémoire.
    pub fn d_essai(noms: &[(&str, std::net::SocketAddr)], adresses: Adresses) -> Self {
        Self {
            trousseau: Arc::new(crate::secrets::TrousseauMemoire::default()),
            reseau: Reseau::d_essai(noms),
            courrier: Courrier::d_essai(noms, Vec::new(), Duration::from_secs(5)),
            adresses,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::Cle;

    #[test]
    fn don2_une_installation_neuve_est_vide() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        for table in ["businesses", "zones", "searches", "geocode_cache"] {
            let n: i64 = app
                .base
                .lire(|c| Ok(c.query_row(&format!("SELECT count(*) FROM {table}"), [], |l| l.get(0))?))
                .unwrap();
            assert_eq!(n, 0, "{table}");
        }
        assert!(app.reglages.lire().ville.is_empty(), "PL-3");
    }

    #[test]
    fn b112_b30_ce_qui_etait_en_cours_est_signale_a_l_ouverture() {
        let d = tempfile::tempdir().unwrap();
        let ouvrir = || App::ouvrir(d.path(), Exterieur::d_essai(&[], Adresses::default())).unwrap();
        let app = ouvrir();
        app.base
            .ecrire(|tx| {
                tx.execute_batch(
                    "INSERT INTO searches (zone, started_at, status) VALUES ('Lyon','x','en cours');
                     INSERT INTO email_drafts (batch, osm_id, to_email, subject, body, status, created_at)
                     VALUES (1,'node/1','a@b.test','o','c','en cours','x');",
                )?;
                Ok(())
            })
            .unwrap();
        drop(app);
        let lire = |sql: &str| ouvrir().base.lire(|c| Ok(c.query_row(sql, [], |l| l.get::<_, String>(0))?)).unwrap();
        assert_eq!(lire("SELECT status FROM searches"), "interrompue");
        assert_eq!(lire("SELECT status FROM email_drafts"), "incertain");
    }

    #[test]
    fn don3_tout_effacer_ne_laisse_rien() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        app.secrets.ecrire(Cle::Notion, "ntn_FAUX00000000000000000000000000001").unwrap();
        app.sauvegarder();
        app.reglages
            .modifier(|r| {
                r.ville = "Lyon".into();
                Ok(())
            })
            .unwrap();
        app.tout_effacer().unwrap();
        assert_eq!(std::fs::read_dir(&app.chemins.donnees).unwrap().count(), 0);
        assert!(!app.secrets.present(Cle::Notion));
    }

    #[tokio::test]
    async fn b13_fermer_annule_puis_attend() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        let fini = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let temoin = fini.clone();
        app.taches
            .lancer(crate::taches::Genre::Search, |t| async move {
                let resultat = t.dormir(Duration::from_secs(60)).await;
                // L'étape en cours se termine avant la fermeture.
                tokio::time::sleep(Duration::from_millis(50)).await;
                temoin.store(true, std::sync::atomic::Ordering::SeqCst);
                resultat
            })
            .unwrap();
        assert!(app.arreter().await);
        assert!(fini.load(std::sync::atomic::Ordering::SeqCst));
    }
}
