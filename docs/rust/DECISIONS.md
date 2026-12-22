# Décisions techniques

| # | Choix | Raison |
|---|---|---|
| T1 | Tauri 2.13.1 et non 3.0 | La version 3 n'existe qu'en préversion (alpha 7) au 21 décembre 2026. L'enchaînement demande une version stable |
| T2 | Une commande Tauri par ancienne route, toutes écrites dans `core::commandes` | La logique se teste sans fenêtre, et un serveur web pourra la reprendre |
| T3 | Deux connexions SQLite en WAL, une pour écrire et une pour lire | L'interface reste fluide pendant l'enregistrement d'une recherche |
| T4 | Tous les commerces d'une région sont gardés dans une table `catalogue`, à part des commerces suivis | Une recherche est toujours complète. Les erreurs de couverture B34, B36, B39, B40, B41, B109, B120 et B150 deviennent impossibles |
| T5 | Le contour réel de la commune est demandé à Nominatim avec le lieu, puis gardé en cache | Un rectangle ramasse les communes voisines (B40, B41) |
| T6 | Le suivi est dans `followups`, les liens Notion dans `notion_links` | Notion est une option : l'app doit marcher sans cette table |
| T7 | Code et commentaires en français, noms de colonnes de l'ancienne base gardés | Le projet entier est en français, et l'import se relit colonne par colonne |
| T8 | `scraper` pour lire les pages | Même arbre qu'un navigateur, temps linéaire (D13). Les règles de parité portent sur le résultat, pas sur l'analyseur de Python |
| T9 | Réglages dans `reglages.json`, à côté de la base | Lisible, sauvegardé et réparable sans outil. Aucune clé n'y entre |
| T10 | Pas de symboles de débogage dans les profils de développement | 14 Go libres sur le poste |
| T11 | `commandes::NOMS` donne la liste des commandes, et l'app Tauri les relie sans macro | Une seule liste à tenir. Un test appelle chaque nom avec des paramètres absents ou mal typés (B71) |
| T12 | Option `compression` de Tauri désactivée | Les pages sont lisibles dans l'exe : le contrôle du paquet (DIST-1) peut y chercher un secret |
| T13 | Données dans `%APPDATA%\org.prospectioncommerces.app` | Dossier de l'utilisateur (DON-1), différent de celui de l'ancienne app |
| T14 | Images de la carte servies par un protocole `tuiles` de l'app | La page n'accède pas au réseau. L'app envoie son propre nom au serveur et garde les images 7 à 30 jours (OSM-7) |
| T15 | Pas d'extension pour retenir la taille de la fenêtre | Une fenêtre rouverte hors de l'écran serait pire qu'une taille à refaire |
| T16 | Crate `controle` à part pour vérifier le paquet et le dépôt | Le contrôle tourne sans l'app, et ses paquets piégés sont testés avec le reste (DIST-4) |
| T17 | Option de compilation `essais` : serveurs simulés, trousseau en mémoire | L'app complète se teste sans réseau ni compte. Le code n'existe pas dans la version livrée |
| T18 | Un seul contrat `Fiches` entre emails et Notion : relire tout le lot, réserver avant l'envoi, remettre la date si rien n'est parti | Deux postes ne peuvent pas écrire au même commerce (B11) |
| T19 | Notion injoignable : tout le lot est écarté, pas seulement les commerces déjà liés | Plus strict que OPT-7. Un commerce sans lien sur ce poste peut être suivi par quelqu'un d'autre (B10) |
| T20 | API Claude appelée en HTTP avec `reqwest` | Le SDK Rust d'Anthropic est en préversion |
| T21 | API Notion en version 2026-03-11, une demande toutes les 0,35 s, cinq essais | Sous la limite de trois demandes par seconde |
| T22 | « Ne pas contacter » n'est levé que s'il a été changé dans l'app et dans Notion | OPT-6 : il l'emporte toujours, d'où qu'il vienne |
| T23 | Un libellé Notion inconnu n'est jamais remplacé et empêche l'envoi | L'app ne devine pas ce que l'utilisateur a voulu dire (B27) |
| T24 | Les essais d'envoi comptent dans la limite du jour | Le fournisseur les compte aussi |
| T25 | Premier email seulement si le statut est « À contacter » dans l'app et dans Notion | B12 |
| T26 | `rayon` pour lire les fichiers OpenStreetMap | 60 000 commerces lus en 2,2 s avec 110 Mo de mémoire, en profil de développement |
| T27 | Enchaînement des travaux longs dans `core::deroule` | La recherche, la reprise et la mise à jour hebdomadaire passent par le même code |
| T28 | Mise à jour hebdomadaire annulée à la main : elle attend le créneau suivant. Coupée par la fermeture de l'app : elle repart à l'ouverture | Annuler est un choix, fermer non |
| T29 | « Tester » une clé Claude demande la fiche du modèle, sans rédiger | Contrôle la clé et le modèle sans rien dépenser (PL-5) |
| T30 | Une étiquette OpenStreetMap `operator:wikidata` seule ne fait plus une enseigne | L'exploitant d'un commerce indépendant peut avoir une fiche Wikidata |
| T31 | Avant de dire « Cassé », l'app cherche une autre adresse au même nom | Sur 35 vrais sites annoncés cassés, 34 adresses ne marchaient pas, mais 4 commerces n'avaient rien de cassé et 6 restaient douteux |
| T32 | Un serveur trop lent donne « Non vérifiable », pas « Cassé » | Le site sera relu plus tard : la lenteur peut venir du moment |
| T33 | « Réanalyser » un seul commerce suit les mêmes précautions qu'un lot (`analyse::un_seul`) | Sinon le bouton de la fiche redonnait « Cassé » à un commerce qui a déménagé |
| T34 | Version simulée du front (`front/src/lib/simule.ts`) en développement seulement | Les écrans s'ouvrent dans un navigateur, sans l'app ni la vraie base |
