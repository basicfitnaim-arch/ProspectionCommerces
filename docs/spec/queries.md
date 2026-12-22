# `queries` : filtres, tri et pagination des commerces

## Rôle

Transforme les paramètres de l'interface en SQL. Les mêmes paramètres servent au tableau, à la carte, à l'export CSV,
à la tournée, à la sélection des emails et à la synchro Notion ciblée. Aucune dépendance.

| Fonction | Résultat |
|---|---|
| `build_where(params)` | `(texte, valeurs)`. Texte = `WHERE …` avec des `?`, ou `''` si aucune condition |
| `order_by(params)` | `ORDER BY …` |

`params` est un dictionnaire : paramètres d'URL (textes) ou objet JSON. La table `businesses` porte l'alias `b`.
Toutes les valeurs passent par des `?`, et la colonne de tri vient d'une liste fermée : aucune injection SQL possible.

## Lecture des valeurs

| Type | Règle |
|---|---|
| Liste | absent → vide. Texte coupé sur `\|`, ou liste JSON. Chaque élément est débarrassé de ses espaces autour ; les éléments vides sont retirés |
| Entier | absent ou `''` → pas de filtre. Conversion en entier, espaces autour acceptés. Texte non entier (`12.5`, `abc`) → pas de filtre, sans erreur |
| Drapeau | absent ou `''` → valeur par défaut. Vrai si le texte en minuscules est `1`, `true`, `on`, `oui` ou `yes`. Tout autre texte est faux |

En Rust : un entier trop grand pour SQLite ne doit pas provoquer d'erreur 500 (c'est le cas aujourd'hui) ; bornez-le.

Valeur spéciale `(vide)` dans une liste : colonne nulle ou chaîne vide. Une condition de liste s'écrit donc
`(b.col IN (?,?) OR (b.col IS NULL OR b.col=''))`, avec seulement la partie utile.

## Filtres

Toutes les conditions sont reliées par `AND`, dans cet ordre.

| Paramètre | Type | Défaut | Condition SQL |
|---|---|---|---|
| `q` | texte | — | `(b.name LIKE ? OR b.address LIKE ? OR b.website LIKE ?)` avec `%texte%`. Voir « Recherche de texte » |
| `states` | liste | — | sur `b.site_state`. `Non analysé` équivaut à `(vide)` |
| `cats` | liste | — | sur `b.category` (libellés) |
| `groups` | liste | — | sur `b.category_group` |
| `statuses` | liste | — | sur `b.notion_status` |
| `potentials` | liste | — | sur `b.potential` |
| `zones` | liste | — | `b.osm_id IN (SELECT osm_id FROM business_zones WHERE zone IN (…))`. `(vide)` n'a pas de sens spécial ici |
| `smin` | entier | — | `b.score >= ?` |
| `smax` | entier | — | `b.score <= ?` |
| `pmin` | entier | — | `b.priority >= ?` |
| `phone` | drapeau | faux | `b.phone <> ''` |
| `email` | drapeau | faux | `b.email <> ''` |
| `nophone` | drapeau | faux | `(b.phone IS NULL OR b.phone = '')` |
| `hide_chains` | drapeau | **vrai** | `b.is_chain = 0` |
| `hide_dnc` | drapeau | **vrai** | `(b.notion_status IS NULL OR b.notion_status <> 'Ne pas contacter')` |
| `show_gone` | drapeau | faux | si faux : `b.gone = 0`. Si vrai : disparus **et** présents |
| `relance_due` | drapeau | faux | `b.notion_relance IS NOT NULL AND b.notion_relance <> '' AND date(b.notion_relance) <= date('now', '+7 day')` |
| `in_notion` | drapeau | faux | `b.notion_page_id IS NOT NULL` |
| `ids` | liste | — | `b.osm_id IN (…)` |

À savoir :

- Sans aucun paramètre, trois conditions s'appliquent : enseignes, « Ne pas contacter » et disparus sont masqués.
- `smin` et `smax` écartent les commerces sans score (non analysés, site non trouvé), car leur score est nul.
- `relance_due` prend les dates passées et celles des 7 jours à venir, bornes comprises. `date()` et `now` sont en UTC.
- `phone` et `nophone` ensemble ne donnent rien.
- `in_notion`, `groups` et `ids` existent mais l'interface ne les envoie pas. `nophone` sert à la « Tournée terrain ».

### Recherche de texte

Comportement voulu : le texte est débarrassé de ses espaces autour, puis cherché n'importe où dans le nom, l'adresse ou le
site, **sans tenir compte de la casse ni des accents**, et `%` et `_` sont des caractères ordinaires.
« epicerie » et « épicerie » trouvent « Épicerie du Marché ».

Le code actuel utilise `LIKE`, qui n'ignore la casse que pour les lettres A à Z sans accent [B53](../audit/BUGS.md#b53), et laisse passer
`%` et `_` comme jokers [B152](../audit/BUGS.md#b152). En Rust : une fonction SQL qui retire accents et casse des deux côtés (forme NFD sans les
marques, puis minuscules), et `LIKE … ESCAPE '\'`.

Le texte est cherché d'un seul bloc : « marché épicerie » ne trouve pas « Épicerie du Marché ».

## Tri

Paramètre `sort`, valeur inconnue ou absente → `priority` :

| `sort` | Expression |
|---|---|
| `priority` | `b.priority` |
| `name` | `b.name COLLATE NOCASE` |
| `category` | `b.category COLLATE NOCASE` |
| `site_state` | `b.site_state` (ordre alphabétique) |
| `score` | `b.score` |
| `notion_status` | `b.notion_status` (ordre alphabétique) |
| `potential` | `CASE b.potential WHEN 'Fort' THEN 3 WHEN 'Moyen' THEN 2 WHEN 'Faible' THEN 1 ELSE 0 END` |

Paramètre `dir` : `asc` (casse ignorée) → croissant, tout le reste → décroissant, y compris pour `name`.

Résultat : `ORDER BY <expression> <ASC|DESC> NULLS LAST, b.priority DESC, b.name COLLATE NOCASE`.
Les valeurs nulles sont toujours à la fin, dans les deux sens.

Voulu en Rust :

- noms et catégories triés sans tenir compte des accents : « Épicerie » entre D et F, pas après Z [B151](../audit/BUGS.md#b151) ;
- `b.osm_id` ajouté en dernier critère, pour un ordre fixe entre commerces de même nom et même priorité.

## Méthodes de `Database` qui s'en servent

| Méthode | Résultat |
|---|---|
| `query(params, offset=0, limit=200)` | `{"total", "rows", "states"}`. `total` : nombre de commerces filtrés. `rows` : la page. `states` : objet état → nombre sur tout le filtre, `Non analysé` si nul |
| `query_ids(params)` | tous les `osm_id`, sans tri |
| `query_all(params)` | tous les commerces, toutes les colonnes, triés |
| `points(params)` | `[osm_id, lat, lon, site_state, priority, name]`, positions arrondies à 6 décimales, commerces sans latitude exclus, sans tri |

Colonnes de `rows` (constante `LIST_COLUMNS`) : `osm_id`, `name`, `category`, `category_group`, `address`, `phone`, `email`,
`website`, `site_state`, `score`, `priority`, `priority_reason`, `is_chain`, `gone`, `lat`, `lon`, `notion_status`,
`notion_relance`, `potential`, `potential_note`, `notion_page_id`. La mise en forme ajoute `problems`, toujours `[]` ici.

## Pagination

`LIMIT ? OFFSET ?`. La route `/api/businesses` borne `limit` entre 1 et 1000 (défaut 200) et `offset` à 0 au minimum ; si l'un
des deux n'est pas un entier, les deux reprennent leur défaut. L'interface demande des pages de 200 et les ajoute à la suite.

Sur une base qui ne change pas, les pages mises bout à bout donnent chaque commerce une seule fois (vérifié avec 5 000
commerces et beaucoup d'égalités). Si la base change entre deux pages, un commerce peut apparaître deux fois ou manquer.
