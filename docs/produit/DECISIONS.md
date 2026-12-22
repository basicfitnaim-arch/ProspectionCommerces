# Décisions produit

Prises le 21 décembre 2026, en l'absence de l'utilisateur. Ce fichier prime sur `docs/spec/` et sur `docs/public/EXIGENCES.md` pour la réécriture. Les preuves sont dans [REVUE.md](REVUE.md).

Quand rien n'est écrit ici, la spécification s'applique, avec les corrections marquées « voulu ».

## Les 10 décisions à relire en priorité

| # | Décision | Pourquoi | Pour revenir en arrière |
|---|---|---|---|
| 1 | L'app **cherche elle-même le site** d'un commerce qui n'en a pas dans OpenStreetMap (P1) | 10 sur 30 en avaient un | Réglages, Analyse : « Chercher le site des commerces qui n'en ont pas » |
| 2 | **Aucun email « pas de site » sans vérification** par l'utilisateur, en un clic (P2) | Une phrase fausse à l'écrit reste | Constante `EXIGER_VERIFICATION` dans `emails` |
| 3 | L'app **ne dit que ce qui est prouvé**, et « Cassé » demande deux essais (P3, P4) | 24 phrases sur 44 étaient fausses, trompeuses ou périmées | Chaque règle a son code : on la rétablit seule |
| 4 | **Le potentiel est calculé** et devient la seule notion visible pour choisir qui appeler. La priorité reste en coulisse (P5) | 5 130 « priorités hautes », 0 potentiel rempli | La saisie à la main l'emporte toujours |
| 5 | **Le suivi vit dans l'app** : résultat de chaque appel, rappel, rendez-vous. Notion devient une option (P6, P9) | Aucun rendez-vous n'est mesuré aujourd'hui | Notion garde les mêmes colonnes : on peut continuer à y travailler |
| 6 | Après un vrai envoi, le commerce passe **« Contacté » avec un rappel à 7 jours**. Pas d'email de relance automatique (P8) | Un envoi est un fait. Un second email avant 30 jours est un risque | Réglages, Emails : délai du rappel, 0 pour aucun |
| 7 | **Vos offres selon l'état du site** : quatre lignes à remplir, reprises dans la fiche d'appel et les emails (P7) | L'app proposait toujours un site | Laisser vide : l'activité générale est reprise |
| 8 | **Plus de tâche Windows le lundi** : la mise à jour se fait quand l'app est ouverte, et rattrape un oubli à l'ouverture (P11) | La tâche échoue en silence et n'existe pas sur macOS | Ajouter une option `--maj-hebdo` à l'exe |
| 9 | **La tournée est un écran de l'app**, et chaque commerce a un **constat d'une page** à imprimer (P10) | 55 % des indépendants ne se touchent qu'en visite | Sans objet |
| 10 | **SIRENE et la fiche Google attendent** la version suivante. La vitesse mesurée par Google est une option avec votre clé (P12) | Ni téléphone ni email dans SIRENE ; Google Places interdit de garder les données | Voir « Plus tard » |

## Décisions par fonction

### P1. Recherche du site

**Décision.** Pour chaque commerce gardé, indépendant et sans site, l'app essaie quelques adresses et ne retient que celles dont la page prouve qu'il s'agit du bon commerce.

**Raison.** 23 sites trouvés sur 298 en moins d'une minute, sans clé ni service payant.

**Ce que fait Rust.**
- Candidats, dans l'ordre, 8 au plus :
  1. le domaine de l'email, sauf fournisseur grand public ;
  2. le site d'un commerce du même nom déjà connu ;
  3. le nom collé, puis avec des tirets, avec et sans les petits mots (le, la, de, chez…), en `.fr` puis `.com`. Un nom de moins de 5 lettres n'est pas essayé.
- Pour chacun : résolution DNS, puis `https://`, `https://www.`, `http://`. La page d'accueil seulement.
- Preuve **sûre** : le numéro de téléphone (9 derniers chiffres) ou le numéro et la rue sont dans la page. Le site est adopté, puis analysé comme les autres. La fiche dit « Site trouvé par l'app ».
- Preuve **probable** : tous les mots du nom et la ville (ou un code postal du département) sont dans la page. Le site n'est **pas** adopté. La fiche dit « Site possible », avec « C'est le bon » et « Ce n'est pas lui ».
- Ni l'un ni l'autre, page à vendre, page d'attente : rien n'est affiché.
- L'état ne devient jamais « a un site » sur une preuve probable, mais aucune phrase ne dit plus qu'il n'en a pas tant que l'utilisateur n'a pas répondu.
- Un site écarté par l'utilisateur n'est plus proposé.

**Destinataire de plus dans « Qui reçoit quoi » (ANO-2)** : les sites essayés, qui voient le nom et la version de l'app.

**Revenir en arrière.** L'interrupteur des Réglages coupe la recherche ; les sites déjà trouvés gardent leur origine en base (`website_source`), on peut donc les retirer.

### P2. Vérifier avant d'affirmer

**Décision.** Un commerce sans site a trois situations : à vérifier, vérifié sans site, site trouvé. Seul l'utilisateur fait passer à « vérifié ».

**Ce que fait Rust.**
- Dans la fiche : « Chercher sur le web » ouvre le navigateur, puis « Pas de site, vérifié » ou « Ajouter son site ». La date est gardée.
- Une vérification vaut 180 jours, puis redevient « à vérifier ».
- L'email d'un commerce « à vérifier » est exclu de l'envoi, réel ou de test, avec la raison « Site à vérifier avant d'écrire ».
- À l'oral et à l'écrit, la formule reste « nous n'avons pas trouvé de site à votre nom », jamais « vous n'avez pas de site ».

### P3. Des phrases sûres

**Décision.** Une phrase n'est affichée que si elle resterait vraie dite au commerçant.

**Ce que fait Rust, par rapport à [analyzer.md](../spec/analyzer.md).**

| Règle | Avant | Maintenant |
|---|---|---|
| Pas de HTTPS | L'adresse finale est en `http` | L'app essaie aussi `https://`. Si le site y répond, elle dit « Le site a une version sécurisée, mais n'y envoie pas ses visiteurs » (moitié moins de points) |
| Année du copyright | « semble ne plus être mis à jour depuis X ans » | « Le bas de page affiche encore « © 2012 » ». Les points ne changent pas |
| Accueil presque sans texte | Toujours | Pas si la page est construite par JavaScript |
| Page construite par JavaScript | Notée comme les autres | Seules les règles sur la connexion, le mobile, le titre et la description s'appliquent. Si presque rien n'est lisible, l'état est « Non vérifiable » |
| Domaine à vendre, page d'attente, page « site introuvable » de l'hébergeur | Notés comme un vrai site | « Cassé », avec une seule phrase : « L'adresse n'affiche plus de site ». Aucune autre règle |
| Ni carte ni réservation | Liens de l'accueil avec « carte » ou « menu » | Aussi les noms de plats et de rubriques (pizzas, burgers, formules, tarifs…). La phrase commence par « Sur la page d'accueil » |
| Autre domaine | -5 points | Aucune phrase, aucun point : c'est une information de la fiche |
| Description trop courte | « Pas de description » | « La description affichée dans Google est très courte » |
| Site trop lent | Une mesure | Deux mesures, la meilleure est gardée. « La page d'accueil a mis 6,4 s à répondre » |
| Certificat | Une adresse | Essai avec et sans `www` avant de l'annoncer |

Les tests de parité comparent ces cas à une valeur propre, avec le code de la décision (P3). Tous les autres restent identiques à la version Python.

### P4. « Cassé » seulement après deux essais

**Ce que fait Rust.**
- Un échec est refait une fois, au moins 3 secondes plus tard, avec et sans `www`, en `https` et en `http`.
- Avant d'annoncer un échec de connexion, l'app vérifie que la connexion du poste marche. Sinon, l'état ne change pas.
- Codes 401, 403, 405, 406, 409, 418, 429, 451, 999, page anti-robot : « Non vérifiable », jamais « Cassé ».
- Une page vraiment blanche (ni texte, ni image, ni script) est « Cassée ».
- Une adresse qui mène à un PDF ou à une image : l'app essaie l'accueil du même site.
- Les requêtes DNS sont limitées à 8 à la fois.
- Avant de dire « Cassé », l'app cherche une autre adresse au même nom. Si elle en trouve une, elle la propose et l'utilisateur confirme. Si elle ne peut pas conclure, l'état est « Non vérifiable ». Cette recherche suit le réglage de recherche des sites : coupée, un commerce qui a changé d'adresse redevient « Cassé ».
- Un serveur trop lent (délai dépassé, codes 408, 504, 522, 524) donne « Non vérifiable » et sera relu.

### P5. Potentiel : une seule notion

**Décision.** L'utilisateur voit l'état du site (un fait), le score (le détail de ce fait) et le **potentiel** (la décision). La priorité de 0 à 100 n'est plus affichée. Elle sert à trier à potentiel égal, et reste envoyée dans la colonne Notion existante.

**Ce que fait Rust.**

| Potentiel | Condition, première qui s'applique |
|---|---|
| Aucun | Client, pas intéressé, ne pas contacter, disparu |
| Faible | Enseigne nationale ; site correct ; pas encore analysé ; non vérifiable |
| Fort | Site cassé ou faible, avec téléphone ou email |
| Fort | Pas de site, avec téléphone, et : vérifié par l'utilisateur, ou seulement une page sur un réseau social |
| Moyen | Site cassé ou faible, sans contact |
| Moyen | Pas de site, avec un téléphone, un email ou un réseau social |
| Faible | Tout le reste, à voir en tournée |

- Une raison d'une ligne accompagne toujours le potentiel.
- Un choix fait à la main l'emporte et n'est jamais recalculé. « Automatique » le rend à l'app.
- Seul le choix fait à la main part dans la colonne Notion « Potentiel ».
- Sur la base de test : Fort 389, Moyen 1 663, Faible 9 959.
- Le calcul de la priorité de [priority.md](../spec/priority.md) ne change pas.

### P6. Suivi et résultat d'appel

**Ce que fait Rust.**
- Tables `followups` (statut, rappel, note, potentiel choisi, personne à demander, rendez-vous) et `interactions` (date, canal, résultat, note). La seconde n'est jamais modifiée après coup, seulement annulée.
- Sept rôles de statut, aux libellés modifiables (OPT-4).
- Un résultat se note en un clic, pour un appel ou une visite :

| Résultat | Statut | Rappel |
|---|---|---|
| Pas de réponse | Contacté | Dans 2 jours ouvrés |
| À rappeler | Contacté, ou Relancé si déjà contacté | Date choisie |
| Rendez-vous pris | Intéressé | Date du rendez-vous |
| Intéressé | Intéressé | Dans 3 jours ouvrés |
| Pas intéressé | Pas intéressé | Aucun |
| Ne plus contacter | Ne pas contacter, et son email rejoint la liste d'exclusion | Aucun |

- Un statut ne recule jamais seul : « Client » reste « Client » après « Pas de réponse ».
- « Commerce suivant » passe à la ligne suivante de la liste filtrée.
- Le filtre « À relancer » montre les rappels dus aujourd'hui ou avant.

### P7. Fiche d'appel et offres

**Ce que fait Rust.**
- Trois lignes : accroche, constat, question. Le nom et l'entreprise viennent des Réglages.
- Le constat reprend au plus deux problèmes, choisis par leur code et non par une recherche dans le texte.
- L'offre vient de « Vos offres », une ligne par situation : pas de site, site cassé, site faible, site correct. Vide : l'activité générale. Tout vide : aucune offre n'est citée. L'app ne parle jamais de site web si l'utilisateur ne l'a pas écrit (ID-7).
- La mention « en 3D » disparaît.
- La fiche rappelle d'écouter un refus et de noter « Ne plus contacter ».

### P8. Emails

**Ce que fait Rust, en plus de EXIGENCES (parties 4 et 5).**
- Sélection par défaut : potentiel « Fort » avec un email.
- La raison d'exclusion « Site à vérifier avant d'écrire » s'ajoute aux autres (P2).
- Un brouillon qui affirme que le commerce n'a pas de site est **bloqué** tant qu'il n'est pas corrigé. Les autres avertissements n'empêchent rien.
- Après un envoi réel : statut « Contacté », rappel à 7 jours, ligne dans l'historique.
- Après un envoi de test : le brouillon reste disponible pour l'envoi réel.
- Les envois de test comptent dans la limite du jour, car ils partent de la même adresse.
- L'adresse est relue au moment de l'envoi. Si elle a changé, la confirmation le montre.
- La pause entre deux emails s'applique aussi après un échec.
- Pas de relance automatique par email : la règle des 30 jours reste (MAIL-6).

### P9. Notion

**Ce que fait Rust.**
- La synchro vérifie les colonnes à chaque fois. S'il en manque, elle s'arrête avant d'écrire et demande : ajouter, ou continuer sans. Le bouton des Réglages devient « Vérifier les colonnes ».
- Une saisie faite dans l'app part à la prochaine synchro. Notion injoignable n'empêche plus d'enregistrer.
- Le rendez-vous et les résultats d'appel restent dans l'app. Notion reçoit le statut et la date de relance.

### P10. Tournée et constat

**Ce que fait Rust.**
- La tournée est un écran, avec impression. Elle part de la liste filtrée, sans les commerces qui ont un téléphone, sauf si l'on choisit « Tous ». Le titre le dit.
- 400 commerces au plus, ceux au meilleur potentiel d'abord, avec le nombre de ceux qui restent.
- « Vu » enregistre une visite (P6).
- Le **constat** tient sur une page : nom du commerce, date, ce qui a été constaté en phrases sûres, nom et contact de l'utilisateur, source. Rien sur l'app elle-même (ANO-4). Il n'existe que pour un site cassé ou faible, ou une absence de site vérifiée.

### P11. Mise à jour hebdomadaire

**Ce que fait Rust.**
- Désactivée au départ, jour et heure tirés au hasard à l'activation (OSM-6).
- Elle se lance si l'app est ouverte à l'heure dite, sinon à l'ouverture suivante.
- Chaque zone suivie garde les critères de sa dernière recherche.

### P12. Vitesse mesurée par Google

**Ce que fait Rust.**
- Réglage facultatif : une clé Google, gardée dans le trousseau.
- Un bouton dans la fiche, jamais d'appel en série. L'app garde le temps d'affichage, la note mobile et la date.
- La phrase cite sa source : « Google mesure 6,4 s avant l'affichage du contenu principal sur mobile, le 21/12/2026 ».
- Destinataire de plus dans « Qui reçoit quoi » : Google, seulement avec une clé.

### P13. Recherche des commerces

**Ce que fait Rust.**
- Fichier régional de Geofabrik lu sur le poste (OSM-5, OSM-10). Overpass reste possible avec un serveur personnel (OSM-12).
- « Nouveaux dans la zone » : filtre sur la date de première vue, à partir de la deuxième recherche d'une zone.
- Enseigne nationale : `brand:wikidata`, ou `brand` vu au moins 3 fois dans la région. `operator:wikidata` seul ne suffit plus. Les garages et concessions gardent la règle `brand:wikidata` seule, car `brand` y désigne la marque vendue.
- Un commerce dont l'identifiant OSM change (même nom, moins de 60 m, même famille) garde sa fiche, son suivi et son lien Notion.
- Si une recherche perd plus de la moitié des commerces connus d'une zone, aucun n'est marqué disparu.

### P14. Tableau de bord

Il commence par les rendez-vous de la période, puis appels, visites et emails, et « un rendez-vous pour N contacts ». Le reste suit la spec, calculé sur le suivi local.

### P15. Fonctions gardées

Carte, filtres enregistrés, export CSV et diagnostic suivent la spec et EXIGENCES. Deux ajouts : la source OpenStreetMap dans l'export, et le potentiel avec sa raison.

### P16. Pas de reprise de l'ancienne app

Décidé par l'utilisateur le 22 décembre 2026 : l'app démarre vide et n'a aucune fonction d'import. Les exigences IMP-1 à IMP-7 ne s'appliquent plus.

## Points douteux de l'audit

Réponses aux points D01 à D83 de [BUGS.md](../audit/BUGS.md).

| Point | Réponse |
|---|---|
| D01, D02, D03, D04 | Voir P4 |
| D05 | Le contrôle du certificat passe par Windows ou macOS, qui complètent la chaîne comme le navigateur |
| D06 | « En construction » compte dans le titre, dans un titre principal, ou si la page a moins de 400 caractères visibles. Formules françaises ajoutées |
| D07, D08, D09 | Voir P3 |
| D10, D11 | Listes complétées |
| D12 | L'âge se compte à la date d'il y a trois mois : rien ne change au 1er janvier |
| D13 | Lecteur HTML au temps linéaire, page limitée à 3 Mo |
| D14 | Voir P5 : plus de potentiel après une réponse |
| D15, D24 | Sans objet, voir P11 |
| D16 | Les variables d'environnement ne sont plus lues |
| D17 | Données dans `%APPDATA%` |
| D18 | À l'import, un commentaire précédé d'un espace est retiré, sauf pour un mot de passe |
| D19 | Aucune catégorie veut dire toutes |
| D20 | Voir P11 |
| D21, D22, D23 | Sans objet : mises à jour par Tauri |
| D25 | Chaque clé a « Remplacer » et « Supprimer » |
| D26 | Voir P13 |
| D27 | Un lieu en cache expire après 6 mois. « Chercher à nouveau » le refait tout de suite |
| D28 | Voir P13 |
| D29 | `no` et `vacant` sont écartés. `yes` s'affiche « Boutique » |
| D30 | Les listes séparées par `;` sont acceptées |
| D31 | Un seul choix par métier, avec toutes ses étiquettes |
| D32 | Un lieu sans contour se cherche autour de son centre, et l'app le dit |
| D33, D34 | Sans objet sans serveur public. 60 s au plus pour un serveur personnel |
| D35 | Le message dépend du nombre de commerces, pas du rang administratif |
| D36 | Sans objet |
| D37 | Une sauvegarde par jour, 14 gardées |
| D38 | La liste entière est lue en une fois : plus de pages |
| D39 | Vraie transaction |
| D40 | Voulu : la dernière zone qui a gardé au moins un commerce |
| D41 | Dates comparées comme des dates, en temps universel |
| D42 | Voir P13 |
| D43 | Réglage supprimé. L'aperçu prévient au-delà de 500 commerces |
| D44 | Seule la recherche interrompue reprend, avec ses options, après accord |
| D45 | Voir P9 |
| D46 | Une réponse illisible est une erreur, jamais une liste vide |
| D47 | Limite par poste, et respect du délai demandé |
| D48 | La durée s'arrête à la fin |
| D49 | Les enseignes ne sont pas analysées, sauf demande dans la fiche |
| D50, D51, D52, D53, D56 | Voir P8 |
| D54 | L'estimation est donnée comme un ordre de grandeur. Le coût réel, lu dans la réponse, s'affiche après |
| D55 | Un compte d'envoi par poste. Le texte ne parle plus d'équipe |
| D57 à D60, D66 à D71, D78 | Sans objet : plus de serveur local |
| D61, D62 | Valeurs contrôlées par le type de chaque commande |
| D63 | Le réglage n'est gardé que si la recherche part |
| D64 | La liste donne aussi les problèmes |
| D65 | Une limite atteinte s'affiche |
| D72 | Le texte cite tout ce qui part, état du site compris |
| D73, D74 | Voir P10 |
| D75 | Durée comptée sur le nombre d'attentes |
| D76 | Accents et majuscules ignorés |
| D77 | Dates au format 05/01/2027, avec l'année |
| D79 | Titre : « État des sites (indépendants en activité) » |
| D80 | « Vide » est une vraie valeur de filtre |
| D81 | L'état d'une tâche survit au rechargement |
| D82 | Adresse `tile.openstreetmap.org`, lien vers la licence partout |
| D83 | La fiche s'ouvre d'abord, la carte suit |

## Plus tard

Du plus utile au moins utile pour les rendez-vous.

1. **Ouvertures récentes par SIRENE** (M). API ouverte et sans clé. À faire en premier. Il faut écarter les adresses de domicile et respecter la diffusion partielle.
2. **Base partagée à plusieurs**, avec la version web (L). Elle remplacera Notion pour ceux qui le veulent.
3. **Capture du site dans le constat** (M). Une image vaut mieux qu'une phrase.
4. **Lecture de plusieurs pages** du site, avec JavaScript (M). Pour lever les « Non vérifiable ».
5. **Séquence d'emails de relance** (M), après une mesure du taux de réponse.
6. **Lecture des réponses et des STOP** dans la boîte d'envoi (L).
7. **Fiche Google du commerce** avec la clé de l'utilisateur (M), si les conditions le permettent.
8. **Recherche web automatique** avec la clé de l'utilisateur (M), même réserve.
9. **Comparaison avec deux concurrents de la rue** dans le constat (M).
10. **Connexion Outlook.com** par OAuth (M).
11. **Recherche des lieux dans le fichier régional**, sans Nominatim (M). Utile si beaucoup de monde installe l'app.
