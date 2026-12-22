//! Notion : client, synchronisation et contrôle avant envoi, contre une base simulée.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use prospection_core::base::Base;
use prospection_core::base::commerces::{self, Commerce, DonneesOsm};
use prospection_core::base::filtres::Filtres;
use prospection_core::emails::fiches::{Fiche, Fiches};
use prospection_core::essais::Reponse;
use prospection_core::notion::faux::{BASE, CLE, FauxNotion, PAGE_PARENTE};
use prospection_core::notion::{self, Bilan, Client, Controle, Options, synchroniser};
use prospection_core::potentiel::Potentiel;
use prospection_core::reglages::{Magasin, Reglages};
use prospection_core::reseau::Reseau;
use prospection_core::secrets::{Cle, Secret, Secrets};
use prospection_core::suivi::{self, Canal, Changements, NouveauResultat, Resultat, Statut};
use prospection_core::taches::{Etat, Genre, Gestionnaire, Tache};
use prospection_core::{Erreur, Res};

const ANCIEN: &str = "2026-07-01T08:00:00+00:00";
const RECENT: &str = "2026-11-01T08:00:00+00:00";

/// Un poste : sa base, ses réglages et son lien vers Notion.
struct Poste {
    /// Efface le dossier à la fin du test.
    _dossier: tempfile::TempDir,
    base: Base,
    magasin: Magasin,
    client: Client,
}

impl Poste {
    fn nouveau(faux: &FauxNotion) -> Self {
        let dossier = tempfile::tempdir().unwrap();
        let base = Base::ouvrir(&dossier.path().join("base.sqlite3")).unwrap();
        let magasin = Magasin::ouvrir(&dossier.path().join("reglages.json"));
        let poste = Self { _dossier: dossier, base, magasin, client: faux.client() };
        poste.regler(|r| r.notion.base_id = BASE.into());
        poste
    }

    fn regler(&self, changer: impl FnOnce(&mut Reglages)) {
        self.magasin
            .modifier(|r| {
                changer(r);
                Ok(())
            })
            .unwrap();
    }

    fn commerce(&self, id: &str, nom: &str) {
        let d = DonneesOsm {
            osm_id: id.into(),
            name: nom.into(),
            category_group: "restaurants".into(),
            category: "Bar, tabac".into(),
            address: format!("{} Rue des Écoles, 69001 Lyon", id.rsplit('/').next().unwrap()),
            phone: "04 78 00 00 01".into(),
            website: "http://chez-paul.test".into(),
            ..Default::default()
        };
        self.enregistrer(&d);
    }

    fn enregistrer(&self, d: &DonneesOsm) {
        self.base
            .ecrire(|tx| {
                let zone = commerces::zone(tx, "Lyon")?;
                commerces::enregistrer(tx, d, &zone, ANCIEN)
            })
            .unwrap();
    }

    fn sql(&self, requete: &str) {
        self.base.ecrire(|tx| Ok(tx.execute_batch(requete)?)).unwrap();
    }

    fn lire(&self, id: &str) -> Commerce {
        self.base.lire(|c| commerces::exiger(c, id)).unwrap()
    }

    fn en_attente(&self, id: &str) -> bool {
        let sql = "SELECT count(*) FROM followups WHERE dirty=1 AND osm_id=?";
        self.base.lire(|c| Ok(c.query_row(sql, [id], |l| l.get::<_, i64>(0))?)).unwrap() > 0
    }

    fn saisir(&self, id: &str, ch: &Changements) {
        self.base.ecrire(|tx| suivi::modifier(tx, id, ch)).unwrap();
    }

    fn statut(&self, id: &str, statut: Statut) {
        self.saisir(id, &Changements { status: Some(statut), ..Default::default() });
    }

    async fn essayer(&self, options: &Options) -> (Res<Bilan>, Tache) {
        let tache = Tache::d_essai();
        (synchroniser(&self.base, &self.magasin, &self.client, &tache, options).await, tache)
    }

    async fn synchro(&self) -> Bilan {
        let bilan = self.essayer(&Options::default()).await.0.unwrap();
        assert_eq!(bilan.errors, Vec::<String>::new());
        bilan
    }

    async fn synchro_de(&self, ids: &[&str]) -> Bilan {
        let ids = Some(ids.iter().map(|i| (*i).to_string()).collect());
        self.essayer(&Options { filtres: Filtres { ids, ..Default::default() }, recreer: false }).await.0.unwrap()
    }
}

fn note(texte: &str) -> Changements {
    Changements { note: Some(texte.into()), ..Default::default() }
}

async fn avec_un_commerce() -> (FauxNotion, Poste) {
    let faux = FauxNotion::nouveau().await;
    let poste = Poste::nouveau(&faux);
    poste.commerce("node/1", "Chez Paul");
    (faux, poste)
}

// Client

#[tokio::test]
async fn b25_une_creation_dont_la_reponse_se_perd_ne_fait_qu_une_fiche() {
    for perdue in [Reponse::coupure(), FauxNotion::erreur(504, "gateway_timeout"), Reponse::nouvelle(200, "<html>")] {
        let (faux, poste) = avec_un_commerce().await;
        faux.perdre("POST", "/pages", 1, perdue);
        assert_eq!(poste.synchro().await.created, 1);
        assert_eq!((faux.total(), faux.appels("POST", "/pages").len()), (1, 1));
        assert_eq!(poste.lire("node/1").notion_page_id.as_ref(), faux.de("node/1").first());
    }
    // La demande n'est jamais arrivée : elle est refaite.
    let (faux, poste) = avec_un_commerce().await;
    faux.refuser("POST", "/pages", 1, FauxNotion::erreur(503, "service_unavailable"));
    assert_eq!(poste.synchro().await.created, 1);
    assert_eq!((faux.total(), faux.appels("POST", "/pages").len()), (1, 2));
}

#[tokio::test]
async fn b25_b107_la_base_est_creee_une_seule_fois() {
    let faux = FauxNotion::sans_base().await;
    faux.perdre("POST", "/databases", 1, Reponse::coupure());
    let poste = Poste::nouveau(&faux);
    poste.commerce("node/1", "Chez Paul");
    poste.regler(|r| (r.notion.base_id, r.notion.page_parente_id) = (String::new(), PAGE_PARENTE.into()));
    assert!(notion::verifier(&poste.client, &poste.magasin.lire()).await.unwrap().message.contains("sera créée"));
    assert_eq!(poste.synchro().await.created, 1);
    assert_eq!(faux.appels("POST", "/databases").len(), 1);
    assert_eq!(poste.magasin.lire().notion.base_id, BASE);
    assert_eq!(faux.colonnes().len(), 20);
    assert_eq!(poste.synchro().await.unchanged, 1);
}

#[tokio::test]
async fn b107_pret_avec_une_cle_et_une_base_ou_une_page() {
    let secrets = Secrets::d_essai();
    let mut r = Reglages::default();
    r.notion.page_parente_id = PAGE_PARENTE.into();
    assert!(!notion::est_pret(&r, &secrets));
    secrets.ecrire(Cle::Notion, CLE).unwrap();
    assert!(notion::est_pret(&r, &secrets) && !notion::est_connecte(&r, &secrets));
    r.notion.page_parente_id.clear();
    assert!(!notion::est_pret(&r, &secrets));
    // Rien à envoyer n'est pas « non configuré ».
    let faux = FauxNotion::nouveau().await;
    let poste = Poste::nouveau(&faux);
    let (bilan, tache) = poste.essayer(&Options::default()).await;
    assert_eq!(bilan.unwrap().created, 0);
    assert!(tache.instantane().log.iter().any(|l| l.ends_with("Aucun commerce à envoyer.")));
    // Ni base ni page.
    poste.regler(|r| r.notion.base_id.clear());
    let Err(Erreur::Accord { code, .. }) = poste.essayer(&Options::default()).await.0 else { panic!() };
    assert_eq!(code, "notion_a_configurer");
}

#[tokio::test]
async fn b92_conflits_et_pannes_passageres_sont_reessayes() {
    for (statut, code) in [(409, "conflict_error"), (429, "rate_limited"), (529, "service_overload")] {
        let (faux, poste) = avec_un_commerce().await;
        faux.refuser("POST", "/pages", 4, FauxNotion::erreur(statut, code));
        assert_eq!(poste.synchro().await.created, 1, "{statut}");
        assert_eq!(faux.appels("POST", "/pages").len(), 5);
    }
    let (faux, poste) = avec_un_commerce().await;
    faux.refuser("GET", "/databases", 5, FauxNotion::erreur(500, "internal_server_error"));
    let e = poste.essayer(&Options::default()).await.0.unwrap_err();
    assert_eq!(e.to_string(), "Notion ne répond pas correctement, réessayez plus tard.");
    assert_eq!(faux.appels("GET", "/databases").len(), 5, "abandon au cinquième essai");
}

#[tokio::test]
async fn le_delai_demande_par_notion_est_respecte() {
    let (faux, _) = avec_un_commerce().await;
    faux.refuser("GET", "/users/me", 1, FauxNotion::erreur(429, "rate_limited").entete("Retry-After", "1"));
    let reseau = Reseau::d_essai(&[]);
    let client = Client::vers(&reseau, Secret::nouveau(CLE), &faux.serveur.url());
    let debut = Instant::now();
    assert_eq!(client.moi().await.unwrap(), "Robot");
    assert!(debut.elapsed() >= Duration::from_secs(1), "{:?}", debut.elapsed());
    // Deux copies du client partagent le même rythme.
    let debut = Instant::now();
    let copie = Client::vers(&reseau, Secret::nouveau(CLE), &faux.serveur.url());
    let (a, b) = tokio::join!(client.moi(), copie.moi());
    assert!(a.is_ok() && b.is_ok() && debut.elapsed() >= Duration::from_millis(600), "{:?}", debut.elapsed());
}

#[tokio::test]
async fn b93_sec3_une_panne_se_dit_en_francais_et_sans_la_cle() {
    let (faux, poste) = avec_un_commerce().await;
    let faux_client = Client::vers(&Reseau::d_essai(&[]), Secret::nouveau("ntn_mauvaise"), &faux.serveur.url());
    let e = notion::verifier(&faux_client.sans_attente(), &poste.magasin.lire()).await.unwrap_err();
    assert!(e.to_string().starts_with("Clé Notion refusée"), "{e}");
    let bavarde = Reponse::json(400, &serde_json::json!({ "code": "x", "message": format!("Bad key {CLE}") }));
    faux.refuser("GET", "/databases", 1, bavarde);
    let e = notion::verifier(&poste.client, &poste.magasin.lire()).await.unwrap_err();
    assert!(!e.to_string().contains("ntn_") && e.to_string().contains("Bad key …"), "{e}");
    let ferme = Client::vers(&Reseau::d_essai(&[]), Secret::nouveau(CLE), "http://rien.invalid").sans_attente();
    let e = notion::verifier(&ferme, &poste.magasin.lire()).await.unwrap_err();
    assert_eq!(e.to_string(), "Notion est injoignable : vérifiez la connexion internet.");
}

#[tokio::test]
async fn plus_de_fiches_que_la_limite_d_une_question() {
    let faux = FauxNotion::nouveau().await;
    for i in 0..450 {
        faux.ajouter(&[("Nom", "x"), ("ID OSM", &format!("node/{i}"))]);
    }
    faux.limiter(200);
    let poste = Poste::nouveau(&faux);
    poste.commerce("node/449", "Dernier");
    let bilan = poste.synchro().await;
    assert_eq!((bilan.total_notion, bilan.created), (450, 0), "la fin de la base est lue aussi");
    // Une liste illisible n'est pas une base vide : rien n'est créé.
    faux.refuser("POST", "/data_sources", 1, Reponse::json(200, &serde_json::json!({ "object": "list" })));
    assert!(poste.essayer(&Options::default()).await.0.is_err());
    assert_eq!(faux.total(), 450);
}

// Saisies de l'app

#[tokio::test]
async fn b04_une_saisie_de_l_app_n_est_pas_effacee_par_la_synchro() {
    let (faux, poste) = avec_un_commerce().await;
    let fiche = faux.ajouter(&[("Nom", "Chez Paul"), ("ID OSM", "node/1"), ("Statut", "À contacter")]);
    let saisie = Changements { potential: Some("Fort".into()), ..note("Le patron veut un devis") };
    poste.saisir("node/1", &saisie);
    // Même si le commerce n'est pas dans la sélection envoyée.
    poste.synchro_de(&[]).await;
    let c = poste.lire("node/1");
    assert_eq!((c.potential_manuel, c.note.as_str()), (Some(Potentiel::Fort), "Le patron veut un devis"));
    assert_eq!(faux.valeur(&fiche, "Potentiel"), "Fort");
    assert_eq!(faux.valeur(&fiche, "Note potentiel"), "Le patron veut un devis");
    assert!(!poste.en_attente("node/1"));
    // Notion coupe à 2 000 caractères : la note de l'app reste entière.
    let longue = "é".repeat(2500);
    poste.saisir("node/1", &note(&longue));
    poste.synchro().await;
    poste.synchro().await;
    assert_eq!((poste.lire("node/1").note, faux.valeur(&fiche, "Note potentiel").chars().count()), (longue, 2000));
    // Effacer dans l'app efface aussi dans Notion.
    poste.saisir("node/1", &Changements { potential: Some(String::new()), ..note("") });
    poste.synchro().await;
    assert_eq!((faux.valeur(&fiche, "Potentiel"), faux.valeur(&fiche, "Note potentiel")), Default::default());
}

#[tokio::test]
async fn b04_la_marque_reste_si_l_ecriture_echoue() {
    let (faux, poste) = avec_un_commerce().await;
    poste.synchro().await;
    poste.saisir("node/1", &note("Rappeler mardi"));
    faux.refuser("PATCH", "/pages", 1, FauxNotion::erreur(400, "validation_error"));
    let bilan = poste.essayer(&Options::default()).await.0.unwrap();
    assert_eq!(bilan.errors.len(), 1);
    assert!(poste.en_attente("node/1"));
    poste.synchro().await;
    assert_eq!(faux.valeur(&faux.de("node/1")[0], "Note potentiel"), "Rappeler mardi");
    assert_eq!(poste.lire("node/1").note, "Rappeler mardi");
}

#[tokio::test]
async fn b05_une_note_sans_potentiel_part_a_la_creation() {
    let (faux, poste) = avec_un_commerce().await;
    poste.saisir("node/1", &note("Rappeler mardi, demander Paul"));
    poste.synchro().await;
    poste.synchro().await;
    assert_eq!(faux.valeur(&faux.de("node/1")[0], "Note potentiel"), "Rappeler mardi, demander Paul");
    assert_eq!(poste.lire("node/1").note, "Rappeler mardi, demander Paul");
}

#[tokio::test]
async fn b06_la_date_d_envoi_arrive_dans_notion() {
    let (faux, poste) = avec_un_commerce().await;
    let envoi = |resultat| NouveauResultat {
        osm_id: "node/1".into(),
        canal: Canal::Email,
        resultat,
        note: String::new(),
        relance: None,
        rdv_at: None,
    };
    poste.base.ecrire(|tx| suivi::noter(tx, &envoi(Resultat::EmailEnvoye))).unwrap();
    let date = poste.lire("node/1").email_sent_at.unwrap();
    // Fiche créée après l'envoi.
    poste.synchro().await;
    let fiche = &faux.de("node/1")[0];
    assert_eq!(
        (faux.valeur(fiche, "Email envoyé le"), faux.valeur(fiche, "Statut")),
        (date.clone(), "Contacté".into())
    );
    // Fiche déjà là : la date la plus récente gagne, dans les deux sens.
    faux.remplir(fiche, &[("Email envoyé le", ANCIEN)]);
    poste.synchro().await;
    assert_eq!(faux.valeur(fiche, "Email envoyé le"), date);
    faux.remplir(fiche, &[("Email envoyé le", "2027-06-01T10:00:00.000+02:00")]);
    poste.synchro().await;
    assert_eq!(poste.lire("node/1").email_sent_at.as_deref(), Some("2027-06-01T10:00:00.000+02:00"));
}

#[tokio::test]
async fn b91_une_saisie_faite_pendant_la_synchro_reste_en_attente() {
    let (faux, poste) = avec_un_commerce().await;
    poste.synchro().await;
    poste.saisir("node/1", &note("Première"));
    faux.refuser("PATCH", "/pages", 1, FauxNotion::erreur(503, "x").apres(Duration::from_millis(300)));
    let (bilan, ()) = tokio::join!(poste.synchro(), async {
        tokio::time::sleep(Duration::from_millis(150)).await;
        poste.saisir("node/1", &note("Seconde"));
    });
    assert_eq!(bilan.updated, 1);
    assert_eq!(poste.lire("node/1").note, "Seconde");
    assert!(poste.en_attente("node/1"), "la seconde note n'est pas encore partie");
    poste.synchro().await;
    assert_eq!(faux.valeur(&faux.de("node/1")[0], "Note potentiel"), "Seconde");
}

// Ce que l'équipe remplit dans Notion

#[tokio::test]
async fn opt6_notion_l_emporte_mais_une_case_vide_n_efface_rien() {
    let (faux, poste) = avec_un_commerce().await;
    poste.synchro().await;
    let fiche = faux.de("node/1")[0].clone();
    let saisies = [
        ("Statut", "Relancé"),
        ("Relancer le", "2027-02-03"),
        ("Potentiel", "Moyen"),
        ("Note potentiel", "Voir Paul"),
        ("Assigné à", "Camille"),
    ];
    faux.remplir(&fiche, &saisies);
    faux.oublier_les_appels();
    poste.synchro().await;
    let c = poste.lire("node/1");
    assert_eq!((c.status, c.relance.as_deref()), (Statut::Relance, Some("2027-02-03")));
    assert_eq!(
        (c.potential_manuel, c.note.as_str(), c.assigned.as_str()),
        (Some(Potentiel::Moyen), "Voir Paul", "Camille")
    );
    assert_eq!(faux.ecritures(), 0, "les colonnes de l'équipe ne sont jamais réécrites");
    // Tout est vidé dans Notion : l'app garde ses valeurs, et ne les y remet pas d'elle-même.
    faux.remplir(&fiche, &saisies.map(|(nom, _)| (nom, "")));
    poste.synchro().await;
    let c = poste.lire("node/1");
    assert_eq!((c.status, c.relance.as_deref(), c.note.as_str()), (Statut::Relance, Some("2027-02-03"), "Voir Paul"));
    assert_eq!((faux.valeur(&fiche, "Relancer le"), faux.valeur(&fiche, "Note potentiel")), Default::default());
}

#[tokio::test]
async fn opt6_ne_pas_contacter_gagne_toujours_et_rejoint_la_liste_d_exclusion() {
    let (faux, poste) = avec_un_commerce().await;
    poste.sql("UPDATE businesses SET email='Paul@Exemple.test'");
    poste.synchro().await;
    let fiche = faux.de("node/1")[0].clone();
    // Dans Notion, pendant qu'un résultat attend dans l'app.
    faux.remplir(&fiche, &[("Statut", "Ne pas contacter"), ("Relancer le", "2027-02-03")]);
    poste.statut("node/1", Statut::Interesse);
    poste.synchro().await;
    let c = poste.lire("node/1");
    assert_eq!((c.status, c.relance), (Statut::NePasContacter, None));
    assert!(poste.base.lire(|c| suivi::est_exclue(c, "paul@exemple.test")).unwrap());
    // Dans l'app, même si Notion dit autre chose ensuite.
    faux.remplir(&fiche, &[("Statut", "Client")]);
    poste.synchro().await;
    assert_eq!(poste.lire("node/1").status, Statut::NePasContacter);
    assert_eq!(faux.valeur(&fiche, "Statut"), "Ne pas contacter");
    // Lever un refus demande de le faire des deux côtés, et l'app le dit.
    poste.statut("node/1", Statut::AContacter);
    let bilan = poste.synchro().await;
    assert!(bilan.avertissements[0].contains("Changez aussi son statut dans Notion"), "{:?}", bilan.avertissements);
    poste.statut("node/1", Statut::AContacter);
    faux.remplir(&fiche, &[("Statut", "À contacter")]);
    poste.synchro().await;
    assert_eq!(poste.lire("node/1").status, Statut::AContacter);
}

#[tokio::test]
async fn b173_un_potentiel_ajoute_a_la_main_dans_notion_reste() {
    let (faux, poste) = avec_un_commerce().await;
    poste.saisir("node/1", &Changements { potential: Some("Fort".into()), ..note("Voir Paul\nRappeler mardi") });
    poste.synchro().await;
    let fiche = faux.de("node/1")[0].clone();
    faux.remplir(&fiche, &[("Potentiel", "Très fort")]);
    for texte in ["Voir Paul", "Voir Paul\nRappeler jeudi"] {
        poste.saisir("node/1", &note(texte));
        poste.synchro().await;
        assert_eq!(faux.valeur(&fiche, "Note potentiel"), texte);
        assert_eq!(faux.valeur(&fiche, "Potentiel"), "Très fort");
    }
    poste.saisir("node/1", &Changements { potential: Some("Moyen".into()), ..Default::default() });
    poste.synchro().await;
    assert_eq!(faux.valeur(&fiche, "Potentiel"), "Moyen");
}

#[tokio::test]
async fn b148_la_date_de_lecture_avance_meme_sans_changement() {
    let (_faux, poste) = avec_un_commerce().await;
    assert_eq!(poste.base.meta(notion::LU_LE).unwrap(), None);
    poste.synchro().await;
    poste.base.noter_meta(notion::LU_LE, ANCIEN).unwrap();
    assert_eq!(poste.synchro().await.unchanged, 1);
    assert!(poste.base.meta(notion::LU_LE).unwrap().unwrap().as_str() > ANCIEN);
}

#[tokio::test]
async fn b33_un_email_envoye_ne_fait_pas_reculer_client() {
    let (faux, poste) = avec_un_commerce().await;
    poste.synchro().await;
    let fiche = faux.de("node/1")[0].clone();
    faux.remplir(&fiche, &[("Statut", "Client")]);
    poste.statut("node/1", Statut::Contacte);
    poste.synchro().await;
    assert_eq!((poste.lire("node/1").status, faux.valeur(&fiche, "Statut")), (Statut::Client, "Client".into()));
}

#[tokio::test]
async fn b07_un_contact_complete_dans_notion_est_garde_et_repris() {
    let (faux, poste) = avec_un_commerce().await;
    poste.sql("UPDATE businesses SET phone='', email='', website='', address=''");
    poste.synchro().await;
    let fiche = faux.de("node/1")[0].clone();
    let saisies = [
        ("Téléphone", "04 78 11 11 11"),
        ("Email", "paul@exemple.test"),
        ("Adresse", "3 Place des Écoles"),
        ("Site", "https://chez-paul.test"),
    ];
    faux.remplir(&fiche, &saisies);
    poste.sql("UPDATE businesses SET category='Bar'"); // Force une mise à jour de la fiche.
    poste.synchro().await;
    for (nom, attendu) in saisies {
        assert_eq!(faux.valeur(&fiche, nom), attendu);
    }
    let c = poste.lire("node/1");
    assert_eq!((c.phone.as_str(), c.email.as_str()), ("04 78 11 11 11", "paul@exemple.test"));
    assert_eq!((c.website.as_str(), c.site_possible.as_str()), ("", "https://chez-paul.test"), "à confirmer (P1)");
    // Une nouvelle recherche OpenStreetMap ne l'efface pas.
    let osm = DonneesOsm { osm_id: "node/1".into(), name: "Chez Paul".into(), ..Default::default() };
    poste.enregistrer(&osm);
    assert_eq!(poste.lire("node/1").phone, "04 78 11 11 11");
}

#[tokio::test]
async fn b07_un_telephone_change_dans_openstreetmap_part_dans_notion() {
    let (faux, poste) = avec_un_commerce().await;
    poste.synchro().await;
    poste.sql("UPDATE businesses SET phone='04 78 22 22 22'");
    poste.synchro().await;
    assert_eq!(faux.valeur(&faux.de("node/1")[0], "Téléphone"), "04 78 22 22 22");
    assert_eq!(poste.lire("node/1").phone, "04 78 22 22 22");
}

#[tokio::test]
async fn b20_une_analyse_plus_ancienne_n_ecrase_pas_celle_d_un_associe() {
    let (faux, poste) = avec_un_commerce().await;
    let analyse = |date: &str, score: u8| {
        poste.sql(&format!("UPDATE businesses SET site_state='Faible', score={score}, analyzed_at='{date}'"));
    };
    analyse(ANCIEN, 40);
    let fiche = faux.ajouter(&[
        ("ID OSM", "node/1"),
        ("Dernière analyse", RECENT),
        ("Score", "80"),
        ("État du site", "Correct"),
    ]);
    poste.synchro().await;
    assert_eq!((faux.valeur(&fiche, "Score"), faux.valeur(&fiche, "État du site")), ("80".into(), "Correct".into()));
    assert_eq!(faux.valeur(&fiche, "Nom"), "Chez Paul", "les autres colonnes partent");
    analyse("2026-12-01T08:00:00+00:00", 30);
    poste.synchro().await;
    assert_eq!((faux.valeur(&fiche, "Score"), faux.valeur(&fiche, "État du site")), ("30".into(), "Faible".into()));
}

// Une seule fiche par commerce

#[tokio::test]
async fn b19_les_fiches_lues_sont_reliees_meme_hors_de_la_selection() {
    let (faux, poste) = avec_un_commerce().await;
    poste.commerce("node/2", "Le Fournil");
    let fiche = faux.ajouter(&[("Nom", "Le Fournil"), ("ID OSM", " node/2 "), ("Statut", "Contacté")]);
    poste.synchro_de(&["node/1"]).await;
    let c = poste.lire("node/2");
    assert_eq!((c.notion_page_id, c.status), (Some(fiche), Statut::Contacte));
}

#[tokio::test]
async fn b21_un_associe_cree_les_memes_fiches_pendant_la_synchro() {
    // Entre la lecture de la base et la création.
    let lectures = Arc::new(Mutex::new(0));
    let faux = FauxNotion::avec_un_associe(move |contenu, methode, chemin| {
        let mut n = lectures.lock().unwrap();
        *n += usize::from(methode == "POST" && chemin.ends_with("/query"));
        if *n == 2 {
            *n += 1;
            contenu.ajouter(&[("Nom", "Chez Paul"), ("ID OSM", "node/1"), ("Statut", "Client")]);
        }
    })
    .await;
    let poste = Poste::nouveau(&faux);
    poste.commerce("node/1", "Chez Paul");
    let bilan = poste.synchro().await;
    assert_eq!((bilan.created, faux.total()), (0, 1));
    assert_eq!(poste.lire("node/1").status, Statut::Client);
    assert_eq!(faux.valeur(&faux.de("node/1")[0], "Priorité"), poste.lire("node/1").priority.to_string());

    // Au même instant : la plus ancienne reste, la nôtre part à la corbeille.
    let mut fait = false;
    let faux = FauxNotion::avec_un_associe(move |contenu, methode, chemin| {
        if methode == "POST" && chemin == "/pages" && !std::mem::replace(&mut fait, true) {
            contenu.ajouter(&[("Nom", "Chez Paul"), ("ID OSM", "node/1")]);
        }
    })
    .await;
    let poste = Poste::nouveau(&faux);
    poste.commerce("node/1", "Chez Paul");
    poste.saisir("node/1", &note("Voir Paul"));
    poste.synchro().await;
    assert_eq!((faux.total(), faux.de("node/1").len()), (2, 1));
    assert_eq!(poste.lire("node/1").notion_page_id, Some(faux.de("node/1")[0].clone()));
    poste.synchro().await;
    assert_eq!(faux.valeur(&faux.de("node/1")[0], "Note potentiel"), "Voir Paul", "la saisie n'est pas perdue");
}

#[tokio::test]
async fn b22_le_statut_le_plus_prudent_des_doublons_compte() {
    let (faux, poste) = avec_un_commerce().await;
    let premiere = faux.ajouter(&[("ID OSM", "node/1"), ("Statut", "À contacter")]);
    faux.ajouter(&[("ID OSM", "node/1"), ("Statut", "Ne pas contacter")]);
    let bilan = poste.synchro().await;
    let c = poste.lire("node/1");
    assert_eq!((c.status, c.notion_page_id), (Statut::NePasContacter, Some(premiere)));
    assert_eq!((bilan.duplicates_existing, bilan.doublons[0].urls.len()), (1, 2));
    assert!(bilan.phrase().contains("1 commerce en double dans Notion"), "{}", bilan.phrase());
}

#[tokio::test]
async fn b24_une_fiche_supprimee_n_est_pas_recreee_sans_accord() {
    let (faux, poste) = avec_un_commerce().await;
    poste.statut("node/1", Statut::NePasContacter);
    // Un refus que les associés ne peuvent pas voir est signalé.
    let bilan = poste.synchro().await;
    assert_eq!(bilan.created, 0);
    assert!(bilan.avertissements[0].contains("1 commerce « Ne pas contacter » n'a pas de fiche"), "{bilan:?}");
    let tout = Filtres { hide_dnc: false, ..Default::default() };
    let options = Options { filtres: tout, recreer: false };
    assert_eq!(poste.essayer(&options).await.0.unwrap().created, 1);
    faux.mettre_a_la_corbeille(&faux.de("node/1")[0]);
    let bilan = poste.essayer(&options).await.0.unwrap();
    assert_eq!((bilan.created, bilan.supprimees.as_slice(), faux.total()), (0, &["Chez Paul".to_string()][..], 1));
    assert_eq!(bilan.supprimees_ids, ["node/1"]);
    // Un commerce sans fiche n'en gagne pas une au passage : seules les fiches supprimées sont recréées.
    poste.commerce("node/2", "Jamais envoyé");
    let filtres = Filtres { ids: Some(bilan.supprimees_ids), hide_dnc: false, ..Default::default() };
    let bilan = poste.essayer(&Options { filtres, recreer: true }).await.0.unwrap();
    assert_eq!((bilan.created, faux.de("node/2").len()), (1, 0));
    assert_eq!(faux.valeur(&faux.de("node/1")[0], "Statut"), "Ne pas contacter");
}

#[tokio::test]
async fn b24_changer_de_base_garde_le_dernier_statut() {
    let (faux, poste) = avec_un_commerce().await;
    poste.synchro().await;
    faux.remplir(&faux.de("node/1")[0], &[("Statut", "Intéressé")]);
    poste.synchro().await;
    // Une autre base, vide, à la même adresse simulée.
    faux.mettre_a_la_corbeille(&faux.de("node/1")[0]);
    poste.base.noter_meta("notion_base", PAGE_PARENTE).unwrap();
    assert_eq!(poste.synchro().await.created, 1);
    assert_eq!(faux.valeur(&faux.de("node/1")[0], "Statut"), "Intéressé");
}

#[tokio::test]
async fn une_fiche_creee_a_la_main_est_reconnue_a_son_nom_et_son_adresse() {
    let (faux, poste) = avec_un_commerce().await;
    poste.commerce("node/2", "Chez Paul"); // Même nom, autre adresse.
    let fiche =
        faux.ajouter(&[("Nom", "CHEZ PAUL"), ("Adresse", "1 rue des ecoles, 69001 LYON"), ("Statut", "Client")]);
    let bilan = poste.synchro().await;
    assert_eq!((bilan.created, bilan.updated), (1, 1));
    assert_eq!((faux.valeur(&fiche, "ID OSM"), poste.lire("node/1").status), ("node/1".into(), Statut::Client));
    assert_ne!(poste.lire("node/2").notion_page_id, Some(fiche));
}

#[tokio::test]
async fn un_commerce_dont_l_identifiant_change_garde_sa_fiche() {
    let (faux, poste) = avec_un_commerce().await;
    poste.synchro().await;
    let fiche = faux.de("node/1")[0].clone();
    for table in ["businesses", "business_zones", "notion_links"] {
        poste.sql(&format!("UPDATE {table} SET osm_id='way/9'"));
    }
    let bilan = poste.synchro().await;
    assert_eq!((bilan.created, faux.de("way/9")), (0, vec![fiche]));
}

// Colonnes de l'utilisateur

#[tokio::test]
async fn b23_une_colonne_de_type_statut_est_lue_et_ecrite() {
    let (faux, poste) = avec_un_commerce().await;
    poste.synchro().await;
    let fiche = faux.de("node/1")[0].clone();
    let choix = Statut::TOUS.map(|s| Reglages::default().statuts.de(s).to_string());
    faux.changer_colonne("Statut", "Statut", "status", &choix.each_ref().map(String::as_str));
    faux.remplir(&fiche, &[("Statut", "Client")]);
    poste.synchro().await;
    assert_eq!(poste.lire("node/1").status, Statut::Client);
    poste.statut("node/1", Statut::NePasContacter);
    poste.synchro().await;
    assert_eq!(faux.valeur(&fiche, "Statut"), "Ne pas contacter");
}

#[tokio::test]
async fn b23_un_type_impossible_arrete_la_synchro_sans_rien_effacer() {
    let (faux, poste) = avec_un_commerce().await;
    poste.statut("node/1", Statut::Client);
    poste.synchro().await;
    faux.changer_colonne("Statut", "Statut", "checkbox", &[]);
    faux.oublier_les_appels();
    let Err(Erreur::Accord { code, message }) = poste.essayer(&Options::default()).await.0 else { panic!() };
    assert_eq!(code, "notion_types");
    assert!(message.contains("« Statut » est de type « Case à cocher »"), "{message}");
    assert_eq!((faux.ecritures(), poste.lire("node/1").status), (0, Statut::Client));
}

#[tokio::test]
async fn opt5_une_colonne_n_est_ajoutee_qu_apres_accord() {
    let (faux, poste) = avec_un_commerce().await;
    faux.retirer_colonne("Potentiel");
    faux.retirer_colonne("Score");
    let Err(Erreur::Accord { code, message }) = poste.essayer(&Options::default()).await.0 else { panic!() };
    assert_eq!(code, "notion_colonnes");
    assert!(message.contains("« Score », « Potentiel »"), "{message}");
    assert_eq!((faux.ecritures(), faux.colonnes().len()), (0, 18), "rien n'a été écrit");
    let v = notion::verifier(&poste.client, &poste.magasin.lire()).await.unwrap();
    assert_eq!(
        (v.manquantes, v.bot.as_str(), v.database_title.as_str()),
        (vec!["Score", "Potentiel"], "Robot", "Prospection")
    );
    // Continuer sans l'une, ajouter l'autre.
    notion::refuser_colonnes(&poste.magasin, &["Score".into(), "ID OSM".into()]).unwrap();
    assert_eq!(poste.magasin.lire().notion.colonnes_refusees, ["Score"]);
    assert_eq!(notion::ajouter_colonnes(&poste.client, &poste.magasin.lire()).await.unwrap(), ["Potentiel"]);
    assert_eq!(poste.synchro().await.created, 1);
    assert!(!faux.colonnes().contains(&"Score".to_string()));
    // Sans la colonne « Statut », un refus noté dans Notion ne se verrait pas : pas d'envoi réel.
    faux.retirer_colonne("Statut");
    poste.regler(|r| r.notion.colonnes_refusees.push("Statut".into()));
    assert_eq!(poste.synchro().await.unchanged, 1);
    let controle = Controle::ouvrir(&poste.base, &poste.client, &poste.magasin.lire()).await;
    assert!(controle.blocage().unwrap().contains("n'est pas associée"));
    // Sans « ID OSM », l'app créerait des doublons.
    faux.retirer_colonne("ID OSM");
    poste.regler(|r| r.notion.colonnes_refusees = vec!["ID OSM".into(), "Score".into(), "Statut".into()]);
    let Err(Erreur::Accord { code, .. }) = poste.essayer(&Options::default()).await.0 else { panic!() };
    assert_eq!(code, "notion_id_osm");
}

#[tokio::test]
async fn opt4_une_base_existante_avec_ses_colonnes_et_ses_libelles() {
    let (faux, poste) = avec_un_commerce().await;
    poste.sql("UPDATE businesses SET email='paul@exemple.test'");
    faux.changer_colonne("Statut", "Étape", "select", &["À faire", "Appelé", "Signé", "Perdu", "Stop"]);
    faux.changer_colonne("Nom", "Commerce", "title", &[]);
    poste.regler(|r| {
        r.notion.colonnes.insert("Statut".into(), "Étape".into());
        r.statuts.a_contacter = "à faire".into();
        r.statuts.contacte = "Appelé".into();
        r.statuts.client = "Signé".into();
        r.statuts.pas_interesse = "Perdu".into();
    });
    // « Ne pas contacter » n'est associé à rien : l'envoi réel reste bloqué.
    let controle = Controle::ouvrir(&poste.base, &poste.client, &poste.magasin.lire()).await;
    assert!(controle.blocage().unwrap().contains("« Ne pas contacter »"));
    let v = notion::verifier(&poste.client, &poste.magasin.lire()).await.unwrap();
    assert_eq!(v.libelles_inconnus, ["Stop"]);
    poste.regler(|r| r.statuts.ne_pas_contacter = "Stop".into());
    assert_eq!(Controle::ouvrir(&poste.base, &poste.client, &poste.magasin.lire()).await.blocage(), None);

    poste.synchro().await;
    let fiche = faux.de("node/1")[0].clone();
    assert_eq!((faux.valeur(&fiche, "Étape"), faux.valeur(&fiche, "Commerce")), ("À faire".into(), "Chez Paul".into()));
    faux.remplir(&fiche, &[("Étape", "Stop")]);
    poste.synchro().await;
    assert_eq!(poste.lire("node/1").status, Statut::NePasContacter);
    assert!(poste.base.lire(|c| suivi::est_exclue(c, "paul@exemple.test")).unwrap());
    // « Relancé » n'existe pas dans cette base : l'app le dit et n'ajoute pas de choix.
    poste.commerce("node/2", "Le Fournil");
    poste.statut("node/2", Statut::Relance);
    let bilan = poste.synchro().await;
    assert!(bilan.avertissements[0].contains("« Relancé » n'est pas un choix"), "{:?}", bilan.avertissements);
    assert_eq!(faux.valeur(&faux.de("node/2")[0], "Étape"), "");
    assert!(poste.en_attente("node/2"));
}

#[tokio::test]
async fn un_libelle_inconnu_ne_change_rien_dans_l_app() {
    let (faux, poste) = avec_un_commerce().await;
    poste.synchro().await;
    poste.statut("node/1", Statut::Interesse);
    let fiche = faux.de("node/1")[0].clone();
    faux.remplir(&fiche, &[("Statut", "En pause")]);
    let bilan = poste.synchro().await;
    assert!(bilan.avertissements.iter().any(|a| a.contains("« En pause »")), "{:?}", bilan.avertissements);
    assert_eq!((poste.lire("node/1").status, faux.valeur(&fiche, "Statut")), (Statut::Interesse, "En pause".into()));
}

// Déroulement

#[tokio::test]
async fn sans_changement_rien_n_est_ecrit() {
    let (faux, poste) = avec_un_commerce().await;
    poste.sql(
        r#"UPDATE businesses SET site_state='Faible', score=40, analyzed_at='2026-07-01T08:00:00+00:00',
        problems='[{"code":"a","phrase":"Pas de HTTPS","court":"x"},{"code":"b","phrase":"Page lente","court":"y"}]'"#,
    );
    poste.synchro().await;
    let fiche = faux.de("node/1")[0].clone();
    assert_eq!(faux.valeur(&fiche, "Problèmes"), "• Pas de HTTPS\n• Page lente");
    assert_eq!(
        (faux.valeur(&fiche, "Catégorie"), faux.valeur(&fiche, "Statut")),
        ("Bar  tabac".into(), "À contacter".into())
    );
    assert_eq!(faux.valeur(&fiche, "Lien OSM"), "https://www.openstreetmap.org/node/1");
    faux.oublier_les_appels();
    assert_eq!((poste.synchro().await.unchanged, faux.ecritures()), (1, 0));
    // Un poste neuf qui a les mêmes données ne réécrit rien non plus.
    let neuf = Poste::nouveau(&faux);
    neuf.commerce("node/1", "Chez Paul");
    neuf.sql(
        r#"UPDATE businesses SET site_state='Faible', score=40, analyzed_at='2026-07-01T08:00:00Z',
        problems='[{"code":"a","phrase":"Pas de HTTPS","court":"x"},{"code":"b","phrase":"Page lente","court":"y"}]'"#,
    );
    assert_eq!((neuf.synchro().await.unchanged, faux.ecritures()), (1, 0));
}

#[tokio::test]
async fn un_commerce_disparu_garde_sa_fiche_et_n_en_recoit_pas() {
    let (faux, poste) = avec_un_commerce().await;
    poste.synchro().await;
    poste.commerce("node/2", "Fermé");
    poste.sql("UPDATE businesses SET gone=1");
    let tout = Options { filtres: Filtres { show_gone: true, ..Default::default() }, recreer: false };
    let bilan = poste.essayer(&tout).await.0.unwrap();
    assert_eq!((bilan.unchanged, bilan.excluded, bilan.created), (1, 1, 0));
    assert_eq!(faux.de("node/1").len(), 1);
}

#[tokio::test]
async fn b89_une_coupure_arrete_la_synchro_apres_trois_echecs() {
    let (faux, poste) = avec_un_commerce().await;
    for i in 2..60 {
        poste.commerce(&format!("node/{i}"), "Commerce");
    }
    poste.synchro().await;
    poste.sql("UPDATE businesses SET category='Bar'");
    faux.oublier_les_appels();
    faux.refuser("PATCH", "/pages", usize::MAX, Reponse::coupure());
    let (resultat, tache) = poste.essayer(&Options::default()).await;
    let message = resultat.unwrap_err().to_string();
    assert!(message.starts_with("Notion est injoignable") && message.contains("Synchronisation arrêtée"), "{message}");
    assert!(faux.appels("PATCH", "/pages").len() <= 30, "trois commerces, cinq essais, trois à la fois");
    assert_eq!(tache.instantane().result["errors"], serde_json::json!([]), "un seul message");
}

#[tokio::test]
async fn b90_b153_b162_une_synchro_refusee_ou_incomplete_ne_s_annonce_pas_terminee() {
    let (faux, poste) = avec_un_commerce().await;
    poste.commerce("node/2", "Le Fournil");
    faux.refuser("POST", "/pages", 1, FauxNotion::erreur(400, "validation_error"));
    let (bilan, tache) = poste.essayer(&Options::default()).await;
    let bilan = bilan.unwrap();
    assert!(bilan.phrase().contains("1 commerce en échec"), "{}", bilan.phrase());
    let journal = tache.instantane().log.join("\n");
    assert!(journal.contains(&bilan.errors[0]), "chaque échec est dans le journal : {journal}");

    faux.refuser("POST", "/pages", 1, FauxNotion::erreur(403, "restricted_resource"));
    let gestion = Gestionnaire::default();
    let poste = Arc::new(poste);
    let copie = poste.clone();
    gestion
        .lancer(Genre::Sync, |t| async move {
            let r = synchroniser(&copie.base, &copie.magasin, &copie.client, &t, &Options::default()).await;
            r.map(|_| ())
        })
        .unwrap();
    assert!(gestion.attendre_la_fin(Duration::from_secs(5)).await);
    let etat = gestion.etat().unwrap();
    assert_eq!(etat.status, Etat::Error);
    assert!(etat.message.contains("droits nécessaires"), "{}", etat.message);
}

#[tokio::test]
async fn la_limite_du_forfait_gratuit_est_expliquee() {
    let (faux, poste) = avec_un_commerce().await;
    let limite = serde_json::json!({
        "code": "restricted_resource", "message": "This workspace has used all of its free blocks.",
        "additional_data": { "block_limit": "block_creation" },
    });
    faux.refuser("POST", "/pages", 1, Reponse::json(403, &limite));
    let e = poste.essayer(&Options::default()).await.0.unwrap_err();
    assert!(e.to_string().contains("forfait gratuit"), "{e}");
}

#[tokio::test]
async fn une_synchro_annulee_s_arrete_vite_et_reprend_sans_doublon() {
    let faux = FauxNotion::nouveau().await;
    let poste = Arc::new(Poste::nouveau(&faux));
    for i in 0..120 {
        poste.commerce(&format!("node/{i}"), "Commerce");
    }
    // Les premières fiches passent, puis Notion fait attendre.
    let gestion = Gestionnaire::default();
    let copie = poste.clone();
    gestion
        .lancer(Genre::Sync, |t| async move {
            synchroniser(&copie.base, &copie.magasin, &copie.client, &t, &Options::default()).await.map(|_| ())
        })
        .unwrap();
    while faux.total() < 20 {
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    faux.refuser("POST", "/pages", usize::MAX, FauxNotion::erreur(429, "rate_limited").apres(Duration::from_secs(20)));
    tokio::time::sleep(Duration::from_millis(50)).await;
    let debut = Instant::now();
    gestion.annuler();
    assert!(gestion.attendre_la_fin(Duration::from_secs(1)).await, "{:?}", debut.elapsed());
    let etat = gestion.etat().unwrap();
    assert_eq!(etat.status, Etat::Cancelled);
    assert!(etat.result["created"].as_u64().unwrap() > 0, "le bilan partiel est publié");
    let faites = faux.total();
    assert!(faites < 120);
    faux.calmer();
    let bilan = poste.synchro().await;
    assert_eq!((faux.total(), bilan.created), (120, 120 - faites));
}

// Contrôle avant un envoi d'emails

fn ids(liste: &[&str]) -> Vec<String> {
    liste.iter().map(|i| (*i).to_string()).collect()
}

#[tokio::test]
async fn b10_un_refus_est_trouve_meme_sans_lien_sur_ce_poste() {
    let (faux, poste) = avec_un_commerce().await;
    poste.commerce("node/2", "Le Fournil");
    faux.ajouter(&[("ID OSM", "node/1"), ("Statut", "Ne pas contacter")]);
    faux.ajouter(&[("ID OSM", "node/2"), ("Statut", "Contacté"), ("Email envoyé le", RECENT)]);
    let controle = Controle::ouvrir(&poste.base, &poste.client, &poste.magasin.lire()).await;
    let lues = controle.relire(&ids(&["node/1", "node/2", "node/3"])).await.unwrap();
    assert_eq!(lues["node/1"], Ok(Fiche { statut: Statut::NePasContacter, email_envoye_le: None }));
    assert_eq!(lues["node/2"], Ok(Fiche { statut: Statut::Contacte, email_envoye_le: Some(RECENT.into()) }));
    assert!(!lues.contains_key("node/3"));
    assert_eq!(poste.lire("node/1").status, Statut::NePasContacter);
    let c = poste.lire("node/2");
    assert_eq!(
        (c.status, c.email_sent_at.as_deref()),
        (Statut::Contacte, Some(RECENT)),
        "le suivi de l'app est à jour"
    );
    assert_eq!(faux.ecritures(), 0);
}

#[tokio::test]
async fn b11_le_statut_est_relu_et_le_commerce_reserve() {
    let (faux, poste) = avec_un_commerce().await;
    poste.synchro().await;
    let fiche = faux.de("node/1")[0].clone();
    let controle = Controle::ouvrir(&poste.base, &poste.client, &poste.magasin.lire()).await;
    let un = ids(&["node/1"]);
    let libre = Fiche { statut: Statut::AContacter, email_envoye_le: None };
    assert_eq!(controle.relire(&un).await.unwrap()["node/1"], Ok(libre));
    // Le poste réserve, l'autre le voit avant d'envoyer.
    controle.reserver("node/1", RECENT).await.unwrap();
    let autre = Poste::nouveau(&faux);
    autre.commerce("node/1", "Chez Paul");
    let controle_autre = Controle::ouvrir(&autre.base, &autre.client, &autre.magasin.lire()).await;
    controle_autre.relire(&un).await.unwrap();
    assert_eq!(autre.lire("node/1").email_sent_at.as_deref(), Some(RECENT));
    // L'email n'est pas parti : la date d'avant revient.
    controle.liberer("node/1", None).await.unwrap();
    assert_eq!(faux.valeur(&fiche, "Email envoyé le"), "");
    // Le statut change pendant le lot.
    faux.remplir(&fiche, &[("Statut", "Client")]);
    assert_eq!(controle.relire(&un).await.unwrap()["node/1"].as_ref().unwrap().statut, Statut::Client);
    // Sans fiche, rien à réserver.
    poste.commerce("node/2", "Le Fournil");
    faux.oublier_les_appels();
    controle.reserver("node/2", RECENT).await.unwrap();
    assert_eq!(faux.ecritures(), 0);
}

#[tokio::test]
async fn opt7_b97_notion_injoignable_est_dit_apres_deux_essais() {
    let (faux, poste) = avec_un_commerce().await;
    poste.synchro().await;
    let tous: Vec<String> = (1..200).map(|i| format!("node/{i}")).collect();
    let controle = Controle::ouvrir(&poste.base, &poste.client, &poste.magasin.lire()).await;
    faux.oublier_les_appels();
    faux.refuser("POST", "/data_sources", usize::MAX, Reponse::coupure());
    assert!(controle.relire(&tous).await.unwrap_err().starts_with("Notion est injoignable"));
    assert_eq!(faux.appels("POST", "/data_sources").len(), 2, "un seul lot essayé, deux fois");
    // Panne dès l'ouverture.
    faux.refuser("GET", "/databases", usize::MAX, Reponse::coupure());
    let controle = Controle::ouvrir(&poste.base, &poste.client, &poste.magasin.lire()).await;
    assert!(controle.relire(&tous).await.is_err());
    assert_eq!(controle.blocage(), None);
}

#[tokio::test]
async fn un_statut_inconnu_de_l_app_empeche_l_envoi() {
    let (faux, poste) = avec_un_commerce().await;
    faux.ajouter(&[("ID OSM", "node/1"), ("Statut", "Fermé définitivement")]);
    let controle = Controle::ouvrir(&poste.base, &poste.client, &poste.magasin.lire()).await;
    let raison = controle.relire(&ids(&["node/1"])).await.unwrap().remove("node/1").unwrap().unwrap_err();
    assert!(raison.contains("« Fermé définitivement »"), "{raison}");
}
