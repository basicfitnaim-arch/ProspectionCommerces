//! Analyse de nombreux sites à la fois. Les résultats sont enregistrés au fil de l'eau : une annulation ou une
//! coupure ne perd presque rien.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use serde::Serialize;
use tokio::sync::mpsc;

use crate::analyse::telecharger::{Lecteur, LecteurWeb};
use crate::analyse::{
    EtatSite, PAUSE_ENTRE_ESSAIS, Resultat, adresse_a_analyser, analyser_adresse, domaine, enregistrer, juger, regles,
    telecharger_deux_fois, tour,
};
use crate::base::{Base, commerces};
use crate::osm::est_reseau_social;
use crate::reglages::Reglages;
use crate::reseau::Reseau;
use crate::taches::Tache;
use crate::texte::pluriel;
use crate::trouver_site::{self, Proposition, Recherche};
use crate::{Erreur, Res, temps};

/// Ce qu'a donné un lot, pour la phrase de fin.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Bilan {
    /// Résultats enregistrés.
    pub analyses: usize,
    /// Nombre par état, avec le texte affiché.
    pub par_etat: BTreeMap<&'static str, usize>,
    /// Commerces laissés tels quels : site changé pendant l'analyse, commerce effacé, ou panne du poste.
    pub inchanges: usize,
}

impl Bilan {
    pub fn nombre(&self, etat: EtatSite) -> usize {
        self.par_etat.get(etat.texte()).copied().unwrap_or(0)
    }
}

/// Une adresse et les commerces qui la partagent : la page est lue une fois, puis jugée pour chacun (B106).
struct Site {
    adresse: String,
    nom: String,
    /// Identifiant et groupe de catégories.
    commerces: Vec<(String, String)>,
}

/// Analyse les sites de ces commerces. Un commerce sans site reçoit son état sans aucune requête (B111).
///
/// S'arrête avec une erreur si le poste perd sa connexion. Tout ce qui a été vu avant est enregistré.
pub async fn lot(base: &Base, reseau: &Reseau, reglages: &Reglages, tache: &Tache, ids: &[String]) -> Res<Bilan> {
    let lecteur = LecteurWeb::nouveau(reseau, reglages);
    lot_avec(&lecteur, base, reseau, reglages, tache, ids, PAUSE_ENTRE_ESSAIS).await
}

pub(crate) async fn lot_avec<L: Lecteur>(
    lecteur: &L,
    base: &Base,
    reseau: &Reseau,
    reglages: &Reglages,
    tache: &Tache,
    ids: &[String],
    pause: Duration,
) -> Res<Bilan> {
    let aujourdhui = temps::aujourdhui();
    let sites = regrouper(base, ids)?;
    let (chaines, a_lire) = enchainer(sites);
    let total = ids.len();
    tache.phase("analyse");
    tache.progres(0, total);
    if a_lire > 0 {
        tache.noter(format!("Analyse de {}…", pluriel(a_lire, "site")));
    }
    let (envoi, mut reception) = mpsc::unbounded_channel::<(String, Resultat, Option<Proposition>)>();
    // Une chaîne par hébergeur : ses sites passent l'un après l'autre, les autres hébergeurs n'attendent pas.
    let analyser_une_chaine = move |chaine: Vec<Site>| {
        let envoi = envoi.clone();
        async move {
            for site in chaine {
                let sans_reseau = site.adresse.is_empty() || est_reseau_social(&site.adresse);
                let place = if sans_reseau { None } else { tour(reseau, reglages, &site.adresse).await };
                if !sans_reseau {
                    tache.dire(format!("Analyse de {} — {}", site.nom, site.adresse));
                }
                let recu = Arc::new(telecharger_deux_fois(lecteur, &site.adresse, pause).await);
                // La recherche d'un autre site attend d'autres hébergeurs : celui-ci n'est plus retenu.
                drop(place);
                let mut deja: HashMap<&str, Resultat> = HashMap::new();
                for (id, categorie) in &site.commerces {
                    if !deja.contains_key(categorie.as_str()) {
                        let resultat = juger(&site.adresse, recu.clone(), categorie, aujourdhui).await;
                        deja.insert(categorie, resultat);
                    }
                    let vu = deja[categorie.as_str()].clone();
                    let (resultat, autre) = douter(lecteur, base, reseau, reglages, id, &site.adresse, vu, pause).await;
                    // L'autre bout n'est fermé que si le lot s'arrête.
                    let _ = envoi.send((id.clone(), resultat, autre));
                }
            }
        }
    };
    // Plus de chaînes que de places : une chaîne en pause entre deux essais ne retient pas les autres.
    let simultanees = reglages.analyse.concurrence.max(1) * 4;
    let lecture = futures::stream::iter(chaines.into_iter().map(analyser_une_chaine)).buffer_unordered(simultanees);
    // La fin de la lecture ferme l'envoi, ce qui termine l'enregistrement.
    let lecture = async {
        lecture.for_each(|()| async {}).await;
        Ok(())
    };
    let ecriture = async {
        let mut bilan = Bilan::default();
        let (mut recus, mut vus) = (Vec::new(), 0);
        while reception.recv_many(&mut recus, 100).await > 0 {
            vus += recus.len();
            let hors_ligne = recus.iter().any(|(_, r, _)| r.hors_ligne);
            base.ecrire(|tx| {
                for (id, resultat, autre) in &recus {
                    if enregistrer(tx, id, resultat)? {
                        if let Some(p) = autre {
                            trouver_site::proposer(tx, id, p)?;
                        }
                        bilan.analyses += 1;
                        *bilan.par_etat.entry(resultat.etat.texte()).or_default() += 1;
                    } else {
                        bilan.inchanges += 1;
                    }
                }
                Ok(())
            })?;
            recus.clear();
            tache.progres(vus, total);
            if hors_ligne {
                return Err(Erreur::service(
                    "La connexion internet de ce poste ne répond plus : l'analyse s'est arrêtée. Les sites déjà vus \
                     sont enregistrés. Relancez l'analyse quand la connexion est revenue.",
                ));
            }
        }
        Ok(bilan)
    };
    let (bilan, ()) = tache.ou_annuler(async { tokio::try_join!(ecriture, lecture) }).await??;
    tache.progres(total, total);
    Ok(bilan)
}

/// Avant de dire « Cassé », cherche si le commerce a changé d'adresse.
#[allow(clippy::too_many_arguments)]
async fn douter<L: Lecteur>(
    lecteur: &L,
    base: &Base,
    reseau: &Reseau,
    reglages: &Reglages,
    osm_id: &str,
    adresse: &str,
    vu: Resultat,
    pause: Duration,
) -> (Resultat, Option<Proposition>) {
    if vu.etat != EtatSite::Casse {
        return (vu, None);
    }
    match trouver_site::ailleurs(lecteur, base, reseau, reglages, osm_id, adresse, pause).await {
        Recherche::Trouve(p) => (regles::vers_un_autre_site(&vu, &p.url), Some(p)),
        Recherche::Incomplete | Recherche::HorsLigne => (regles::autre_site_illisible(&vu), None),
        Recherche::Rien => (vu, None),
    }
}

/// Analyse un seul commerce, avec les mêmes précautions qu'un lot. Rend faux si le poste est hors ligne.
pub async fn un_seul(base: &Base, reseau: &Reseau, reglages: &Reglages, osm_id: &str) -> Res<bool> {
    let c = base.lire(|c| commerces::exiger(c, osm_id))?;
    let adresse = adresse_a_analyser(&c).to_string();
    let vu = analyser_adresse(reseau, reglages, &adresse, &c.category_group).await;
    if vu.hors_ligne {
        return Ok(false);
    }
    let lecteur = LecteurWeb::nouveau(reseau, reglages);
    let (resultat, autre) = douter(&lecteur, base, reseau, reglages, osm_id, &adresse, vu, PAUSE_ENTRE_ESSAIS).await;
    base.ecrire(|tx| {
        if enregistrer(tx, osm_id, &resultat)?
            && let Some(p) = &autre
        {
            trouver_site::proposer(tx, osm_id, p)?;
        }
        Ok(())
    })?;
    Ok(true)
}

/// Les adresses à lire, chacune avec les commerces qui la partagent.
fn regrouper(base: &Base, ids: &[String]) -> Res<Vec<Site>> {
    base.lire(|c| {
        let mut sites: Vec<Site> = Vec::new();
        let mut places: HashMap<String, usize> = HashMap::new();
        for id in ids {
            let Some(commerce) = commerces::lire(c, id)? else { continue };
            let adresse = adresse_a_analyser(&commerce).to_string();
            let place = *places.entry(adresse.clone()).or_insert_with(|| {
                sites.push(Site { adresse, nom: commerce.name.clone(), commerces: Vec::new() });
                sites.len() - 1
            });
            sites[place].commerces.push((commerce.osm_id, commerce.category_group));
        }
        Ok(sites)
    })
}

/// Range les sites par hébergeur, et compte ceux qui demandent une lecture.
fn enchainer(sites: Vec<Site>) -> (Vec<Vec<Site>>, usize) {
    let mut chaines: Vec<Vec<Site>> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    let mut a_lire = 0;
    for site in sites {
        let sans_reseau = site.adresse.is_empty() || est_reseau_social(&site.adresse);
        a_lire += usize::from(!sans_reseau);
        // Les commerces sans site forment une seule chaîne, qui n'attend personne.
        let cle = if sans_reseau { String::new() } else { domaine(&site.adresse) };
        let place = *places.entry(cle).or_insert_with(|| {
            chaines.push(Vec::new());
            chaines.len() - 1
        });
        chaines[place].push(site);
    }
    (chaines, a_lire)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use tempfile::TempDir;

    use super::*;
    use crate::analyse::telecharger::{Echec, Telechargement};
    use crate::base::commerces::DonneesOsm;
    use crate::base::commerces::tests::{ajouter, donnees, relire};
    use crate::essais::{Reponse, Serveur};

    const PAGE: &str = include_str!("../../../../tests/fixtures/analyseur/pages/reference.html");

    struct Essai {
        _dossier: TempDir,
        base: Base,
        reseau: Reseau,
        reglages: Reglages,
        ids: Vec<String>,
    }

    impl Essai {
        /// Un commerce par site donné, numéroté dans l'ordre. Tous les noms mènent au serveur.
        fn nouveau(serveur: &Serveur, sites: &[&str]) -> Self {
            let (dossier, base) = Base::d_essai();
            let reseau = Reseau::d_essai(&[("nominatim.openstreetmap.org", serveur.adresse)]);
            let mut ids = Vec::new();
            for (i, site) in sites.iter().enumerate() {
                let id = format!("node/{}", i + 1);
                ajouter(&base, &DonneesOsm { website: (*site).into(), ..donnees(&id, "Essai") }, "Lyon");
                if let Some(nom) = crate::osm::hote(site) {
                    reseau.resolveur.fixer(&nom, serveur.adresse);
                }
                ids.push(id);
            }
            let mut reglages = Reglages::default();
            reglages.analyse.delai_hote_s = 0.0;
            Self { _dossier: dossier, base, reseau, reglages, ids }
        }

        async fn lancer(&self, tache: &Tache) -> Res<Bilan> {
            let lecteur = LecteurWeb::nouveau(&self.reseau, &self.reglages);
            lot_avec(&lecteur, &self.base, &self.reseau, &self.reglages, tache, &self.ids, Duration::ZERO).await
        }
    }

    #[tokio::test]
    async fn b35_une_adresse_folle_n_arrete_pas_les_autres() {
        let serveur = Serveur::nouveau(|q| match q.hote() {
            "a.test" => Reponse::redirection(302, "http://["),
            "b.test" => Reponse::html(vec![0xff; 5_000]),
            "c.test" => Reponse::coupure(),
            _ => Reponse::html(PAGE),
        })
        .await;
        let sites = [
            "http://a.test",
            "http://b.test",
            "http://c.test",
            "http://",
            "pas une adresse",
            "ftp://x",
            "http://d.test",
        ];
        let e = Essai::nouveau(&serveur, &sites);
        let tache = Tache::d_essai();
        let bilan = e.lancer(&tache).await.unwrap();
        assert_eq!((bilan.analyses, bilan.inchanges), (7, 0));
        assert_eq!(relire(&e.base, "node/7").site_state, Some(EtatSite::Correct));
        assert_eq!(bilan.nombre(EtatSite::Correct), 1);
        let etat = tache.instantane();
        assert_eq!((etat.phase.as_str(), etat.done, etat.total), ("analyse", 7, 7));
        assert!(etat.log[0].ends_with("Analyse de 7 sites…"));
    }

    #[tokio::test]
    async fn b106_un_site_partage_est_lu_une_fois_et_juge_pour_chacun() {
        let serveur = Serveur::nouveau(|_| Reponse::html(PAGE)).await;
        let e = Essai::nouveau(&serveur, &["http://a.test", "http://a.test"]);
        e.base
            .ecrire(
                |tx| Ok(tx.execute("UPDATE businesses SET category_group='restaurants' WHERE osm_id='node/2'", [])?),
            )
            .unwrap();
        e.lancer(&Tache::d_essai()).await.unwrap();
        assert_eq!(serveur.recues().len(), 1);
        let codes = |id| relire(&e.base, id).problems.into_iter().map(|p| p.code).collect::<Vec<_>>();
        assert_eq!(
            (codes("node/1"), codes("node/2")),
            (vec!["https".into()], vec!["https".into(), "restaurant".into()])
        );
    }

    #[tokio::test]
    async fn b111_sans_site_l_etat_vient_de_la_fiche_sans_requete() {
        let serveur = Serveur::nouveau(|_| Reponse::html(PAGE)).await;
        let e = Essai::nouveau(&serveur, &["", ""]);
        e.base
            .ecrire(|tx| {
                Ok(tx.execute("UPDATE businesses SET social='https://facebook.com/a' WHERE osm_id='node/2'", [])?)
            })
            .unwrap();
        let tache = Tache::d_essai();
        let bilan = e.lancer(&tache).await.unwrap();
        assert_eq!((bilan.nombre(EtatSite::NonTrouve), serveur.recues().len()), (2, 0));
        assert!(tache.instantane().log.is_empty());
        let phrase = |id| relire(&e.base, id).problems[0].phrase.clone();
        assert!(phrase("node/1").starts_with("Aucun site indiqué dans OpenStreetMap"));
        assert!(phrase("node/2").contains("une page Facebook"));
    }

    #[tokio::test]
    async fn les_hebergeurs_differents_sont_lus_ensemble_dans_la_limite_des_reglages() {
        let serveur = Serveur::nouveau(|_| Reponse::html(PAGE).apres(Duration::from_millis(100))).await;
        let sites: Vec<String> = (0..24).map(|i| format!("http://site{i}.test")).collect();
        let mut e = Essai::nouveau(&serveur, &sites.iter().map(String::as_str).collect::<Vec<_>>());
        e.reglages.analyse.concurrence = 6;
        let debut = Instant::now();
        let bilan = e.lancer(&Tache::d_essai()).await.unwrap();
        let duree = debut.elapsed();
        assert_eq!(bilan.analyses, 24);
        // 24 pages de 0,1 s par 6 : 0,4 s au moins, bien moins que 2,4 s.
        assert!(duree >= Duration::from_millis(400) && duree < Duration::from_millis(2_000), "{duree:?}");
        let recues: Vec<_> = serveur.recues().iter().map(|q| q.recue_a).collect();
        let ensemble = |t| recues.iter().filter(|a| **a >= t && **a < t + Duration::from_millis(90)).count();
        assert_eq!(recues.iter().map(|t| ensemble(*t)).max(), Some(6));
    }

    #[tokio::test]
    async fn un_hebergeur_recoit_une_visite_a_la_fois_avec_une_pause() {
        let serveur = Serveur::nouveau(|_| Reponse::html(PAGE)).await;
        let mut e = Essai::nouveau(&serveur, &["http://a.wixsite.com", "http://b.wixsite.com", "http://c.wixsite.com"]);
        e.reglages.analyse.delai_hote_s = 0.15;
        e.lancer(&Tache::d_essai()).await.unwrap();
        let recues = serveur.recues();
        assert_eq!(recues.len(), 3);
        for paire in recues.windows(2) {
            assert!(paire[1].recue_a - paire[0].recue_a >= Duration::from_millis(150));
        }
    }

    #[tokio::test]
    async fn l_annulation_garde_ce_qui_est_fait_et_prend_moins_d_une_seconde() {
        let serveur = Serveur::nouveau(|q| {
            let lent = if q.hote() == "vite.test" { 0 } else { 30 };
            Reponse::html(PAGE).apres(Duration::from_secs(lent))
        })
        .await;
        let e = Essai::nouveau(&serveur, &["http://vite.test", "http://lent.test", "http://lent2.test"]);
        let tache = Tache::d_essai();
        let arret = async {
            while relire(&e.base, "node/1").site_state.is_none() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            tache.annuler();
            Instant::now()
        };
        let essai = async { tokio::join!(e.lancer(&tache), arret) };
        let (resultat, demande) = tokio::time::timeout(Duration::from_secs(10), essai).await.unwrap();
        assert!(matches!(resultat, Err(Erreur::Annule)));
        assert!(demande.elapsed() < Duration::from_secs(1));
        assert_eq!(relire(&e.base, "node/2").site_state, None);
    }

    #[tokio::test]
    async fn b44_sans_connexion_le_lot_s_arrete_et_ne_change_rien() {
        let serveur = Serveur::nouveau(|_| Reponse::coupure()).await;
        let mut e = Essai::nouveau(&serveur, &["http://a.test", "http://b.test"]);
        // Aucun témoin ne répond : c'est le poste qui n'a plus de connexion.
        e.reseau = Reseau::d_essai(&[]);
        e.base.ecrire(|tx| Ok(tx.execute("UPDATE businesses SET site_state='Correct', score=90", [])?)).unwrap();
        let erreur = e.lancer(&Tache::d_essai()).await.unwrap_err();
        assert!(matches!(&erreur, Erreur::Service(m) if m.contains("connexion internet")), "{erreur:?}");
        assert_eq!(relire(&e.base, "node/1").site_state, Some(EtatSite::Correct));
    }

    #[tokio::test]
    async fn p4_un_commerce_qui_a_change_d_adresse_n_a_pas_un_site_casse() {
        // Relevés sur de vrais commerces : tiret retiré, autre extension, domaine principal, nom avec le métier.
        let cas = [
            ("Atelier Perdu", "https://www.atelierperdu.fr/", "", ""),
            (
                "Maraval Couture",
                "https://www.maraval-couture.fr/",
                "maravalcouture.fr",
                "Maraval Couture, sur mesure à Lyon",
            ),
            ("École de Danse Rock", "http://www.moussclub.com", "moussclub.fr", "Mouss club, danse à Lyon"),
            ("Sushi Hand", "https://lyon8.sushihand.fr/", "sushihand.fr", "Commandez en quelques clics !"),
            ("Alebrije", "https://alebrijelyon.fr/", "restaurant-alebrije.fr", "ALEBRIJE Tél. 04 72 00 03 02"),
            // Un homonyme ailleurs, et l'accueil d'un hébergeur, ne sont pas le site du commerce.
            ("Maison Zoé", "https://www.maison-zoe.fr/", "maisonzoe.fr", "Maison Zoé, à Bordeaux. {LONG}"),
            // Une adresse à son nom existe, mais ne se laisse pas lire : dans le doute, rien n'est affirmé.
            ("Bistrot Zinc", "https://www.bistrot-zinc.fr/", "bistrotzinc.fr", "503"),
            ("Entropia", "https://www.entropia-vl.fr/", "entropia-vl.com", "Mot de passe"),
            ("Droit Public", "https://droitpublic.heberge.fr/", "heberge.fr", "Créez votre site à Lyon"),
        ];
        let trouve = |i: usize| (1..=4).contains(&i);
        let serveur = Serveur::nouveau(move |q| match cas.iter().find(|c| c.2 == q.hote()) {
            Some(c) if c.3 == "503" => Reponse::nouvelle(503, "Temporairement indisponible"),
            Some(c) => {
                Reponse::html(format!("<title>Accueil</title><p>{}</p>", c.3.replace("{LONG}", &"mot ".repeat(200))))
            }
            None => Reponse::nouvelle(404, ""),
        })
        .await;
        let e = Essai::nouveau(&serveur, &cas.map(|c| c.1));
        for (i, (nom, _, autre, _)) in cas.iter().enumerate() {
            let requete = "UPDATE businesses SET name=?, phone='+33 4 72 00 03 02', category_group='restaurants'
                           WHERE osm_id=?";
            e.base.ecrire(|tx| Ok(tx.execute(requete, [*nom, &e.ids[i]])?)).unwrap();
            if !autre.is_empty() {
                e.reseau.resolveur.fixer(autre, serveur.adresse);
            }
        }
        let bilan = e.lancer(&Tache::d_essai()).await.unwrap();
        for (i, (_, adresse, autre, _)) in cas.iter().enumerate() {
            let c = relire(&e.base, &e.ids[i]);
            assert_eq!(c.website, *adresse);
            if trouve(i) {
                assert_eq!((c.site_state, c.score), (Some(EtatSite::NonVerifiable), None), "{adresse}");
                assert_eq!((c.problems[0].code.as_str(), c.site_possible), ("autre_site", format!("http://{autre}/")));
                assert!(c.problems[0].phrase.contains(autre) && c.infos.iter().any(|i| i.contains("404")));
            } else if (6..=7).contains(&i) {
                assert_eq!((c.site_state, c.site_possible.as_str()), (Some(EtatSite::NonVerifiable), ""));
                assert_eq!(c.problems[0].code, "autre_site_illisible");
            } else {
                assert_eq!((c.site_state, c.site_possible.as_str()), (Some(EtatSite::Casse), ""), "{adresse}");
            }
        }
        assert_eq!((bilan.nombre(EtatSite::Casse), bilan.nombre(EtatSite::NonVerifiable)), (3, 6));

        // « Ce n'est pas lui » : l'état est à refaire, et ce site n'est plus proposé.
        e.base.ecrire(|tx| trouver_site::ecarter(tx, &e.ids[1])).unwrap();
        assert_eq!(relire(&e.base, &e.ids[1]).site_state, None);
        // « C'est le bon » : l'adresse est remplacée.
        e.base.ecrire(|tx| trouver_site::confirmer(tx, &e.ids[2])).unwrap();
        assert_eq!(relire(&e.base, &e.ids[2]).website, "http://moussclub.fr/");
        e.lancer(&Tache::d_essai()).await.unwrap();
        assert_eq!(relire(&e.base, &e.ids[1]).site_state, Some(EtatSite::Casse));
        assert_eq!(relire(&e.base, &e.ids[2]).analyzed_url, "http://moussclub.fr/");
    }

    #[tokio::test]
    async fn p4_un_site_propose_protege_aussi_l_analyse_d_un_seul_commerce() {
        let serveur = Serveur::nouveau(|_| Reponse::html(PAGE)).await;
        let e = Essai::nouveau(&serveur, &["http://a.test"]);
        let p = Proposition { url: "https://b.test/".into(), preuve: trouver_site::Preuve::NomEtVille };
        let casse = regles::juger("http://a.test", &Telechargement::Echec(Echec::Connexion), "", temps::aujourdhui());
        e.base.ecrire(|tx| trouver_site::proposer(tx, "node/1", &p)).unwrap();
        assert!(e.base.ecrire(|tx| enregistrer(tx, "node/1", &casse)).unwrap());
        assert_eq!(relire(&e.base, "node/1").problems[0].code, "autre_site");
        // L'adresse connue marche de nouveau : la proposition disparaît.
        e.lancer(&Tache::d_essai()).await.unwrap();
        let c = relire(&e.base, "node/1");
        assert_eq!((c.site_state, c.site_possible.as_str()), (Some(EtatSite::Correct), ""));
    }
}
