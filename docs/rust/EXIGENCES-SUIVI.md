# Suivi des exigences

Les exigences de [EXIGENCES.md](../public/EXIGENCES.md), relevées le 21 décembre 2026 en lisant le code et les noms des tests. Les tests n'ont pas été relancés pour écrire ce tableau.

- **Fait** : un test automatique existe et couvre l'essentiel de l'exigence.
- **Partiel** : une partie est prouvée. La colonne de droite dit ce qui manque.
- **À faire** : rien ne le prouve encore.

Aucune exigence n'a encore passé la vérification finale, qui se fait sur le paquet installé sur un compte neuf. `sh tests/app/essai.sh` parcourt la vraie fenêtre avec les écrans de `front/` et refait les captures de `docs/rust/captures/` (`tests/app/parcours.mjs`).

Chemins des tests : `src/` et `tests/` sont dans `crates/core/`, sauf mention contraire.

## Premier lancement

| Exigence | État | Preuve | Ce qui manque |
|---|---|---|---|
| PL-1 | Partiel | `pl1_une_ville_et_un_contact_suffisent_pour_chercher` (tests/parcours.rs), étape « Assistant » de `tests/app/parcours.mjs`, captures 01 à 07 | L'ordre des étapes de `front/src/ecrans/Assistant.svelte` n'est plus celui du tableau : l'import vient en premier, et une étape « Vos offres » est ajoutée. À accepter, ou à remettre dans l'ordre |
| PL-2 | Partiel | `Assistant.svelte` : bouton « Plus tard » sur les étapes facultatives, cliqué aux étapes 1, 5 et 7 par `tests/app/parcours.mjs` | Relire ce que chaque étape dit perdre sans elle |
| PL-3 | Partiel | `pl3_aucune_valeur_preremplie_avec_une_donnee_d_equipe` (src/reglages.rs) | Captures 01 à 07 à relire, prises avec des réponses déjà tapées |
| PL-4 | Partiel | Étape « Assistant » de `tests/app/parcours.mjs` : fermé à l'étape 4 par la croix, il rouvre à l'étape 4 avec les réponses. « Rouvrir l'assistant » dans `reglages/Application.svelte` | Essayer « Rouvrir l'assistant » dans le parcours |
| PL-5 | Partiel | `pl5_osm2_chaque_service_se_teste_et_dit_ce_qui_ne_va_pas` (tests/parcours.rs). `tests/app/parcours.mjs` : faux mot de passe SMTP dans l'assistant et faux jeton Notion dans les réglages, la cause est affichée | Une fausse clé Claude dans la fenêtre |

## Secrets

| Exigence | État | Preuve | Ce qui manque |
|---|---|---|---|
| SEC-1 | Partiel | `sec1_le_trousseau_du_systeme_garde_puis_efface` (src/secrets.rs), avec la clé Notion. Le test s'arrête sans échouer si le poste n'a pas de trousseau | Voir les trois entrées dans le Gestionnaire d'identification. macOS non essayé |
| SEC-2 | Partiel | `sec2_un_secret_n_atteint_jamais_le_fichier` et `b54_b55_sec5_rien_de_secret_ne_reste` (src/journal.rs) | Chercher trois valeurs témoins dans tous les dossiers après usage complet |
| SEC-3 | Fait | `sec3_trousseau_en_panne_garde_la_cle_en_memoire` (src/secrets.rs) | |
| SEC-4 | Fait | `sec4_un_secret_ne_s_affiche_jamais` (src/secrets.rs), `sec4_une_cle_n_est_jamais_rendue` (src/commandes/reglages.rs) | |
| SEC-5 | Fait | `sec5_diagnostic_masque` (src/commandes/entretien.rs), `b54_b55_sec5_rien_de_secret_ne_reste` (src/journal.rs) | |

## Notion et Claude facultatifs

| Exigence | État | Preuve | Ce qui manque |
|---|---|---|---|
| OPT-1 | Partiel | `opt2_sans_cle_le_modele_local_redige` (tests/emails/redaction.rs), `b107_pret_avec_une_cle_et_une_base_ou_une_page` (tests/notion.rs). `front/src/ecrans/Notion.svelte` : une phrase et « Connecter Notion » | Parcourir chaque ligne du tableau sans Notion, puis sans clé |
| OPT-2 | Fait | `opt2_modele_local_complet_et_sans_alerte` (src/emails/redaction.rs), `opt2_sans_cle_le_modele_local_redige` (tests/emails/redaction.rs), capture 25 | |
| OPT-3 | Partiel | `p6_chaque_resultat_pose_le_statut_et_le_rappel` (src/suivi.rs), `b31_b104_exclusions_avant_la_limite_et_meme_selection_partout` (tests/emails/redaction.rs), `revenir_de_ne_pas_contacter_rend_l_adresse_mais_jamais_apres_un_stop` (src/suivi.rs), étape « Fiche : suivi » de `tests/app/parcours.mjs`, sans Notion | Le parcours exact : « Ne pas contacter » sans Notion, puis envoi |
| OPT-4 | Fait | `opt4_les_libelles_de_statut_se_changent` (src/reglages.rs), `opt4_une_base_existante_avec_ses_colonnes_et_ses_libelles` (tests/notion.rs) | |
| OPT-5 | Fait | `opt5_une_colonne_n_est_ajoutee_qu_apres_accord` (tests/notion.rs), `opt5_un_statut_bloquant_non_associe_bloque_l_envoi_reel` (tests/emails/envoi.rs) | |
| OPT-6 | Fait | `opt6_toutes_les_combinaisons_de_statuts` et `opt6_b04_textes` (src/notion/fusion.rs), `opt6_notion_l_emporte_mais_une_case_vide_n_efface_rien` et `opt6_ne_pas_contacter_gagne_toujours_et_rejoint_la_liste_d_exclusion` (tests/notion.rs) | |
| OPT-7 | Fait | `b97_opt7_notion_injoignable_n_est_demande_qu_une_fois` (tests/emails/envoi.rs), `opt7_b97_notion_injoignable_est_dit_apres_deux_essais` (tests/notion.rs). Plus strict que demandé : tout le lot est écarté (T19) | |
| OPT-8 | Fait | `opt8_chaque_refus_dit_quoi_faire` et `opt8_une_panne_passagere_est_reessayee_et_un_ancien_modele_accepte` (tests/emails/redaction.rs), `opt8_un_modele_inconnu_a_un_cout_inconnu` (src/emails/claude.rs) | |

## Envoi des emails

| Exigence | État | Preuve | Ce qui manque |
|---|---|---|---|
| MAIL-1 | Partiel | Réglages séparés dans `src/reglages.rs`, `b74_port_smtp_impossible` (même fichier) | Envoi réussi avec trois vrais fournisseurs, en 465 et en 587 |
| MAIL-2 | Partiel | `mail2_certificat_toujours_verifie` (tests/emails/envoi.rs) | Vérifier que le cas « serveur sans TLS » est couvert |
| MAIL-3 | Fait | `b98_mail3_quatre_causes_distinctes_sans_mot_de_passe` (tests/emails/envoi.rs) | |
| MAIL-4 | Partiel | `mail4_cas_connus_ou_un_mot_de_passe_ne_suffit_pas` (src/emails/smtp.rs) | Voir l'aide s'afficher avant le test, dans la nouvelle interface |
| MAIL-5 | Partiel | `b28_mail5_la_limite_du_jour_vaut_par_adresse_d_envoi` et `b145_la_limite_du_jour_repart_a_minuit_heure_du_poste` (tests/emails/envoi.rs) | Relire dans l'écran la phrase sur les envois faits depuis un autre ordinateur |
| MAIL-6 | Partiel | `mail6_le_mode_test_demande_une_confirmation` (src/commandes/reglages.rs), `mail6_annuler_pendant_la_pause_garde_le_resultat`, `b26_une_confirmation_en_mode_test_n_envoie_rien_pour_de_vrai` et `relance_seulement_30_jours_apres_un_email` (tests/emails/envoi.rs). Un brouillon devenu faux ne part pas : `un_brouillon_dont_le_site_a_change_ne_part_pas` et `un_brouillon_dont_l_etat_du_site_a_change_ne_part_pas` (même fichier). Relecture, confirmation et mot à taper : étapes « Emails » de `tests/app/parcours.mjs`, captures 25 à 32 | Un essai avec un vrai serveur |

## Expéditeur et désinscription

| Exigence | État | Preuve | Ce qui manque |
|---|---|---|---|
| ID-1 | Fait | `id1_id2_id6_pied_ajoute_par_l_app` (src/emails/message.rs), `id1_l_envoi_est_refuse_tant_qu_il_manque_un_reglage` (tests/emails/envoi.rs) | |
| ID-2 | Partiel | `id1_id2_id6_pied_ajoute_par_l_app` (src/emails/message.rs) | Recevoir l'email dans Gmail, Outlook et Apple Mail, puis cliquer sur le lien |
| ID-3 | Fait | `id3_desinscription_en_un_clic_seulement_avec_une_page` et `b103_en_tetes_du_message` (src/emails/message.rs) | |
| ID-4 | Partiel | `id4_coller_plusieurs_adresses` (src/commandes/suivi.rs), `b31_b104_exclusions_avant_la_limite_et_meme_selection_partout` (tests/emails/redaction.rs) | Un test qui supprime puis retrouve le commerce |
| ID-5 | Fait | `front/src/composants/EmailsEnvoyer.svelte` : bloc « Réponses « STOP » » avant l'envoi, capture 27. `tests/app/parcours.mjs` : l'adresse notée est exclue, et rien ne part vers elle | |
| ID-6 | Fait | `id1_id2_id6_pied_ajoute_par_l_app` (src/emails/message.rs) | |
| ID-7 | Fait | `id7_une_autre_activite_ne_parle_pas_de_site` (src/fiche.rs), `id7_aucun_site_web_propose_sans_que_l_utilisateur_l_ait_ecrit` (src/emails/redaction.rs) | |

## Services OpenStreetMap

| Exigence | État | Preuve | Ce qui manque |
|---|---|---|---|
| OSM-1 | Fait | `b117_b118_osm1_user_agent` (src/reseau.rs), `osm4_osm1_requete_cache_et_contact` et `b118_sans_contact_aucune_requete` (src/osm/lieux.rs), `osm7_nom_de_l_app_et_cache` (src/tuiles.rs) | |
| OSM-2 | Partiel | `pl5_osm2_chaque_service_se_teste_et_dit_ce_qui_ne_va_pas` (tests/parcours.rs), `reglages/Services.svelte` | Changer chaque adresse sans redémarrer, puis revenir aux valeurs par défaut |
| OSM-3 | Partiel | `osm3_nouvelle_adresse_signee` et `un_fichier_modifie_est_refuse` (src/publie.rs) | Un vrai fichier publié, lu par une app déjà installée |
| OSM-4 | Fait | `osm4_deux_requetes_sont_espacees_d_une_seconde` et `osm4_osm1_requete_cache_et_contact` (src/osm/lieux.rs), `b43_osm4_une_zone_suivie_se_relance_sans_nominatim` (src/recherche/tests.rs) | |
| OSM-5 | Fait | `osm5_b44_sans_internet_les_commerces_sont_trouves_et_aucun_site_n_est_dit_casse` et `osm5_osm4_ensuite_la_recherche_et_la_mise_a_jour_se_passent_de_reseau` (tests/parcours.rs) | |
| OSM-6 | Fait | `osm6_desactivee_au_depart_puis_au_hasard` (src/hebdo.rs, dix tirages), `osm6_l_activation_attend_le_premier_creneau` (src/commandes/reglages.rs) | |
| OSM-7 | Partiel | `osm7_nom_de_l_app_et_cache` (src/tuiles.rs), mention dans `front/src/lib/leaflet.ts` | Voir la mention sur chaque carte |
| OSM-8 | Fait | `osm8_le_delai_demande_est_respecte` (src/osm/refus.rs), `osm8_une_attente_courte_est_respectee_une_seule_fois` (src/osm/overpass.rs), `osm8_osm11_refus_et_panne` (src/osm/regions.rs) | |
| OSM-9 | Partiel | `b72_osm9_aucune_formule_et_source_citee` (src/export.rs) pour le CSV | Imprimer une tournée depuis `Tournee.svelte` et y lire la source sur le papier. Le texte est dans l'en-tête imprimé |
| OSM-10 | Partiel | `osm10_telechargement_complet_puis_fichier_supprime`, `osm10_un_telechargement_coupe_reprend_ou_il_en_etait` et `osm10_fichier_abime_refuse_et_annulation_gardee` (src/osm/regions.rs), captures 10 et 11 | Un test nommé pour deux mises à jour hebdomadaires de suite. Le délai de 30 jours est dans `FRAICHEUR_JOURS` (src/osm/regions.rs) |
| OSM-11 | Fait | `osm10_osm11_region_absente_puis_geofabrik_en_panne` (src/recherche/tests.rs), `osm8_osm11_refus_et_panne` (src/osm/regions.rs) | |
| OSM-12 | Partiel | `osm12_serveur_personnel_et_memoire` (src/osm/overpass.rs), `osm12_b36_b109_avec_un_serveur_personnel` (src/recherche/tests.rs) | La recherche de la clé témoin dans tous les dossiers (voir SEC-2) |

## Reprise d'une base existante

| Exigence | État | Preuve | Ce qui manque |
|---|---|---|---|
| IMP-1 | Sans objet | | Import retiré à la demande de l'utilisateur (P16) |
| IMP-2 | Sans objet | | Import retiré à la demande de l'utilisateur (P16) |
| IMP-3 | Sans objet | | Import retiré à la demande de l'utilisateur (P16) |
| IMP-4 | Sans objet | | Import retiré à la demande de l'utilisateur (P16) |
| IMP-5 | Sans objet | | Import retiré à la demande de l'utilisateur (P16) |
| IMP-6 | Sans objet | | Import retiré à la demande de l'utilisateur (P16) |
| IMP-7 | Sans objet | | Import retiré à la demande de l'utilisateur (P16) |

## Données et textes

| Exigence | État | Preuve | Ce qui manque |
|---|---|---|---|
| DON-1 | Partiel | `src/chemins.rs`, décision T13 | Lancer l'app installée depuis un dossier en lecture seule |
| DON-2 | Fait | `don2_une_installation_neuve_est_vide` (src/app.rs) | |
| DON-3 | Fait | `don3_tout_effacer_ne_laisse_rien` (src/app.rs), `don3_effacer_demande_un_mot` (src/commandes/entretien.rs) | |
| DON-4 | Partiel | Leaflet est une dépendance de `front/package.json`, la page n'autorise que ses propres scripts (`crates/app/tauri.conf.json`) et `unpkg` n'apparaît plus dans `front/` | Afficher la carte et la liste hors connexion, dans l'app |
| TXT-1 | Partiel | Désactivé au départ : `pl3_aucune_valeur_preremplie_avec_une_donnee_d_equipe` (src/reglages.rs). « Par personne » n'apparaît que si l'option est active (`Tableau.svelte`) | Un message de synchronisation dit encore « votre équipe » (src/notion/synchro.rs, ligne 378) |
| TXT-2 | Partiel | [GUIDE.md](../guide/GUIDE.md) | L'essai par une personne extérieure |

## Distribution

| Exigence | État | Preuve | Ce qui manque |
|---|---|---|---|
| DIST-1 | Partiel | `outils/verifier-paquet.ps1`, appelé par `.github/workflows/publier.yml` | Un passage réel dans GitHub Actions : aucun dépôt distant n'existe |
| DIST-2 | Fait | `dist2_sans_liste_d_identifiants_le_controle_echoue`, `dist2_le_message_ne_montre_jamais_la_valeur` et `dist4_un_identifiant_de_l_equipe` (crates/controle/tests/pieges.rs), `fichiers-autorises.txt` | |
| DIST-3 | Fait | `dist3_fichiers_interdits_et_imprevus` (crates/controle/tests/pieges.rs) | |
| DIST-4 | Fait | `dist4_un_paquet_propre_passe`, `dist4_une_cle_de_chaque_type` et `dist4_un_identifiant_de_l_equipe` (crates/controle/tests/pieges.rs), lancés par les deux workflows | |
| DIST-5 | Partiel | `tests/app/mise_a_jour.mjs` : un paquet modifié et une autre clé sont refusés | Ce script ne tourne pas dans l'intégration continue. Essai avec une vraie version publiée |
| DIST-6 | À faire | | Certificat Windows non acheté, compte Apple absent |
| DIST-7 | Partiel | `.github/workflows/verifier.yml` lance `prospection-controle -- depot` à chaque envoi | Passer `gitleaks` sur tout l'historique. Dépôt distant à créer |
| DIST-8 | À faire | | Contrôle à refaire avant chaque publication |

## Anonymat

| Exigence | État | Preuve | Ce qui manque |
|---|---|---|---|
| ANO-1 | Partiel | `ano1_ano2_aucune_adresse_inconnue_dans_le_code` (tests/adresses.rs) lit le code | Une capture de tout le trafic sur un compte neuf |
| ANO-2 | Partiel | Même test | Le parcours complet derrière un proxy de test, à chaque build |
| ANO-3 | Partiel | `tests/app/mise_a_jour.mjs` : aucune demande sans clic | Une journée app ouverte |
| ANO-4 | Partiel | `id1_id2_id6_pied_ajoute_par_l_app` (src/emails/message.rs), `p10_ano4_le_constat_ne_cite_pas_l_app` (src/fiche.rs) | Lire la source complète d'un email reçu |
| ANO-5 | Partiel | Le texte du diagnostic reste sur l'ordinateur (`reglages/Donnees.svelte`) | Relire tous les textes de l'app. La page d'aide publique n'existe pas encore |
| ANO-6 | Partiel | « Qui reçoit quoi » dans `reglages/Donnees.svelte`, commande `qui_recoit_quoi` | Comparer la page à la capture de trafic d'ANO-1 |
