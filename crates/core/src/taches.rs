//! Tâches longues : une à la fois, avec progression, journal et annulation en moins d'une seconde.

use std::collections::VecDeque;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use crate::{Erreur, Res, temps};

const LIGNES_JOURNAL: usize = 200;
/// Envoyées à l'interface : les dernières.
const LIGNES_MONTREES: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    Search,
    Pending,
    Preview,
    Sync,
    Emails,
    Send,
    Region,
    Weekly,
    Import,
}

impl Genre {
    /// Nom montré à l'utilisateur, par exemple à la fermeture de l'app.
    pub fn nom(self) -> &'static str {
        match self {
            Self::Search => "recherche de commerces",
            Self::Pending => "analyse des sites",
            Self::Preview => "aperçu",
            Self::Sync => "synchronisation avec Notion",
            Self::Emails => "rédaction des emails",
            Self::Send => "envoi des emails",
            Self::Region => "téléchargement d'une région",
            Self::Weekly => "mise à jour hebdomadaire",
            Self::Import => "import",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Etat {
    Running,
    Done,
    Cancelled,
    Error,
}

#[derive(Debug, Clone, Serialize)]
pub struct Instantane {
    /// Change à chaque tâche : une tâche très courte est vue même si elle est déjà finie (B61).
    pub id: u64,
    pub kind: Genre,
    pub label: &'static str,
    pub status: Etat,
    pub phase: String,
    pub message: String,
    /// Code de l'erreur, vide sinon. `region` demande par exemple l'accord pour un téléchargement.
    pub code: String,
    pub done: usize,
    /// 0 : durée inconnue.
    pub total: usize,
    pub log: Vec<String>,
    /// Numéro de la première ligne de `log`, pour que chaque ligne garde le sien.
    pub log_debut: usize,
    pub result: Value,
    /// Secondes depuis le départ, figées à la fin (D48).
    pub elapsed: u64,
    /// Vrai entre la demande d'arrêt et l'arrêt.
    pub cancelling: bool,
    /// Quand la tâche a fini.
    pub finie_le: Option<String>,
}

struct Donnees {
    status: Etat,
    phase: String,
    message: String,
    code: String,
    done: usize,
    total: usize,
    log: VecDeque<String>,
    /// Lignes déjà sorties du journal.
    sorties: usize,
    result: Value,
    fin: Option<Instant>,
    finie_le: Option<String>,
}

struct Interieur {
    id: u64,
    genre: Genre,
    debut: Instant,
    annulation: CancellationToken,
    donnees: Mutex<Donnees>,
    signal: watch::Sender<u64>,
}

/// Une tâche, partagée entre le travail en cours et l'interface.
#[derive(Clone)]
pub struct Tache(Arc<Interieur>);

impl Tache {
    fn nouvelle(id: u64, genre: Genre, signal: watch::Sender<u64>) -> Self {
        Self(Arc::new(Interieur {
            id,
            genre,
            debut: Instant::now(),
            annulation: CancellationToken::new(),
            donnees: Mutex::new(Donnees {
                status: Etat::Running,
                phase: String::new(),
                message: "Démarrage…".into(),
                code: String::new(),
                done: 0,
                total: 0,
                log: VecDeque::new(),
                sorties: 0,
                result: Value::Object(serde_json::Map::new()),
                fin: None,
                finie_le: None,
            }),
            signal,
        }))
    }

    /// Tâche isolée, pour les tests.
    #[cfg(any(test, feature = "essais"))]
    pub fn d_essai() -> Self {
        Self::nouvelle(0, Genre::Search, watch::channel(0).0)
    }

    fn donnees(&self) -> MutexGuard<'_, Donnees> {
        self.0.donnees.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changer(&self, action: impl FnOnce(&mut Donnees)) {
        action(&mut self.donnees());
        self.0.signal.send_modify(|n| *n += 1);
    }

    pub fn phase(&self, phase: &str) {
        self.changer(|d| (d.phase, d.done, d.total) = (phase.into(), 0, 0));
    }

    /// Change la phrase affichée, sans l'écrire dans le journal.
    pub fn dire(&self, message: impl Into<String>) {
        let message = message.into();
        self.changer(|d| d.message = message);
    }

    /// Change la phrase affichée et l'ajoute au journal.
    pub fn noter(&self, message: impl Into<String>) {
        let message = message.into();
        self.changer(|d| {
            if d.log.len() >= LIGNES_JOURNAL {
                d.log.pop_front();
                d.sorties += 1;
            }
            d.log.push_back(format!("{}  {message}", chrono::Local::now().format("%H:%M:%S")));
            d.message = message;
        });
    }

    pub fn progres(&self, fait: usize, total: usize) {
        self.changer(|d| (d.done, d.total) = (fait, total));
    }

    /// Ajoute une valeur au résultat.
    pub fn resultat(&self, cle: &str, valeur: impl Serialize) {
        let valeur = serde_json::to_value(valeur).unwrap_or(Value::Null);
        self.changer(|d| d.result[cle] = valeur);
    }

    pub fn annulee(&self) -> bool {
        self.0.annulation.is_cancelled()
    }

    /// À appeler entre deux étapes.
    pub fn continuer(&self) -> Res<()> {
        if self.annulee() { Err(Erreur::Annule) } else { Ok(()) }
    }

    /// Attend un travail, ou s'arrête dès la demande d'annulation. Le travail abandonné est fermé.
    pub async fn ou_annuler<T>(&self, travail: impl Future<Output = T>) -> Res<T> {
        tokio::select! {
            biased;
            () = self.0.annulation.cancelled() => Err(Erreur::Annule),
            resultat = travail => Ok(resultat),
        }
    }

    pub async fn dormir(&self, duree: Duration) -> Res<()> {
        self.ou_annuler(tokio::time::sleep(duree)).await
    }

    pub fn annuler(&self) {
        if self.donnees().status == Etat::Running {
            self.0.annulation.cancel();
            self.dire("Annulation demandée…");
        }
    }

    pub fn instantane(&self) -> Instantane {
        let d = self.donnees();
        let cachees = d.log.len().saturating_sub(LIGNES_MONTREES);
        Instantane {
            id: self.0.id,
            kind: self.0.genre,
            label: self.0.genre.nom(),
            status: d.status,
            phase: d.phase.clone(),
            message: d.message.clone(),
            code: d.code.clone(),
            done: d.done,
            total: d.total,
            log: d.log.iter().skip(cachees).cloned().collect(),
            log_debut: d.sorties + cachees,
            result: d.result.clone(),
            elapsed: d.fin.unwrap_or_else(Instant::now).duration_since(self.0.debut).as_secs(),
            cancelling: d.status == Etat::Running && self.annulee(),
            finie_le: d.finie_le.clone(),
        }
    }

    fn finir(&self, resultat: Res<()>) {
        self.changer(|d| {
            d.fin = Some(Instant::now());
            d.finie_le = Some(temps::maintenant());
            if let Err(e) = &resultat {
                d.code = e.code().into();
            }
            (d.status, d.message) = match resultat {
                Ok(()) => (Etat::Done, std::mem::take(&mut d.message)),
                Err(Erreur::Annule) => (Etat::Cancelled, "Annulé.".into()),
                Err(e) => (Etat::Error, e.to_string()),
            };
        });
    }
}

/// Lance les tâches, une seule à la fois.
#[derive(Clone)]
pub struct Gestionnaire {
    courante: Arc<Mutex<Option<Tache>>>,
    compteur: Arc<AtomicU64>,
    signal: watch::Sender<u64>,
}

impl Default for Gestionnaire {
    fn default() -> Self {
        Self { courante: Arc::default(), compteur: Arc::default(), signal: watch::channel(0).0 }
    }
}

impl Gestionnaire {
    fn courante(&self) -> MutexGuard<'_, Option<Tache>> {
        self.courante.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Dernière tâche, en cours ou finie.
    pub fn etat(&self) -> Option<Instantane> {
        self.courante().as_ref().map(Tache::instantane)
    }

    pub fn en_cours(&self) -> Option<Genre> {
        self.courante().as_ref().filter(|t| t.donnees().status == Etat::Running).map(|t| t.0.genre)
    }

    pub fn exiger_libre(&self) -> Res<()> {
        if self.en_cours().is_some() { Err(Erreur::Occupe) } else { Ok(()) }
    }

    /// Prévient à chaque changement d'une tâche.
    pub fn changements(&self) -> watch::Receiver<u64> {
        self.signal.subscribe()
    }

    /// Réserve la place et lance le travail. Refuse si une tâche tourne.
    pub fn lancer<F, T>(&self, genre: Genre, travail: F) -> Res<u64>
    where
        F: FnOnce(Tache) -> T,
        T: Future<Output = Res<()>> + Send + 'static,
    {
        let tache = {
            let mut courante = self.courante();
            if courante.as_ref().is_some_and(|t| t.donnees().status == Etat::Running) {
                return Err(Erreur::Occupe);
            }
            let tache = Tache::nouvelle(self.compteur.fetch_add(1, Ordering::Relaxed) + 1, genre, self.signal.clone());
            *courante = Some(tache.clone());
            tache
        };
        let id = tache.0.id;
        let futur = travail(tache.clone());
        tokio::spawn(async move {
            // Une panique dans le travail devient une erreur affichée : la place est toujours libérée.
            let resultat = tokio::spawn(futur)
                .await
                .unwrap_or_else(|_| Err(Erreur::interne("La tâche s'est arrêtée sur une erreur imprévue.")));
            tache.finir(resultat);
        });
        Ok(id)
    }

    pub fn annuler(&self) {
        if let Some(tache) = self.courante().as_ref() {
            tache.annuler();
        }
    }

    /// Attend la fin de la tâche en cours, au plus `delai`. Rend vrai si plus rien ne tourne.
    pub async fn attendre_la_fin(&self, delai: Duration) -> bool {
        let mut signal = self.changements();
        let fin = async {
            while self.en_cours().is_some() {
                let _ = tokio::time::timeout(Duration::from_millis(200), signal.changed()).await;
            }
        };
        tokio::time::timeout(delai, fin).await.is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn une_seule_tache_a_la_fois() {
        let g = Gestionnaire::default();
        g.lancer(Genre::Search, |t| async move { t.dormir(Duration::from_secs(30)).await }).unwrap();
        for _ in 0..15 {
            assert!(matches!(g.lancer(Genre::Sync, |_| async { Ok(()) }), Err(Erreur::Occupe)));
        }
        let debut = Instant::now();
        g.annuler();
        assert!(g.attendre_la_fin(Duration::from_secs(1)).await);
        assert!(debut.elapsed() < Duration::from_secs(1));
        let etat = g.etat().unwrap();
        assert_eq!((etat.status, etat.message.as_str()), (Etat::Cancelled, "Annulé."));
        assert!(g.lancer(Genre::Sync, |_| async { Ok(()) }).is_ok());
    }

    #[tokio::test]
    async fn b172_chaque_tache_porte_son_nom() {
        let g = Gestionnaire::default();
        for (genre, nom) in [
            (Genre::Emails, "rédaction des emails"),
            (Genre::Send, "envoi des emails"),
            (Genre::Preview, "aperçu"),
            (Genre::Search, "recherche de commerces"),
        ] {
            g.lancer(genre, |_| async { Ok(()) }).unwrap();
            assert!(g.attendre_la_fin(Duration::from_secs(1)).await);
            assert_eq!(g.etat().unwrap().label, nom);
        }
    }

    #[tokio::test]
    async fn b61_une_tache_rapide_a_son_numero_et_son_resultat() {
        let g = Gestionnaire::default();
        for attendu in 1..=2 {
            let id = g
                .lancer(Genre::Preview, |t| async move {
                    t.noter("Fini.");
                    t.resultat("found", 3);
                    Ok(())
                })
                .unwrap();
            assert!(g.attendre_la_fin(Duration::from_secs(1)).await);
            let etat = g.etat().unwrap();
            assert_eq!((id, etat.id, etat.status), (attendu, attendu, Etat::Done));
            assert_eq!(etat.result["found"], 3);
            assert!(etat.log[0].ends_with("  Fini."));
        }
    }

    #[test]
    fn chaque_ligne_du_journal_garde_son_numero() {
        let t = Tache::d_essai();
        for n in 0..LIGNES_JOURNAL + 5 {
            t.noter(format!("ligne {n}"));
            let vu = t.instantane();
            assert_eq!(vu.log_debut + vu.log.len(), n + 1);
            assert!(vu.log.last().unwrap().ends_with(&format!("  ligne {n}")));
        }
    }

    #[tokio::test]
    async fn la_tache_dit_quand_elle_a_fini() {
        let g = Gestionnaire::default();
        g.lancer(Genre::Sync, |t| async move { t.dormir(Duration::from_millis(20)).await }).unwrap();
        assert_eq!(g.etat().unwrap().finie_le, None);
        g.attendre_la_fin(Duration::from_secs(1)).await;
        let fin = g.etat().unwrap().finie_le.unwrap();
        tokio::time::sleep(Duration::from_millis(1100)).await;
        assert_eq!(g.etat().unwrap().finie_le.unwrap(), fin);
        assert!(temps::jours_depuis(&fin).unwrap() < 0.01);
    }

    #[tokio::test]
    async fn une_panique_libere_la_place() {
        let g = Gestionnaire::default();
        g.lancer(Genre::Search, |_| async { panic!("essai") }).unwrap();
        assert!(g.attendre_la_fin(Duration::from_secs(2)).await);
        assert_eq!(g.etat().unwrap().status, Etat::Error);
    }

    #[tokio::test]
    async fn d48_la_duree_s_arrete_a_la_fin() {
        let g = Gestionnaire::default();
        g.lancer(Genre::Search, |_| async { Err(Erreur::service("Panne.")) }).unwrap();
        g.attendre_la_fin(Duration::from_secs(1)).await;
        tokio::time::sleep(Duration::from_millis(1100)).await;
        let etat = g.etat().unwrap();
        assert_eq!((etat.elapsed, etat.message.as_str()), (0, "Panne."));
    }
}
