# Module `notion` : client de l'API Notion

## Rôle

Appeler l'API HTTP de Notion en respectant ses limites, et traduire ses erreurs en phrases affichables.
Le module ne connaît rien des commerces : la correspondance des colonnes est dans [sync.md](sync.md).

Dépend de : `requests`, une horloge monotone, un générateur aléatoire. N'utilise ni la base locale ni la configuration : le jeton
est passé au constructeur.
Utilisé par : `sync`, `jobs` (envoi automatique), `web` (réglages, potentiel, synchro), `emails` (statut, date d'envoi), `maintenance` (hebdo).

## Constantes

| Nom | Valeur |
|---|---|
| URL de base | `https://api.notion.com/v1` |
| Version d'API (`Notion-Version`) | `2025-09-03` (une base contient des « data sources » ; les lignes et les colonnes appartiennent à la data source) |
| Intervalle minimal entre deux appels | 0,35 s |
| Nombre d'essais | 5 (numérotés 0 à 4) |
| Délai d'attente par appel | 30 s (connexion et lecture) |

## En-têtes envoyés

```
Authorization: Bearer <jeton>
Notion-Version: 2025-09-03
Content-Type: application/json
```

Aucun `User-Agent` particulier. Le jeton ne doit jamais apparaître dans un message ou un journal.

## Limite de débit

- Un verrou par client entoure : calcul de l'attente (`0,35 − temps écoulé depuis le départ du dernier appel`), sommeil si l'attente est
  positive, mise à jour de l'heure de départ. L'appel HTTP lui-même se fait hors du verrou. Chaque essai passe par cette étape.
- La limite est propre à chaque instance. Chaque route web crée son client : deux tâches simultanées, ou trois postes avec le même
  jeton, dépassent ensemble les 3 requêtes/s de Notion. Le 429 est alors le vrai régulateur.
- Rust : un seul limiteur par processus, partagé par tous les appels.

## Réessais

Pour chaque essai `n` de 0 à 4 :

| Réponse | Action actuelle | Attente avant l'essai suivant |
|---|---|---|
| Erreur réseau (DNS, connexion, TLS, délai dépassé) | nouvel essai ; au 5e, erreur `(0, "network", "Notion injoignable : <détail>")` | `2^n` s, soit 1, 2, 4, 8 (15 s en tout) |
| 429 avec `code = "public_api_request_blocked"` | erreur immédiate `(429, code, message ou "bloqué")` | aucune |
| 429 | nouvel essai | en-tête `Retry-After` en secondes (décimales acceptées), 1 s s'il manque, plus un aléa de 0 à 0,5 s |
| 500 et plus (dont 529) | nouvel essai | `min(30, 2^n + aléa de 0 à 1)` s |
| 400 à 499 sauf 429 | erreur immédiate `(statut, code, message)` | aucune |
| moins de 400 | corps JSON renvoyé | — |

- `code` et `message` viennent du corps JSON de Notion. S'ils manquent : `code = ""`, `message` = les 300 premiers caractères du corps brut.
- Après cinq 429 ou 5xx : erreur `(dernier statut, "retry_exhausted", "Notion ne répond pas correctement, réessayez plus tard.")`.
- Mesuré : cinq 503 = environ 33 s d'attente ; cinq 429 avec `Retry-After: 30` = environ 151 s.
- Une réponse 2xx dont le corps n'est pas du JSON est lue comme un objet vide `{}`.

Comportement voulu dans la version Rust :

- **Ne jamais rejouer à l'aveugle une création** (`POST /pages`, `POST /databases`) après une erreur réseau ou un 5xx : la première demande a pu
  aboutir. Il faut d'abord chercher la fiche par « ID OSM » [B25](../audit/BUGS.md#b25). Les `GET`, `PATCH` et `POST …/query` peuvent être rejoués.
- **409 `conflict_error`** : réessayer comme un 5xx [B92](../audit/BUGS.md#b92).
- Ne pas dormir après le dernier essai (aujourd'hui 16 à 17 s perdues sur un 5xx, un `Retry-After` entier sur un 429).
- Une réponse 2xx illisible est une erreur, jamais une réponse vide : une lecture de base « vide » ferait recréer toutes les fiches.
- Les attentes doivent pouvoir être interrompues par l'annulation de la tâche.

## Appels disponibles

| Fonction | Appel HTTP | Corps |
|---|---|---|
| `me()` | `GET /users/me` | — |
| `get_database(id)` | `GET /databases/{id}` | — |
| `get_data_source(id)` | `GET /data_sources/{id}` | — |
| `update_data_source(id, colonnes)` | `PATCH /data_sources/{id}` | `{"properties": colonnes}` |
| `create_database(page, titre, colonnes)` | `POST /databases` | voir ci-dessous |
| `query_all(id, colonnes?)` | `POST /data_sources/{id}/query` | `{"page_size": 100, "start_cursor"?: …}` |
| `create_page(id, valeurs)` | `POST /pages` | `{"parent": {"type": "data_source_id", "data_source_id": id}, "properties": valeurs}` |
| `update_page(page, valeurs)` | `PATCH /pages/{page}` | `{"properties": valeurs}` |
| `get_page(page)` | `GET /pages/{page}` | — |

Création de la base :

```json
{
  "parent": {"type": "page_id", "page_id": "<page>"},
  "title": [{"type": "text", "text": {"content": "<titre>"}}],
  "icon": {"type": "emoji", "emoji": "🎯"},
  "initial_data_source": {"properties": { … }}
}
```

La réponse contient `id` (la base) et `data_sources[0].id` (la data source).

### Pagination de `query_all`

1. Paramètres d'URL : `filter_properties=<id de colonne>` répété pour chaque colonne voulue ; aucun paramètre si la liste est vide.
   Les identifiants sont ceux du champ `id` renvoyé par `GET /data_sources/{id}`, passés tels quels puis encodés dans l'URL.
2. Pages de 100. Tant que `has_more` est vrai, rappel avec `start_cursor = next_cursor`.
3. Les `results` sont accumulés dans l'ordre reçu. Aucun filtre ni tri n'est demandé.
4. Une erreur au milieu fait échouer toute la lecture : une lecture partielle n'est jamais utilisée. À conserver.

Rust : s'arrêter en erreur si `has_more` est vrai sans `next_cursor` (aujourd'hui, boucle sans fin).

## Erreurs

`NotionError(status: int, code: str, message)`. Phrase affichée (`friendly`), premier cas qui correspond :

| Condition | Texte |
|---|---|
| statut 401 | `Token Notion refusé : vérifiez qu'il est bien copié en entier dans les Réglages.` |
| statut 404 ou code `object_not_found` | `Notion ne trouve pas la page ou la base. Ouvrez-la dans Notion → menu « ••• » → « Connexions » → ajoutez votre intégration.` |
| statut 403 | `L'intégration Notion n'a pas les droits nécessaires (lecture, modification et création de contenu).` |
| autre | `Erreur Notion {statut} ({code}) : {message}` |

Voulu : une phrase dédiée pour la coupure réseau (statut 0), par exemple « Notion est injoignable : vérifiez la connexion internet », sans le texte
technique de la bibliothèque [B93](../audit/BUGS.md#b93).

## Limites de Notion à respecter

| Donnée | Limite | Où elle est appliquée |
|---|---|---|
| Texte d'un bloc `rich_text` ou `title` | 2000 caractères | `sync` coupe à 2000 |
| Nom d'option de `select` | 100 caractères, pas de virgule | `sync` coupe à 100 et remplace `,` par une espace (catégorie) |
| URL | 2000 caractères | `sync` coupe à 2000 |
| Téléphone, email | 200 caractères | `sync` coupe à 200 |
| Débit | environ 3 requêtes/s par intégration | intervalle de 0,35 s et 429 |

Python coupe en points de code Unicode. Si Notion compte en unités UTF-16, un texte de 2000 caractères contenant des emojis pourrait être refusé : point
non vérifiable hors ligne. En Rust, couper sur 2000 unités UTF-16 est sûr dans les deux cas (sans casser une paire).

## Tests

`tests/audit/test_synchro.py` : `test_b25…03`, `test_429_attend_retry_after`, `test_5xx_reessaye_puis_abandonne_au_5e`, `test_espacement_des_appels`,
`test_sans_changement_aucune_ecriture` (pagination). La classe `FauxNotion` de ce fichier simule l'API et peut servir de modèle.
