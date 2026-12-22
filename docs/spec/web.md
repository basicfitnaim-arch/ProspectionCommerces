# Module `web` : serveur HTTP local

## Rôle

Sert l'interface (deux pages HTML, fichiers statiques) et l'API JSON utilisée par le front. Écoute seulement sur `127.0.0.1`.
Ne contient presque pas de logique métier : lit les paramètres, appelle les autres modules, met en forme la réponse.

Dépendances : `config`, `db`, `jobs`, `osm`, `sync`, `notion`, `categories`, `assistant`, `maintenance`, `emails`, `updater`.
Le démarrage du serveur et le choix du port sont dans `docs/spec/app.md`.

## Création de l'application

`create_app(db, auto_resume)` :

1. Ouvre la base si aucune n'est donnée, crée le gestionnaire de tâches (une seule tâche à la fois, voir `jobs.md`).
2. Prend les recherches restées à l'état `en cours` et les passe à `interrompue`, message `app fermée pendant la recherche`.
   Voulu : ne pas toucher à une recherche menée par un autre processus vivant (tâche hebdo) [B112](../audit/BUGS.md#b112).
3. Si `auto_resume` est vrai, qu'il y avait au moins une recherche interrompue et qu'il reste des sites en attente d'analyse :
   lance la tâche `pending` (toutes zones).

État en mémoire du processus : heure du dernier `/api/ping` (0 au départ), cache de `/api/update` (1 heure).

## Règles communes

### `protect` : contrôle avant chaque requête

Comportement actuel, pour les seules requêtes `POST` (y compris vers une adresse inconnue) :

1. En-tête `Origin` présent et non vide, et sa partie `hôte:port` différente de l'en-tête `Host` (comparaison exacte) → **403**.
2. Type du corps différent de `application/json` (ou `application/…+json`) → **415**.

Aucun contrôle sur les autres méthodes, ni sur `Host`.

**Comportement voulu en Rust**, pour toutes les requêtes, dans cet ordre :

1. `Host` doit être exactement `127.0.0.1:<port>` ou `localhost:<port>` (port réel du serveur). Sinon 403. C'est la
   seule défense contre le rebinding DNS : l'attaquant contrôle à la fois `Host` et `Origin`, qui sont égaux [B01](../audit/BUGS.md#b01).
   Ne comptez pas sur `Sec-Fetch-Site` pour cela : Edge ne l'envoie pas dans ce scénario.
2. Si `Origin` est présent : il doit être `http://` suivi d'un des deux hôtes ci-dessus. `null` est refusé. Sinon 403.
3. `Sec-Fetch-Site` présent et égal à `cross-site` ou `same-site`, sur une adresse `/api/…` → 403. Cela bloque aussi les `GET` coûteux
   déclenchés par une autre page (diagnostic, test Notion).
4. `POST` : `Content-Type` obligatoirement `application/json`, sinon 415.
5. Toutes les réponses portent `X-Frame-Options: DENY` et une `Content-Security-Policy` avec `frame-ancestors 'none'` [B70](../audit/BUGS.md#b70),
   et des scripts limités à l'app (une fois Leaflet embarqué).
6. Jamais d'en-tête `Access-Control-*`.

### Méthodes et erreurs

| Cas | Code actuel | Corps actuel |
|---|---|---|
| Origine refusée | 403 | page HTML de Flask |
| Corps non JSON | 415 | page HTML |
| Adresse inconnue | 404 | page HTML |
| Méthode non prévue | 405, avec `Allow` | page HTML |
| Exception non prévue | 500 | page HTML |
| Erreur prévue | voir chaque route | `{"error": "<message>"}` |

Le front affiche `error` s'il existe, sinon `Erreur <code>`. **Voulu** : toute erreur d'une adresse `/api/…` est en JSON avec un
`error` en français. Aucune valeur envoyée par le client ne doit donner un 500 [B71](../audit/BUGS.md#b71).

`HEAD` est accepté partout où `GET` l'est. `OPTIONS` répond 200 avec `Allow`, sans en-tête CORS.

### Lecture du corps JSON

- Corps illisible, vide, `null`, `false`, `0`, `""` ou `[]` → traité comme `{}`. Attention : un corps abîmé envoyé à `/api/sync` lance donc une
  synchronisation complète. **Voulu** : corps illisible ou autre qu'un objet → 400 `Requête illisible.`
- **Voulu** : chaque champ a un type strict. Mauvais type, `NaN`, infini, nombre hors bornes → 400 avec un message. Aujourd'hui :
  500 dans la plupart des cas, et un texte à la place d'une liste est lu lettre par lettre (`{"ids": "12"}` désigne les
  brouillons 1 et 2, `{"zones": "Lyon"}` enregistre `L`, `y`, `o`, `n`) [B71](../audit/BUGS.md#b71).

### Réponses JSON

UTF-8 sans échappement des accents, séparateurs compacts, un saut de ligne à la fin. Les clés sortent triées par ordre alphabétique ; le front
n'en dépend pas. Type `application/json`. Pas d'en-tête de cache. Les fichiers `/static/…` ont `Cache-Control: no-cache`, `ETag` et `Last-Modified`.

« Vérité » d'un champ : `bool(x)` au sens de Python, donc le texte `"false"` vaut vrai. Le front envoie de vrais booléens : en Rust,
n'acceptez que `true` et `false`.

## Tableau des routes

45 routes, plus les fichiers statiques. « Tâche » : la route lance une tâche de fond et répond tout de suite ; le suivi se fait par `/api/job`.

| Méthode | Adresse | Rôle | Effets de bord |
|---|---|---|---|
| GET | `/` | page de l'app | — |
| GET | `/tournee` | feuille de route imprimable | — |
| GET | `/static/<fichier>` | fichiers du front | — |
| GET | `/api/ping` | signal de vie | note l'heure |
| GET | `/api/state` | état général | — |
| GET | `/api/job` | tâche en cours ou dernière tâche | — |
| POST | `/api/cancel` | annule la tâche | tâche |
| POST | `/api/search` | recherche par catégories (ancienne) | tâche `search` |
| POST | `/api/pending` | analyse les sites en attente | tâche `pending` |
| GET | `/api/assist/types` | types de commerces | — |
| POST | `/api/assist/locate` | vérifie une zone | Nominatim, cache de géocodage |
| POST | `/api/assist/preview` | aperçu d'une recherche | tâche `preview` |
| POST | `/api/assist/search` | lance la recherche | `config.json`, tâche `search` |
| GET | `/api/businesses` | page de résultats | — |
| GET | `/api/points` | points de la carte | — |
| GET | `/api/facets` | valeurs des filtres | — |
| GET | `/api/business` | fiche d'un commerce | — |
| GET | `/api/export.csv` | export | — |
| GET | `/api/filters` | jeux de filtres enregistrés | — |
| POST | `/api/filters` | enregistre ou supprime un jeu | base |
| POST | `/api/potential` | potentiel et note | base, Notion |
| GET | `/api/dashboard` | tableau de bord | — |
| POST | `/api/notion/columns` | ajoute les colonnes manquantes | Notion |
| GET | `/api/diagnostic` | diagnostic | Notion, Overpass, `schtasks` |
| GET | `/api/weekly` | zones suivies, tâche planifiée | `schtasks` (lecture) |
| POST | `/api/weekly` | modifie zones et planification | `config.json`, `schtasks` |
| GET | `/api/email-settings` | réglages des emails | — |
| POST | `/api/email-settings` | modifie ces réglages | `config.json`, `.env` |
| GET | `/api/emails/estimate` | nombre et coût des brouillons | — |
| POST | `/api/emails/prepare` | fait rédiger les brouillons | tâche `emails`, API Claude (payant) |
| GET | `/api/emails/drafts` | brouillons à relire | — |
| POST | `/api/emails/draft` | modifie un brouillon | base |
| POST | `/api/emails/regenerate` | fait réécrire un brouillon | API Claude (payant), base |
| POST | `/api/emails/remove` | retire un brouillon | base |
| POST | `/api/emails/check` | contrôle avant envoi | Notion (lecture) |
| POST | `/api/emails/send` | envoie | tâche `send`, SMTP, Notion, base |
| GET | `/api/emails/history` | emails envoyés | — |
| POST | `/api/emails/contacted` | passe à « Contacté » | Notion, base |
| GET | `/api/update` | nouvelle version ? | GitHub, une fois par heure |
| GET | `/api/update/settings` | réglages des mises à jour | — |
| POST | `/api/update/settings` | modifie ces réglages | `config.json`, `.env` |
| POST | `/api/update/install` | installe la mise à jour | téléchargement, script, arrêt de l'app |
| POST | `/api/reanalyze` | réanalyse un commerce | site du commerce, base |
| POST | `/api/sync` | synchronise avec Notion | tâche `sync`, Notion |
| GET | `/api/settings` | connexion Notion | Notion (lecture) |
| POST | `/api/settings` | modifie la connexion Notion | `config.json`, `.env`, Notion (lecture) |

`/api/ping` est aussi appelé par le lanceur (voir `app.md`). Aucun `GET` ne modifie de données.

Réponse 409 commune aux routes qui lancent une tâche :
`{"error": "Une tâche est déjà en cours. Attendez la fin ou annulez-la."}`

## Pages HTML

### GET `/`

Variables du modèle `index.html` :

| Variable | Valeur |
|---|---|
| `groups` | liste de `{key, label, icon}` des 8 catégories |
| `cfg` | `config.json` complété par les valeurs par défaut. Utilisés : `zone_defaut`, `synchro_auto_apres_recherche`, `reanalyse_apres_jours`, `delai_entre_sites_s` |
| `sender` | `{name: EXPEDITEUR_NOM, company: entreprise_nom}`, vides si absents |
| `version` | version de l'app |

`groups` et `sender` sont injectés dans `window.APP` en JSON sûr pour un script (`<`, `>`, `&`, `'` échappés). Le reste est échappé en HTML.

### GET `/tournee`

Paramètres : filtres et tri de `docs/spec/queries.md`. Le front envoie les filtres de l'onglet Résultats plus `nophone=1&sort=name&dir=asc`.

1. Prend les 400 premiers commerces dans l'ordre du tri. Pas de message s'il y en a plus, le titre compte ceux qui sont affichés.
2. Regroupe par rue. Actuellement : texte de l'adresse avant la première virgule, dont on retire tous les mots commençant par un chiffre.
   **Voulu** : retirer seulement le numéro en tête (`12`, `12 bis`, `12B`, `10-12`), pas les nombres du nom de la rue [B76](../audit/BUGS.md#b76).
   Rue vide → `Adresse non renseignée`.
3. Trie les rues par nom en minuscules, `Adresse non renseignée` en dernier. Dans une rue, l'ordre du tri est gardé.
4. Donne à la carte `[lat, lon, nom]` pour les commerces qui ont une latitude.

Page : titre `Tournée terrain — N commerce(s)`, puis par rue un `<h2>` avec le nombre et un tableau : case à cocher, nom, catégorie et adresse,
état du site (`Non analysé` si vide), priorité, premier problème, zone de notes. Sans résultat : `Aucun commerce ne correspond aux filtres.`

**Voulu** : le nom affiché dans l'infobulle de la carte est du texte, jamais du HTML [B02](../audit/BUGS.md#b02).

## État et tâches

### GET `/api/ping`

`{"app":"ProspectionCommerces","version":"1.1"}`. Note l'heure de l'appel. Le front l'appelle au chargement puis toutes les 15 s.

### GET `/api/state`

```json
{"count": 2, "job": null, "last_zone": "Saint-Étienne", "notion_database_id": "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0",
 "notion_ready": true, "pending": 0, "pending_by_zone": [],
 "searches": [{"id": 1, "zone": "Saint-Étienne", "groups": "[\"shop=bakery\"]", "started_at": "2026-12-21T15:45:33+00:00",
   "finished_at": "2026-12-21T15:45:33+00:00", "status": "terminée", "found": 2, "new": 2, "gone": 0, "message": ""}]}
```

| Champ | Valeur |
|---|---|
| `count` | nombre de commerces en base, disparus compris |
| `job` | comme `/api/job` |
| `notion_ready` | jeton présent **et** (identifiant de base **ou** page parente) |
| `notion_database_id` | `config.json`, `""` si absent |
| `pending`, `pending_by_zone` | sites en attente d'analyse ; paires `[zone, nombre]` |
| `last_zone` | zone de la dernière recherche `terminée` si elle contient des commerces, sinon `null` |
| `searches` | 5 dernières. `groups` est un texte JSON |

### GET `/api/job`

`null` si aucune tâche depuis le démarrage. Sinon la tâche en cours ou la dernière finie :

```json
{"kind": "search", "status": "done", "phase": "priorite", "message": "Terminé : 2 commerces, 1 sites analysés.",
 "done": 1, "total": 1, "elapsed": 0, "log": ["17:45:33  Recherche des commerces dans OpenStreetMap…"],
 "result": {"found": 2, "total_zone": 2, "new": 2, "gone": 0, "analysed": 1, "zone_name": "Saint-Étienne",
   "removed": {"enseignes": 0, "sans_telephone": 0, "ont_un_site": 0, "au_dela_du_maximum": 0}}}
```

- `kind` : `search`, `pending`, `preview`, `emails`, `send`, `sync`.
- `status` : `running`, `done`, `cancelled`, `error`, `confirm` (seulement `/api/search`).
- `log` : 60 dernières lignes, `HH:MM:SS` + deux espaces + texte, heure locale.
- `elapsed` : secondes entières depuis le début, continue d'augmenter après la fin.
- `result` : selon la tâche.

| Tâche | `result` |
|---|---|
| `preview` | `found`, `kept`, `removed`, `to_analyze`, `without_site`, `social_only`, `minutes`, `zone`, `zone_name`, `source` (`osm`, `base`, `locale`), `source_date`, `source_error` |
| `search` (assistant) | ci-dessus, plus `notion` si l'envoi automatique est demandé |
| `search` (ancienne) | `zone` (objet), `found`, `new`, `gone`, `analysed` ; à l'état `confirm` : `count`, `minutes`, `zone_name`, `groups` |
| `pending` | `analysed` |
| `emails` | `batch`, `drafts`, `skipped_no_email`, `errors` |
| `send` | `sent`, `failed`, `excluded`, `test_mode` |
| `sync` | `created`, `updated`, `unchanged`, `excluded`, `errors`, `total_notion`, `duplicates_existing`, `cancelled` |

### POST `/api/cancel`

Aucun paramètre. Si une tâche tourne : demande l'arrêt et affiche `Annulation demandée… (fin de l'étape en cours)`. Répond toujours
`{"ok": true}`, sans attendre l'arrêt.

### POST `/api/pending`

| Paramètre | Type | Défaut |
|---|---|---|
| `zone` | texte ou `null` | toutes les zones ; `""` = toutes |

400 `Aucun site en attente d'analyse.` ; 409 ; sinon `{"ok": true}`.

### POST `/api/search`

Ancienne recherche. L'interface ne l'appelle plus que pour confirmer une tâche à l'état `confirm`, état que seule cette route peut produire.
Le réglage `seuil_confirmation` (3000) n'agit donc jamais dans l'interface actuelle. **À ne pas reprendre** en Rust, sauf décision contraire ;
la tâche hebdo utilise la même recherche par l'intérieur.

| Paramètre | Type | Défaut |
|---|---|---|
| `zone` | texte | espaces retirés autour |
| `groups` | liste | clés inconnues ignorées |
| `force` | booléen | faux : réanalyse les sites récents |
| `confirmed` | booléen | faux : saute la question sur la taille |

400 `Indiquez une ville ou un quartier.` puis `Cochez au moins une catégorie.` ; 409 ; sinon `{"ok": true}`.

## Assistant de recherche

### GET `/api/assist/types`

Liste des 8 catégories, chacune avec ses types triés par libellé :
`[{"key": "boutiques", "label": "Boutiques", "icon": "🛍️", "types": [{"tag": "shop=fashion_accessories", "label": "Accessoires de mode"}, …]}, …]`.
185 types au total (73, 8, 37, 7, 19, 23, 7, 11).

### POST `/api/assist/locate`

`{"zone": "Saint-Étienne"}`. Zone vide : 400 `Indiquez une ville, un quartier ou une adresse.` Erreur de géocodage : 400 avec le message
d'`osm.md`. Réponse :

```json
{"kind": "area", "area_id": 3600117671, "label": "Saint-Étienne, Loire, France", "lat": 45.4401, "lon": 4.3873,
 "rank": 16, "type": "city", "bbox": [45.37, 45.47, 4.24, 4.48], "level": "ville"}
```

`area_id` et `bbox` peuvent manquer. `level` : `trop_grand`, `ville` ou `petit` (voir `assistant.md`).

### Paramètres communs à `preview` et `search`

| Paramètre | Type | Défaut | Règle actuelle | Voulu |
|---|---|---|---|---|
| `zone` | texte | `""` | espaces retirés, coupé à 150 caractères | idem, 400 au-delà |
| `scope` | texte | `zone` | `radius` ou, pour toute autre valeur, `zone` | 400 si inconnu |
| `radius_m` | entier | 1000 | absent, `0`, `""` ou `null` → 1000. Converti en entier (`500.7` → 500, `"500"` → 500). Ramené entre 100 et 5000 plus loin, seulement si `scope` = `radius` | entier entre 100 et 5000 |
| `groups` | liste | `[]` | clés inconnues ignorées | idem |
| `types` | liste | `[]` | éléments non texte ignorés, **60 premiers gardés sans avertir** [B75](../audit/BUGS.md#b75) ; un type inconnu passe ici, il est ignoré plus loin | tous gardés, ou 400 |
| `require_phone` | booléen | faux | vérité | booléen strict |
| `exclude_chains` | booléen | **vrai** | vrai sauf si exactement `false` | idem |
| `only_no_site` | booléen | faux | vérité | booléen strict |
| `max_results` | entier | 0 | 0 = pas de limite. Un nombre négatif est accepté et retire des commerces en fin de liste | entier ≥ 0 |
| `auto_notion` | booléen | faux | vérité | booléen strict |
| `fresh` | booléen | faux | vrai = ne pas utiliser la base locale | booléen strict |

### POST `/api/assist/preview`

400 `Indiquez une zone.` puis `Choisissez au moins un type de commerce.` (ni type ni catégorie) ; 409 ; sinon `{"ok": true}`, tâche `preview`.

### POST `/api/assist/search`

Mêmes paramètres plus `force` (booléen, faux). 400 `Zone et types de commerces requis.` ; 409 ; sinon `{"ok": true}`, tâche `search`.
Si `auto_notion` diffère du réglage `synchro_auto_apres_recherche`, il est enregistré dans `config.json`, même quand la réponse est ensuite 409.

## Résultats

Filtres (`q`, `states`, `cats`, `groups`, `statuses`, `potentials`, `zones`, `smin`, `smax`, `pmin`, `phone`, `email`, `nophone`, `hide_chains`,
`hide_dnc`, `show_gone`, `relance_due`, `in_notion`, `ids`) et tri (`sort`, `dir`) : voir `queries.md`. Sans paramètre, les enseignes, les
« Ne pas contacter » et les disparus sont masqués.

### GET `/api/businesses`

| Paramètre | Défaut | Bornes |
|---|---|---|
| `limit` | 200 | ramené entre 1 et 1000 |
| `offset` | 0 | ramené à 0 si négatif |

Un des deux illisible → les deux reprennent leur défaut. Un `offset`, `smin`, `smax` ou `pmin` trop grand pour SQLite donne 500 [B71](../audit/BUGS.md#b71).

`{"total": 2, "states": {"Cassé": 1, "Site non trouvé (à vérifier)": 1}, "rows": [ … ]}`. `total` et `states` portent sur tout le résultat filtré.
Une ligne :

```json
{"osm_id": "node/2", "name": "Au Bon Pain", "category": "Boulangerie", "category_group": "boutiques", "address": "",
 "phone": "+33 4 77 00 00 00", "email": "", "website": "http://…/", "site_state": "Cassé", "score": 0, "priority": 100,
 "priority_reason": "Site cassé (ne répond pas) · téléphone dispo", "problems": [], "is_chain": false, "gone": false,
 "lat": 45.441, "lon": 4.388, "notion_status": null, "notion_relance": null, "notion_page_id": null,
 "potential": null, "potential_note": null, "osm_url": "https://www.openstreetmap.org/node/2"}
```

`problems` est toujours vide dans cette liste, car la colonne n'est pas lue ; la fiche et l'export la donnent.

### GET `/api/points`

Mêmes filtres, sans pagination ni tri. Liste de `[osm_id, lat, lon, site_state, priority, name]`, coordonnées arrondies à 6 décimales, commerces
sans latitude exclus. Exemple : `[["node/1",45.44,4.387,"Site non trouvé (à vérifier)",78,"Boulangerie Untel"]]`.

### GET `/api/facets`

`{"categories": [["Boulangerie", 2]], "zones": [["Saint-Étienne", 2]], "statuses": []}`. Voir `db.md`.

### GET `/api/business?id=node/2`

404 `Commerce inconnu.` Sinon toutes les colonnes de `businesses` (`problems` en liste, `is_chain` et `gone` en booléens), plus `osm_url` et `zones` (liste).
La lecture des zones doit passer par le verrou de la base [B146](../audit/BUGS.md#b146).

### GET `/api/export.csv`

Mêmes filtres et même tri, sans limite. En-têtes : `Content-Type: text/csv; charset=utf-8` (aujourd'hui `charset` est écrit deux fois),
`Content-Disposition: attachment; filename="prospection-AAAA-MM-JJ.csv"`, date locale.

Format : BOM UTF-8, séparateur `;`, fins de ligne `\r\n`, guillemets doubles seulement si la valeur contient `;`, `"`, `\r` ou `\n` ; `"` doublé. Valeur nulle → vide.
Colonnes dans l'ordre :

| Titre | Champ | Titre | Champ |
|---|---|---|---|
| Nom | `name` | Priorité | `priority` |
| Catégorie | `category` | Pourquoi | `priority_reason` |
| Adresse | `address` | Statut Notion | `notion_status` |
| Téléphone | `phone` | Potentiel | `potential` |
| Email | `email` | Note potentiel | `potential_note` |
| Site | `website` | Relancer le | `notion_relance` |
| État du site | `site_state` | Problèmes | `problems`, joints par ` \| ` |
| Score | `score` | Lien OSM | `osm_url` |

**Voulu** : une valeur textuelle qui commence par `=`, `+`, `-`, `@`, tabulation ou retour chariot est précédée d'une apostrophe `'` [B72](../audit/BUGS.md#b72).
Exception : la colonne Téléphone, si elle ne contient que des chiffres, espaces, `.`, `-`, `/`, `(`, `)` et un `+` initial.

### GET et POST `/api/filters`

GET : `[{"name": "Mes filtres", "params": {"q": "pain", "hide_chains": "1"}, "saved_at": "2026-12-21T15:45:33+00:00"}]`, triés par nom.

POST, réponse : la nouvelle liste complète.

| Paramètre | Règle |
|---|---|
| `name` | espaces retirés, coupé à 80 caractères. Vide : 400 `Donnez un nom au jeu de filtres.` |
| `delete` | vrai : supprime ce nom, sans erreur s'il n'existe pas |
| `params` | objet. Remplace un jeu du même nom. Aujourd'hui tout type est accepté ; voulu : objet seulement |

### POST `/api/potential`

| Paramètre | Règle |
|---|---|
| `osm_id` | texte. Inconnu : 404 `Commerce inconnu.` |
| `potential` | `Fort`, `Moyen`, `Faible`, ou vide/absent = effacer. Autre : 400 `Potentiel inconnu.` |
| `note` | texte, espaces retirés, coupé à 2000 caractères. Vide = effacer |

Les deux champs sont toujours écrits : en omettre un l'efface. Erreur Notion : 502 `Potentiel non enregistré : <message Notion>`, rien n'est écrit
localement. Réponse : `{"ok": true, "potential": "Fort", "note": "À rappeler", "written_to_notion": false}`. Voir `sync.md`.

### GET `/api/dashboard`

```json
{"in_notion": 2, "statuses": {"(vide)": 2}, "assigned": [["Personne", 2, null, null]], "categories": [["Boulangerie", 2, null, null]],
 "states": {"Cassé": 1, "Site non trouvé (à vérifier)": 1}, "potentials": {"(vide)": 1, "Fort": 1}, "relances": 0,
 "last_sync": "2026-12-21T15:45:33+00:00"}
```

`assigned` : `[personne, fiches, contactées, clients]`. `categories` : `[catégorie, fiches, clients, intéressés]`, 12 au plus. Un total vaut `null`
quand aucun statut n'est renseigné ; voulu : `0`. Voir `db.md`.

### POST `/api/reanalyze`

`{"osm_id": "node/2"}`. Fait dans la requête, sans tâche de fond. Refusé si une tâche tourne : 409 `Une tâche est en cours, réessayez après.`
Inconnu : 404 `Commerce inconnu.` Réponse : la ligne complète et `osm_url`, sans `zones`.

## Notion

### POST `/api/sync`

| Paramètre | Règle |
|---|---|
| `filters` | absent ou `null` : tous les commerces. Objet : seulement ceux qui correspondent |

Base vide : 400 `Aucun commerce en base : lancez d'abord une recherche.` Filtre sans résultat : 400 `Aucun commerce ne correspond aux filtres.`
409 ; sinon `{"ok": true}`, tâche `sync`. `{"filters": {}}` applique les filtres par défaut, donc sans enseignes ni disparus.

Déroulement de la tâche : phase `notion` ; jeton absent → erreur `Aucun token Notion. Allez dans Réglages pour le renseigner.` ; progression
`Envoi vers Notion : <nom>` ; fin `Synchronisation terminée : <créés> créés, <maj> mis à jour, <inchangés + exclus> ignorés.` ; état `cancelled` si
annulée ; erreur Notion → état `error` avec le message lisible.

### POST `/api/notion/columns`

Sans paramètre. 400 `Aucun token Notion.`, 400 `Aucune base Notion configurée.`, 400 avec le message Notion. Sinon `{"added": ["Note potentiel"]}`.

### GET et POST `/api/settings`

GET : teste la connexion Notion à chaque appel (aucun cache, jusqu'à 5 essais).

```json
{"token_present": true, "token_hint": "ntn_…9Zq1", "bot": "Prospection", "parent_page": "",
 "database_id": "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0", "database_title": "Prospection commerces",
 "database_url": "https://www.notion.so/…", "rows": null, "ok": true, "message": "Connexion OK : la base est accessible."}
```

`token_hint` : 4 premiers caractères, `…`, 4 derniers ; vide si le jeton a 12 caractères ou moins. `rows` vaut toujours `null`. Messages : voir `sync.md`.

POST, réponse : comme GET après enregistrement.

| Paramètre | Règle | Erreur 400 |
|---|---|---|
| `token` | ignoré si vide. Commence par `ntn_` ou `secret_`, 30 caractères au moins | `Ce token ne ressemble pas à un token Notion (il commence par « ntn_ » ou « secret_ »).` |
| `parent_page` | `null` ou absent : inchangé. `""` : efface. Sinon adresse ou identifiant | `Adresse de page Notion non reconnue.` |
| `database` | idem | `Adresse de base Notion non reconnue.` |

**Voulu** : tout vérifier, puis tout écrire en une fois. Aujourd'hui le jeton est déjà remplacé quand la page est refusée [B73](../audit/BUGS.md#b73).

## Entretien

### GET `/api/diagnostic`

Appelle Notion, le serveur Overpass et `schtasks`. Peut durer plusieurs dizaines de secondes. Contenu : voir `maintenance.md`.
`{"app", "python", "systeme", "dossier", "base": {"taille_mo", "commerces", "avec_site", "en_attente"}, "dernieres_recherches": [{"zone", "status", "found", "started_at"}], "overpass", "notion": {"ok", "message", "base"}, "planification", "journal"}`

### GET et POST `/api/weekly`

GET : `{"zones": [], "status": "non programmée", "known_zones": ["Saint-Étienne"]}`. POST : `{"zones": […], "status": "…"}`.

| Paramètre | Règle |
|---|---|
| `zones` | si présent, remplace la liste. Éléments non texte ou vides retirés, espaces retirés, **20 premières gardées sans avertir** [B75](../audit/BUGS.md#b75) |
| `schedule` | si présent : vrai programme, faux supprime la tâche Windows. Échec : 400 avec le message, zones déjà enregistrées |

### GET `/api/update`

`{"current": "1.1", "available": false, "configured": false, "frozen": false}`, plus `latest`, `notes`, `asset_api_url` ou `error` (voir `updater.md`).
Gardé 1 heure en mémoire, erreurs comprises ; vidé quand les réglages de mise à jour changent.

### GET et POST `/api/update/settings`

`{"repo": "https://github.com/compte/depot", "read_token": false, "publish_token": false, "version": "1.1"}` : les jetons sont de simples booléens.

| Paramètre | Règle | Erreur 400 |
|---|---|---|
| `repo` | si présent, remplace. `""` efface. Doit être reconnu par `updater` | `Adresse de dépôt non reconnue (ex. https://github.com/compte/depot).` |
| `read_token`, `publish_token` | ignorés si vides. Commencent par `github_pat_` ou `ghp_` | `Ce token ne ressemble pas à un token GitHub (github_pat_… ou ghp_…).` |

**Voulu** : ne rien enregistrer en cas d'erreur [B87](../audit/BUGS.md#b87).

### POST `/api/update/install`

Refait la vérification, télécharge, lance le script, répond `{"ok": true, "version": "1.2"}`, puis arrête le processus 1,5 s plus tard.
Erreur prévue : 400 avec son message ; autre erreur : 502 `Téléchargement impossible : <type>`.
**Voulu** : 409 si une tâche tourne [B18](../audit/BUGS.md#b18), et arrêt propre (voir `app.md`).

## Emails

La logique (contrôles, plafond, message) est dans `emails.md`. Ici : les routes.

### GET et POST `/api/email-settings`

```json
{"company": "Atelier Exemple", "company_info": "", "sender_name": "Testeur", "smtp_host": "smtp.gmail.com", "smtp_port": 587,
 "smtp_user": "expediteur@exemple.test", "smtp_password_set": true, "api_key_set": true, "model": "claude-haiku-5-5",
 "test_mode": true, "test_address": "boite-test@exemple.test", "delay_s": 20.0, "daily_max": 40, "footer": "--\nTesteur\n…"}
```

Ni le mot de passe ni la clé ne sont renvoyés. POST, réponse : idem après enregistrement.

| Paramètre | Écrit dans | Règle actuelle |
|---|---|---|
| `company` | `config.json` `entreprise_nom` | si présent. Espaces retirés, 200 caractères. `""` efface |
| `company_info` | `config.json` `entreprise_coordonnees` | idem |
| `sender_name` | `.env` `EXPEDITEUR_NOM` | ignoré si `""` ou `null` |
| `smtp_host` | `.env` `SMTP_HOTE` | idem |
| `smtp_port` | `.env` `SMTP_PORT` | idem. Chiffres seulement, sinon 400 `Le port SMTP doit être un nombre (587 ou 465).` |
| `smtp_user` | `.env` `SMTP_ADRESSE` | ignoré si vide |
| `smtp_password` | `.env` `SMTP_MOT_DE_PASSE` | idem |
| `api_key` | `.env` `ANTHROPIC_API_KEY` | idem. Commence par `sk-ant-`, sinon 400 `Cette clé ne ressemble pas à une clé API Anthropic (elle commence par « sk-ant- »).` |
| `test_address` | `.env` `EMAIL_ADRESSE_TEST` | ignoré si vide |
| `test_mode` | `.env` `EMAIL_MODE_TEST` (`1` ou `0`) | faux exige `"confirm": "DESACTIVER"` exactement, sinon 400 `Confirmation manquante pour désactiver le mode test.` |

**Voulu** :

- tout vérifier avant d'écrire quoi que ce soit [B73](../audit/BUGS.md#b73) ;
- port entier entre 1 et 65535. Aujourd'hui `0`, `99999` et `²` passent, et `²` met en erreur 500 toutes les routes d'emails [B74](../audit/BUGS.md#b74) ;
- vider un champ non secret l'efface vraiment [B101](../audit/BUGS.md#b101) ;
- refuser tout caractère de contrôle ou séparateur de ligne Unicode dans une valeur [B159](../audit/BUGS.md#b159).

### Choix des commerces (`estimate` et `prepare`)

| Mode | Filtres |
|---|---|
| `default`, inconnu, ou absent sans `filters` | potentiel `Fort`, sans enseignes, sans « Ne pas contacter » |
| `priority` | priorité ≥ `pmin` (défaut 90, ramené entre 0 et 100), sans enseignes, sans « Ne pas contacter » |
| `filters`, ou absent avec `filters` non vide | ceux des Résultats |

Dans tous les cas : seulement avec un email, tri par priorité décroissante, `limit` premiers (0, négatif ou absent = tous).
En JSON, `pmin` = `0` (nombre) est pris pour absent et devient 90, alors que `"0"` donne 0. Voulu : 0 partout.

### GET `/api/emails/estimate`

Paramètres d'URL : `use` (le mode), `limit`, `pmin`, et les filtres pour `use=filters`.
`{"emails": 1, "model": "claude-haiku-5-5", "known_price": true, "usd": 0.0004, "per_email_usd": 0.00039}`.

`pmin` sert à deux choses : seuil du mode `priority` et filtre « Priorité ≥ » des Résultats. La route le retire toujours des filtres, et le front
l'écrase par le seuil. L'estimation du mode `filters` ignore donc le filtre de priorité [B104](../audit/BUGS.md#b104). **Voulu** : même sélection que `prepare` ;
le plus simple est une estimation en POST avec le même corps.

### POST `/api/emails/prepare`

Corps : `{"mode": "default", "pmin": "90", "limit": "10", "filters": {…}}`. Dans l'ordre :

- 400 `Aucun commerce avec un email ne correspond à cette sélection.`
- 400 `<n> commerces : préparez au plus 200 emails à la fois (affinez les filtres).` au-delà de 200
- 400 `Aucune clé API Anthropic : renseignez-la dans Réglages → Emails.`
- 409
- `{"ok": true, "count": 1}`, tâche `emails` : `Rédaction pour <nom>…`, puis `<n> brouillons prêts à relire.`

### GET `/api/emails/drafts`

`{"drafts": [ … ], "footer": "…"}`, brouillons à l'état `brouillon`, par numéro. Un brouillon :

```json
{"id": 1, "batch": 1, "osm_id": "node/1", "to_email": "contact@untel.test", "subject": "Votre site internet", "body": "Bonjour,\n…",
 "warnings": [], "status": "brouillon", "created_at": "2026-12-21T15:45:33+00:00", "sent_at": null, "sent_to": null, "sent_text": null,
 "test_mode": null, "name": "Boulangerie Untel", "category": "Boulangerie", "site_state": "Site non trouvé (à vérifier)", "notion_status": null}
```

### POST `/api/emails/draft`

`{"id": 1, "subject": "…", "body": "…"}`. Inconnu : 404 `Brouillon introuvable.` Objet (150 caractères) ou texte vide : 400
`L'objet et le texte ne peuvent pas être vides.` Recalcule les avertissements. Réponse : le brouillon, sans les champs du commerce.
**Voulu** : 409 si le brouillon n'est plus à l'état `brouillon` [B99](../audit/BUGS.md#b99).

### POST `/api/emails/regenerate` et `/api/emails/remove`

`{"id": 1}`. `regenerate` appelle Claude dans la requête et renvoie le brouillon ; erreur : 400 avec le message (`Brouillon introuvable.`…).
`remove` passe à l'état `retiré` et répond toujours `{"ok": true}`, même pour un numéro inconnu ou un email déjà envoyé (qui reste `envoyé`).

### POST `/api/emails/check`

`{"ids": [1]}`. Rien n'est envoyé.

```json
{"to_send": [{"id": 1, "name": "Boulangerie Untel", "to": "contact@untel.test", "actual_to": "boite-test@exemple.test"}],
 "excluded": [{"id": 2, "name": "…", "reason": "Statut Notion : Client"}],
 "test_mode": true, "test_address": "boite-test@exemple.test", "delay_s": 20.0, "daily_max": 40}
```

Numéro inconnu ou déjà traité : ignoré, sans apparaître dans `excluded`.

### POST `/api/emails/send`

`{"ids": [1], "confirmed": true}`. `confirmed` doit être exactement `true`, sinon 400 `Envoi non confirmé.` Liste vide : 400 `Aucun brouillon sélectionné.`
Réglages manquants : 400 `Réglages incomplets : <liste>.` 409. Sinon `{"ok": true}`, tâche `send` : `Envoi à <nom>…`, puis
`<n> emails envoyés (mode test), <n> exclus, <n> en échec.` (`(mode test)` seulement dans ce mode). La vérification de `check` est refaite dans la tâche.

La connexion au serveur SMTP est ouverte même si aucun brouillon n'est à envoyer. **Voulu** : seulement s'il y en a un.

### GET `/api/emails/history`

200 derniers emails `envoyé`, du plus récent au plus ancien : `id`, `osm_id`, `name`, `to_email` (commerce), `sent_to` (adresse réelle), `sent_at`,
`subject`, `sent_text`, `test_mode` (0 ou 1), `notion_status`, `notion_page_id`.

### POST `/api/emails/contacted`

`{"osm_id": "node/1"}`. 400 `Ce commerce n'est pas encore dans Notion : synchronisez d'abord.` (aussi pour un commerce inconnu), 400
`Notion n'est pas configuré.`, 502 avec le message Notion, sinon `{"ok": true}`.
