//! Envoi : garde-fous, pannes du serveur, limite du jour, Notion.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use prospection_core::emails::brouillons::{self, Etat, Origine, Texte};
use prospection_core::emails::envoi::{Demande, envoyes_aujourdhui};
use prospection_core::emails::smtp::{Cause, Compte, Courrier};
use prospection_core::reglages::{Magasin, Securite};
use prospection_core::secrets::{Cle, Secret};
use prospection_core::suivi::{self, Statut};
use prospection_core::taches::{self, Genre, Gestionnaire};
use prospection_core::{Erreur, temps, trouver_site};

use crate::outils::*;
use crate::smtp::{Chiffrement, HOTE, MOT_DE_PASSE, Smtp, Sort};

#[tokio::test]
async fn p8_un_envoi_reel_note_le_suivi() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(1);
    let (fin, resultat) = envoyer(&poste.postier(&smtp), &confirme(&ids, false)).await;
    fin.unwrap();
    assert_eq!(liste(&resultat, "sent", "to"), ["contact@c1.test"]);
    let recu = &smtp.recus()[0];
    assert_eq!((recu.de.as_str(), recu.a.as_str()), (ENVOI, "contact@c1.test"));
    assert!(recu.texte.contains("Content-Language: fr\r\n"));
    let commerce = poste.relire("node/1");
    let rappel = (temps::aujourdhui() + chrono::Duration::days(7)).to_string();
    assert_eq!((commerce.status, commerce.relance.as_deref()), (Statut::Contacte, Some(rappel.as_str())));
    assert!(commerce.email_sent_at.is_some());
    let historique = poste.base.lire(|c| suivi::historique(c, "node/1")).unwrap();
    assert_eq!((historique[0].canal.as_str(), historique[0].resultat.as_str()), ("email", "email_envoye"));
    let envoye = &poste.base.lire(brouillons::historique).unwrap()[0];
    assert!(envoye.sent_text.as_ref().unwrap().contains("Camille Exemple\nAtelier Exemple\n01 23 45 67 89"));
    assert_eq!((envoye.sent_from.as_deref(), envoye.test_mode), (Some(ENVOI), false));
    // Annuler ce résultat rend aussi le rappel.
    poste.base.ecrire(|tx| suivi::annuler(tx, historique[0].id)).unwrap();
    assert_eq!(poste.relire("node/1").relance, None);
}

#[tokio::test]
async fn p8_apres_un_essai_le_brouillon_reste_disponible() {
    let poste = Poste::nouveau();
    poste.regler(|r| r.emails.mode_test = true);
    let smtp = accepter().await;
    let ids = poste.lot(1);
    let (fin, resultat) = envoyer(&poste.postier(&smtp), &confirme(&ids, true)).await;
    fin.unwrap();
    assert_eq!(resultat["test_mode"], true);
    let recu = &smtp.recus()[0];
    assert_eq!(recu.a, ESSAI);
    assert_eq!(poste.relire("node/1").status, Statut::AContacter);
    let historique = poste.base.lire(brouillons::historique).unwrap();
    assert_eq!((historique.len(), historique[0].test_mode), (1, true));
    assert_eq!(poste.base.lire(|c| envoyes_aujourdhui(c, ENVOI)).unwrap(), 1, "un essai compte dans la limite");
    // Le même brouillon part ensuite pour de vrai.
    poste.regler(|r| r.emails.mode_test = false);
    envoyer(&poste.postier(&smtp), &confirme(&ids, false)).await.0.unwrap();
    assert_eq!(smtp.recus()[1].a, "contact@c1.test");
}

/// Change quelque chose sur le poste quand le premier email arrive au serveur.
async fn au_premier_email(action: impl Fn() + Send + Sync + 'static) -> Smtp {
    Smtp::nouveau(Chiffrement::Starttls, move |n| {
        if n == 0 {
            action();
        }
        Sort::Accepter
    })
    .await
}

#[tokio::test]
async fn b08_reactiver_le_mode_test_arrete_le_lot() {
    let poste = Poste::nouveau();
    let magasin = poste.magasin.clone();
    let smtp = au_premier_email(move || regler(&magasin, |r| r.emails.mode_test = true)).await;
    let ids = poste.lot(3);
    let (fin, resultat) = envoyer(&poste.postier(&smtp), &confirme(&ids, false)).await;
    assert_eq!(code(&fin.unwrap_err()), "mode_change");
    assert_eq!((smtp.recus().len(), liste(&resultat, "sent", "name").len()), (1, 1));
    assert_eq!(poste.etats(&ids), ["envoyé", "brouillon", "brouillon"]);
}

#[tokio::test]
async fn b09_un_brouillon_retire_pendant_l_envoi_ne_part_pas() {
    let poste = Poste::nouveau();
    let ids = poste.lot(2);
    let (base, second) = (poste.base.clone(), ids[1]);
    let smtp = au_premier_email(move || base.ecrire(|tx| brouillons::retirer(tx, second)).unwrap()).await;
    envoyer(&poste.postier(&smtp), &confirme(&ids, false)).await.0.unwrap();
    assert_eq!(smtp.recus().len(), 1);
    assert_eq!(poste.etats(&ids), ["envoyé", "retiré"]);
}

#[tokio::test]
async fn b10_un_commerce_sans_fiche_liee_est_quand_meme_cherche_dans_notion() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(2);
    let notion = Arc::new(FauxNotion::default());
    notion.statut("node/1", Statut::NePasContacter);
    assert_eq!(poste.relire("node/1").notion_page_id, None);
    let mut postier = poste.postier(&smtp);
    postier.fiches = Some(notion.clone());
    let (fin, resultat) = envoyer(&postier, &confirme(&ids, false)).await;
    fin.unwrap();
    assert_eq!(liste(&resultat, "excluded", "reason"), ["Statut Notion : Ne pas contacter"]);
    // Aucune fiche pour le second : le suivi local fait foi.
    assert_eq!(smtp.recus()[0].a, "contact@c2.test");
}

#[tokio::test]
async fn b11_les_controles_sont_refaits_avant_chaque_email() {
    let poste = Poste::nouveau();
    let ids = poste.lot(4);
    let notion = Arc::new(FauxNotion::default());
    let (base, vu) = (poste.base.clone(), notion.clone());
    let smtp = au_premier_email(move || {
        vu.statut("node/2", Statut::Interesse);
        base.ecrire(|tx| suivi::exclure(tx, "Contact@C3.test", "STOP")).unwrap();
    })
    .await;
    let mut postier = poste.postier(&smtp);
    postier.fiches = Some(notion);
    let (fin, resultat) = envoyer(&postier, &confirme(&ids, false)).await;
    fin.unwrap();
    assert_eq!(liste(&resultat, "sent", "name"), ["Commerce 1", "Commerce 4"]);
    assert_eq!(
        liste(&resultat, "excluded", "reason"),
        ["Statut Notion : Intéressé", "adresse dans votre liste à ne plus contacter"]
    );
}

#[tokio::test]
async fn b11_le_commerce_est_reserve_dans_notion_avant_l_envoi() {
    let poste = Poste::nouveau();
    let ids = poste.lot(3);
    // Le deuxième est refusé par son serveur : sa date d'avant revient.
    let smtp =
        Smtp::nouveau(Chiffrement::Starttls, |n| if n == 1 { Sort::RefuserAdresse(550) } else { Sort::Accepter }).await;
    let notion = Arc::new(FauxNotion::default());
    let mut postier = poste.postier(&smtp);
    postier.fiches = Some(notion.clone());
    envoyer(&postier, &confirme(&ids, false)).await.0.unwrap();
    let attendu = [("node/1", true), ("node/2", true), ("node/2", false), ("node/3", true)];
    assert_eq!(notion.dates(), attendu.map(|(id, date)| (id.to_string(), date)));
    assert_eq!(smtp.recus().len(), 2);
    // Un essai ne réserve rien pour l'équipe.
    poste.regler(|r| r.emails.mode_test = true);
    let restant = [ids[1]];
    envoyer(&postier, &confirme(&restant, true)).await.0.unwrap();
    assert_eq!(notion.dates().len(), 4);
}

#[tokio::test]
async fn b11_sans_reservation_possible_rien_ne_part() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(2);
    let mut postier = poste.postier(&smtp);
    postier.fiches = Some(Arc::new(FauxNotion { lecture_seule: true, ..Default::default() }));
    let (fin, resultat) = envoyer(&postier, &confirme(&ids, false)).await;
    fin.unwrap();
    assert_eq!(liste(&resultat, "excluded", "reason"), ["Notion ne répond pas : écriture refusée"; 2]);
    assert!(smtp.recus().is_empty());
    let restants = poste.base.lire(brouillons::lister).unwrap();
    assert!(restants.iter().all(|b| b.status == Etat::Brouillon), "les brouillons restent disponibles");
}

#[tokio::test]
async fn b12_seul_a_contacter_recoit_un_premier_email() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(7);
    for (rang, statut) in Statut::TOUS.into_iter().enumerate() {
        poste.statut(&format!("node/{}", rang + 1), statut);
    }
    let controle = poste.postier(&smtp).controler(&ids, false).await.unwrap();
    assert_eq!(controle.to_send.iter().map(|e| e.id).collect::<Vec<_>>(), [ids[0]]);
    assert_eq!(controle.excluded[0].refus.reason, "Statut : Contacté");
    assert_eq!(controle.excluded.len(), 6);
}

#[tokio::test]
async fn b26_une_confirmation_en_mode_test_n_envoie_rien_pour_de_vrai() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(1);
    let postier = poste.postier(&smtp);
    for test_mode in [Some(true), None] {
        let demande = Demande { test_mode, ..confirme(&ids, false) };
        assert_eq!(code(&postier.verifier(&demande).unwrap_err()), "mode_change");
        assert!(envoyer(&postier, &demande).await.0.is_err());
    }
    let demande = Demande { confirmed: false, ..confirme(&ids, false) };
    assert_eq!(postier.verifier(&demande).unwrap_err().to_string(), "Envoi non confirmé.");
    assert_eq!(smtp.connexions(), 0);
}

#[tokio::test]
async fn b27_un_statut_notion_illisible_exclut_sans_toucher_au_suivi() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(2);
    poste.statut("node/1", Statut::AContacter);
    let notion = Arc::new(FauxNotion::default());
    notion.repond("node/1", Err("la colonne « Statut » manque".into()));
    let mut postier = poste.postier(&smtp);
    postier.fiches = Some(notion.clone());
    let (fin, resultat) = envoyer(&postier, &confirme(&ids, false)).await;
    fin.unwrap();
    assert_eq!(liste(&resultat, "excluded", "reason"), ["Statut Notion illisible : la colonne « Statut » manque"]);
    assert_eq!(smtp.recus().len(), 1, "les autres fiches restent lues");
    assert_eq!(poste.relire("node/1").status, Statut::AContacter);
}

#[tokio::test]
async fn b28_mail5_la_limite_du_jour_vaut_par_adresse_d_envoi() {
    let poste = Poste::nouveau();
    poste.regler(|r| r.emails.max_par_jour = 2);
    let smtp = accepter().await;
    let ids = poste.lot(3);
    let ligne = "INSERT INTO envois (at, sent_from, test_mode)";
    poste.sql(&format!("{ligne} VALUES ('{}', 'autre@atelier.test', 0)", temps::maintenant()));
    let postier = poste.postier(&smtp);
    let controle = postier.controler(&ids, false).await.unwrap();
    assert_eq!((controle.to_send.len(), controle.sent_today), (2, 0));
    let (fin, resultat) = envoyer(&postier, &confirme(&ids, false)).await;
    fin.unwrap();
    let raison = "limite de 2 emails par jour atteinte (anti-spam) : à envoyer demain";
    assert_eq!(liste(&resultat, "excluded", "reason"), [raison]);
    assert_eq!(controle.excluded[0].refus.reason, raison);
    assert_eq!(smtp.recus().len(), 2);
}

#[tokio::test]
async fn b29_une_adresse_partagee_ne_recoit_qu_un_email() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let a = poste.brouillon(&poste.commerce(1, "Le Fournil", "Patron@Partage.test"));
    let b = poste.brouillon(&poste.commerce(2, "Le Fournil Sud", "patron@partage.test; autre@partage.test"));
    let postier = poste.postier(&smtp);
    let controle = postier.controler(&[a, b], false).await.unwrap();
    assert_eq!((controle.to_send.len(), controle.excluded[0].refus.code), (1, "doublon"));
    let (_, resultat) = envoyer(&postier, &confirme(&[a, b], false)).await;
    assert_eq!((liste(&resultat, "sent", "name").len(), smtp.recus().len()), (1, 1));
    // Le lendemain non plus.
    let (_, resultat) = envoyer(&postier, &confirme(&[b], false)).await;
    assert!(liste(&resultat, "excluded", "reason")[0].starts_with("déjà un email à cette adresse le "));
}

#[tokio::test]
async fn b30_un_email_au_resultat_inconnu_ne_repart_jamais_seul() {
    let poste = Poste::nouveau();
    let smtp = Smtp::nouveau(Chiffrement::Starttls, |n| if n == 0 { Sort::CouperApres } else { Sort::Accepter }).await;
    let ids = poste.lot(2);
    let postier = poste.postier(&smtp);
    let (fin, resultat) = envoyer(&postier, &confirme(&ids, false)).await;
    fin.unwrap();
    assert_eq!(liste(&resultat, "uncertain", "name"), ["Commerce 1"]);
    assert_eq!(poste.etats(&ids), ["incertain", "envoyé"]);
    // Un second clic n'envoie rien, et un nouveau brouillon pour ce commerce non plus.
    let nouveau = poste.brouillon("node/1");
    let (_, resultat) = envoyer(&postier, &confirme(&[ids[0], nouveau], false)).await;
    assert_eq!((smtp.recus().len(), liste(&resultat, "excluded", "code")), (2, vec!["recent"]));
    // L'utilisateur tranche : « il n'est pas arrivé » le rend disponible.
    let r = poste.magasin.lire();
    poste.base.ecrire(|tx| brouillons::trancher(tx, &r, ids[0], false)).unwrap();
    assert_eq!(poste.etats(&ids[..1]), ["brouillon"]);
    envoyer(&postier, &confirme(&ids[..1], false)).await.0.unwrap();
    assert_eq!(poste.relire("node/1").status, Statut::Contacte);
}

#[test]
fn b30_un_envoi_interrompu_par_la_fermeture_est_signale() {
    let poste = Poste::nouveau();
    let ids = poste.lot(3);
    poste.sql(&format!(
        "UPDATE email_drafts SET status='en cours', sent_at='{0}', sent_to=to_email WHERE id={1};
         UPDATE email_drafts SET status='en cours', sent_at='{0}', test_mode=1 WHERE id={2};",
        temps::maintenant(),
        ids[0],
        ids[1]
    ));
    assert_eq!(brouillons::reprendre_apres_arret(&poste.base).unwrap(), 1);
    assert_eq!(poste.etats(&ids), ["incertain", "brouillon", "brouillon"]);
    let r = poste.magasin.lire();
    poste.base.ecrire(|tx| brouillons::trancher(tx, &r, ids[0], true)).unwrap();
    assert_eq!((poste.lire(ids[0]).status, poste.relire("node/1").status), (Etat::Envoye, Statut::Contacte));
    assert!(poste.base.ecrire(|tx| brouillons::trancher(tx, &r, ids[0], true)).is_err());
}

#[tokio::test]
async fn b69_chaque_echec_donne_le_nom_et_la_raison() {
    let poste = Poste::nouveau();
    let smtp = Smtp::nouveau(Chiffrement::Starttls, |n| match n {
        0 => Sort::RefuserAdresse(550),
        1 => Sort::RefuserTexte(554),
        _ => Sort::Accepter,
    })
    .await;
    let ids = poste.lot(3);
    let tache = taches::Tache::d_essai();
    poste.postier(&smtp).envoyer(&tache, &confirme(&ids, false)).await.unwrap();
    let etat = tache.instantane();
    assert_eq!(liste(&etat.result, "failed", "name"), ["Commerce 1", "Commerce 2"]);
    let raisons = liste(&etat.result, "failed", "error");
    assert_eq!(raisons[0], "Adresse refusée (code 550) : elle n'existe plus ou refuse ce message.");
    assert!(raisons[1].contains("(code 554)"));
    assert_eq!(etat.message, "1 email envoyé, 0 exclu, 2 en échec.");
    // Rien n'est parti pour les deux premiers : ils restent disponibles, sans prendre de place dans la limite.
    assert_eq!(poste.etats(&ids), ["brouillon", "brouillon", "envoyé"]);
    assert_eq!(poste.lire(ids[0]).error, raisons[0]);
    assert_eq!(poste.nombre("SELECT count(*) FROM envois"), 1);
    assert_eq!(smtp.connexions(), 1);
}

#[tokio::test]
async fn b94_un_message_impossible_n_arrete_pas_le_lot() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(3);
    poste.sql(&format!(
        "UPDATE email_drafts SET subject='Une question'||char(10)||'Bcc: x@y.test' WHERE id={};
         UPDATE businesses SET email='contact@c2.test'||char(10)||'autre@c2.test' WHERE osm_id='node/2';",
        ids[0]
    ));
    let (fin, resultat) = envoyer(&poste.postier(&smtp), &confirme(&ids, false)).await;
    fin.unwrap();
    assert_eq!(liste(&resultat, "failed", "error"), ["L'objet doit tenir sur une seule ligne."]);
    let recus: Vec<String> = smtp.recus().into_iter().map(|r| r.a).collect();
    assert_eq!(recus, ["contact@c2.test", "contact@c3.test"]);
}

#[tokio::test]
async fn b95_reconnexion_une_fois_puis_arret() {
    let poste = Poste::nouveau();
    let smtp = Smtp::nouveau(Chiffrement::Starttls, |n| if n == 1 { Sort::CouperAvant } else { Sort::Accepter }).await;
    let ids = poste.lot(3);
    envoyer(&poste.postier(&smtp), &confirme(&ids, false)).await.0.unwrap();
    assert_eq!((smtp.recus().len(), smtp.connexions()), (3, 2));

    let poste = Poste::nouveau();
    let smtp = Smtp::nouveau(Chiffrement::Starttls, |n| if n == 0 { Sort::Accepter } else { Sort::CouperAvant }).await;
    let ids = poste.lot(4);
    let (fin, resultat) = envoyer(&poste.postier(&smtp), &confirme(&ids, false)).await;
    assert!(fin.unwrap_err().to_string().contains("coupée deux fois de suite"));
    assert_eq!((smtp.recus().len(), smtp.connexions()), (1, 2));
    assert_eq!(liste(&resultat, "sent", "name"), ["Commerce 1"]);
    assert_eq!(poste.etats(&ids), ["envoyé", "brouillon", "brouillon", "brouillon"]);
}

#[tokio::test]
async fn b97_opt7_notion_injoignable_n_est_demande_qu_une_fois() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(12);
    let notion = Arc::new(FauxNotion { panne: Some("délai dépassé".into()), ..Default::default() });
    let mut postier = poste.postier(&smtp);
    postier.fiches = Some(notion.clone());
    let controle = postier.controler(&ids, false).await.unwrap();
    assert_eq!((controle.to_send.len(), controle.excluded.len()), (0, 12));
    assert_eq!(*notion.lectures.lock().unwrap(), 1);
    let (fin, resultat) = envoyer(&postier, &confirme(&ids, false)).await;
    fin.unwrap();
    assert_eq!((*notion.lectures.lock().unwrap(), smtp.connexions()), (2, 0));
    assert_eq!(liste(&resultat, "excluded", "reason")[11], "Notion ne répond pas : délai dépassé");
}

#[tokio::test]
async fn b98_mail3_quatre_causes_distinctes_sans_mot_de_passe() {
    let poste = Poste::nouveau();
    let essayer = async |smtp: &Smtp| poste.postier(smtp).essayer().await.unwrap_err().to_string();
    let bon = accepter().await;

    poste.regler(|r| r.emails.hote = "absent.atelier.test".into());
    assert!(essayer(&bon).await.starts_with("Serveur d'envoi introuvable : « absent.atelier.test »"));
    poste.regler(|r| r.emails.hote = HOTE.into());

    let sans = Smtp::nouveau(Chiffrement::Aucun, |_| Sort::Accepter).await;
    assert!(essayer(&sans).await.contains("ne propose pas de chiffrement"));
    assert!(sans.commandes().iter().all(|c| !c.contains("AUTH")), "le mot de passe n'est jamais parti");

    poste.secrets.ecrire(Cle::Smtp, "mauvais-secret").unwrap();
    let message = essayer(&bon).await;
    assert!(message.starts_with("Identifiants refusés par « smtp.atelier.test » (code 535)"), "{message}");
    assert!(!message.contains("mauvais-secret"));
    poste.secrets.ecrire(Cle::Smtp, MOT_DE_PASSE).unwrap();

    let refus = Smtp::nouveau(Chiffrement::Starttls, |_| Sort::RefuserAdresse(550)).await;
    assert!(essayer(&refus).await.starts_with("Adresse refusée (code 550)"));

    assert_eq!(poste.postier(&bon).essayer().await.unwrap(), ESSAI);
    assert_eq!(bon.recus()[0].a, ESSAI);
    assert!(bon.commandes().iter().filter(|c| c.contains("AUTH")).all(|c| c.starts_with("chiffré")));
    assert_eq!(poste.base.lire(|c| envoyes_aujourdhui(c, ENVOI)).unwrap(), 1);
}

#[tokio::test]
async fn mail2_certificat_toujours_verifie() {
    let compte = |securite| Compte {
        hote: HOTE.into(),
        port: 587,
        securite,
        identifiant: ENVOI.into(),
        mot_de_passe: Secret::nouveau(MOT_DE_PASSE),
    };
    let courrier = |smtp: &Smtp, racine: &Smtp| {
        Courrier::d_essai(&[(HOTE, smtp.adresse)], racine.racine.clone(), Duration::from_secs(2))
    };
    for (chiffrement, securite) in [(Chiffrement::Direct, Securite::Tls), (Chiffrement::Starttls, Securite::Starttls)] {
        let bon = Smtp::nouveau(chiffrement, |_| Sort::Accepter).await;
        courrier(&bon, &bon).connecter(&compte(securite)).await.map(|_| ()).unwrap();
        // Certificat d'un autre nom, puis certificat au bon nom mais signé par un inconnu.
        let autre = Smtp::nomme("autre.test", chiffrement, |_| Sort::Accepter).await;
        let inconnu = Smtp::nouveau(chiffrement, |_| Sort::Accepter).await;
        for (serveur, racine) in [(&autre, &autre), (&inconnu, &bon)] {
            let refus = courrier(serveur, racine).connecter(&compte(securite)).await.map(|_| ()).unwrap_err();
            assert_eq!(refus.cause, Cause::Chiffrement);
            assert!(refus.message.contains("le certificat du serveur"), "{}", refus.message);
            assert!(serveur.commandes().iter().all(|c| !c.contains("AUTH")));
        }
    }
    // Le mauvais choix de sécurité est expliqué dans les deux sens.
    let direct = Smtp::nouveau(Chiffrement::Direct, |_| Sort::Accepter).await;
    let refus = courrier(&direct, &direct).connecter(&compte(Securite::Starttls)).await.map(|_| ()).unwrap_err();
    assert!(refus.cause == Cause::Chiffrement && refus.message.contains("Essayez « TLS »"), "{}", refus.message);
    let starttls = accepter().await;
    let refus = courrier(&starttls, &starttls).connecter(&compte(Securite::Tls)).await.map(|_| ()).unwrap_err();
    assert!(refus.cause == Cause::Chiffrement && refus.message.contains("Essayez « STARTTLS »"), "{}", refus.message);
    // Personne n'écoute sur ce port.
    let ferme = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    for securite in [Securite::Tls, Securite::Starttls] {
        let courrier = Courrier::d_essai(&[(HOTE, ferme)], direct.racine.clone(), Duration::from_secs(4));
        let refus = courrier.connecter(&compte(securite)).await.map(|_| ()).unwrap_err();
        assert_eq!(refus.cause, Cause::Serveur, "{}", refus.message);
    }
}

#[tokio::test]
async fn un_expediteur_refuse_arrete_le_lot() {
    let poste = Poste::nouveau();
    let smtp = Smtp::nouveau(Chiffrement::Starttls, |_| Sort::RefuserExpediteur(553)).await;
    let ids = poste.lot(3);
    let (fin, _) = envoyer(&poste.postier(&smtp), &confirme(&ids, false)).await;
    assert!(fin.unwrap_err().to_string().contains("refuse l'adresse d'envoi « camille@atelier.test »"));
    assert_eq!(poste.etats(&ids), ["brouillon"; 3]);
    assert_eq!(poste.nombre("SELECT count(*) FROM envois"), 0);
}

#[tokio::test]
async fn b99_un_email_parti_ne_change_plus() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(2);
    envoyer(&poste.postier(&smtp), &confirme(&ids[..1], false)).await.0.unwrap();
    let texte = Texte { objet: "Autre", corps: "Autre texte", origine: None, site_vu: None };
    let refus = poste.base.ecrire(|tx| brouillons::modifier(tx, ids[0], &texte)).unwrap_err();
    assert_eq!(
        (code(&refus), refus.to_string().as_str()),
        ("deja_parti", "Cet email est déjà parti : il ne peut plus changer.")
    );
    assert_eq!(code(&poste.base.ecrire(|tx| brouillons::retirer(tx, ids[0])).unwrap_err()), "deja_parti");
    // Un brouillon normal se modifie, et ses contrôles sont refaits.
    let texte = Texte { objet: " Vous n'avez pas\nde site ", corps: "Bonjour", origine: None, site_vu: None };
    let modifie = poste.base.ecrire(|tx| brouillons::modifier(tx, ids[1], &texte)).unwrap();
    assert_eq!(modifie.subject, "Vous n'avez pas de site");
    assert!(modifie.warnings[0].bloquant && modifie.origine == Origine::Modele);
    let vide = Texte { objet: " ", corps: "Bonjour", origine: None, site_vu: None };
    let refus = poste.base.ecrire(|tx| brouillons::modifier(tx, ids[1], &vide)).unwrap_err();
    assert_eq!(refus.to_string(), "L'objet et le texte ne peuvent pas être vides.");
    assert!(matches!(poste.base.ecrire(|tx| brouillons::retirer(tx, 999)), Err(Erreur::Introuvable(_))));
}

#[tokio::test]
async fn b100_un_identifiant_repete_ne_part_qu_une_fois() {
    let poste = Poste::nouveau();
    poste.regler(|r| r.emails.mode_test = true);
    let smtp = accepter().await;
    let id = poste.lot(1)[0];
    let postier = poste.postier(&smtp);
    assert_eq!(postier.controler(&[id, id, id], false).await.unwrap().to_send.len(), 1);
    envoyer(&postier, &confirme(&[id, id, id], true)).await.0.unwrap();
    assert_eq!(smtp.recus().len(), 1);
}

#[test]
fn b101_vider_un_reglage_l_efface_et_bloque_l_envoi() {
    let poste = Poste::nouveau();
    poste.regler(|r| (r.telephone, r.emails.adresse_test) = (String::new(), String::new()));
    let relu = Magasin::ouvrir(&poste.dossier.path().join("reglages.json")).lire();
    assert_eq!((relu.telephone.as_str(), relu.emails.adresse_test.as_str()), ("", ""));
    let manques = prospection_core::emails::envoi::manques(&relu, &poste.secrets);
    assert_eq!(manques, ["un moyen de contact (adresse, téléphone ou site)"]);
}

#[tokio::test]
async fn id1_l_envoi_est_refuse_tant_qu_il_manque_un_reglage() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(1);
    poste.regler(|r| (r.entreprise, r.telephone, r.emails.hote) = Default::default());
    poste.secrets.effacer(Cle::Smtp).unwrap();
    let refus = poste.postier(&smtp).verifier(&confirme(&ids, false)).unwrap_err().to_string();
    assert_eq!(
        refus,
        "Réglages incomplets : serveur SMTP, mot de passe, votre entreprise, un moyen de contact (adresse, téléphone ou \
         site)."
    );
    assert_eq!(poste.postier(&smtp).controler(&ids, false).await.unwrap().missing.len(), 4);
}

#[test]
fn b145_la_limite_du_jour_repart_a_minuit_heure_du_poste() {
    let poste = Poste::nouveau();
    let minuit = temps::lire(&temps::debut_du_jour(temps::aujourdhui())).unwrap();
    for (secondes, adresse) in [(-1, ENVOI), (0, ENVOI), (0, "CAMILLE@atelier.test")] {
        let at = temps::ecrire(minuit + chrono::Duration::seconds(secondes));
        poste.sql(&format!("INSERT INTO envois (at, sent_from, test_mode) VALUES ('{at}', '{adresse}', 0)"));
    }
    assert_eq!(poste.base.lire(|c| envoyes_aujourdhui(c, ENVOI)).unwrap(), 2);
}

#[tokio::test]
async fn opt5_un_statut_bloquant_non_associe_bloque_l_envoi_reel() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(1);
    let mut postier = poste.postier(&smtp);
    let message = "Associez « Client » à un statut de votre base Notion.";
    postier.fiches = Some(Arc::new(FauxNotion { blocage: Some(message.into()), ..Default::default() }));
    assert_eq!(postier.controler(&ids, false).await.unwrap().blocked.as_deref(), Some(message));
    assert_eq!(postier.verifier(&confirme(&ids, false)).unwrap_err().to_string(), message);
    poste.regler(|r| r.emails.mode_test = true);
    assert!(postier.verifier(&confirme(&ids, true)).is_ok());
}

#[tokio::test]
async fn p2_p8_site_a_verifier_et_texte_bloquant_ne_partent_pas() {
    let poste = Poste::nouveau();
    poste.regler(|r| r.emails.mode_test = true);
    let smtp = accepter().await;
    let ids = poste.lot(3);
    poste.sql(&format!(
        "UPDATE businesses SET sans_site_verifie_le=NULL WHERE osm_id='node/1';
         UPDATE email_drafts SET body='Votre commerce n''a pas de site.' WHERE id={};",
        ids[1]
    ));
    let (fin, resultat) = envoyer(&poste.postier(&smtp), &confirme(&ids, true)).await;
    fin.unwrap();
    assert_eq!(liste(&resultat, "excluded", "code"), ["site", "texte"]);
    assert_eq!(liste(&resultat, "excluded", "reason")[0], "Site à vérifier avant d'écrire");
    assert_eq!(smtp.recus().len(), 1);
}

#[tokio::test]
async fn p8_l_adresse_est_relue_et_le_changement_montre() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(1);
    poste.sql("UPDATE businesses SET email='nouveau@c1.test', email_manuel='nouveau@c1.test' WHERE osm_id='node/1'");
    let postier = poste.postier(&smtp);
    let controle = postier.controler(&ids, false).await.unwrap();
    let ligne = &controle.to_send[0];
    assert_eq!((ligne.to.as_str(), ligne.previous_to.as_deref()), ("nouveau@c1.test", Some("contact@c1.test")));
    envoyer(&postier, &confirme(&ids, false)).await.0.unwrap();
    assert_eq!(smtp.recus()[0].a, "nouveau@c1.test");
    // Cette adresse a été saisie à la main : l'email ne prétend pas qu'elle vient d'OpenStreetMap.
    assert!(!poste.lire(ids[0]).sent_text.unwrap().contains("OpenStreetMap"));
}

#[tokio::test]
async fn relance_seulement_30_jours_apres_un_email() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(3);
    for (n, jours) in [(1, 31), (2, 29)] {
        poste.statut(&format!("node/{n}"), Statut::Contacte);
        let date = temps::ecrire(chrono::Utc::now() - chrono::Duration::days(jours));
        poste.sql(&format!("UPDATE followups SET email_sent_at='{date}' WHERE osm_id='node/{n}'"));
    }
    poste.statut("node/3", Statut::Contacte);
    let postier = poste.postier(&smtp);
    let demande = Demande { relance: true, ..confirme(&ids, false) };
    let (_, resultat) = envoyer(&postier, &demande).await;
    assert_eq!(liste(&resultat, "sent", "name"), ["Commerce 1"]);
    assert_eq!(liste(&resultat, "excluded", "code"), ["recent", "statut"]);
    assert_eq!(poste.relire("node/1").status, Statut::Relance);
}

#[tokio::test]
async fn mail6_annuler_pendant_la_pause_garde_le_resultat() {
    let poste = Poste::nouveau();
    poste.regler(|r| r.emails.delai_s = 60.0);
    let recus = Arc::new(AtomicUsize::new(0));
    let vus = recus.clone();
    let smtp = Smtp::nouveau(Chiffrement::Starttls, move |_| {
        vus.fetch_add(1, Ordering::SeqCst);
        // La pause suit aussi un échec.
        Sort::RefuserAdresse(550)
    })
    .await;
    let ids = poste.lot(2);
    let (postier, demande) = (poste.postier(&smtp), confirme(&ids, false));
    let taches = Gestionnaire::default();
    taches.lancer(Genre::Send, |t| async move { postier.envoyer(&t, &demande).await }).unwrap();
    while !taches.etat().unwrap().message.starts_with("Pause de ") {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let debut = Instant::now();
    taches.annuler();
    assert!(taches.attendre_la_fin(Duration::from_secs(1)).await);
    assert!(debut.elapsed() < Duration::from_secs(1));
    let etat = taches.etat().unwrap();
    assert_eq!((etat.status, recus.load(Ordering::SeqCst)), (taches::Etat::Cancelled, 1));
    assert_eq!(liste(&etat.result, "failed", "name"), ["Commerce 1"]);
}

#[tokio::test]
async fn un_brouillon_dont_le_site_a_change_ne_part_pas() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    let ids = poste.lot(3);
    let postier = poste.postier(&smtp);
    // Le texte dit « Je n'ai pas trouvé de site à votre nom ». L'utilisateur trouve ensuite celui du premier.
    poste.base.ecrire(|tx| trouver_site::ajouter(tx, "node/1", "www.c1.test")).unwrap();
    let raison = "Le site a changé depuis la rédaction : régénérez le texte";
    let controle = postier.controler(&ids, false).await.unwrap();
    assert_eq!(
        controle.excluded.iter().map(|e| (e.id, e.refus.reason.as_str())).collect::<Vec<_>>(),
        [(ids[0], raison)]
    );
    // Corriger une virgule ne rend pas la phrase vraie.
    let texte = Texte { objet: "Une question", corps: "Je n'ai pas trouvé de site.", origine: None, site_vu: None };
    poste.base.ecrire(|tx| brouillons::modifier(tx, ids[0], &texte)).unwrap();
    let (fin, resultat) = envoyer(&postier, &confirme(&ids, false)).await;
    fin.unwrap();
    assert_eq!(liste(&resultat, "excluded", "reason"), [raison]);
    assert_eq!(smtp.recus().len(), 2);
    // Un texte rédigé avec le nouveau site part.
    let site_vu = Some(brouillons::site_vu(&poste.relire("node/1")));
    let texte = Texte { objet: "Une question", corps: "Bonjour.", origine: Some(Origine::Modele), site_vu };
    poste.base.ecrire(|tx| brouillons::modifier(tx, ids[0], &texte)).unwrap();
    envoyer(&postier, &confirme(&ids[..1], false)).await.0.unwrap();
    assert_eq!(smtp.recus().len(), 3);
}

#[tokio::test]
async fn un_brouillon_dont_l_etat_du_site_a_change_ne_part_pas() {
    let poste = Poste::nouveau();
    let smtp = accepter().await;
    poste.commerce(1, "Commerce 1", "contact@c1.test");
    let etat = |etat: &str, phrases: &str| {
        poste.sql(&format!(
            "UPDATE businesses SET website='http://c1.test', site_state='{etat}', problems='{phrases}', analyzed_at='{}'",
            temps::maintenant()
        ));
    };
    let panne = r#"[{"code":"injoignable","court":"","phrase":"Le site ne répond pas."}]"#;
    etat("Cassé", panne);
    let ids = [poste.brouillon("node/1")];
    let postier = poste.postier(&smtp);
    etat("Cassé", panne);
    assert_eq!(postier.controler(&ids, false).await.unwrap().to_send.len(), 1, "même résultat : le texte reste vrai");
    etat("Correct", "[]");
    let controle = postier.controler(&ids, false).await.unwrap();
    assert_eq!((controle.to_send.len(), controle.excluded[0].refus.code), (0, "redaction"));
}
