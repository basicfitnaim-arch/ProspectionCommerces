# Suivi des bugs de l'audit

Les 174 bugs de [BUGS.md](../audit/BUGS.md). 140 ont un test Rust qui porte leur numéro. Les autres viennent de l'interface, ou de parties
de l'ancienne app qui n'existent plus. Pour l'interface, la preuve est le fichier du front qui porte la correction, et l'étape de `tests/app/parcours.mjs` quand le parcours la rejoue dans la vraie fenêtre. « Lu dans le code » : aucun test ne le rejoue.

| Bug | Symptôme dans l'ancienne app | Preuve dans la nouvelle |
|---|---|---|
| B01 | Un site web peut piloter l'app en faisant pointer son nom de domaine vers 127.0.0.1 (rebinding DNS) | Non applicable. L'app n'a plus de serveur HTTP local ni de port : la fenêtre appelle les fonctions directement (T3). |
| B02 | Le nom d'un commerce dans OpenStreetMap est inséré comme du HTML dans la carte de la tournée | Interface. Les noms sont échappés partout. `front/src/composants/CarteCommerces.svelte` écrit la bulle avec `textContent`, et la carte de `ecrans/Tournee.svelte` ne met que le numéro dans le HTML. Lu dans le code. |
| B03 | Une page web peut faire installer l'exe de n'importe quel dépôt GitHub | Non applicable. L'adresse des versions est fixée à la compilation et chaque paquet doit porter la signature de l'app. Aucune commande ne la change. |
| B04 | Un potentiel et une note saisis dans l'app sont effacés par la synchro | `opt6_b04_textes` (core/src/notion/fusion.rs)<br>`b04_un_statut_choisi_a_la_main_est_garde_et_part_vers_notion` (core/src/suivi.rs)<br>`b04_une_saisie_de_l_app_n_est_pas_effacee_par_la_synchro` (core/tests/notion.rs)<br>`b04_la_marque_reste_si_l_ecriture_echoue` (core/tests/notion.rs) |
| B05 | Une note saisie sans potentiel n'est jamais envoyée, puis elle est effacée | `b05_deux_notes_ecrites_en_meme_temps_restent` (core/src/notion/fusion.rs)<br>`b05_une_note_sans_potentiel_part_a_la_creation` (core/tests/notion.rs) |
| B06 | La synchro ne transmet jamais la date d'envoi des emails : un associé peut réécrire au même commerce | `b06_la_date_d_envoi_arrive_dans_notion` (core/tests/notion.rs) |
| B07 | Un téléphone ou un email complété à la main dans Notion est effacé | `b07_un_contact_complete_dans_notion_est_garde_et_repris` (core/tests/notion.rs)<br>`b07_un_telephone_change_dans_openstreetmap_part_dans_notion` (core/tests/notion.rs) |
| B08 | Réactiver le mode test n'arrête pas un envoi réel en cours | `b08_reactiver_le_mode_test_arrete_le_lot` (core/tests/emails/envoi.rs) |
| B09 | Un brouillon retiré du lot pendant l'envoi part quand même | `b09_un_brouillon_retire_pendant_l_envoi_ne_part_pas` (core/tests/emails/envoi.rs) |
| B10 | « Ne pas contacter » est ignoré si la fiche Notion n'est pas liée sur ce poste | `b10_un_commerce_sans_fiche_liee_est_quand_meme_cherche_dans_notion` (core/tests/emails/envoi.rs)<br>`b10_un_refus_est_trouve_meme_sans_lien_sur_ce_poste` (core/tests/notion.rs) |
| B11 | Notion est vérifié une seule fois, au début du lot | `b11_les_controles_sont_refaits_avant_chaque_email` (core/tests/emails/envoi.rs)<br>`b11_le_commerce_est_reserve_dans_notion_avant_l_envoi` (core/tests/emails/envoi.rs)<br>`b11_sans_reservation_possible_rien_ne_part` (core/tests/emails/envoi.rs)<br>`b11_le_statut_est_relu_et_le_commerce_reserve` (core/tests/notion.rs) |
| B12 | Un commerce déjà contacté par un associé n'est pas exclu | `b12_seul_a_contacter_recoit_un_premier_email` (core/tests/emails/envoi.rs) |
| B13 | Fermer la fenêtre tue la tâche en cours sans prévenir | `b13_fermer_annule_puis_attend` (core/src/app.rs)<br>`b13_d44_une_recherche_coupee_par_la_fermeture_est_proposee_au_retour` (core/tests/parcours.rs)<br>`b13_la_fermeture_ne_compte_pas_comme_un_passage_hebdomadaire` (core/tests/parcours.rs) |
| B14 | Avec deux fenêtres, fermer la première coupe la deuxième | Non applicable. Il n'y a qu'une fenêtre et qu'un processus : une seconde ouverture montre la fenêtre déjà ouverte. |
| B15 | L'exe téléchargé est installé sans contrôle d'empreinte ni de signature | Mise à jour signée. Test : `tests/app/mise_a_jour.mjs` (un paquet modifié est refusé). |
| B16 | Une copie ratée laisse l'app à moitié remplacée, sans retour arrière | Non applicable. L'ancien remplacement de fichiers n'existe plus. L'installateur signé de Tauri remplace l'app en entier. |
| B17 | Un fichier verrouillé bloque la mise à jour sans fin | Non applicable. L'ancien remplacement de fichiers n'existe plus. L'installateur signé de Tauri remplace l'app en entier. |
| B18 | La mise à jour coupe une tâche en cours | `exiger_libre` avant et après le téléchargement. Test : `tests/app/mise_a_jour.mjs`. |
| B19 | Synchro ciblée ou automatique : les fiches lues ne sont pas reliées aux commerces locaux | `b19_les_fiches_lues_sont_reliees_meme_hors_de_la_selection` (core/tests/notion.rs) |
| B20 | Une analyse ancienne écrase dans Notion l'analyse plus récente d'un associé | `b20_une_analyse_plus_ancienne_n_ecrase_pas_celle_d_un_associe` (core/tests/notion.rs) |
| B21 | Deux postes qui synchronisent en même temps créent des fiches en double | `b21_un_associe_cree_les_memes_fiches_pendant_la_synchro` (core/tests/notion.rs) |
| B22 | Fiches en double : seul le statut de la première est lu | `b22_le_statut_le_plus_prudent_des_doublons_compte` (core/tests/notion.rs) |
| B23 | Colonne « Statut » convertie en type « Statut » de Notion : tous les statuts locaux sont effacés en silence | `b23_une_colonne_de_type_statut_est_lue_et_ecrite` (core/tests/notion.rs)<br>`b23_un_type_impossible_arrete_la_synchro_sans_rien_effacer` (core/tests/notion.rs) |
| B24 | Une fiche mise à la corbeille revient avec le statut « À contacter » | `b24_une_fiche_supprimee_n_est_pas_recreee_sans_accord` (core/tests/notion.rs)<br>`b24_changer_de_base_garde_le_dernier_statut` (core/tests/notion.rs) |
| B25 | Une création rejouée après une réponse perdue crée deux fiches | `b25_une_creation_dont_la_reponse_se_perd_ne_fait_qu_une_fiche` (core/tests/notion.rs)<br>`b25_b107_la_base_est_creee_une_seule_fois` (core/tests/notion.rs) |
| B26 | Une confirmation donnée en mode test peut déclencher un envoi réel | `b26_une_confirmation_en_mode_test_n_envoie_rien_pour_de_vrai` (core/tests/emails/envoi.rs) |
| B27 | Si la colonne Statut change de type ou de nom, les exclusions disparaissent sans bruit | `b27_un_statut_notion_illisible_exclut_sans_toucher_au_suivi` (core/tests/emails/envoi.rs) |
| B28 | Le plafond de 40 emails par jour est compté par poste | `b28_mail5_la_limite_du_jour_vaut_par_adresse_d_envoi` (core/tests/emails/envoi.rs) |
| B29 | Deux commerces avec la même adresse : la même personne reçoit deux emails | `b29_une_adresse_partagee_ne_recoit_qu_un_email` (core/tests/emails/envoi.rs) |
| B30 | Un email parti mais pas enregistré repart au clic suivant | `b112_b30_ce_qui_etait_en_cours_est_signale_a_l_ouverture` (core/src/app.rs)<br>`b30_un_email_au_resultat_inconnu_ne_repart_jamais_seul` (core/tests/emails/envoi.rs)<br>`b30_un_envoi_interrompu_par_la_fermeture_est_signale` (core/tests/emails/envoi.rs) |
| B31 | « Préparer les emails » reprend toujours les mêmes commerces | `b31_b104_exclusions_avant_la_limite_et_meme_selection_partout` (core/tests/emails/redaction.rs) |
| B32 | Les brouillons relus sont perdus quand Claude ne répond pas | `b32_les_brouillons_relus_restent_si_claude_ne_repond_pas` (core/tests/emails/redaction.rs) |
| B33 | « Marquer Contacté » efface « Ne pas contacter » ou « Client » dans Notion | `b33_un_email_envoye_ne_fait_pas_reculer_client` (core/tests/notion.rs) |
| B34 | Chercher « Boutiques » fait disparaître les restaurants de la zone | `b34_b109_b149_disparus_selon_les_types_demandes` (core/src/recherche/tests.rs) |
| B35 | Une seule adresse de site malformée arrête toute l'analyse, à chaque reprise | `b35_une_adresse_folle_n_arrete_pas_les_autres` (core/src/analyse/lot.rs)<br>`b35_une_redirection_illisible_n_est_pas_une_panne_de_l_app` (core/src/analyse/telecharger.rs)<br>`b35_b108_annuler_garde_ce_qui_est_fait_et_se_reprend` (core/tests/parcours.rs) |
| B36 | Une réponse partielle d'Overpass est prise pour complète | `b36_d46_une_reponse_incomplete_ou_illisible_est_une_erreur` (core/src/osm/overpass.rs)<br>`b36_p13_au_dela_de_la_moitie_rien_ne_disparait` (core/src/recherche/tests.rs)<br>`osm12_b36_b109_avec_un_serveur_personnel` (core/src/recherche/tests.rs) |
| B37 | Un code postal fait planter « Vérifier » | `b37_b38_b114_choix_du_lieu` (core/tests/parite_osm.rs) |
| B38 | Un bâtiment ou une rue homonyme passe avant le quartier | `b37_b38_b114_choix_du_lieu` (core/tests/parite_osm.rs) |
| B39 | Un aperçu ou une recherche limitée fait croire que toute la zone est déjà en base | `b39_b150_une_recherche_limitee_ne_cache_pas_le_reste` (core/src/recherche/tests.rs) |
| B40 | Une commune voisine est crue déjà téléchargée | `b40_b41_seuls_les_commerces_du_vrai_contour_sont_gardes` (core/src/recherche/tests.rs) |
| B41 | Des commerces de la commune voisine sont rattachés à la zone, puis marqués « disparus » | `b40_b41_seuls_les_commerces_du_vrai_contour_sont_gardes` (core/src/recherche/tests.rs) |
| B42 | Une catégorie entière cochée avec un type précis est ignorée | `b42_un_type_et_une_categorie_entiere` (core/src/recherche/tests.rs)<br>`b42_types_et_categories_s_ajoutent` (core/tests/parite_categories.rs)<br>`b42_requetes_pour_un_serveur_personnel` (core/tests/parite_osm.rs) |
| B43 | Les zones proposées pour le suivi hebdomadaire sont introuvables | `b43_le_nom_d_une_zone_se_relit` (core/src/osm/mod.rs)<br>`b43_osm4_une_zone_suivie_se_relance_sans_nominatim` (core/src/recherche/tests.rs) |
| B44 | Une panne de réseau du poste transforme les bons sites en « Cassé » | `b44_sans_connexion_le_lot_s_arrete_et_ne_change_rien` (core/src/analyse/lot.rs)<br>`b44_une_panne_du_poste_laisse_l_etat_connu` (core/src/analyse/mod.rs)<br>`b44_une_panne_du_poste_n_est_pas_une_panne_du_site` (core/src/analyse/telecharger.rs)<br>`b44_l_etat_de_la_connexion_vient_d_une_vraie_connexion` (core/src/analyse/telecharger.rs)<br>`b44_sans_connexion_la_recherche_ne_conclut_rien` (core/src/trouver_site.rs)<br>`osm5_b44_sans_internet_les_commerces_sont_trouves_et_aucun_site_n_est_dit_casse` (core/tests/parcours.rs) |
| B45 | Un vrai site est déclaré « pas en ligne » à cause d'un mot caché dans son code | `b45_b139_page_d_attente_lue_dans_le_texte_visible` (core/src/analyse/regles.rs) |
| B46 | L'app affirme que le contenu manque alors qu'elle ne peut pas le voir | `b46_rien_n_est_dit_de_ce_que_l_app_ne_voit_pas` (core/src/analyse/regles.rs) |
| B47 | La règle « restaurant sans carte ni réservation » ne se déclenche presque jamais | `b47_restaurant_sans_carte` (core/src/analyse/regles.rs) |
| B48 | HTTPS n'est jamais essayé quand l'adresse OSM est en http | `b48_le_site_securise_est_cherche_avant_d_etre_dit_absent` (core/src/analyse/telecharger.rs) |
| B49 | L'année de copyright est fausse dans plusieurs écritures courantes | `b49_annee_du_copyright` (core/src/analyse/regles.rs) |
| B50 | Un site pas encore analysé est présenté comme « Aucun site trouvé dans OSM » | `b50_b140_b141_b142_priorites_et_raisons` (core/tests/parite_priorite.rs) |
| B51 | Les bonnes sauvegardes sont remplacées par des copies d'une base abîmée | `b51_une_copie_ratee_ne_remplace_pas_les_bonnes` (core/src/base/mod.rs) |
| B52 | Une base illisible empêche l'app de démarrer, malgré les sauvegardes | `b52_une_base_illisible_reprend_la_derniere_sauvegarde` (core/src/base/mod.rs) |
| B53 | La recherche ne trouve pas « Épicerie » quand on tape « épicerie » ou « epicerie » | `b53_la_recherche_ignore_accents_et_majuscules` (core/src/base/filtres.rs) |
| B54 | Le mot de passe SMTP n'est pas masqué dans le diagnostic | `b54_b55_sec5_rien_de_secret_ne_reste` (core/src/journal.rs) |
| B55 | Les jetons GitHub ne sont pas masqués dans le diagnostic | `b54_b55_sec5_rien_de_secret_ne_reste` (core/src/journal.rs) |
| B56 | La tâche hebdomadaire est dite « programmée » alors qu'elle vise un exe disparu | `b56_p11_au_creneau_ou_a_l_ouverture_suivante` (core/src/hebdo.rs) |
| B57 | Un config.json en UTF-8 avec BOM empêche l'app de démarrer | `b57_un_bom_en_tete_est_ignore` (core/src/reglages.rs) |
| B58 | Un fichier de réglages illisible rend toute l'app inutilisable | `b58_b80_un_fichier_illisible_reprend_la_derniere_copie` (core/src/reglages.rs) |
| B59 | Une écriture interrompue vide le .env ou config.json | `b59_une_ecriture_interrompue_garde_l_ancien_fichier` (core/src/reglages.rs) |
| B60 | Leaflet est chargé depuis unpkg sans contrôle d'intégrité | Non applicable. Leaflet est dans l'app, et la fenêtre refuse tout script extérieur (règle CSP de `tauri.conf.json`). |
| B61 | La fin d'une tâche rapide n'est jamais signalée | `b61_une_tache_rapide_a_son_numero_et_son_resultat` (core/src/taches.rs) |
| B62 | Un critère changé pendant l'aperçu n'est pas pris en compte | Interface : un critère changé pendant l'aperçu annule l'aperçu. `front/src/lib/recherche.svelte.ts` : `aJour` compare les réponses à celles de l'aperçu, sinon « Recomptez avant de lancer ». Lu dans le code. |
| B63 | Les filtres choisis sont effacés après chaque tâche | Interface : les filtres restent après une tâche. `front/src/lib/liste.svelte.ts` garde les filtres, une fin de tâche relit la liste sans les changer. Lu dans le code. |
| B64 | Un envoi d'emails en cours ne peut pas être arrêté | Interface : un envoi en cours s'arrête. « Arrêter l'envoi » dans `front/src/composants/EmailsEnvoyer.svelte`. Côté Rust : `mail6_annuler_pendant_la_pause_garde_le_resultat` (core/tests/emails/envoi.rs). |
| B65 | Les corrections d'un brouillon sont perdues quand on agit sur un autre | Interface : les corrections d'un brouillon restent. `front/src/lib/emails.svelte.ts` : `garder`. Étape « Emails en mode test » de `tests/app/parcours.mjs`. |
| B66 | La fiche d'appel transforme un problème en « domaine expiré » | `b66_la_phrase_dite_est_celle_du_probleme` (core/src/fiche.rs) |
| B67 | La fiche d'appel parle d'un site qui n'a pas été regardé | `b67_rien_n_est_dit_d_un_site_pas_regarde` (core/src/fiche.rs) |
| B68 | « Préparer les emails » part sur toute la base si aucun filtre n'a été choisi | `b68_sans_filtre_la_selection_par_defaut_s_applique` (core/src/emails/choix.rs)<br>`b68_sans_filtre_seuls_les_meilleurs_commerces_sont_prepares` (core/tests/emails/redaction.rs) |
| B69 | La raison d'un échec de rédaction ou d'envoi n'est jamais affichée | `b69_chaque_echec_donne_le_nom_et_la_raison` (core/tests/emails/envoi.rs)<br>`b69_les_echecs_de_redaction_sont_nommes_et_le_cout_reel_affiche` (core/tests/emails/redaction.rs) |
| B70 | L'app peut être affichée dans la page d'un autre site | `b70_seuls_les_liens_sans_risque_s_ouvrent` (app/src/coquille.rs) |
| B71 | Un paramètre mal typé donne une erreur 500, ou est mal compris | `b71_un_filtre_mal_ecrit_ne_plante_pas` (core/src/base/filtres.rs)<br>`b71_d61_aucun_parametre_ne_fait_planter` (core/src/commandes/mod.rs) |
| B72 | Un nom de commerce peut devenir une formule dans l'export CSV | `b72_osm9_aucune_formule_et_source_citee` (core/src/export.rs) |
| B73 | Les réglages sont enregistrés à moitié quand un champ est refusé | `b73_b101_tout_ou_rien_et_vider_efface` (core/src/commandes/reglages.rs)<br>`b73_b87_un_champ_refuse_n_enregistre_rien` (core/src/reglages.rs) |
| B74 | Un port SMTP impossible est accepté | `b74_port_smtp_impossible` (core/src/reglages.rs) |
| B75 | Les listes trop longues sont coupées sans le dire | `b75_tous_les_types_choisis_sont_gardes` (core/tests/parite_categories.rs) |
| B76 | La tournée abîme les noms de rue qui contiennent un nombre | `b76_les_nombres_du_nom_de_la_rue_restent` (core/src/adresse.rs)<br>`b76_d73_d74_par_rue_et_par_numero` (core/src/tournee.rs) |
| B77 | Deux lancements rapprochés démarrent deux serveurs sur la même base | Non applicable. Il n'y a qu'une fenêtre et qu'un processus : une seconde ouverture montre la fenêtre déjà ouverte. |
| B78 | En mode navigateur, l'app peut s'arrêter alors que son onglet est ouvert | Non applicable. Il n'y a qu'une fenêtre et qu'un processus : une seconde ouverture montre la fenêtre déjà ouverte. |
| B79 | Si les 20 ports sont pris, la fenêtre s'ouvre sur un autre programme | Non applicable. L'app n'a plus de serveur HTTP local ni de port : la fenêtre appelle les fonctions directement (T3). |
| B80 | Un port invalide dans config.json empêche l'app de s'ouvrir | `b58_b80_un_fichier_illisible_reprend_la_derniere_copie` (core/src/reglages.rs) |
| B81 | Le navigateur n'a que 60 s pour s'ouvrir, au lieu des 180 s prévues | Non applicable. Il n'y a qu'une fenêtre et qu'un processus : une seconde ouverture montre la fenêtre déjà ouverte. |
| B82 | Un « % » dans le dossier de l'app, ou un « & » dans celui du profil, fait échouer la mise à jour | Non applicable. L'ancien remplacement de fichiers n'existe plus. L'installateur signé de Tauri remplace l'app en entier. |
| B83 | Une archive sans `_internal` est acceptée et casse l'app | Non applicable. L'ancien remplacement de fichiers n'existe plus. L'installateur signé de Tauri remplace l'app en entier. |
| B84 | Comparaison de versions fausse pour « 1.1.0 » et les préversions | Comparaison faite par le module officiel de Tauri, selon la norme SemVer. Test : `tests/app/mise_a_jour.mjs` (1.10.0 est plus récent que 1.9.0, une version égale n'est pas proposée). |
| B85 | L'adresse du dépôt copiée du navigateur coupe les mises à jour sans message | Non applicable. L'utilisateur ne saisit plus d'adresse de dépôt. |
| B86 | Les fichiers temporaires de mise à jour ne sont jamais supprimés | Non applicable. L'ancien remplacement de fichiers n'existe plus. L'installateur signé de Tauri remplace l'app en entier. |
| B87 | Une adresse de dépôt refusée écrase quand même la bonne | `b73_b87_un_champ_refuse_n_enregistre_rien` (core/src/reglages.rs) |
| B88 | Les erreurs de vérification des mises à jour ne sont jamais affichées | Chaque échec a sa phrase. Test : `tests/app/mise_a_jour.mjs` (page absente, signature fausse). |
| B89 | Coupure réseau pendant la synchro : l'app insiste commerce par commerce | `b89_une_coupure_arrete_la_synchro_apres_trois_echecs` (core/tests/notion.rs) |
| B90 | Une synchro refusée par Notion s'annonce « terminée » | `b90_b153_b162_une_synchro_refusee_ou_incomplete_ne_s_annonce_pas_terminee` (core/tests/notion.rs) |
| B91 | Un potentiel enregistré pendant la lecture de Notion est remplacé par l'ancien dans l'app | `b91_une_saisie_faite_pendant_la_synchro_reste_en_attente` (core/tests/notion.rs) |
| B92 | L'erreur 409 « conflit » n'est jamais réessayée | `b92_conflits_et_pannes_passageres_sont_reessayes` (core/tests/notion.rs) |
| B93 | Une panne internet s'affiche « Erreur Notion 0 (network) » | `b93_messages_en_francais` (core/src/notion/client.rs)<br>`b93_sec3_une_panne_se_dit_en_francais_et_sans_la_cle` (core/tests/notion.rs) |
| B94 | Une adresse contenant un saut de ligne arrête tout le lot | `b94_un_saut_de_ligne_est_refuse` (core/src/emails/message.rs)<br>`b94_un_message_impossible_n_arrete_pas_le_lot` (core/tests/emails/envoi.rs) |
| B95 | Après une coupure, tous les emails suivants échouent | `b95_reconnexion_une_fois_puis_arret` (core/tests/emails/envoi.rs) |
| B96 | Adresses multiples ou invalides acceptées telles quelles | `b96_une_seule_adresse_valable_quel_que_soit_le_separateur` (core/src/emails/choix.rs) |
| B97 | Notion injoignable : 15 secondes d'attente par brouillon | `b97_opt7_notion_injoignable_n_est_demande_qu_une_fois` (core/tests/emails/envoi.rs)<br>`opt7_b97_notion_injoignable_est_dit_apres_deux_essais` (core/tests/notion.rs) |
| B98 | Les erreurs de connexion SMTP sont affichées sous forme technique | `b98_mail3_quatre_causes_distinctes_sans_mot_de_passe` (core/tests/emails/envoi.rs) |
| B99 | Modifier ou retirer un brouillon déjà envoyé affiche un succès | `b99_un_email_parti_ne_change_plus` (core/tests/emails/envoi.rs) |
| B100 | Un identifiant répété envoie deux fois le même email | `b100_un_identifiant_repete_ne_part_qu_une_fois` (core/tests/emails/envoi.rs) |
| B101 | Vider un réglage est ignoré, mais annoncé comme enregistré | `b73_b101_tout_ou_rien_et_vider_efface` (core/src/commandes/reglages.rs)<br>`b101_vider_un_reglage_l_efface` (core/src/reglages.rs)<br>`b101_vider_un_reglage_l_efface_et_bloque_l_envoi` (core/tests/emails/envoi.rs) |
| B102 | Un nom de commerce peut sortir du bloc de données envoyé à Claude | `b102_un_nom_ne_peut_pas_sortir_du_bloc_de_donnees` (core/tests/emails/redaction.rs) |
| B103 | L'en-tête Content-Language n'est jamais envoyé | `b103_en_tetes_du_message` (core/src/emails/message.rs) |
| B104 | L'estimation ignore le filtre de priorité minimale | `b31_b104_exclusions_avant_la_limite_et_meme_selection_partout` (core/tests/emails/redaction.rs) |
| B105 | Envoi automatique annulé ou en échec annoncé comme réussi | `b105_notion_en_panne_n_est_pas_annonce_comme_une_reussite` (core/tests/parcours.rs) |
| B106 | Deux commerces avec le même site reçoivent la même note, sans tenir compte de leur catégorie | `b106_un_site_partage_est_lu_une_fois_et_juge_pour_chacun` (core/src/analyse/lot.rs) |
| B107 | Envoi automatique ignoré tant que la base Notion n'est pas créée | `b25_b107_la_base_est_creee_une_seule_fois` (core/tests/notion.rs)<br>`b107_pret_avec_une_cle_et_une_base_ou_une_page` (core/tests/notion.rs) |
| B108 | Après une erreur, les priorités ne sont pas recalculées | `b35_b108_annuler_garde_ce_qui_est_fait_et_se_reprend` (core/tests/parcours.rs) |
| B109 | Quand le dernier commerce d'un type ferme, il n'est jamais marqué disparu | `b34_b109_b149_disparus_selon_les_types_demandes` (core/src/recherche/tests.rs)<br>`osm12_b36_b109_avec_un_serveur_personnel` (core/src/recherche/tests.rs) |
| B110 | L'historique affiche 0 commerce pour une recherche annulée | `b110_l_historique_garde_les_nombres_connus` (core/src/recherche/tests.rs) |
| B111 | Une page Facebook ajoutée dans OSM n'est pas reprise dans les problèmes | `b111_sans_site_l_etat_vient_de_la_fiche_sans_requete` (core/src/analyse/lot.rs)<br>`b111_une_page_facebook_ajoutee_est_reprise` (core/src/recherche/tests.rs) |
| B112 | Ouvrir l'app pendant la mise à jour hebdomadaire la déclare interrompue et refait son travail | `b112_b30_ce_qui_etait_en_cours_est_signale_a_l_ouverture` (core/src/app.rs) |
| B113 | Une réponse illisible de Nominatim donne une erreur 500 | `b113_osm8_reponses_inattendues` (core/src/osm/lieux.rs) |
| B114 | Une adresse portée par un bâtiment devient une zone vide | `b37_b38_b114_choix_du_lieu` (core/tests/parite_osm.rs) |
| B115 | Un pseudo Instagram ou Facebook avec un point est pris pour un site | `b115_un_pseudo_avec_un_point_n_est_pas_un_site` (core/src/osm/convertir.rs)<br>`b115_b116_b119_objet_vers_commerce` (core/tests/parite_osm.rs) |
| B116 | Le vrai site est perdu quand une page Facebook est indiquée avant | `b116_le_vrai_site_est_trouve_apres_la_page_facebook` (core/src/osm/convertir.rs)<br>`b115_b116_b119_objet_vers_commerce` (core/tests/parite_osm.rs) |
| B117 | Un caractère spécial dans `contact` bloque toutes les recherches | `b117_un_contact_avec_des_caracteres_speciaux_ne_bloque_rien` (core/src/osm/lieux.rs)<br>`b117_b118_osm1_user_agent` (core/src/reseau.rs) |
| B118 | Aucun moyen de contact n'est envoyé à Nominatim et Overpass | `b118_sans_contact_aucune_requete` (core/src/osm/lieux.rs)<br>`b117_b118_osm1_user_agent` (core/src/reseau.rs) |
| B119 | La catégorie d'un commerce ne correspond pas à son type | `b119_classement_des_commerces` (core/tests/parite_categories.rs)<br>`b115_b116_b119_objet_vers_commerce` (core/tests/parite_osm.rs) |
| B120 | La même recherche ne redonne pas le même commerce | `b120_les_etiquettes_utiles_sont_gardees` (core/src/osm/convertir.rs)<br>`b120_d30_les_etiquettes_multiples_se_retrouvent` (core/src/recherche/tests.rs) |
| B121 | Le rayon `rayon_quartier_m` est ignoré par le contrôle de couverture | `b121_b144_le_rayon_des_reglages_est_le_seul_utilise` (core/src/recherche/tests.rs) |
| B122 | L'aperçu annonce des sites qui ne seront pas analysés | `b122_l_apercu_annonce_les_sites_que_la_recherche_analysera` (core/src/recherche/tests.rs) |
| B123 | Les types accentués sont classés après la lettre Z | `b123_d31_choix_dans_l_ordre_alphabetique_et_sans_doublon` (core/tests/parite_categories.rs) |
| B124 | jQuery 1.x est raté dans ses formes les plus courantes, et reproché à tort ailleurs | `b124_jquery_1_dans_ses_formes_courantes` (core/src/analyse/regles.rs) |
| B125 | Un vrai nom de domaine est déclaré « adresse gratuite » après redirection | `b125_b133_domaines` (core/src/analyse/regles.rs) |
| B126 | Un viewport `initial-scale=1` est déclaré non adapté au mobile | `b126_initial_scale_suffit` (core/src/analyse/regles.rs) |
| B127 | Flash est reproché à des sites qui ne l'utilisent pas | `b127_flash_seulement_dans_une_balise_flash` (core/src/analyse/regles.rs) |
| B128 | Un numéro écrit en texte passe pour un numéro cliquable | `b128_un_numero_en_texte_n_est_pas_cliquable` (core/src/analyse/regles.rs) |
| B129 | « Informations légales » n'est pas reconnu comme mentions légales | `b129_autres_noms_des_mentions_legales` (core/src/analyse/regles.rs) |
| B130 | Un champ de recherche compte comme formulaire de contact | `b130_seul_un_formulaire_de_message_compte` (core/src/analyse/regles.rs) |
| B131 | Un domaine redirigé vers Facebook est déclaré « Cassé » | `b131_un_renvoi_vers_un_reseau_social_n_appelle_pas_le_reseau_social` (core/src/analyse/telecharger.rs) |
| B132 | Des variantes d'adresse sont oubliées : un site qui répond est dit « Cassé » | `b132_toutes_les_ecritures_de_l_adresse_sont_essayees` (core/src/analyse/telecharger.rs) |
| B133 | La comparaison des domaines se trompe | `b125_b133_domaines` (core/src/analyse/regles.rs) |
| B134 | Un seul octet invalide fait lire toute la page dans le mauvais alphabet | `b134_encodage_dans_l_ordre_des_navigateurs` (core/src/analyse/page.rs) |
| B135 | La taille de page annoncée est fausse | `b135_taille_annoncee` (core/src/analyse/regles.rs) |
| B136 | Rien ne limite la durée d'analyse d'un site | `b136_un_serveur_au_compte_gouttes_est_coupe` (core/src/analyse/telecharger.rs)<br>`b136_une_page_compressee_enorme_est_coupee` (core/src/analyse/telecharger.rs) |
| B137 | Une donnée OSM peut faire appeler une adresse du réseau local | `b137_le_reseau_local_est_refuse_a_chaque_saut` (core/src/analyse/telecharger.rs)<br>`b137_adresses_du_reseau_local` (core/src/reseau.rs) |
| B138 | Une redirection par balise `meta refresh` n'est pas suivie | `b138_redirection_dans_la_page` (core/src/analyse/page.rs) |
| B139 | « Domaine à vendre » n'est pas reconnu quand l'accent est écrit `&agrave;` | `b45_b139_page_d_attente_lue_dans_le_texte_visible` (core/src/analyse/regles.rs) |
| B140 | La raison est coupée au milieu d'un mot | `b50_b140_b141_b142_priorites_et_raisons` (core/tests/parite_priorite.rs) |
| B141 | Un lien mort dans OSM est résumé en « domaine expiré » | `b50_b140_b141_b142_priorites_et_raisons` (core/tests/parite_priorite.rs) |
| B142 | Un site qui redirige vers Facebook donne « Aucun site trouvé dans OSM » | `b50_b140_b141_b142_priorites_et_raisons` (core/tests/parite_priorite.rs) |
| B143 | La même ville écrite avec une autre casse devient une deuxième zone | `b143_la_meme_ville_ecrite_autrement_est_la_meme_zone` (core/src/base/commerces.rs)<br>`b143_situer_et_la_meme_zone_dans_une_autre_casse` (core/src/recherche/tests.rs) |
| B144 | Réduire le rayon de quartier marque disparus les commerces plus éloignés | `b121_b144_le_rayon_des_reglages_est_le_seul_utilise` (core/src/recherche/tests.rs) |
| B145 | Le compteur « emails du jour » change de jour à minuit UTC | `b145_la_limite_du_jour_repart_a_minuit_heure_du_poste` (core/tests/emails/envoi.rs) |
| B146 | La fiche d'un commerce lit la base sans le verrou commun | `b146_lire_pendant_une_ecriture_ne_bloque_pas` (core/src/base/mod.rs) |
| B147 | « À relancer (7 jours) » compte des commerces à ne pas relancer | `b147_a_relancer_ne_montre_que_les_rappels_dus` (core/src/base/filtres.rs)<br>`b147_un_commerce_ferme_n_est_pas_a_relancer` (core/src/tableau.rs) |
| B148 | La date de dernière synchronisation n'avance pas si rien n'a changé | `b148_la_date_de_lecture_avance_meme_sans_changement` (core/tests/notion.rs) |
| B149 | Le nombre affiché à côté d'une zone compte les commerces disparus | `b34_b109_b149_disparus_selon_les_types_demandes` (core/src/recherche/tests.rs) |
| B150 | La couverture reconstruite au démarrage prétend que toutes les catégories sont connues | `b39_b150_une_recherche_limitee_ne_cache_pas_le_reste` (core/src/recherche/tests.rs) |
| B151 | Le tri par nom place les noms accentués après Z | `b151_le_tri_par_nom_ignore_les_accents` (core/src/base/filtres.rs) |
| B152 | Les caractères % et _ servent de jokers dans la recherche | `b152_pourcent_et_souligne_sont_des_caracteres_ordinaires` (core/src/base/filtres.rs) |
| B153 | Les fiches Notion en erreur pendant la tâche hebdo ne laissent aucune trace | `b90_b153_b162_une_synchro_refusee_ou_incomplete_ne_s_annonce_pas_terminee` (core/tests/notion.rs)<br>`b153_une_zone_en_echec_laisse_une_trace_et_n_arrete_pas_les_autres` (core/tests/parcours.rs) |
| B154 | Le journal perd les erreurs quand deux processus l'ont ouvert | `b154_le_journal_tourne_et_continue` (core/src/journal.rs) |
| B155 | Les messages de Windows sont illisibles | Non applicable. L'app n'utilise plus le planificateur de Windows : la mise à jour hebdomadaire se lance quand l'app est ouverte (D41). |
| B156 | Une fenêtre noire peut s'ouvrir à chaque lecture de l'état de la tâche | Non applicable. L'app n'utilise plus le planificateur de Windows : la mise à jour hebdomadaire se lance quand l'app est ouverte (D41). |
| B157 | Deux enregistrements simultanés : l'un des réglages est perdu | `b157_deux_enregistrements_simultanes_gardent_les_deux_reglages` (core/src/reglages.rs) |
| B158 | Un guillemet au début ou à la fin d'une valeur du .env est supprimé | `b158_les_guillemets_d_un_mot_de_passe_sont_gardes` (core/src/secrets.rs) |
| B159 | Un saut de ligne dans un champ des Réglages écrit une autre clé du .env | `b159_un_saut_de_ligne_est_refuse` (core/src/reglages.rs)<br>`b159_une_cle_avec_un_saut_de_ligne_est_refusee` (core/src/secrets.rs) |
| B160 | L'adresse d'une page Notion avec « #bloc » donne l'identifiant du bloc | `b160_identifiant_d_une_adresse` (core/src/notion/client.rs) |
| B161 | La carte peut montrer un ancien filtre | Interface : seule la dernière demande de la carte compte. `front/src/composants/CarteCommerces.svelte` : `poser` numérote ses demandes. Lu dans le code. |
| B162 | Les fiches refusées par Notion après une recherche ne sont pas signalées | `b90_b153_b162_une_synchro_refusee_ou_incomplete_ne_s_annonce_pas_terminee` (core/tests/notion.rs) |
| B163 | Le nom saisi dans Réglages n'arrive pas dans la fiche d'appel | `b163_b164_la_fiche_suit_les_reglages_et_ne_lit_jamais_le_rayon` (core/src/fiche.rs) |
| B164 | Le rayon de recherche est lu dans la fiche d'appel | `b163_b164_la_fiche_suit_les_reglages_et_ne_lit_jamais_le_rayon` (core/src/fiche.rs) |
| B165 | « Réanalyser le site » remplace la fiche ouverte entre-temps | Interface : la fiche ouverte entre-temps reste. `front/src/lib/liste.svelte.ts` : `recevoir` ne remplace que la fiche du même commerce. `composants/Fiche.svelte` recrée les champs pour chaque commerce : étape « Fiche : d'un commerce à l'autre » de `tests/app/parcours.mjs`. |
| B166 | « Régénérer » reste bloqué sur « Rédaction… » après une erreur | Interface : « Régénérer » se débloque après une erreur. `front/src/composants/EmailsRelire.svelte` : `regenerer` rend toujours le bouton. Lu dans le code. |
| B167 | Le message d'annulation cite un bouton qui n'existe pas | Interface : le message d'annulation cite un vrai bouton. `front/src/ecrans/Recherche.svelte` : « Recherche annulée », puis « Voir les résultats ». Lu dans le code. |
| B168 | La liste ouverte n'est pas rechargée à la fin d'une tâche | Interface : la liste se recharge à la fin d'une tâche. `front/src/ecrans/Resultats.svelte` relit la liste quand `appli.version` change. Lu dans le code. |
| B169 | Rien n'indique que « Envoyer… » vérifie les brouillons | Interface : l'app dit qu'elle vérifie les brouillons. « Vérification des adresses et des règles… » dans `front/src/composants/EmailsEnvoyer.svelte`. Lu dans le code. |
| B170 | La fiche d'un commerce ne s'ouvre qu'à la souris | Interface : la fiche s'ouvre au clavier. Le nom est un bouton et les flèches changent de commerce (`front/src/ecrans/Resultats.svelte`). Sur la carte, Entrée ouvre la fiche (`composants/CarteCommerces.svelte`). Lu dans le code. |
| B171 | Un jeu de filtres dont le nom contient deux espaces ne se charge pas | Interface : un jeu de filtres avec deux espaces se charge. `front/src/ecrans/Resultats.svelte` charge le jeu lui-même, pas son nom relu dans la page. Lu dans le code. |
| B172 | Une rédaction ou un envoi d'emails est annoncé comme une recherche | `b172_chaque_tache_porte_son_nom` (core/src/taches.rs) |
| B173 | Enregistrer le potentiel abîme une valeur ou une note venue de Notion | `b173_un_potentiel_ajoute_a_la_main_dans_notion_reste` (core/tests/notion.rs) |
| B174 | Un lieu peut être validé alors qu'un autre est écrit | Interface : changer le lieu écrit oblige à le vérifier de nouveau. `front/src/lib/recherche.svelte.ts` : une réponse arrivée après un changement de zone est ignorée, un aperçu demandé pour un autre lieu aussi. Étape « Recherche » de `tests/app/parcours.mjs` pour le changement de ville. |
