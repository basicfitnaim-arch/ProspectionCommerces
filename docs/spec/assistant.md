# Module `assistant`

Rôle : la recherche guidée en quatre questions (où, quels commerces, lesquels garder, combien), l'aperçu, et la réutilisation des
zones déjà téléchargées. Ce module n'appelle pas l'IA.

Dépendances : `osm`, `categories`, `config`, `db`. Appelé par `web` (`/api/assist/*`) et `jobs` (aperçu, recherche).

## 1. Paramètres d'une recherche

Construits par la route à partir du JSON reçu.

| Champ | Règle | Défaut |
|---|---|---|
| `zone` | texte sans espaces autour, 150 caractères au plus | vide (refusé) |
| `scope` | `radius` si la valeur reçue est `radius`, sinon `zone` | `zone` |
| `radius_m` | entier | 1000 |
| `groups` | catégories connues seulement | vide |
| `types` | textes, 60 au plus | vide |
| `require_phone` | booléen | faux |
| `exclude_chains` | vrai sauf si la valeur reçue est exactement `false` | vrai |
| `only_no_site` | booléen | faux |
| `max_results` | entier, 0 = sans limite | 0 |
| `auto_notion` | booléen, utilisé par `jobs` | faux |
| `fresh` | booléen : ignorer les zones déjà téléchargées | faux |

L'interface propose les rayons 300, 500, 1000 (choisi), 2000 et 3000 m, et les maximums 50, 100, 200 (choisi), 500 et sans limite.

## 2. Liste des types

`type_options()` renvoie, dans l'ordre des catégories : `[{"key", "label", "icon", "types": [{"tag", "label"}]}]`.

Les types d'une catégorie sont triés par libellé, sans tenir compte des accents ni des majuscules ([B123](../audit/BUGS.md#b123)). À libellé égal, garder
l'ordre de la table.

## 3. Où ?

`describe_area(zone)` ajoute `level` à la zone de `osm.geocode` :

| `level` | Condition, dans cet ordre |
|---|---|
| `trop_grand` | `kind` = `area` et `rank` < 13 |
| `ville` | `kind` = `area` et `rank` ≤ 16 |
| `petit` | tout le reste |

`resolve_area(paramètres)` renvoie la zone et son nom enregistré :

- `scope = radius` : `{"kind": "around", lat, lon, label, "radius_m", "rank": 30}`, centrée sur la zone trouvée, même si celle-ci est
  trop grande. Rayon ramené entre 100 et 5000 (1000 si absent ou 0). Nom : `<zone> (<rayon> m)`.
- `scope = zone` : la zone telle quelle, nommée comme l'utilisateur l'a tapée. Trop grande, elle est refusée :
  `« <zone> » est trop grand (région, département ou pays). Choisissez une ville, un quartier, ou un rayon autour d'une adresse.`
- `scope = zone` sur un simple point : le rayon est `rayon_quartier_m` (700 par défaut). Le mettre dans `radius_m` dès cette étape, pour
  que tout le reste utilise la même valeur ([B121](../audit/BUGS.md#b121)).

Le nom enregistré identifie la zone dans la base :
- deux textes qui ont la même clé de géocodage (casse, espaces autour) désignent la même zone ([B143](../audit/BUGS.md#b143)) ;
- un nom terminé par ` (<rayon> m)` doit pouvoir être relancé tel quel, par exemple dans le suivi hebdomadaire ([B43](../audit/BUGS.md#b43)). Le plus
  simple est d'enregistrer séparément le texte, l'étendue et le rayon.

## 4. Quoi ?

Filtres demandés à Overpass = types choisis, puis filtres des catégories entières choisies. Python ignore les catégories dès qu'un type
est coché ([B42](../audit/BUGS.md#b42)).

- Un type `cle=valeur` devient `["cle"="valeur"]`.
- Un type absent de la table est ignoré.
- Aucun filtre au final : erreur `Choisissez au moins un type de commerce.`

La requête a la même forme que dans `osm.md`, avec un `timeout` de 150 s pour une zone et 30 s autour d'un point.

## 5. Téléchargement

`download(paramètres) -> (zone, nom, commerces)`. L'aperçu et la recherche passent tous les deux par ici.

1. **Mémoire.** Même `zone`, `scope`, `radius_m`, `types`, `groups` et `fresh` depuis moins de 900 s : renvoyer le même résultat. C'est ce
   qui évite une deuxième requête au lancement. Les critères (téléphone, enseignes, sans site, maximum) n'en font pas partie.
2. **Zone.** `resolve_area`, puis filtres.
3. **Base.** Si `fresh` est faux et qu'un téléchargement de moins de 30 jours couvre la demande : prendre les commerces de la base.
   Source `base`, date du téléchargement dans `source_date`. Ce résultat n'est pas gardé en mémoire.
4. **OpenStreetMap.** Sinon, interroger Overpass, convertir, retirer les objets sans nom et les doublons d'`osm_id`. Source `osm`.
   Enregistrer la couverture et garder en mémoire.
5. **Secours.** Si Overpass échoue : commerces correspondants de la base, source `locale`, message d'erreur dans `source_error`. S'il n'y
   en a aucun : `<erreur> Aucun commerce correspondant n'est déjà dans la base locale.` Ce résultat n'est pas gardé en mémoire : le
   lancement interroge de nouveau OpenStreetMap.

`Cancelled` traverse sans secours.

## 6. Couverture locale — comportement voulu

Principe : une couverture affirme « la base contient TOUS les commerces de cette zone et de ces types ». Elle ne peut être enregistrée que
si c'est vrai.

### Enregistrement

- Enregistrer en base tous les objets téléchargés, dans la même transaction que la couverture. Ceux que l'utilisateur n'a pas gardés (ou
  pas encore, après un simple aperçu) portent une marque et n'apparaissent pas dans les Résultats ([B39](../audit/BUGS.md#b39)).
- Jamais de couverture après une réponse partielle ([B36](../audit/BUGS.md#b36)).
- Une couverture garde : date, sorte, centre et rayon ou `area_id`, liste des types (`shop=bakery`) et catégories (`g:boutiques`).
- Ne pas déduire de couverture « tous les commerces » d'une ancienne recherche : elle a pu porter sur une partie des catégories
  ([B150](../audit/BUGS.md#b150)).

### Zone couverte ?

| Demande | Couverture | Couverte si |
|---|---|---|
| cercle | cercle | distance des centres + rayon demandé ≤ rayon couvert + 1 m |
| contour | contour | même `area_id` |
| cercle ou contour | autre contour | seulement si on connaît le vrai polygone. Un rectangle englobant ne suffit pas ([B40](../audit/BUGS.md#b40)) |
| contour | cercle | non |

### Types couverts ?

Tous les types demandés doivent être couverts : le même type, la même catégorie entière, ou un type dont la catégorie entière est
couverte.

La date la plus récente l'emporte. Une couverture de plus de 30 jours, ou dont la date est illisible, est ignorée. Une date sans fuseau
est en UTC.

### Commerces de la base

Commerces non disparus, avec une position, qui remplissent deux conditions :
- leurs tags OSM sont acceptés par au moins un filtre demandé ([B120](../audit/BUGS.md#b120)) ;
- ils sont dans la zone : distance au centre pour un cercle, appartenance enregistrée lors du téléchargement pour un contour. Python
  utilise le rectangle englobant et ramasse les commerces des communes voisines ([B41](../audit/BUGS.md#b41)).

Distance : formule de haversine, rayon terrestre 6 371 000 m.

### Commerces disparus

Après un téléchargement complet depuis OpenStreetMap, et seulement dans ce cas, un commerce de la zone est marqué disparu si la requête
aurait dû le trouver (ses tags sont acceptés par un filtre demandé) et qu'il est absent de la réponse ([B34](../audit/BUGS.md#b34)). Les sources `base` et
`locale` ne marquent rien.

## 7. Qui ? et Combien ?

`apply_criteria(commerces, paramètres, centre) -> (gardés, retirés)`. Chaque commerce est compté dans le premier motif qui le concerne :

| Ordre | Motif | Condition |
|---|---|---|
| 1 | `enseignes` | `exclude_chains` et `is_chain` |
| 2 | `sans_telephone` | `require_phone` et pas de téléphone |
| 3 | `ont_un_site` | `only_no_site` et `website` rempli (une page Facebook seule ne compte pas comme un site) |
| 4 | `au_dela_du_maximum` | rang supérieur à `max_results`, après tri |

Tri par distance au centre, croissante et stable. Un commerce sans position passe en dernier (distance 10¹² m). `max_results` à 0 signifie
sans limite ; une valeur négative doit être refusée ou ramenée à 0.

## 8. Résumé de l'aperçu

| Champ | Contenu |
|---|---|
| `zone` | libellé de Nominatim |
| `zone_name` | nom enregistré |
| `found` | commerces dans la zone, avant critères |
| `kept` | commerces gardés |
| `removed` | les quatre compteurs ci-dessus |
| `to_analyze` | sites qui seront réellement visités, avec la même règle que la recherche ([B122](../audit/BUGS.md#b122) : Python compte aussi les sites déjà analysés) |
| `without_site` | gardés sans `website` |
| `minutes` | `arrondi(to_analyze × (delai_entre_sites_s + 1) / 60)`, minimum 0. L'interface affiche « moins d'une minute » pour 0 |
| `social_only` | gardés avec `social` et sans `website` |
| `source` | `osm`, `base` ou `locale` |
| `source_error` | erreur Overpass si `locale`, sinon vide |
| `source_date` | date ISO du téléchargement si `base`, sinon vide |

L'aperçu, l'estimation et la recherche doivent partir du même ensemble de commerces et des mêmes critères. Entre un aperçu et son
lancement, le nombre gardé ne change pas, sauf si une source `locale` est remplacée par une réponse d'OpenStreetMap.
