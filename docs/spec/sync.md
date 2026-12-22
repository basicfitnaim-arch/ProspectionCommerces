# Module `sync` : synchronisation avec la base Notion partagée

## Rôle

Envoyer les commerces de la base locale dans une base Notion commune aux trois postes, et relire les colonnes remplies à la main.
La base Notion est le seul endroit partagé : chaque poste a sa propre base SQLite.

Dépend de : `notion` (client), `db` (base locale), `config` (`notion_database_id`, `notion_exclure_chaines`, `notion_priorite_min`,
`NOTION_TOKEN`, `NOTION_PARENT_PAGE_ID`), `analyzer` (noms des états), `osm.osm_url`.

## Garanties à tenir

1. Un commerce = une fiche, identifiée par la colonne « ID OSM » (`node/123`, `way/45`, `relation/6`).
2. Les colonnes manuelles ne sont jamais envoyées lors d'une mise à jour.
3. Un commerce disparu d'OpenStreetMap n'est ni supprimé ni archivé dans Notion.

Les garanties 1 et 2 ne sont pas tenues dans tous les cas aujourd'hui : [B21](../audit/BUGS.md#b21), [B25](../audit/BUGS.md#b25), [B04](../audit/BUGS.md#b04).

## Schéma de la base Notion

Titre : `Prospection commerces`. Icône : 🎯. Colonnes, dans l'ordre de création :

| Colonne | Type | Options (couleur) | Propriétaire | Champ local |
|---|---|---|---|---|
| `Nom` | title | | app | `name` |
| `ID OSM` | rich_text | | app (clé) | `osm_id` |
| `Catégorie` | select | créées à la volée | app | `category` |
| `Adresse` | rich_text | | app | `address` |
| `Téléphone` | phone_number | | app | `phone` |
| `Email` | email | | app | `email` |
| `Site` | url | | app | `website` |
| `État du site` | select | `Site non trouvé (à vérifier)` (purple), `Cassé` (red), `Faible` (orange), `Correct` (green), `Non vérifiable (à regarder)` (gray) | app | `site_state` |
| `Score` | number, format `number` | | app | `score` |
| `Priorité` | number, format `number` | | app | `priority` |
| `Raison priorité` | rich_text | | app | `priority_reason` |
| `Problèmes` | rich_text | | app | `problems` |
| `Lien OSM` | url | | app | `https://www.openstreetmap.org/{osm_id}` |
| `Dernière analyse` | date | | app | `analyzed_at` |
| `Statut` | select | `À contacter` (blue), `Contacté` (yellow), `Relancé` (orange), `Intéressé` (purple), `Client` (green), `Pas intéressé` (gray), `Ne pas contacter` (red) | équipe | `notion_status` |
| `Assigné à` | people | | équipe | `notion_assigned` |
| `Notes` | rich_text | | équipe | jamais lue ni écrite |
| `Relancer le` | date | | équipe | `notion_relance` |
| `Potentiel` | select | `Fort` (green), `Moyen` (yellow), `Faible` (gray) | équipe | `potential` |
| `Note potentiel` | rich_text | | équipe | `potential_note` |
| `Email envoyé le` | date | | module `emails` | `email_sent_at` |

Qui écrit quoi :

| Colonnes | Création de fiche | Mise à jour | Autre écriture |
|---|---|---|---|
| Les 14 colonnes « app » | oui | oui, toutes à la fois | non |
| `Statut` | `À contacter` | jamais | bouton « Marquer Contacté » (`emails.mark_contacted`) |
| `Potentiel`, `Note potentiel` | si saisis en local et en attente | jamais | enregistrement depuis la fiche (`set_potential`) |
| `Email envoyé le` | jamais (voulu : oui) [B06](../audit/BUGS.md#b06) | jamais (voulu : si la date locale est plus récente) [B06](../audit/BUGS.md#b06) | après chaque envoi réel (`emails.send`) |
| `Assigné à`, `Notes`, `Relancer le` | jamais | jamais | jamais |

## Valeurs envoyées (`build_properties`)

| Colonne | Valeur exacte |
|---|---|
| Textes (`Nom`, `ID OSM`, `Adresse`, `Raison priorité`, `Problèmes`) | coupés à 2000 caractères ; `[{"type":"text","text":{"content": …}}]`, ou `[]` si vide |
| `Catégorie` | `{"name": …}` coupé à 100 caractères puis `,` remplacée par une espace ; `null` si vide |
| `Téléphone`, `Email` | coupés à 200 ; `null` si vide |
| `Site` | coupé à 2000 ; `null` si vide |
| `État du site` | `{"name": état}` ; `null` si jamais analysé |
| `Score`, `Priorité` | nombre, ou `null` |
| `Problèmes` | une ligne par problème, précédée de `• `, jointes par `\n`, puis coupées à 2000 |
| `Dernière analyse` | `{"start": analyzed_at}` (ISO 8601 en UTC, `2026-01-05T08:00:00+00:00`) ; `null` sinon |

Si la colonne titre de la base ne s'appelle pas `Nom`, la valeur de `Nom` est envoyée sous le vrai nom de la colonne titre.

Voulu : lors d'une **mise à jour**, ne pas envoyer `Téléphone`, `Email` et `Adresse` quand la valeur locale est vide, pour ne pas effacer ce qu'un associé a complété
[B07](../audit/BUGS.md#b07).

## Empreinte (`digest`)

`digest(props)` = les 20 premiers caractères hexadécimaux du SHA-256 de l'objet `properties` (après renommage de la colonne titre, sans `Statut` ni potentiel),
écrit en JSON UTF-8 avec : clés triées par point de code à tous les niveaux, séparateurs `", "` et `": "`, caractères accentués non échappés, `\n` échappé.

Exemple de texte haché, qui donne `8846addcf745bbd013c6` :

```
{"Adresse": {"rich_text": []}, "Catégorie": {"select": {"name": "Bar  tabac"}}, "Dernière analyse": {"date": null}, "Email": {"email": null}, "ID OSM": {"rich_text": [{"text": {"content": "node/1"}, "type": "text"}]}, "Lien OSM": {"url": "https://www.openstreetmap.org/node/1"}, "Nom": {"title": [{"text": {"content": "Chez Paul"}, "type": "text"}]}, "Priorité": {"number": 0}, "Problèmes": {"rich_text": [{"text": {"content": "• a\n• b"}, "type": "text"}]}, "Raison priorité": {"rich_text": []}, "Score": {"number": null}, "Site": {"url": null}, "Téléphone": {"phone_number": null}, "État du site": {"select": null}}
```

(commerce `node/1`, « Chez Paul », catégorie `Bar, tabac`, priorité 0, problèmes `a` et `b`, tout le reste vide).

L'empreinte est enregistrée dans `notion_hash`. Si la version Rust change le calcul, chaque fiche sera réécrite une fois (0,35 s par fiche) : sans danger une fois
[B20](../audit/BUGS.md#b20) corrigé.

## Trouver ou créer la base (`ensure_database`)

1. `notion_database_id` présent dans `config.json` (identifiant extrait d'une adresse si besoin) :
   1. `GET /databases/{id}` ; si `data_sources` est vide : erreur `La base Notion indiquée n'a pas de source de données.`
   2. prendre la **première** data source et lire ses colonnes ;
   3. colonnes manquantes = colonnes du schéma absentes **par leur nom** ; `Nom` est ignoré si une colonne de type `title` existe déjà ;
   4. s'il en manque : journal `Ajout des colonnes manquantes dans Notion : {noms séparés par « , »}` puis `PATCH /data_sources/{id}`.
2. Sinon, `NOTION_PARENT_PAGE_ID` présent dans `.env` : journal `Création de la base « Prospection commerces » dans Notion…`, création avec tout le schéma, enregistrement de
   l'identifiant dans `config.json`.
3. Sinon : erreur `Aucune base Notion configurée. Indiquez dans les Réglages la page Notion où créer la base (ou l'adresse d'une base existante).`

Une colonne renommée dans Notion est recréée vide sous son ancien nom. Les options existantes d'un select ne sont pas modifiées.

Voulu : contrôler aussi le **type** de chaque colonne attendue. Si `Statut` n'est plus un `select`, accepter le type `status` en lecture et en écriture, ou arrêter avec un message
qui nomme la colonne. Ne jamais lire « vide » en silence [B23](../audit/BUGS.md#b23).

`ensure_columns` (bouton « Mettre à jour les colonnes Notion ») fait seulement les étapes 1.1 à 1.4 et renvoie la liste des colonnes ajoutées. Sans base configurée : `Aucune base Notion configurée.`

## Synchronisation (`sync`)

Entrées : base locale, client, signal d'annulation, `progress(i, total, nom)`, `log(texte)`, `only_ids` (ensemble d'ID OSM, ou rien pour tout envoyer).

### 1. Lecture

1. Trouver la base (ci-dessus), relire ses colonnes.
2. Journal `Lecture de la base Notion existante…`. Lire **toutes** les fiches avec les seules colonnes `ID OSM`, `Statut`, `Assigné à`, `Relancer le`, `Potentiel`, `Note potentiel`, `Email envoyé le`.
3. Ignorer les fiches à la corbeille (`in_trash` ou `archived`) et celles dont « ID OSM » est vide (fiches créées à la main). L'ID est débarrassé des espaces autour.
4. Regrouper par ID OSM : `ID → [fiches]`, dans l'ordre renvoyé par Notion.
5. Journal `{nombre de fiches} fiches déjà dans Notion.`

Valeur lue selon le type : select → nom ; date → `start` ; people → noms joints par `, ` (`?` si le nom manque) ; texte → concaténation ; vide → rien.

### 2. Retour vers la base locale

Pour chaque ID OSM connu en local, même hors de `only_ids`, en une seule transaction :

| Colonne Notion | Champ local | Règle actuelle |
|---|---|---|
| `Statut` | `notion_status` | remplacé, y compris par vide |
| `Assigné à` | `notion_assigned` | remplacé |
| `Relancer le` | `notion_relance` | remplacé |
| `Potentiel`, `Note potentiel` | `potential`, `potential_note` | remplacés, et `potential_dirty` remis à 0 |
| `Email envoyé le` | `email_sent_at` | la plus récente des deux dates (comparaison de textes ISO) ; vide = inchangé |

Un commerce présent dans Notion mais inconnu en local est ignoré.

Voulu :

- si `potential_dirty = 1`, la saisie locale gagne : elle est envoyée dans Notion, et `potential_dirty` ne repasse à 0 qu'après une écriture réussie [B04](../audit/BUGS.md#b04) [B05](../audit/BUGS.md#b05) ;
- enregistrer aussi l'identifiant de la fiche (`notion_page_id`) pour tous les commerces lus, pas seulement ceux qu'on envoie [B19](../audit/BUGS.md#b19) ;
- plusieurs fiches pour un même ID : retenir le statut le plus prudent, dans l'ordre `Ne pas contacter`, `Client`, `Pas intéressé`, `Intéressé`, `Relancé`, `Contacté`, `À contacter` [B22](../audit/BUGS.md#b22) ;
- ne pas écraser une valeur changée en local après le début de la lecture [B91](../audit/BUGS.md#b91) ;
- comparer les dates comme des instants, pas comme des textes.

### 3. Envoi

Commerces de la base locale (disparus compris), triés par priorité décroissante puis par nom, filtrés par `only_ids`. Pour chacun :

1. Si l'annulation est demandée : arrêt.
2. `progress(i, total, nom)`.
3. **Exclusion**, seulement si la fiche n'existe pas encore dans Notion. Exclu si : disparu d'OSM ; ou enseigne nationale et `notion_exclure_chaines` (vrai par défaut) ; ou priorité (0 si absente)
   strictement inférieure à `notion_priorite_min` (0 par défaut). Une fiche déjà présente continue d'être mise à jour dans tous les cas.
4. Calculer les valeurs et l'empreinte.
5. Fiche existante : si `notion_page_id` local = la fiche trouvée et `notion_hash` = l'empreinte → **inchangé**, aucun appel. Sinon `PATCH` de la première fiche → **mis à jour**.
6. Fiche absente : `POST` avec les colonnes « app », `Statut = À contacter`, et le potentiel et sa note si `potential_dirty` et si le potentiel est renseigné → **créé**.
7. Enregistrer aussitôt `notion_page_id`, `notion_hash`, `notion_synced_at` : une synchro interrompue reprend sans doublon.

Une erreur Notion sur un commerce ajoute `{nom} : {phrase de l'erreur}` à la liste des erreurs et passe au suivant. Sur 401 ou 403 : arrêt.

Voulu :

- **avant chaque création**, redemander à Notion les fiches dont « ID OSM » égale l'ID (filtre `{"property": "ID OSM", "rich_text": {"equals": id}}`), une requête par commerce ou par lot de 100 avec `or`. Après la
  création, relire : si deux fiches existent, garder la plus ancienne (`created_time`) et mettre la sienne à la corbeille [B21](../audit/BUGS.md#b21) ;
- lire aussi `Dernière analyse`. Si la fiche porte une analyse plus récente que la locale, ne pas envoyer `État du site`, `Score`, `Priorité`, `Raison priorité`, `Problèmes`, `Dernière analyse` [B20](../audit/BUGS.md#b20) ;
- commerce qui avait une fiche (`notion_page_id` connu) et qui n'en a plus : ne pas recréer sans le dire. Si on recrée, reprendre le dernier `Statut` connu, jamais `À contacter` [B24](../audit/BUGS.md#b24) ;
- à la création, envoyer `Email envoyé le` si une date locale existe ; en mise à jour, si la date locale est plus récente que celle de Notion [B06](../audit/BUGS.md#b06) ;
- envoyer une note même sans potentiel [B05](../audit/BUGS.md#b05) ;
- coupure réseau, 404 sur la base ou service indisponible : arrêter après 3 échecs de suite et le dire [B89](../audit/BUGS.md#b89).

### Résultat

| Clé | Sens |
|---|---|
| `created`, `updated`, `unchanged`, `excluded` | nombres de commerces |
| `errors` | liste de phrases |
| `duplicates_existing` | nombre d'ID OSM qui ont plusieurs fiches |
| `total_notion` | nombre d'ID OSM distincts dans Notion après la synchro |
| `cancelled` | annulation demandée |

Le calcul de `cancelled` regarde le signal à la fin : une annulation cliquée pendant le tout dernier commerce donne `true` alors que tout est envoyé.

L'affichage des tâches `sync` est décrit dans [jobs.md](jobs.md). Une synchro arrêtée ou avec des erreurs ne doit pas s'annoncer « terminée » [B90](../audit/BUGS.md#b90).

## Potentiel (`set_potential`)

Entrées : ID OSM, potentiel (`Fort`, `Moyen`, `Faible` ou vide), note (coupée à 2000 par la route, 300 dans l'interface).

- Commerce inconnu : erreur (404 côté web). Potentiel inconnu : erreur (400 côté web).
- Fiche connue (`notion_page_id`) et jeton présent : écriture **immédiate** dans Notion, puis en local avec `potential_dirty = 0`. Si Notion échoue, rien n'est enregistré et la route répond 502 `Potentiel non enregistré : …`.
- Sinon : enregistrement local avec `potential_dirty = 1`. L'interface promet alors : `Enregistré ici ; sera envoyé dans Notion à la prochaine synchronisation (fiche pas encore créée).` Promesse non tenue si un associé a déjà créé la fiche [B04](../audit/BUGS.md#b04).

## Test de connexion (`check_connection`, route `GET /api/settings`)

Réponse : `token_present`, `token_hint` (4 premiers + `…` + 4 derniers caractères si le jeton dépasse 12 caractères, sinon vide), `parent_page`, `database_id`, `ok`, `bot`, `database_title`, `database_url`, `rows` (toujours `null`), `message`.

| Situation | `ok` | `message` |
|---|---|---|
| Pas de jeton | false | `Aucun token Notion : collez-le ci-dessous.` |
| Base configurée et lisible | true | `Connexion OK : la base est accessible.` |
| Pas de base, page parente lisible | true | `Connexion OK : la base sera créée dans la page indiquée à la première synchronisation.` |
| Ni base ni page | true | `Token valide. Indiquez la page Notion où créer la base (ou une base existante).` |
| Erreur Notion | false | phrase de l'erreur |

`bot` = nom renvoyé par `GET /users/me`, ou `intégration`. Le test ne vérifie ni les droits d'écriture ni les colonnes.

## Durées

Au moins 0,35 s par fiche créée ou modifiée et par lot de 100 fiches lues. 1000 créations = 6 min environ, 3000 = 18 min. Une synchro sans changement ne coûte que la lecture.

## Tests

`tests/audit/test_synchro.py` : `test_b04…13` (bugs), `test_colonnes_manuelles_jamais_envoyees`, `test_sans_changement_aucune_ecriture`, `test_synchro_annulee_reprend_sans_doublon`,
`test_regles_d_exclusion`, `test_commerce_disparu_reste_dans_notion`, `test_limites_de_notion_respectees`, `test_colonnes_manquantes_ajoutees` (règles à conserver).
