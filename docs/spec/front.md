# Interface (`templates/` et `static/`)

## 1. Rôle et fichiers

Une seule page HTML avec six écrans, plus une page imprimable pour la tournée. JavaScript sans framework ni étape de compilation.
Les routes sont décrites dans `web.md` ; ce fichier dit ce que l'interface envoie, lit et affiche.

| Fichier | Contenu |
|---|---|
| `templates/index.html` | les six écrans, le panneau de fiche, le message flottant |
| `templates/tournee.html` | la tournée imprimable |
| `static/app.js` | outils communs, navigation, suivi des tâches, Résultats, carte, fiche, Notion, Réglages Notion |
| `static/extras.js` | fiche d'appel, potentiel, tournée, tableau de bord, colonnes Notion |
| `static/assistant.js` | la recherche en quatre étapes |
| `static/maintenance.js` | mise à jour hebdomadaire, diagnostic, mises à jour de l'app |
| `static/emails.js` | emails et réglages des emails |
| `static/app.css` | styles, thème clair ou sombre selon le système |

Les scripts sont chargés dans cet ordre : Leaflet, markercluster, `window.APP`, `app.js`, `extras.js`, `assistant.js`, `maintenance.js`,
`emails.js`. Ils partagent leurs variables globales : l'ordre compte.

## 2. Ce qui dépend du serveur

À reproduire si la version Rust garde ce front.

| Élément | Attendu |
|---|---|
| Gabarits | variables remplies au chargement, HTML échappé d'office |
| `index.html` | `version`, `sender` (`name`, `company`), `groups` (inutilisé), et dans `cfg` : `zone_defaut`, `synchro_auto_apres_recherche`, `reanalyse_apres_jours`, `delai_entre_sites_s` |
| `tournee.html` | `total`, `groups` (liste de `[rue, commerces]`), `points` (liste de `[lat, lon, nom]`) |
| Données dans un `<script>` | JSON où `<`, `>`, `&` et `'` sont écrits `\u003c`, `\u003e`, `\u0026`, `\u0027` |
| Corps des POST | toujours `Content-Type: application/json`. Sinon le serveur répond 415 |
| Erreurs | JSON `{"error": "texte"}` avec un code 4xx ou 5xx. Le texte est affiché tel quel |
| Dates | ISO 8601 avec fuseau (`2026-01-05T10:00:00+00:00`), converties à l'heure du PC |
| Fichiers `static/` | `Cache-Control: no-cache` et `ETag`, sinon une mise à jour de l'app garderait les anciens scripts |
| Fenêtre | téléchargements autorisés (CSV) ; les liens `target="_blank"` et la tournée s'ouvrent dans le navigateur du système |

Voulu : Leaflet 1.9.4 et markercluster 1.5.3 sont servis par l'app, pas par unpkg [B60](../audit/BUGS.md#b60). Seules les tuiles de la carte viennent d'internet.

## 3. Règles communes

- **Appel à l'API.** Sans corps : GET. Avec un corps : POST en JSON. Si la réponse n'est pas 2xx, l'erreur affichée est le champ `error`, ou
  `Erreur {code}` s'il manque.
- **Message flottant.** Un seul à la fois, le nouveau remplace l'ancien. Il reste 3,5 s, ou 6 s pour une erreur (fond rouge).
- **Échappement.** Tout texte venu d'OSM, de Notion, de Claude ou du serveur est échappé (`& < > " '`) avant d'entrer dans du HTML ou un attribut.
  Cela vaut aussi pour les infobulles de carte [B02](../audit/BUGS.md#b02).
- **Dates** : `05 janv. 11:00` (jour, mois court, heure). Date absente : `—`.
- **Nombres** : séparateurs français (`1 234`).
- **Stockage** : rien dans localStorage, sessionStorage ou les cookies. Les filtres en cours, les cases cochées et les textes non enregistrés sont
  perdus au rechargement.
- **Signal de vie** : GET `/api/ping` au chargement puis toutes les 15 s. Les erreurs sont ignorées. Le serveur s'en sert pour s'arrêter (voir `app.md`).

## 4. Navigation

L'écran affiché suit l'ancre de l'adresse. Ancre vide ou inconnue : Recherche.

| Ancre | Menu | Chargé à l'ouverture |
|---|---|---|
| `#recherche` | 🔎 Recherche | rien |
| `#resultats` | 📋 Résultats | facettes et jeux de filtres (une fois), puis la liste si elle est périmée |
| `#emails` | ✉️ Emails | réglages des emails, estimation, brouillons, historique, tâche en cours |
| `#tableau` | 📊 Tableau de bord | `/api/dashboard` |
| `#notion` | 🗂️ Notion | `/api/state`, et le nombre de résultats filtrés s'il est connu |
| `#reglages` | ⚙️ Réglages | réglages Notion (appelle Notion), emails, hebdomadaire, mises à jour |

Le menu montre aussi :

- le nombre de commerces à côté de Résultats (vide si 0) ;
- un point à côté de Réglages si Notion n'est pas configuré ;
- la boîte « Nouvelle version {version} » avec le bouton « Mettre à jour » ;
- la tâche en cours, avec sa barre ;
- `Version {version} · Données © contributeurs OpenStreetMap` (lien vers `https://www.openstreetmap.org/copyright`).

Au démarrage : `/api/ping`, `/api/state`, `/api/assist/types`, `/api/update`, plus ce que demande l'écran ouvert.

## 5. Suivi des tâches

### 5.1 Relevés

| Relevé | Période | Commence | S'arrête |
|---|---|---|---|
| Général | tout de suite, puis 800 ms | après le lancement d'une recherche, reprise ou synchro ; au chargement si une tâche tourne | dès que la tâche ne tourne plus |
| Aperçu | 800 ms | après la demande d'aperçu | fin de l'aperçu, ou si la tâche courante n'est plus un aperçu |
| Emails | 900 ms | après la rédaction ou l'envoi ; à l'ouverture d'Emails si une telle tâche tourne | fin de la tâche |

Tous lisent `/api/job`. Une erreur réseau pendant un relevé est ignorée : on réessaie au suivant.

Voulu : la fin d'une tâche est toujours annoncée, même si elle s'est terminée avant le premier relevé [B61](../audit/BUGS.md#b61).

### 5.2 Affichage

- Pourcentage : `arrondi(done / total × 100)`, 0 si `total` vaut 0. Sans `total`, la barre est animée.
- Menu : `Notion : {message}` pour `sync`, `Analyse : {message}` pour `pending`, `Recherche : {message}` pour `search`. Voulu pour les autres :
  `Aperçu : `, `Rédaction : `, `Envoi : ` [B172](../audit/BUGS.md#b172).
- Carte Progression (tâches `search` et `pending`) :
  - quatre étapes : 1 Zone (`geocode`), 2 Commerces OSM (`overpass`, `comptage`), 3 Analyse des sites (`analyse`), 4 Priorités (`priorite`, `notion`) ;
  - à droite : `{done} / {total} sites`, ou `{elapsed} s` sans total ;
  - le journal (60 lignes au plus) suit la dernière ligne si l'utilisateur était déjà en bas ;
  - bouton « Annuler » visible seulement pendant la tâche.
- Pendant une tâche, « Synchroniser avec Notion » est inactif.

### 5.3 Fin d'une recherche ou d'une reprise

| État | Texte | Suite |
|---|---|---|
| `done` (`search`) | `Recherche terminée. {found} commerces gardés sur {total_zone} dans la zone ({new} nouveaux, {gone} disparus d'OSM), {analysed} sites analysés.` Les parties `sur …` et `, … disparus d'OSM` sont omises si le nombre est 0 | boutons « Voir les résultats » et « Envoyer vers Notion » |
| … avec envoi automatique | ajoute ` Notion : {created} fiches créées, {updated} mises à jour.` Voulu : ajouter le nombre de fiches en erreur [B162](../audit/BUGS.md#b162) | |
| … envoi impossible | ajoute ` Notion : envoi automatique impossible ({error}).` en rouge | |
| `done` (`pending`) | `Analyse terminée. {analysed} sites analysés.` | bouton « Voir les résultats » |
| `cancelled` | `Annulé. Ce qui a déjà été trouvé et analysé est conservé.` puis comment reprendre [B167](../audit/BUGS.md#b167) | |
| `error` | `La recherche a échoué. {message}` | |

Après chaque fin de tâche, `/api/state` est relu et la liste des Résultats est périmée. Voulu : si l'écran Résultats est affiché, il est rechargé
sans changer les filtres [B168](../audit/BUGS.md#b168).

Fin d'une synchro : message `Synchronisation Notion terminée.`, ou le message d'erreur de la tâche.

## 6. Écran Recherche

Titre « Nouvelle recherche ». Texte : « Répondez à quatre questions pour cibler la recherche : l'aperçu indique combien de commerces seront gardés
avant de lancer quoi que ce soit. »

### 6.1 Bandeau de reprise

Visible si `pending` > 0 et qu'aucune tâche ne tourne : « {n} sites n'ont pas encore été analysés (recherche annulée ou interrompue). Reprendre pour : »
puis un bouton `{zone} ({n})` par zone (`pending_by_zone`). Un clic envoie POST `/api/pending` `{"zone": nom}`.

### 6.2 Étape 1 : « Où voulez-vous prospecter ? »

Champ rempli avec `zone_defaut`. « Vérifier » ou Entrée envoie POST `/api/assist/locate` `{"zone": texte}` ; le bouton affiche « Recherche… ».

| `level` | Texte affiché | Portée choisie |
|---|---|---|
| `trop_grand` | `{label} est une région, un département ou un pays : beaucoup trop grand. Cherchez seulement autour d'un point de cette zone, ou précisez une ville.` | rayon ; « Toute la zone trouvée » inactif |
| `ville` | `{label} est une ville entière : cela peut représenter des milliers de commerces. Conseillé : un rayon autour d'un point (le centre, ou tapez une adresse précise).` | rayon |
| autre | `{label} : zone de taille raisonnable.` | rayon si `kind` = `around`, sinon toute la zone |

- Rayons : 300 m, 500 m, 1 km (choisi), 2 km, 3 km. Si `kind` = `around` et que ce n'est pas une ville : 500 m.
- Changer le texte du champ efface la vérification. Une réponse qui arrive après ce changement est ignorée [B174](../audit/BUGS.md#b174).
- Champ vide : `Indiquez une ville, un quartier ou une adresse.`

### 6.3 Étape 2 : « Quels commerces ? »

- Vingt types « Les plus demandés », dans cet ordre : `amenity=restaurant`, `amenity=cafe`, `amenity=bar`, `amenity=fast_food`, `shop=bakery`,
  `shop=butcher`, `shop=hairdresser`, `shop=beauty`, `shop=florist`, `shop=clothes`, `shop=shoes`, `shop=optician`, `shop=car_repair`,
  `craft=carpenter`, `craft=plumber`, `craft=electrician`, `office=estate_agent`, `tourism=hotel`, `tourism=guest_house`, `leisure=fitness_centre`.
  Un type inconnu du serveur n'est pas affiché.
- Puis une liste dépliable par catégorie : `{icône} {catégorie} ({n} types)`, avec « Toute la catégorie (y compris les types non listés) » et un choix
  par type. Un même type coché en haut l'est aussi dans la liste, et inversement.
- « Chercher un type » filtre les libellés sans tenir compte des majuscules, ouvre les catégories qui correspondent et cache les autres.
- « Tout décocher » vide tout.
- Compteur : `{n} type(s) + {g} catégorie(s) entière(s) choisi(s)`, accordé au nombre, ou `Aucun type choisi`.

Voulu : types et catégories cochés s'additionnent [B42](../audit/BUGS.md#b42), et aucun n'est ignoré en silence [B75](../audit/BUGS.md#b75).

### 6.4 Étape 3 : « Lesquels garder ? »

| Choix | Défaut | Champ envoyé |
|---|---|---|
| Exclure les enseignes nationales (Carrefour, Vival…) | coché | `exclude_chains` |
| Seulement ceux qui ont un téléphone | non | `require_phone` |
| Seulement ceux sans site (aucune analyse de site : très rapide) | non | `only_no_site` |
| Au maximum 50, 100, 200, 500 ou sans limite (`0`), les plus proches du centre d'abord | 200 | `max_results` |

### 6.5 Étape 4 : « Aperçu avant de lancer »

Les étapes 2 à 4 sont grisées tant que la zone n'est pas vérifiée ; 3 et 4 le sont aussi sans type choisi. « Voir l'aperçu » est inactif dans ces cas.

**Critères envoyés** à `/api/assist/preview` : `zone`, `scope` (`zone` ou `radius`), `radius_m`, `types`, `groups`, `require_phone`, `exclude_chains`,
`only_no_site`, `max_results`, `fresh` (vrai seulement après « Actualiser depuis OpenStreetMap »).

**Toute modification** d'un critère des étapes 1 à 3 efface l'aperçu et rend « Lancer la recherche » inactif. Voulu : c'est vrai aussi pendant
l'aperçu ; un résultat obtenu avec d'autres critères que ceux de l'écran ne permet pas de lancer [B62](../audit/BUGS.md#b62).

**Pendant l'aperçu** : bouton « Aperçu en cours… », « Annuler » visible, `{message} {elapsed} s`. Après 25 s : « OpenStreetMap est lent en ce moment.
Si aucun serveur ne répond, l'app utilisera les commerces déjà dans votre base. »

| Cas | Texte |
|---|---|
| début | `Préparation de l'aperçu…` ou `Actualisation depuis OpenStreetMap…` |
| annulé | `Aperçu annulé.` |
| remplacé par une autre tâche | `L'aperçu a été interrompu. Relancez-le.` |
| erreur | message de la tâche |
| autre tâche en cours | `Une autre tâche est en cours (recherche, analyse ou synchro). Attendez la fin ou annulez-la.` |

**Résultat** :

1. Trois nombres : `{found}` dans la zone, `{kept}` gardés, `{to_analyze}` sites à analyser.
2. `Retirés : …`, avec les parties non nulles séparées par des virgules : `{n} enseignes nationales`, `{n} sans téléphone`, `{n} qui ont déjà un site`,
   `{n} au-delà du maximum (les plus éloignés)`. Sinon `Aucun commerce retiré par vos critères.`
3. `{without_site} sans site`, avec si besoin `(dont {social_only} avec seulement une page Facebook / Instagram)`.
4. `Durée estimée de l'analyse : environ {minutes} min`, ou `moins d'une minute` si 0.
5. `source` = `base` : « Aperçu instantané : cette zone a déjà été téléchargée le {date}. » et le lien « Actualiser depuis OpenStreetMap ».
6. `source` = `locale` : « OpenStreetMap ne répond pas en ce moment. Aperçu fait avec les commerces déjà dans votre base (données des recherches
   précédentes). Vous pouvez lancer quand même, ou réessayer plus tard pour des données fraîches. »
7. Plus de 500 gardés : « Plus de 500 commerces : réduisez le rayon, choisissez moins de types ou baissez le maximum. » (n'empêche pas de lancer).

**Lancer** : bouton `Lancer la recherche ({kept} commerces)`, ou inactif avec `Aucun commerce à garder` si 0. Il envoie à `/api/assist/search` les
critères de l'aperçu, plus :

- `force` : « Réanalyser aussi les sites déjà vérifiés il y a moins de {reanalyse_apres_jours} jours » ;
- `auto_notion` : « Envoyer automatiquement les commerces gardés dans Notion à la fin (sans doublon, vos colonnes manuelles restent intactes) »,
  coché au départ selon `synchro_auto_apres_recherche`.

Sans aperçu valable : `Refaites l'aperçu : un critère a changé.`

### 6.6 Dernières recherches

Les 5 dernières (`searches` de `/api/state`) : Date (`started_at`), Zone, Statut, Trouvés (`found`), Nouveaux (`new`), Disparus (`gone`). Valeur absente :
`—`. Vide : `Aucune recherche pour l'instant.`

## 7. Écran Résultats

### 7.1 Filtres

| Contrôle | Paramètre | Valeur |
|---|---|---|
| Rechercher un nom ou une adresse… | `q` | texte sans espaces autour |
| Catégorie, État du site, Zone, Statut Notion, Potentiel | `cats`, `states`, `zones`, `statuses`, `potentials` | choix séparés par une barre verticale |
| Score min, max | `smin`, `smax` | nombre |
| Priorité ≥ | `pmin` | nombre |
| A un téléphone | `phone` | `1` |
| A un email | `email` | `1` |
| À relancer (7 j) | `relance_due` | `1` |
| Afficher les disparus | `show_gone` | `1` |
| Masquer les enseignes nationales (coché) | `hide_chains` | `1` ou `0`, toujours envoyé |
| Masquer « Ne pas contacter » (coché) | `hide_dnc` | `1` ou `0`, toujours envoyé |

Un filtre vide n'est pas envoyé. Leur sens est dans `queries.md`.

- Catégories et zones viennent de `/api/facets`, avec leur nombre. Au-delà de 8 choix, la liste a un champ « Filtrer… ».
- États : Cassé, Site non trouvé (à vérifier), Faible, Non vérifiable (à regarder), Correct, Non analysé.
- Statuts : À contacter, Contacté, Relancé, Intéressé, Client, Pas intéressé, Ne pas contacter, (vide). Potentiels : Fort, Moyen, Faible, (vide).
- Un changement recharge la liste après 180 ms sans autre changement. Une réponse dépassée par une plus récente est ignorée, pour le tableau
  comme pour la carte [B161](../audit/BUGS.md#b161).
- « Réinitialiser » revient aux deux cases cochées par défaut, sans autre filtre.
- **Dernière zone** : au premier affichage, puis après chaque nouvelle recherche, les filtres sont remis à zéro et réglés sur la zone de la dernière
  recherche, avec « Zone de la dernière recherche : {zone} · changez-la avec le filtre « Zone ». » Les autres tâches ne touchent pas aux filtres [B63](../audit/BUGS.md#b63).

### 7.2 Jeux de filtres

- « Enregistrer les filtres » demande `Nom de ce jeu de filtres (ex. « Restos sans site Jacquard ») :` puis envoie `{"name", "params"}` à `/api/filters`.
  Message : `Jeu de filtres enregistré.`
- Choisir un jeu l'applique : `Filtres « {nom} » chargés.` Tout nom enregistré doit pouvoir être rechargé et supprimé [B171](../audit/BUGS.md#b171).
- « Supprimer » demande `Supprimer le jeu de filtres « {nom} » ?` puis envoie `{"name", "delete": true}`.

### 7.3 Tableau

GET `/api/businesses` avec les filtres, `sort`, `dir`, `offset`, `limit=200`.

| Colonne | Clé de tri | Contenu |
|---|---|---|
| Priorité | `priority` | nombre ; rouge à partir de 75, orange à partir de 50 |
| Commerce | `name` | nom, puis adresse ou `Adresse non renseignée` |
| Catégorie | `category` | |
| État du site | `site_state` | étiquette de couleur ; vide = `Non analysé` |
| Score | `score` | nombre ou `—` |
| Potentiel | `potential` | étiquette et note |
| Statut | `notion_status` | étiquette ou `—` |
| Pourquoi | non triable | `priority_reason` |

- Tri au départ : priorité décroissante. Un clic sur la colonne active inverse le sens. Une nouvelle colonne part en décroissant, sauf Commerce et
  Catégorie (croissant).
- Bouton de suite : `Afficher {n} de plus ({affichés} / {total})`, avec n = 200 au plus.
- Au-dessus : `{total} commerce(s)`, et le nombre par état sur tout le filtre : Cassés, Sans site (à vérifier), Faibles, Non vérifiables, Corrects,
  Non analysés.
- Vide : `Aucun commerce ne correspond. Lancer une recherche`.
- Un clic sur une ligne ouvre la fiche. Voulu : aussi au clavier [B170](../audit/BUGS.md#b170).

« Exporter en CSV » ouvre `/api/export.csv` avec les filtres et le tri.

### 7.4 Carte

- Leaflet, tuiles `https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png`, zoom 19 au plus, attribution « © OpenStreetMap » avec lien vers la licence.
- Vue de départ : 45.44, 4.39, zoom 13. À chaque nouveau filtre, la carte se cadre sur les points (marge 24 px, zoom 16 au plus).
- Données : `/api/points` avec les mêmes filtres, soit `[id, lat, lon, état, priorité, nom]`. Tous les commerces du filtre, pas seulement la page.
- Regroupement par markercluster : rayon 45, ajout par lots, sans contour au survol.
- Point : cercle à bord blanc, rayon 8 si la priorité est d'au moins 75, sinon 6.
- Infobulle : `{nom}` en gras, puis `{état ou Non analysé} · priorité {n}`. Un clic ouvre la fiche.
- Sans Leaflet : `Carte indisponible (pas de connexion Internet ?)`. Le reste de l'écran marche.

| État | Légende | Clair |
|---|---|---|
| Cassé | Cassé | `#dc2626` |
| Site non trouvé (à vérifier) | Non trouvé | `#7c3aed` |
| Faible | Faible | `#d97706` |
| Correct | Correct | `#16a34a` |
| Non vérifiable (à regarder), Non analysé | Non vérifiable | `#6b7280` (thème sombre : `#9aa1ad`) |

## 8. Fiche d'un commerce

Panneau à droite, rempli par GET `/api/business?id=…`. Fermé par ✕, Échap ou un clic à côté. Contenu, dans l'ordre :

1. étiquettes : état du site, `Enseigne nationale`, `Disparu d'OSM`, `Notion : {statut}` ;
2. nom, puis `{catégorie} · {adresse}` ;
3. `Priorité {n} — {raison}`, et le score `{n} / 100` s'il existe ;
4. Potentiel (8.1), puis `Assigné à : {nom}.` et `Relancer le {date}.` s'ils existent ;
5. Fiche d'appel (8.2) ;
6. « Problèmes à mentionner » : la liste, ou `Aucun problème détecté.` Voulu pour un site non analysé : `Site pas encore analysé.` [B67](../audit/BUGS.md#b67) ;
7. pour « Site non trouvé » : « OpenStreetMap n'indique pas de site, mais le commerce peut en avoir un. Vérifier sur Google avant d'appeler. » ;
8. « Coordonnées (OSM) » : Téléphone (`tel:`), Email (`mailto:`), Site, Réseau social `(ce n'est pas un site)`, Arrive sur (si `final_url` diffère de
   `website`), Horaires, Zones, Analysé le (seulement s'il y a un site) ;
9. boutons « Fiche OpenStreetMap » (`osm_url`), « Rechercher sur Google » (`{nom} {adresse} {première zone}`, sans le rayon [B164](../audit/BUGS.md#b164)) et
   « Réanalyser le site » s'il y a un site.

« Réanalyser le site » envoie `{"osm_id"}` à `/api/reanalyze`, affiche `Analyse…`, puis recharge la fiche et la liste : `Site réanalysé.` La fiche n'est
remplacée que si elle est encore ouverte sur ce commerce [B165](../audit/BUGS.md#b165).

### 8.1 Potentiel

Liste `—`, Fort, Moyen, Faible ; note de 300 caractères au plus ; « Enregistrer » envoie `{"osm_id", "potential", "note"}` à `/api/potential`.

- `written_to_notion` vrai : `Enregistré dans Notion.`
- sinon : `Enregistré ici ; sera envoyé dans Notion à la prochaine synchronisation (fiche pas encore créée).`

Voulu : une note sur plusieurs lignes et un potentiel ajouté dans Notion sont conservés [B173](../audit/BUGS.md#b173).

### 8.2 Fiche d'appel

Trois phrases, avec un bouton « Copier le texte ».

1. `Bonjour, {nom} de {entreprise}. Nous créons des sites web pour les commerces de {zone}.` Par défaut : `[votre prénom]`, `[nom de l'entreprise]`,
   `votre quartier`. Voulu : le nom suit les Réglages sans redémarrer [B163](../audit/BUGS.md#b163), et la zone est donnée sans rayon [B164](../audit/BUGS.md#b164).
2. L'accroche :

| État du site | Accroche |
|---|---|
| Site non trouvé | `En cherchant votre {catégorie en minuscules} en ligne, nous n'avons pas trouvé de site à votre nom. Est-ce que vous en avez un ?` |
| Cassé | `En visitant votre site, nous avons remarqué que {problème 1}. Vous étiez au courant ?` |
| autre, avec problèmes | `Nous avons regardé votre site et remarqué que {problème 1}, et que {problème 2}.` (deux au plus) |
| Correct sans problème | `Nous avons regardé votre site, il est plutôt réussi : nous proposons aussi des versions modernisées, en 3D.` |
| Non analysé, Non vérifiable | voulu : une phrase neutre qui ne parle pas du contenu du site [B67](../audit/BUGS.md#b67) |

3. `Est-ce que je pourrais vous montrer en dix minutes ce que nous pourrions faire pour vous, sans engagement ?`

Le problème « Aucun site indiqué… » n'est jamais lu. Les autres sont reformulés. Aujourd'hui, la première règle dont le motif est dans la phrase
gagne ; voulu : un code par problème [B66](../audit/BUGS.md#b66).

| Ordre | Motif (sans tenir compte des majuscules) | Formule |
|---|---|---|
| 1 | `« © AAAA »` | le bas de page indique encore © AAAA |
| 2 | `pas sécurisé`, `HTTPS` | le site s'affiche « Non sécurisé » dans Chrome |
| 3 | `téléphones` | il s'affiche mal sur téléphone |
| 4 | `mentions légales` | il manque les mentions légales, qui sont obligatoires |
| 5 | `carte ni réservation` | on n'y trouve ni la carte ni la réservation en ligne |
| 6 | `lent` | il met du temps à s'ouvrir |
| 7 | `adresse gratuite` | il est sur une adresse gratuite plutôt qu'à votre nom |
| 8 | `Facebook`, `Instagram` | vous êtes surtout présent sur les réseaux sociaux, sans vrai site |
| 9 | `erreur (NNN` | le site affiche une page d'erreur |
| 10 | `n'existe plus`, `expiré` | l'adresse du site ne répond plus, le nom de domaine a peut-être expiré |
| 11 | `ne répond pas`, `injoignable` | le site ne s'ouvre pas |
| 12 | `Flash`, `cadres`, `anciennes` | il utilise une technique ancienne |
| 13 | `cliquable` | on ne peut pas vous appeler d'un simple toucher depuis un téléphone |
| 14 | `contact` | il n'y a pas de moyen simple de vous écrire |
| 15 | aucun | la phrase jusqu'au premier « : », en minuscules |

La règle 10 ne doit servir qu'au domaine disparu. Un certificat invalide et un lien mort ont besoin de leur propre formule [B66](../audit/BUGS.md#b66).

« Test de vitesse Google (mobile) » ouvre `https://pagespeed.web.dev/analysis?url={site}&form_factor=mobile`. Il est absent sans site, ou si l'adresse
contient `facebook` ou `instagram`.

## 9. Tournée terrain

Le bouton « Tournée terrain » ouvre `/tournee` dans une nouvelle fenêtre, avec les filtres et `nophone=1&sort=name&dir=asc`.

- Titre : `Tournée terrain — {total} commerce(s)`. 400 commerces au plus.
- Un groupe par rue : le début de l'adresse jusqu'à la première virgule, sans le numéro. Voulu : seuls le numéro du début et `bis`, `ter`… sont retirés
  [B76](../audit/BUGS.md#b76). Sans adresse : `Adresse non renseignée`, en dernier. Rues par ordre alphabétique, avec leur nombre.
- Par commerce : une case, le nom, `{catégorie} · {adresse}`, `{état} · priorité {n}`, le premier problème, une zone vide pour les notes.
- Carte Leaflet : un point par commerce, infobulle = nom échappé [B02](../audit/BUGS.md#b02). Cachée sans Leaflet ou sans point.
- Bouton « Imprimer ». À l'impression, le bouton disparaît et une ligne n'est jamais coupée entre deux pages.
- Vide : `Aucun commerce ne correspond aux filtres.`

## 10. Écran Emails

### 10.1 Bandeaux

- Sans nom d'expéditeur : « Indiquez votre nom (il signe vos emails) dans Réglages → Emails de prospection. »
- Mode test : « Mode test activé : tous les emails partent vers {adresse}, aucun commerce ne reçoit rien. » Sans adresse :
  `(adresse de test à renseigner dans Réglages)`.

### 10.2 Choisir et rédiger

| Choix | `mode` | Paramètres |
|---|---|---|
| Potentiel « Fort » avec un email (par défaut) | `default` | |
| Priorité très haute : au moins 95, 90 (choisi), 85, 80 | `priority` | `pmin` |
| Les résultats filtrés de l'onglet Résultats (avec un email) | `filters` | `filters` = filtres de 7.1 |

Au maximum : 5, 10 (choisi), 20, 50, 200 (`limit`), les plus prioritaires d'abord.

- **Estimation**, à l'ouverture et à chaque changement : `{n} commerce(s) avec un email. Coût estimé de rédaction avec {modèle} : environ {usd} $.`
  Sous 0,01 : `moins d'un centime`. Tarif inconnu : ` (tarif de ce modèle inconnu : estimation au tarif Haiku)`.
- Voulu : l'estimation et la rédaction utilisent exactement la même sélection [B104](../audit/BUGS.md#b104).
- « Préparer les emails » est inactif si l'estimation vaut 0. Voulu : aussi tant qu'elle n'existe pas, dont le cas « Ouvrez d'abord l'onglet Résultats
  pour choisir vos filtres. » [B68](../audit/BUGS.md#b68).
- Confirmation : `Faire rédiger {n} brouillon(s) par Claude ? Les brouillons non envoyés du lot précédent seront remplacés.`
- Fin : `{n} brouillons prêts.`, avec ` {n} erreur(s).` Voulu : la raison de chaque erreur reste affichée [B69](../audit/BUGS.md#b69).

### 10.3 Relire

Une carte par brouillon : nom, catégorie, adresse, état du site, objet, texte, pied ajouté par l'app (non modifiable), et si besoin
`⚠ À vérifier : {avertissements}`.

| Bouton | Appel | Message |
|---|---|---|
| Enregistrer | `/api/emails/draft` `{"id", "subject", "body"}` | `Brouillon enregistré.` |
| Régénérer (`Rédaction…` pendant l'appel, remis après une erreur [B166](../audit/BUGS.md#b166)) | `/api/emails/regenerate` `{"id"}` | `Nouveau brouillon rédigé.` |
| Retirer du lot | `/api/emails/remove` `{"id"}` | aucun |

Voulu : agir sur un brouillon ne touche pas au texte en cours de saisie dans les autres [B65](../audit/BUGS.md#b65).

### 10.4 Envoyer

1. « Envoyer… » enregistre tous les brouillons affichés, puis demande `/api/emails/check` `{"ids"}`. Voulu : bouton et champs bloqués pendant ce temps
   [B169](../audit/BUGS.md#b169).
2. La fenêtre « Confirmer l'envoi » affiche :
   - en mode test : « Mode test : les {n} emails partiront vers {adresse}, pas vers les commerces. » Sinon : « Envoi réel aux commerces ci-dessous. » ;
   - `{n} email(s) à envoyer, espacés de {delay_s} à {delay_s × 1,8} s (environ {m} min). Limite anti-spam : {daily_max} emails par jour.` avec
     m = plafond(plafond(n × delay_s / 60) × 1,4) ;
   - la liste `{nom} — {adresse}`, avec `→ {adresse réelle}` en mode test ;
   - `Exclus ({n}) :` puis `{nom} : {raison}`.
3. Rien ne part sans un clic sur `Envoyer {n} email(s)`, inactif si n = 0. Il envoie à `/api/emails/send` les identifiants acceptés par le contrôle et
   `"confirmed": true`. « Annuler » ferme la fenêtre.
4. Fin : `{n} email(s) envoyé(s).`, avec ` en mode test` et ` {n} échec(s).` Voulu : la liste des échecs et des exclus [B69](../audit/BUGS.md#b69).

Voulu : un bouton arrête l'envoi en cours (POST `/api/cancel`) [B64](../audit/BUGS.md#b64).

### 10.5 Historique

Colonnes : Date, Commerce, Envoyé à (étiquette `test` si besoin), Objet (texte complet au survol), Statut Notion. Vide : `Aucun email envoyé.`

« Marquer Contacté » apparaît pour un envoi réel dont la fiche existe dans Notion. Voulu : seulement si le statut est vide ou « À contacter »
[B33](../audit/BUGS.md#b33). Message : `Statut passé à « Contacté » dans Notion.`

### 10.6 Règles affichées

- Claude ne reçoit que le nom, la catégorie, la zone et la liste des problèmes trouvés par l'app.
- Sans site connu : « nous n'avons pas trouvé de site à votre nom », jamais « vous n'avez pas de site ».
- Votre nom, celui de la micro-entreprise et la phrase « STOP » sont ajoutés par l'app à chaque email.
- Juste avant l'envoi : exclusion des statuts Ne pas contacter, Pas intéressé, Client, et des commerces déjà écrits il y a moins de 30 jours.
- Après l'envoi, le Statut ne change pas tout seul : bouton « Marquer Contacté ».

Ces phrases doivent rester vraies : les corriger si `emails.md` change.

## 11. Tableau de bord

- Sous-titre : `Données Notion relues à la dernière synchronisation : {date}.` ou `Synchronisez avec Notion pour remplir ce tableau de bord.`
- Six nombres : Fiches dans Notion (`in_notion`) ; Contactés (Contacté + Relancé + Intéressé + Client + Pas intéressé) ; Intéressés ; Clients ; Taux de
  transformation (Clients / Contactés, une décimale, `—` sans contact) ; À relancer (7 jours) (`relances`).
- « Où en est le démarchage (Statut Notion) » : une barre par statut, dans l'ordre de 7.1, plus `Sans statut` s'il y en a.
- « Par associé (Assigné à) » : Associé, Fiches, Contactés, Clients. Vide : `Aucune fiche assignée dans Notion.`
- « Catégories dans Notion » : nombre de fiches, avec `{n} client(s), {n} intéressé(s)` s'il y en a.
- « Potentiel » : Fort, Moyen, Faible, Non renseigné.
- « État des sites (tous les commerces locaux) » : Cassé, Site non trouvé, Faible, Non vérifiable, Correct, Non analysé.

La barre la plus longue vaut 100 %.

## 12. Écran Notion

- Cible : `Base cible : {id} · {count} commerces en local.`, ou `La base sera créée automatiquement à la première synchronisation · {count} commerces en
  local.`, ou `Notion n'est pas encore configuré. Ouvrir les Réglages.`
- « Synchroniser avec Notion » envoie `{}` à `/api/sync`.
- « Seulement les résultats filtrés ({n}) » demande `Envoyer dans Notion uniquement les {n} commerces filtrés dans Résultats ?` puis envoie `{"filters"}`.
  Sans filtres chargés : `Ouvrez d'abord l'onglet Résultats pour choisir les filtres.`
- Bilan : créés (`created`), mis à jour (`updated`), ignorés (`unchanged + excluded`), puis `Ignorés : {unchanged} sans changement depuis la dernière
  synchronisation, {excluded} non envoyés (enseignes nationales ou disparus d'OSM). {total_notion} fiches au total dans Notion.`, avec si besoin
  ` ⚠ {n} doublons existaient déjà dans Notion (créés à la main ?).`, et la liste des erreurs (`errors`).
- Avant la première synchro : `Pas encore de synchronisation pendant cette session.`

## 13. Écran Réglages

| Carte | Lecture | Écriture |
|---|---|---|
| État de la connexion, Modifier | GET `/api/settings` : `token_present`, `token_hint`, `bot`, `database_id`, `database_url`, `database_title`, `parent_page`, `message`, `ok` | `token`, `database`, `parent_page` : seulement les champs remplis |
| Emails de prospection | GET `/api/email-settings` | `company`, `company_info`, `sender_name`, `smtp_host`, `smtp_port`, `smtp_user`, `test_address` ; `api_key` et `smtp_password` seulement si remplis |
| Mise à jour hebdomadaire | GET `/api/weekly` : `zones`, `status`, `known_zones` | `zones` (une par ligne), et `schedule` vrai ou faux selon le bouton |
| Mises à jour (GitHub) | GET `/api/update/settings` : `version`, `repo`, `read_token`, `publish_token` | `repo`, et `read_token`, `publish_token` si remplis |
| Diagnostic | GET `/api/diagnostic` | — |

- Un secret n'est jamais renvoyé à l'interface : seulement `présent`, `(enregistrée)`, `(absente)`… Le champ est vidé après l'enregistrement.
- Notion : `Réglages enregistrés.`, ou `Rien à enregistrer.` si tout est vide. « Mettre à jour les colonnes Notion » : `Colonnes ajoutées dans Notion :
  {liste}` ou `La base Notion a déjà toutes les colonnes.`
- Emails : `Réglages des emails enregistrés.` Voulu : un champ facultatif vidé est vraiment effacé [B101](../audit/BUGS.md#b101).
- **Mode test.** Le désactiver demande `Les emails partiront VRAIMENT aux commerces. Pour confirmer, tapez DESACTIVER :`. Seul le mot exact `DESACTIVER`
  envoie `{"test_mode": false, "confirm": "DESACTIVER"}`. Sinon : `Mode test conservé.` Le réactiver envoie `{"test_mode": true}` sans question.
- Hebdomadaire : « Chaque lundi à 8 h, l'app relance les zones suivies puis synchronise Notion (si le PC est allumé). » `Enregistré.` Programmer sans
  zone : `Indiquez au moins une zone suivie.`
- Diagnostic : le JSON reçu, puis `--- Journal (dernières lignes) ---` et le journal, ou `(vide)`. « Copier » : `Diagnostic copié.`
- Mises à jour : `Réglages des mises à jour enregistrés.`
- Copie refusée par le système : `Copie impossible : sélectionnez le texte à la main.`

## 14. Mise à jour de l'app

GET `/api/update` au chargement. Si `available` : boîte « Nouvelle version {latest} ».

- `frozen` faux : `Version Python : récupérez la nouvelle version avec « git pull ».`
- Sinon : `Installer la version {latest} ? L'app va se fermer et se relancer toute seule. Vos réglages et vos données sont conservés.` Puis POST
  `/api/update/install`, bouton `Téléchargement…`, et la page est remplacée par `Mise à jour en cours… l'app va se relancer dans quelques secondes.`

Aujourd'hui, une erreur de vérification (champ `error`) est ignorée. Voulu : la montrer dans Réglages, carte « Mises à jour (GitHub) » [B88](../audit/BUGS.md#b88).

## 15. À ne pas porter

`#btn-search`, le bouton « Continuer quand même » avec l'état `confirm` et la route `/api/search`, `window.APP.groups`, le niveau `trop_grand_zone`.

## 16. Tests

`tests/audit/test_front.py` charge la page servie par l'app et exécute ses scripts dans node, avec un DOM réduit et une horloge simulée. Il est ignoré si
node est absent. Il pourra viser la version Rust en changeant l'adresse du serveur, si le HTML et les identifiants restent les mêmes.
