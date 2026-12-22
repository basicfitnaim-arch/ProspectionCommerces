# Module `osm`

Rôle : trouver une zone (Nominatim), interroger OpenStreetMap (Overpass), transformer un objet OSM en commerce.

Dépendances : `config` (User-Agent, serveurs), `categories` (filtres, classement), `db` (cache de géocodage).

Cas de référence : `tests/fixtures/overpass.json`, sections `geocodage`, `categories`, `types`, `selections`, `elements`.

Deux erreurs propres au module :
- `SearchError` : le message est affiché tel quel à l'utilisateur ;
- `Cancelled` : l'utilisateur a annulé.

## 1. Géocodage (Nominatim)

`geocode(zone, db, pays="fr") -> zone`

### Cache

- Clé : `<pays>|<zone sans espaces autour, en minuscules>`, par exemple `fr|saint-étienne`.
- Table `geocode_cache(query, result, cached_at)`. `result` est la zone en JSON, sans échappement des accents.
- Une entrée est utilisée si elle existe et contient le champ `rank` (les entrées plus anciennes sont refaites).
- Aucune expiration. Une zone introuvable et une erreur ne sont jamais mises en cache.

### Requête

`GET https://nominatim.openstreetmap.org/search`

| Paramètre | Valeur |
|---|---|
| `q` | texte de l'utilisateur, tel quel |
| `format` | `jsonv2` |
| `limit` | `5` |
| `countrycodes` | clé `pays` de la configuration (`fr`) |
| `accept-language` | `fr` |

- En-tête `User-Agent` : voir la section 5. Délai maximal : 20 s. Aucun réessai.
- Une seule requête à la fois dans tout le processus, avec au moins 1,1 s entre la fin d'une requête et le début de la suivante,
  même après un échec.

### Erreurs

| Cas | Message |
|---|---|
| réseau, délai dépassé | `Impossible de joindre le service de cartes (Nominatim) : <erreur>` |
| statut différent de 200 | `Le service de cartes a répondu une erreur <statut>. Réessayez dans une minute.` |
| liste vide | `Zone « <zone> » introuvable. Essayez par exemple « Jacquard, Saint-Étienne ».` |
| réponse 200 qui n'est pas du JSON | à traiter comme une erreur du service, avec un message affichable ([B113](../audit/BUGS.md#b113)) |

### Choix du résultat

Comportement voulu ([B38](../audit/BUGS.md#b38)) : trier par (contour administratif ou lieu, `importance`), tous deux décroissants, en gardant l'ordre de
Nominatim en cas d'égalité, puis prendre le premier. « Contour administratif ou lieu » signifie : `osm_type` vaut `relation` ou `way`
ET `category` vaut `boundary` ou `place`. `importance` absente compte pour 0.

Le code Python ajoute un critère entre les deux : `osm_type` vaut `relation` ou `way`. C'est lui qui fait passer un hôpital ou une rue
devant un quartier.

### Zone produite

| Résultat retenu | Zone |
|---|---|
| `relation` | `kind: "area"`, `area_id = 3600000000 + osm_id` |
| `way` avec `category` ∈ `boundary`, `place`, `landuse` | `kind: "area"`, `area_id = 2400000000 + osm_id` |
| tout le reste | `kind: "around"` (un point) |

Deux exceptions voulues :
- `osm_type` ou `osm_id` absents (code postal calculé par Nominatim) : `around` ([B37](../audit/BUGS.md#b37)) ;
- `category` = `place` et `type` = `house` (adresse portée par un bâtiment) : `around` ([B114](../audit/BUGS.md#b114)).

Champs communs :

| Champ | Valeur |
|---|---|
| `label` | `display_name`, sinon le texte cherché |
| `lat`, `lon` | nombres |
| `rank` | `place_rank` en entier, 30 si absent |
| `type` | `addresstype`, sinon `type`, sinon chaîne vide |
| `bbox` | `boundingbox` en nombres, dans l'ordre sud, nord, ouest, est ; champ absent si Nominatim ne le donne pas |

### Taille maximale

`too_big(zone)` est vrai si `kind` vaut `area` et `rank < 13` (région 8, département 12, pays 4). Une commune a le rang 16.
Un point n'est jamais trop grand.

## 2. Requêtes Overpass

Forme exacte (retours à la ligne `\n`, deux espaces devant chaque `nwr`, rien après le dernier `;`) :

```
[out:json][timeout:180];
area(3600117761)->.a;
(
  nwr["craft"]["name"](area.a);
  nwr["shop"~"^(car|car_repair|car_parts|motorcycle|tyres)$"]["name"](area.a);
);
out center tags;
```

- Une ligne `nwr` par filtre, dans l'ordre des catégories demandées. `["name"]` est toujours ajouté : un objet sans nom n'est pas demandé.
- Autour d'un point : pas de ligne `area(...)`, et la portée `(area.a)` devient `(around:<rayon entier>,<lat>,<lon>)`, avec
  exactement 6 décimales : `(around:500,45.440100,4.387250)`.
- Comptage : la même requête, où `out center tags;` devient `out count;`.

| Usage | `timeout` |
|---|---|
| recherche complète (`search_job`, mise à jour hebdomadaire) | 180 |
| comptage | 90 |
| assistant, zone `area` | 150 |
| assistant, autour d'un point | 30 |

Sécurité : aucun texte de l'utilisateur n'entre dans une requête Overpass. La zone devient un nombre ou des coordonnées, les catégories
et les types viennent d'une liste fermée. À conserver.

### Comptage et estimation

- `count_elements` renvoie `tags.total` (texte à convertir en entier) du premier élément de type `count`. Si cet élément manque, le code
  Python renvoie 0 ; il faut une erreur ([B36](../audit/BUGS.md#b36)).
- `estimate_minutes(nombre, délai) = max(1, arrondi(nombre × 0,35 × (délai + 1) / 60))`. Avec un délai de 1,5 s : 100 → 1, 1000 → 15,
  3000 → 44. L'arrondi de Python va au pair le plus proche (2,5 → 2).

## 3. Envoi à Overpass

`run_overpass(requête, annulation, état) -> éléments`

`POST`, corps de formulaire `data=<requête>`, en-tête `User-Agent`. Connexion : 10 s. Lecture : `timeout` de la requête + 20 s
(200 s si la requête n'en déclare pas).

### Serveurs, dans l'ordre

1. `overpass_url` de la configuration, sinon `https://overpass-api.de/api/interpreter` ;
2. ceux de `overpass_secours`, sans doublon. Par défaut `https://overpass.private.coffee/api/interpreter` puis
   `https://overpass.kumi.systems/api/interpreter`. Une liste vide supprime les secours.

### Déroulement

Deux tours au maximum sur la liste des serveurs.

| Réponse | Suite |
|---|---|
| 200, JSON lisible, sans erreur dans `remark` | renvoyer `elements` (liste vide si absent) |
| 200 avec `remark` contenant `runtime error` | résultat incomplet : à rejeter et passer au serveur suivant ([B36](../audit/BUGS.md#b36)) |
| 200 illisible | noter `<hôte> : réponse illisible`, serveur suivant |
| 400 | erreur immédiate : `La requête OSM a été refusée (erreur 400). Vérifiez les types choisis.` |
| 429 | voir ci-dessous |
| autre statut | noter `<hôte> : erreur <statut>`, serveur suivant |
| délai dépassé | noter `<hôte> : délai dépassé`, serveur suivant |
| autre erreur réseau | noter `<hôte> : injoignable`, serveur suivant |

Sur un 429 :
1. lire `<adresse du serveur, dernier segment remplacé par status>`, délai 10 s ;
2. attente = 0 si le texte contient `slots available now`, sinon le plus petit nombre trouvé par `in (\d+) seconds`, sinon 30 (aussi
   en cas d'erreur réseau) ;
3. si l'attente est de 30 s au plus : attendre max(attente, 3) secondes et réessayer une fois le même serveur ;
4. si ce réessai n'est pas un 200 lisible, ou si l'attente dépasse 30 s : noter `<hôte> : trop de requêtes`, serveur suivant.

Entre les deux tours : 8 s d'attente. Après le deuxième, erreur :

`Les serveurs OpenStreetMap ne répondent pas pour le moment (<dernières notes, une par serveur, séparées par « ; »>). Réessayez dans quelques minutes.`

Toute autre erreur pendant l'envoi doit aussi devenir une note lisible ([B117](../audit/BUGS.md#b117)).

### Messages d'état

| Moment | Texte |
|---|---|
| premier essai | `Interrogation du serveur OpenStreetMap <hôte>…` |
| essai suivant, dès qu'une note existe | `Serveur OSM indisponible, essai avec <hôte>…` |
| attente après 429, chaque seconde | `Limite de débit sur <hôte>, attente (<secondes restantes> s)…` |
| attente entre deux tours, chaque seconde | `Tous les serveurs OSM sont saturés, nouvel essai (<secondes restantes> s)…` |

### Annulation

Vérifiée avant chaque serveur, toutes les 0,5 s pendant une requête et toutes les secondes pendant une attente. L'annulation rend la main
tout de suite. Le code Python laisse la requête finir en arrière-plan et ignore sa réponse. En Rust, fermer la connexion.

Le géocodage et la lecture de `/api/status` ne sont pas annulables.

## 4. Objet OSM → commerce

`element_to_business(objet) -> commerce ou rien`. Rien si `name` est absent ou vide après suppression des espaces.

« Première valeur de A, B… » : pour chaque clé dans l'ordre, si sa valeur n'est pas vide, on garde la partie avant le premier `;`,
sans espaces autour. Chaîne vide si aucune clé n'est remplie.

| Champ | Règle |
|---|---|
| `osm_id` | `<type>/<id>`, par exemple `node/123` |
| `name` | `name` sans espaces autour |
| `category_group`, `category`, `osm_tag` | voir `categories.md` |
| `address` | `<addr:housenumber> <addr:street, sinon addr:place>`, puis `, `, puis `<addr:postcode> <addr:city>`. Les parties vides et leur séparateur disparaissent |
| `phone` | première valeur de `phone`, `contact:phone`, `contact:mobile`, `mobile` |
| `email` | première valeur de `email`, `contact:email` |
| `website` | première valeur de `website`, `contact:website`, `url`, `operator:website` ; `http://` ajouté si elle ne commence pas par `http://` ou `https://` (majuscules acceptées) |
| `social` | voir ci-dessous |
| `opening_hours` | valeur brute, `;` compris |
| `lat`, `lon` | position du `node`, ou `center` pour `way` et `relation` ; vide si absent |
| `is_chain` | 1 si `brand:wikidata` ou `operator:wikidata` est rempli, sinon 0 |
| `brand` | `brand` brut |

### Réseau social

`is_social(adresse)` : l'hôte, en minuscules, est égal à un domaine de la liste ou finit par `.` suivi de ce domaine. Le schéma est
facultatif. Une adresse illisible n'est pas un réseau social.

Domaines : `facebook.com`, `fb.com`, `fb.me`, `instagram.com`, `linktr.ee`, `tiktok.com`, `x.com`, `twitter.com`, `linkedin.com`,
`snapchat.com`, `pinterest.com`, `youtube.com`, `wa.me`.

1. Si `website` est un réseau social, il devient `social`. Comportement voulu : continuer à chercher un vrai site dans les autres valeurs
   séparées par `;` et dans les clés suivantes ([B116](../audit/BUGS.md#b116)). Python s'arrête et laisse `website` vide.
2. Sinon, si `social` est vide, première clé remplie parmi `contact:facebook`, `facebook` (hôte `facebook.com`), `contact:instagram`,
   `instagram` (hôte `instagram.com`).
   - Valeur avec `://` : gardée telle quelle.
   - Valeur dont la partie avant le premier `/` est un domaine de réseau social : ajouter `https://`.
   - Sinon c'est un pseudo : `https://www.<hôte>/<valeur sans @ ni / au début>`. Un pseudo peut contenir des points
     ([B115](../audit/BUGS.md#b115) : Python prend tout pseudo avec un point pour un domaine).

`osm_url(osm_id)` = `https://www.openstreetmap.org/<osm_id>`.

## 5. User-Agent

Fourni par `config.user_agent()` :

`ProspectionCommerces/<version> (outil interne de prospection, requetes espacees; contact: <contact>)`

La partie `; contact: …` disparaît si la clé `contact` est vide, ce qui est le cas dans la version livrée ([B118](../audit/BUGS.md#b118)). La valeur de
l'en-tête doit être en ASCII : remplacer ou retirer les autres caractères ([B117](../audit/BUGS.md#b117)).
