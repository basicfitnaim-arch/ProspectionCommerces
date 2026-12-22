# `db` : la base locale SQLite

## Rôle

Un seul fichier SQLite par poste : `data/prospection.sqlite3`. Il contient les commerces, les zones, l'historique des
recherches, le cache de géocodage, les zones déjà téléchargées, les emails et les jeux de filtres.
Tout le code passe par la classe `Database`. Les filtres, tris et pages viennent de `queries` (voir `queries.md`).

Dépendances : `config` (chemin, `rayon_quartier_m`), `queries`, et, pendant les migrations seulement, `analyzer` et `osm`.

La version Rust doit ouvrir les bases existantes : gardez les noms, les types et les formats décrits ici.
Le schéma de la base livrée a été comparé à celui d'une base neuve : ils sont identiques.

## Formats

| Donnée | Format |
|---|---|
| Date et heure (`now_iso`) | UTC, sans fraction de seconde, décalage écrit `+00:00`. Exemple : `2026-07-01T08:00:00+00:00` |
| Booléen | entier 0 ou 1 |
| Liste ou objet | texte JSON avec les séparateurs `", "` et `": "` |
| Accents dans le JSON | écrits tels quels, sauf `searches.groups` et `coverage.tags` (échappés en `\uXXXX`) |
| Identifiant de commerce (`osm_id`) | `node/123`, `way/123` ou `relation/123` |

## Schéma

Encodage UTF-8, pages de 4096 octets, journal en mode `delete`, `synchronous=FULL`, clés étrangères non utilisées,
`user_version` à 0. Au démarrage, l'app exécute ce script tel quel :

```sql
CREATE TABLE IF NOT EXISTS businesses (
    osm_id TEXT PRIMARY KEY,          -- ex. "node/123456"
    name TEXT NOT NULL,
    category_group TEXT,
    category TEXT,
    osm_tag TEXT,
    address TEXT,
    phone TEXT,
    email TEXT,
    website TEXT,                     -- site déclaré dans OSM (ou page Facebook)
    opening_hours TEXT,
    lat REAL,
    lon REAL,
    is_chain INTEGER DEFAULT 0,
    brand TEXT,
    zone TEXT,
    first_seen TEXT,
    last_seen TEXT,
    gone INTEGER DEFAULT 0,           -- 1 = n'apparaît plus dans OSM
    site_state TEXT,                  -- Site non trouvé / Cassé / Faible / Correct
    score INTEGER,
    problems TEXT,                    -- JSON : liste de phrases
    final_url TEXT,
    analyzed_at TEXT,
    analyzed_url TEXT,
    priority INTEGER DEFAULT 0,
    priority_reason TEXT,
    notion_page_id TEXT,
    notion_hash TEXT,
    notion_synced_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_business_priority ON businesses(priority DESC);
CREATE TABLE IF NOT EXISTS searches (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    zone TEXT, groups TEXT, started_at TEXT, finished_at TEXT,
    status TEXT, found INTEGER, new INTEGER, gone INTEGER, message TEXT
);
CREATE TABLE IF NOT EXISTS geocode_cache (
    query TEXT PRIMARY KEY, result TEXT, cached_at TEXT
);
-- Un commerce peut appartenir à plusieurs zones recherchées (quartier + ville…)
CREATE TABLE IF NOT EXISTS business_zones (
    osm_id TEXT NOT NULL, zone TEXT NOT NULL, first_seen TEXT, last_seen TEXT,
    PRIMARY KEY (osm_id, zone)
);
CREATE INDEX IF NOT EXISTS idx_bz_zone ON business_zones(zone);
-- Emails de prospection : brouillons, puis historique des envois (destinataire, date, texte envoyé)
CREATE TABLE IF NOT EXISTS email_drafts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    batch INTEGER, osm_id TEXT, to_email TEXT, subject TEXT, body TEXT, warnings TEXT,
    status TEXT DEFAULT 'brouillon',   -- brouillon / retiré / envoyé
    created_at TEXT, sent_at TEXT, sent_to TEXT, sent_text TEXT, test_mode INTEGER
);
CREATE INDEX IF NOT EXISTS idx_drafts_status ON email_drafts(status);
-- Zones déjà téléchargées depuis OpenStreetMap (pour un aperçu instantané sans réinterroger OSM)
CREATE TABLE IF NOT EXISTS coverage (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT, lat REAL, lon REAL, radius_m REAL,
    south REAL, north REAL, west REAL, east REAL,
    tags TEXT,              -- JSON : ["*"] = tous les commerces, sinon types « shop=bakery » / catégories « g:boutiques »
    seen_at TEXT
);
CREATE TABLE IF NOT EXISTS saved_filters (
    name TEXT PRIMARY KEY, params TEXT NOT NULL, saved_at TEXT
);
```

### Table `businesses` : un commerce

Colonnes venues d'OSM, réécrites à chaque nouvelle vue du commerce (constante `APP_FIELDS`, dans cet ordre) :
`name`, `category_group`, `category`, `osm_tag`, `address`, `phone`, `email`, `website`, `opening_hours`, `lat`, `lon`,
`is_chain`, `brand`, `social`.

| Colonne | Signification |
|---|---|
| `osm_id` | clé, voir Formats |
| `name` | nom OSM, obligatoire |
| `category_group` | clé de catégorie : `boutiques`, `restaurants`, `artisans`, `beaute`, `sante`, `services`, `hebergement`, `loisirs` |
| `category` | libellé affiché, par exemple `Boulangerie` |
| `osm_tag` | tag principal, par exemple `shop=bakery` |
| `address`, `phone`, `email`, `opening_hours`, `brand` | texte OSM, `''` si absent |
| `website` | site web, `''` si absent. Jamais une page de réseau social |
| `social` | page Facebook, Instagram, etc., `''` si absente (colonne ajoutée par migration) |
| `lat`, `lon` | position en degrés, peuvent être nulles |
| `is_chain` | 1 = enseigne nationale |
| `zone` | dernière zone où le commerce a été vu. Les filtres utilisent `business_zones`, pas cette colonne |
| `first_seen`, `last_seen` | première et dernière vue dans un résultat enregistré |
| `gone` | 1 = absent du dernier résultat OSM de sa zone |
| `site_state` | nul (non analysé), `Site non trouvé (à vérifier)`, `Cassé`, `Faible`, `Correct` ou `Non vérifiable (à regarder)` |
| `score` | 0 à 100, nul s'il n'y a pas de note |
| `problems` | liste JSON de phrases |
| `final_url` | adresse après redirections |
| `analyzed_at`, `analyzed_url` | date de l'analyse et adresse analysée |
| `priority`, `priority_reason` | 0 à 100, et raison en une ligne |
| `notion_page_id`, `notion_hash`, `notion_synced_at` | fiche Notion liée, empreinte des propriétés envoyées, date du dernier envoi |
| `notion_status`, `notion_assigned`, `notion_relance` | Statut, Assigné à, Relancer le : copies de Notion |
| `potential`, `potential_note` | `Fort`, `Moyen`, `Faible` ou nul, et note libre |
| `potential_dirty` | 1 = potentiel saisi ici, pas encore envoyé à Notion |
| `email_sent_at` | dernier email réel envoyé, par ce poste ou lu dans Notion |

`upsert_business` écrit toujours une valeur explicite dans les colonnes OSM. Le défaut 0 de `is_chain` ne sert donc pas :
un appelant qui l'oublie écrit NULL, et les filtres par défaut masquent alors le commerce. En Rust, rendez ce champ
obligatoire (type `bool`).

### Autres tables

| Table | Colonnes à connaître |
|---|---|
| `business_zones` | lien commerce ↔ nom de zone tel que saisi. Un lien n'est jamais supprimé |
| `searches` | `groups` : liste JSON des types cherchés, ou des catégories s'il n'y a pas de type. `status` : `en cours`, `à confirmer`, `terminée`, `annulée`, `erreur`, `interrompue`. `found`, `new`, `gone` : compteurs |
| `geocode_cache` | `query` = `<pays>\|<zone en minuscules, sans espaces autour>`, `result` = objet JSON de la zone. N'expire jamais |
| `coverage` | `kind` : `area` (rectangle `south`, `north`, `west`, `east`) ou `around` (centre et `radius_m`). `tags` : voir le commentaire SQL |
| `email_drafts` | `batch` : numéro de lot. `warnings` : liste JSON. `sent_to`, `sent_text`, `sent_at`, `test_mode` : remplis à l'envoi. `test_mode` 1 = parti vers la boîte de test |
| `saved_filters` | `params` : objet JSON des paramètres de l'interface, tel que reçu |

## Ouverture et migrations

`Database(path)` : sans chemin, `config.DB_PATH`. Crée le dossier parent (sauf pour `:memory:`), ouvre **une seule**
connexion utilisable par tous les threads, puis exécute sous le verrou, dans cet ordre :

1. Le script du schéma ci-dessus.
2. Les colonnes manquantes de `businesses` (liste `PRAGMA table_info(businesses)`), une par une, avec
   `ALTER TABLE businesses ADD COLUMN <nom> <type>` :

   | Ordre | Colonne | Type |
   |---|---|---|
   | 1 | `notion_status` | `TEXT` |
   | 2 | `notion_assigned` | `TEXT` |
   | 3 | `notion_relance` | `TEXT` |
   | 4 | `potential` | `TEXT` |
   | 5 | `potential_note` | `TEXT` |
   | 6 | `email_sent_at` | `TEXT` |
   | 7 | `potential_dirty` | `INTEGER DEFAULT 0` |
   | 8 | `social` | `TEXT` |

   Une base neuve passe aussi par ces ajouts : ces 8 colonnes sont donc toujours en fin de table.
3. Si `business_zones` est vide : `INSERT OR IGNORE INTO business_zones (osm_id, zone, first_seen, last_seen) SELECT osm_id, zone, first_seen, last_seen FROM businesses WHERE zone IS NOT NULL`.
4. Réseaux sociaux (`_move_social_links`), à chaque ouverture. Pour chaque commerce dont `website` est une page de réseau
   social (`osm.is_social`) :
   `UPDATE businesses SET social=?, website='', site_state=?, score=NULL, problems=?, final_url=NULL, analyzed_url=NULL WHERE osm_id=?`,
   avec l'ancienne adresse, `Site non trouvé (à vérifier)`, et la liste contenant la phrase `analyzer.social_problem(adresse)`.
5. Couverture initiale (`_seed_coverage`), seulement si `coverage` est vide. Pour chaque zone de
   `SELECT zone, MAX(last_seen) FROM business_zones GROUP BY zone` : ignorer les noms finissant par ` m)` (recherches par
   rayon) et celles qui ne sont pas dans `geocode_cache` sous la clé `fr|<zone en minuscules>`. Sinon ajouter une couverture
   datée du dernier passage, avec `radius_m` = `rayon_quartier_m` (défaut 700) si la zone est de type `around`.
   Comportement voulu : n'écrire que les catégories réellement cherchées (`searches.groups`). Le code actuel écrit
   toujours `["*"]` [B150](../audit/BUGS.md#b150).
6. Quatre index : `CREATE INDEX IF NOT EXISTS idx_business_<col> ON businesses(<col>)` pour `site_state`, `category`,
   `category_group`, `zone`.
7. Validation.

Base illisible : le code actuel laisse l'erreur SQLite arrêter l'app. Voulu : le dire clairement, garder le fichier abîmé
sous un autre nom et proposer la dernière sauvegarde saine [B52](../audit/BUGS.md#b52).

## Verrou et transactions

- Un verrou réentrant unique pour tout le processus. Chaque méthode de `Database` le prend pendant ses requêtes SQL.
- Chaque écriture est validée aussitôt, sauf `upsert_business(…, commit=False)`, utilisé en boucle puis suivi de `commit()`.
- Trois endroits utilisent la connexion sans le verrou : la lecture des zones dans `/api/business` [B146](../audit/BUGS.md#b146),
  `maintenance.diagnostic` et `emails.mark_contacted`. Voulu : aucun accès hors des méthodes de la base.
- L'app et la tâche hebdomadaire sont deux processus sur le même fichier. Si l'autre processus garde le verrou d'écriture
  plus de 5 secondes, l'opération échoue avec `database is locked`. Gardez ce délai (`busy_timeout` = 5000 ms) ou plus.
- Il n'y a jamais de `rollback`. Pendant un enregistrement groupé, l'écriture d'un autre thread valide la partie déjà faite,
  et une erreur au milieu laisse cette partie en base. Voulu en Rust : une vraie transaction pour l'enregistrement d'une
  recherche (commerces, liens de zone, disparitions et couverture ensemble), annulée en cas d'erreur.

## Méthodes : commerces et zones

### `upsert_business(data, zone, commit=True)` → vrai si le commerce est nouveau

1. Lit `SELECT osm_id, website FROM businesses WHERE osm_id=?`.
2. Absent : insère `osm_id`, les 14 colonnes OSM, `zone`, `first_seen` = `last_seen` = maintenant, `gone` = 0. Renvoie vrai.
3. Présent : remplace les 14 colonnes OSM (une valeur absente devient NULL), `zone`, `last_seen`, et remet `gone` à 0.
   Si `website` a changé (NULL et `''` sont égaux), met aussi `analyzed_at` à NULL. L'état, le score et les problèmes
   restent ceux de l'ancien site jusqu'à la nouvelle analyse. Renvoie faux.
4. Dans les deux cas, lie la zone :
   `INSERT INTO business_zones (osm_id, zone, first_seen, last_seen) VALUES (?,?,?,?) ON CONFLICT(osm_id, zone) DO UPDATE SET last_seen=excluded.last_seen`.

Les colonnes d'analyse, de priorité, de Notion et de potentiel ne sont pas touchées.
« Nouveau » veut dire absent de toute la base, pas seulement de la zone.

Voulu : deux écritures d'une même zone (`Saint-Étienne`, `saint-étienne`) désignent la même zone, comme dans
`geocode_cache` [B143](../audit/BUGS.md#b143). Garder la première écriture pour l'affichage.

### `mark_gone(zone, groups, seen_ids, tags=None)` → nombre de commerces marqués disparus

- `groups` vide : ne fait rien, renvoie 0.
- Candidats : `SELECT b.osm_id FROM businesses b JOIN business_zones z ON z.osm_id=b.osm_id WHERE z.zone=? AND b.gone=0 AND b.category_group IN (…)`,
  avec en plus `AND b.osm_tag IN (…)` si `tags` n'est pas vide.
- Tout candidat absent de `seen_ids` reçoit `gone=1`, puis validation.

`gone` appartient au commerce, pas à la zone : un commerce présent dans deux zones disparaît des deux.
Il réapparaît (`gone=0`) dès qu'une recherche l'enregistre à nouveau.

Règles que l'appelant doit respecter en Rust :

| Règle | Bug actuel |
|---|---|
| `groups` = catégories demandées par l'utilisateur, et rien d'autre. Ne pas y ajouter les catégories des commerces reçus | [B34](../audit/BUGS.md#b34) |
| Recherche par types : se limiter à `osm_tag`, même si le résultat est vide | [B109](../audit/BUGS.md#b109) |
| Ne jamais appeler `mark_gone` après une réponse Overpass qui contient `remark` (délai ou mémoire dépassés) | [B36](../audit/BUGS.md#b36) |
| Ne pas l'appeler si l'emprise de la zone a changé depuis la dernière recherche (rayon modifié) : ne juger que les commerces situés dans la nouvelle emprise | [B144](../audit/BUGS.md#b144) |
| `seen_ids` = tous les commerces reçus, avant les critères et le maximum | conforme |
| Recherche annulée, ou reprise depuis la base locale : pas d'appel | conforme |

### Analyse en attente

| Méthode | Résultat |
|---|---|
| `pending_analysis_ids(zone=None)` | `osm_id` des commerces à analyser : `b.gone=0 AND b.website<>'' AND b.website IS NOT NULL AND (b.analyzed_at IS NULL OR b.analyzed_url IS NOT b.website)`, plus `AND b.osm_id IN (SELECT osm_id FROM business_zones WHERE zone=?)` si une zone est donnée. Tri : `ORDER BY b.is_chain, b.osm_id` (enseignes en dernier) |
| `pending_by_zone()` | liste `[zone, nombre]` avec la même condition, du plus petit nombre au plus grand. Un commerce de deux zones compte dans chacune |
| `save_analysis(osm_id, state, score, problems, final_url, analyzed_url)` | `UPDATE businesses SET site_state=?, score=?, problems=?, final_url=?, analyzed_at=?, analyzed_url=? WHERE osm_id=?`, `analyzed_at` = maintenant |

### Priorité, potentiel, Notion

| Méthode | Règle |
|---|---|
| `save_priority(osm_id, priority, reason)` | `UPDATE businesses SET priority=?, priority_reason=? WHERE osm_id=?` |
| `save_priorities(rows)` | la même requête pour une liste de `(priorité, raison, osm_id)`, en une transaction |
| `save_potential(osm_id, potential, note, dirty)` | `UPDATE businesses SET potential=?, potential_note=?, potential_dirty=? WHERE osm_id=?` |
| `clear_potential_dirty(osm_id)` | `UPDATE businesses SET potential_dirty=0 WHERE osm_id=?` |
| `save_notion(osm_id, page_id, digest)` | `UPDATE businesses SET notion_page_id=?, notion_hash=?, notion_synced_at=? WHERE osm_id=?`, date = maintenant |
| `set_email_sent_at(osm_id, ts)` | `UPDATE businesses SET email_sent_at=? WHERE osm_id=?` |

`save_notion_manual(values)` reçoit `{osm_id: {propriété Notion: valeur}}` et recopie, en une transaction :

| Propriété Notion | Colonne |
|---|---|
| `Statut` | `notion_status` |
| `Assigné à` | `notion_assigned` |
| `Relancer le` | `notion_relance` |
| `Potentiel` | `potential` |
| `Note potentiel` | `potential_note` |
| `Email envoyé le` | `email_sent_at`, seulement si la valeur est plus récente (comparaison de textes) |

Une propriété vide dans Notion vide la colonne locale : Notion fait foi. Les `osm_id` inconnus sont ignorés.
Exception voulue : si `potential_dirty` vaut 1, garder `potential`, `potential_note` et `potential_dirty` ; la synchro
doit ensuite les envoyer à Notion. Le code actuel les efface et remet `potential_dirty` à 0 [B04](../audit/BUGS.md#b04).

En Rust, comparez `email_sent_at` comme des instants : Notion peut renvoyer une date seule ou un autre décalage horaire.

### Lectures

| Méthode | Résultat |
|---|---|
| `get(osm_id)` | toutes les colonnes d'un commerce, ou rien |
| `all(include_gone=True)` | tous les commerces, `ORDER BY priority DESC, name`. Avec faux : `WHERE gone=0` |
| `count()` | nombre total de commerces, disparus et enseignes compris |
| `zones_of(osm_id)` | zones du commerce, `ORDER BY first_seen` |
| `query`, `query_ids`, `query_all`, `points` | listes filtrées, voir `queries.md` |

Mise en forme d'un commerce lu (`_row`) : `problems` devient une liste (`[]` si vide ou si le JSON est invalide),
`is_chain` et `gone` deviennent des booléens. Le reste est rendu tel quel, y compris les NULL.

## Méthodes : couverture

| Méthode | Règle |
|---|---|
| `add_coverage(area, tags)` | ajoute une ligne datée de maintenant : `INSERT INTO coverage (kind, lat, lon, radius_m, south, north, west, east, tags, seen_at) VALUES (?,?,?,?,?,?,?,?,?,?)`. `area.bbox` est dans l'ordre `[sud, nord, ouest, est]` ; absent, les 4 valeurs sont NULL |
| `coverages()` | toutes les lignes, `ORDER BY seen_at DESC`, `tags` décodé en liste |

Les lignes ne sont jamais supprimées. L'assistant réutilise une couverture de moins de 30 jours et lit alors les commerces
dans la base locale (voir `assistant.md`).

Règle voulue : une couverture n'est écrite que si **tous** les commerces reçus sont enregistrés en base, dans la même
transaction. Aujourd'hui elle est écrite dès le téléchargement, même pour un simple aperçu ou quand les critères écartent
une partie des commerces. L'aperçu suivant annonce alors 0 commerce, ou seulement ceux gardés [B39](../audit/BUGS.md#b39).
Il faut donc enregistrer aussi les commerces écartés par les critères, ou les retenir à part.

## Méthodes : recherches et géocodage

| Méthode | Règle |
|---|---|
| `start_search(zone, groups)` → id | `INSERT INTO searches (zone, groups, started_at, status) VALUES (?,?,?,?)`, statut `en cours` |
| `set_search_zone(id, zone)` | remplace le nom de zone (nom avec le rayon, par exemple `Place Jacquard (1000 m)`) |
| `finish_search(id, status, found=0, new=0, gone=0, message='')` | `UPDATE searches SET finished_at=?, status=?, found=?, new=?, gone=?, message=? WHERE id=?`. Voulu : compteurs NULL quand ils ne sont pas connus (affichés `—`), et vrais compteurs pour une recherche annulée. Aujourd'hui l'historique affiche 0 [B110](../audit/BUGS.md#b110) |
| `last_searches(n=5)` | les `n` dernières, `ORDER BY id DESC` |
| `interrupted_searches()` | toutes celles au statut `en cours`. Au démarrage, l'app les passe à `interrompue`, message `app fermée pendant la recherche` |
| `last_zone()` | zone de la dernière recherche `terminée`, ou rien si aucun commerce n'est lié à cette zone. Ne remonte pas à la recherche d'avant |
| `geocode_get(query)` / `geocode_put(query, result)` | lit l'objet JSON ou rien / `INSERT OR REPLACE INTO geocode_cache VALUES (?,?,?)` |

## Méthodes : emails

| Méthode | Règle |
|---|---|
| `new_email_batch()` → numéro | passe tous les `brouillon` à `retiré`, puis renvoie le plus grand `batch` + 1 (1 pour le premier) |
| `save_email_draft(batch, osm_id, to_email, subject, body, warnings)` → id | insère un brouillon daté de maintenant |
| `get_email_draft(id)` | la ligne, `warnings` décodé, ou rien |
| `update_email_draft(id, subject, body, warnings=None)` | modifie seulement si `status='brouillon'`. `warnings` nul : colonne inchangée |
| `set_draft_status(id, status)` | sans effet si le statut est déjà `envoyé` |
| `drafts()` | les `brouillon`, dans l'ordre des `id`, avec `name`, `category`, `site_state`, `notion_status` du commerce |
| `email_history(limit=200)` | les `envoyé`, `ORDER BY d.sent_at DESC` : `id`, `osm_id`, `to_email`, `sent_to`, `sent_at`, `subject`, `sent_text`, `test_mode`, `name`, `notion_status`, `notion_page_id` |
| `mark_email_sent(id, sent_to, text, ts, test_mode)` | statut `envoyé`, avec date, destinataire réel, texte envoyé et mode |
| `emails_sent_today(include_test=False)` | nombre de lignes `envoyé` du jour. Sans `include_test`, seulement `test_mode = 0` |

« Du jour » : voulu, jour à l'heure du poste. Le code actuel compare les 10 premiers caractères de `sent_at` à la date UTC :
en France, le compteur repart à zéro à 1 h (hiver) ou 2 h (été) [B145](../audit/BUGS.md#b145).
Ce décompte ne voit que les envois de ce poste (voir la spec `emails`).

## Méthodes : jeux de filtres

`saved_filters()` : liste `{name, params, saved_at}`, `ORDER BY name COLLATE NOCASE`.
`save_filter(name, params)` : `INSERT OR REPLACE INTO saved_filters VALUES (?,?,?)`, le nom est la clé (casse comprise).
`delete_filter(name)` : supprime, sans erreur si le nom est inconnu.

## Tableau de bord et facettes

`facets()` :

| Clé | Contenu |
|---|---|
| `categories` | `[libellé, nombre]`, `gone=0`, du plus grand nombre au plus petit. NULL devient `''` |
| `zones` | `[zone, nombre]`, du plus grand au plus petit. Voulu : ne compter que `gone=0`, comme les catégories [B149](../audit/BUGS.md#b149) |
| `statuses` | `[statut Notion, nombre]`, statuts non nuls |

Ces nombres comptent les enseignes nationales, que la liste masque par défaut.

`dashboard()`. Sauf mention, seuls les commerces avec `notion_page_id` comptent.

| Clé | Contenu |
|---|---|
| `in_notion` | nombre de commerces liés à une fiche |
| `statuses` | objet statut → nombre, `(vide)` si nul |
| `assigned` | lignes `[personne, fiches, contactés, clients]`, `Personne` si vide. Contactés = statut parmi `Contacté`, `Relancé`, `Intéressé`, `Client`, `Pas intéressé`. Tri : fiches, décroissant |
| `categories` | les 12 premières `[catégorie, fiches, clients, intéressés]`, tri par fiches décroissant |
| `states` | objet état du site → nombre, `Non analysé` si nul. Ici : tous les commerces `gone=0 AND is_chain=0`, dans Notion ou non |
| `potentials` | objet potentiel → nombre, `(vide)` si nul |
| `relances` | nombre à relancer dans les 7 jours. Voulu : même résultat que le filtre `relance_due` avec les filtres par défaut. Le code actuel compte aussi les disparus, les enseignes et les « Ne pas contacter » [B147](../audit/BUGS.md#b147) |
| `last_sync` | date de la dernière synchro. Voulu : date de la dernière lecture réussie de Notion, à enregistrer à part. Le code actuel prend `MAX(notion_synced_at)`, qui n'avance pas si aucune fiche n'a changé [B148](../audit/BUGS.md#b148) |

Les sommes (contactés, clients, intéressés) valent NULL quand tous les statuts du groupe sont nuls. L'interface affiche 0 ;
en Rust, renvoyez 0.

## Sauvegarde

`backup(folder, keep=5)`, appelée une fois à chaque démarrage normal avec `data/sauvegardes` (pas par la tâche `--hebdo`).
Une erreur est journalisée (`Sauvegarde de la base impossible : …`) et n'arrête pas l'app.

1. Rien à faire pour une base `:memory:`.
2. Copie complète avec l'API de sauvegarde de SQLite vers `prospection-AAAAMMJJ-HHMMSS.sqlite3` (heure locale).
   Deux appels dans la même seconde écrivent le même fichier.
3. Trie les fichiers `prospection-*.sqlite3` par nom et supprime tout sauf les `keep` derniers.
4. Renvoie le chemin créé.

Voulu en Rust [B51](../audit/BUGS.md#b51) : écrire sous un nom temporaire, contrôler la copie (`PRAGMA quick_check`), la renommer, et ne faire
la rotation que si la copie est saine. Garder au moins une sauvegarde par jour sur plusieurs jours : aujourd'hui, cinq
ouvertures dans la même journée effacent celles des jours précédents.
