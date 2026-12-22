# Module `jobs` : tâches de fond

## Rôle

Exécuter une tâche longue à la fois (recherche, analyse, synchro, emails) dans un fil séparé, avec progression, journal et annulation.

Dépend de : `osm` (géocodage, Overpass, exception `Cancelled`), `assistant` (téléchargement et critères), `analyzer`, `priority`, `sync` et `notion` (envoi automatique), `db`, `config`.
Utilisé par : `web` (toutes les routes qui lancent une tâche), `maintenance` (mise à jour hebdomadaire, qui appelle `search_job` sans passer par `start`).

## Une tâche (`Job`)

| Champ | Type | Départ | Sens |
|---|---|---|---|
| `kind` | texte | donné | `search`, `pending`, `preview`, `sync`, `emails`, `send` |
| `status` | texte | `running` | voir les états |
| `phase` | texte | vide | `geocode`, `comptage`, `overpass`, `analyse`, `priorite`, `notion`, `envoi` |
| `message` | texte | `Démarrage…` | dernière phrase |
| `done`, `total` | entiers | 0, 0 | progression ; `total = 0` = durée inconnue |
| `log` | liste | vide | 200 dernières lignes gardées, `HH:MM:SS` (heure locale), deux espaces, phrase |
| `result` | objet | `{}` | résultat, selon la tâche |
| `cancel` | signal | non levé | demande d'annulation |

`say(phrase, log=False)` change `message`, et ajoute la phrase au journal si `log` est vrai.

Forme JSON (`GET /api/job`, et champ `job` de `GET /api/state`) : `kind, status, phase, message, done, total, log` (60 dernières lignes), `result, elapsed`. `elapsed` = secondes entières depuis le départ ;
aujourd'hui il continue d'augmenter après la fin. Voulu : le figer à la fin. Sans tâche depuis le démarrage : `null`.

### États

| État | Quand |
|---|---|
| `running` | dès la création |
| `done` | la fonction s'est terminée sans changer l'état |
| `cancelled` | exception `Cancelled` (message `Annulé.`), ou synchro interrompue |
| `error` | toute autre exception ; `message` = texte de l'exception, ou nom de sa classe s'il est vide ; trace complète dans le journal de l'app |
| `confirm` | `search_job` attend une confirmation (grande zone) ; la tâche est finie, l'utilisateur la relance avec `confirmed` |

Tous les états sauf `running` libèrent la place.

## Une seule tâche à la fois (`JobManager`)

- `busy()` = il y a une tâche et son état est `running`.
- `start(kind, fonction, args…)` : sous verrou, refuse si `busy()`, sinon crée la tâche et la rend courante. Le fil est lancé après. Seize demandes simultanées : une passe, quinze sont refusées (testé).
- Refus : `Une tâche est déjà en cours. Attendez la fin ou annulez-la.` (HTTP 409).
- La dernière tâche terminée reste lisible jusqu'à la suivante. Rien n'est gardé après la fermeture de l'app.
- Le verrou ne vaut que dans un processus : la mise à jour hebdomadaire peut tourner en même temps que l'app [B112](../audit/BUGS.md#b112).

`POST /api/reanalyze` (un seul commerce, voir plus bas) refuse aussi si une tâche tourne, mais s'exécute dans la requête web, sans prendre la place.

### Annulation

`POST /api/cancel` lève le signal et affiche `Annulation demandée… (fin de l'étape en cours)`. Répond toujours `{"ok": true}`. Le signal est regardé :

| Étape | Délai avant l'arrêt |
|---|---|
| Géocodage | non annulable (20 s au plus) |
| Overpass | 0,5 s ; l'appel HTTP abandonné continue dans son coin |
| Analyse | avant chaque site (un site mort peut prendre 45 s) |
| Synchro Notion | avant chaque commerce ; pas pendant la lecture de la base ni pendant les réessais |
| Emails | avant chaque email |

Voulu : toutes les attentes (délai entre sites, réessais Notion, lecture paginée) s'interrompent en moins d'une seconde.

## Tâches

### `search_job(zone, groupes, force, confirmed)` : recherche par catégories

Lancée par `POST /api/search` et par la mise à jour hebdomadaire (`confirmed = true`).

1. Ligne `en cours` dans `searches`.
2. Phase `geocode`. Journal `Localisation de « {zone} »…`, puis `Zone trouvée : {libellé} ({où})` avec `où` = `dans les limites de la zone` ou `dans un rayon de {rayon_quartier_m} m`. `result.zone` = la zone.
3. Zone trop grande : erreur `« {zone} » est trop grand (région, département ou pays) : la recherche prendrait des heures et surchargerait les serveurs OpenStreetMap. Choisissez une ville ou un quartier.`
4. Si `confirmed` est faux et si la zone est une surface (`kind = "area"`), phase `comptage` :
   - journal `Estimation du nombre de commerces…`, requête Overpass de comptage ;
   - minutes = `max(1, arrondi(nombre × 0,35 × (delai_entre_sites_s + 1) / 60))`, arrondi au pair ;
   - journal `Environ {nombre} commerces dans la zone (analyse estimée : ~{minutes} min).` ;
   - si nombre **strictement supérieur** à `seuil_confirmation` (3000) : `result` reçoit `count`, `minutes`, `zone_name`, `groups` ; état `confirm` ; message
     `La zone contient environ {nombre} commerces (~{minutes} min d'analyse). Confirmez pour continuer.` ; recherche close en `à confirmer` ; fin.
5. Phase `overpass`. Journal `Recherche des commerces dans OpenStreetMap (peut prendre jusqu'à 1 à 2 minutes)…`. Une requête pour toutes les catégories. Annulation demandée : arrêt, rien n'est enregistré.
6. Enregistrer chaque commerce nommé une seule fois (premier vu), compter les nouveaux.
7. Marquer disparus les commerces connus de cette zone et de ces catégories qui ne sont pas dans la réponse. **Voulu : seulement si la réponse est complète** [B36](../audit/BUGS.md#b36).
8. Journal `{trouvés} commerces trouvés ({nouveaux} nouveaux, {disparus} disparus d'OSM).` ; `result` reçoit `found`, `new`, `gone`.
9. Choisir les sites à analyser, puis les analyser (ci-dessous) ; `result.analysed`.
10. Phase `priorite`, recalcul de toutes les priorités. Journal `Terminé : {trouvés} commerces, {analysés} sites analysés.` Recherche close en `terminée`.

### `assisted_search_job(critères, force)` : recherche de l'assistant

Lancée par `POST /api/assist/search`. Critères : voir la spécification du module `assistant`.

1. Ligne `en cours` avec la zone saisie et les types (ou, sans types, les catégories).
2. Phase `overpass`. Journal `Recherche des commerces dans OpenStreetMap…`. Téléchargement par `assistant.download`, qui peut venir de quatre sources : le cache de l'aperçu (15 min), une zone déjà téléchargée
   (`source = "base"`), Overpass (`osm`), ou la base locale si Overpass ne répond pas (`locale`). La recherche prend le nom de zone renvoyé, par exemple `Jacquard (500 m)`.
3. Annulation demandée : arrêt, rien n'est enregistré.
4. Appliquer les critères : commerces **gardés** et décompte des retirés. Seuls les gardés sont enregistrés. Conséquence sur les recherches suivantes : [B39](../audit/BUGS.md#b39).
5. Disparus :
   - source `locale` : journal `OpenStreetMap ne répond pas : utilisation des commerces déjà dans la base locale.`, aucun disparu ;
   - source `base` : journal `Zone déjà téléchargée récemment : commerces repris de la base locale.`, aucun disparu ;
   - sinon : comparer avec **tous** les commerces téléchargés (pas seulement les gardés). Un maximum ou un critère ne fait donc rien disparaître : à conserver.
     Voulu : limiter la comparaison aux catégories ou aux types **demandés** [B34](../audit/BUGS.md#b34), même quand la réponse est vide [B109](../audit/BUGS.md#b109), et seulement si elle est complète [B36](../audit/BUGS.md#b36).
6. Journal `{téléchargés} commerces dans la zone, {gardés} gardés selon vos critères ({nouveaux} nouveaux).` ; `result` reçoit `found` (gardés), `total_zone`, `new`, `gone`, `zone_name`, `removed`.
7. Analyse des sites des commerces gardés, puis phase `priorite` et recalcul des priorités.
8. Si `auto_notion` : envoi automatique (ci-dessous) ; `result.notion`.
9. Journal `Terminé : {gardés} commerces, {analysés} sites analysés.` Recherche close en `terminée`.

Il n'y a pas de seuil de confirmation ici : l'aperçu en tient lieu.

### `preview_job(critères)` : aperçu

Phase `overpass`, même téléchargement, puis `result = assistant.summarize(…)`. Journal `{found} commerces trouvés, {kept} gardés avec vos critères.` N'écrit pas dans `searches` et n'enregistre aucun commerce.

### `pending_job(zone ou rien)` : reprendre l'analyse

Analyse les sites jamais analysés, ou dont l'adresse a changé, de la zone (ou de toutes), hors disparus, les enseignes en dernier puis par ID OSM. Recalcule les priorités même en cas d'erreur ou d'annulation.
`result.analysed`. Journal `Terminé : {n} sites analysés.` Les réanalyses par ancienneté et l'envoi vers Notion n'en font pas partie.

### Synchro (`sync`), rédaction (`emails`) et envoi (`send`)

Définies dans `web`, exécutées par `start`. Pour `sync` : phase `notion` ; `done = i`, `total` = nombre de commerces, message `Envoi vers Notion : {nom}` ; à la fin
`Synchronisation terminée : {créés} créés, {mis à jour} mis à jour, {inchangés + exclus} ignorés.` ; état `cancelled` si interrompue ; `result` = résultat de `sync.sync`.
Sans jeton : erreur `Aucun token Notion. Allez dans Réglages pour le renseigner.`
Voulu : le message cite le nombre d'erreurs, et une synchro arrêtée par un refus (401, 403) finit en `error` [B90](../audit/BUGS.md#b90).

## Choix des sites à analyser (`_sites_to_analyze`)

Pour chaque commerce :

- **sans site** : si l'état n'est pas déjà `Site non trouvé (à vérifier)`, enregistrer cet état, sans score, avec un problème : la phrase « réseau social » de l'analyseur si une page sociale est connue, sinon
  `Aucun site indiqué dans OpenStreetMap (à vérifier : le commerce peut en avoir un).` Voulu : refaire ce choix quand la page sociale change [B111](../audit/BUGS.md#b111) ;
- **avec site**, à analyser si l'une des conditions est vraie :
  - jamais analysé, ou adresse différente de celle de la dernière analyse ;
  - dernière analyse vieille de `reanalyse_apres_jours` (7) jours ou plus ;
  - dernier état `Cassé` ou `Non vérifiable (à regarder)` ;
  - `force`.

## Analyse des sites (`_analyze`)

Phase `analyse`, `total` = nombre de commerces. Journal `Analyse de {n} sites (une requête toutes les {delai} s environ)…`. En série, pour chaque commerce : regarder l'annulation, message `Analyse de {nom} — {adresse}`, analyser, enregistrer aussitôt.

- Une adresse déjà analysée dans la même tâche (texte identique) réutilise le résultat, sans requête ni attente. Voulu : réutiliser la page téléchargée mais refaire le barème par catégorie [B106](../audit/BUGS.md#b106).
- Attente de `delai_entre_sites_s` (1,5 s) après chaque adresse visitée, la dernière comprise, même si le site suivant est chez un autre hébergeur.
- Voulu : une erreur imprévue sur un site le classe `Cassé` (adresse invalide) ou le signale, et l'analyse continue [B35](../audit/BUGS.md#b35).

### Durée

Attente seule = 1,5 s × nombre d'adresses distinctes (mesuré avec une horloge simulée). L'app estime 1 s de plus par site pour l'analyse.

| Adresses distinctes | Attente seule | Estimation de l'app |
|---|---|---|
| 100 | 2 min 30 | 4 min |
| 500 | 12 min 30 | 21 min |
| 1000 | 25 min | 42 min |
| 3000 | 1 h 15 | 2 h 05 |

Ce n'est pas un bug : c'est une politesse voulue (le User-Agent dit « requetes espacees »). Mais elle est mal placée : l'attente protège un hébergeur, or deux sites qui se suivent sont presque toujours chez des hébergeurs
différents. À l'inverse, pour un même site, l'analyseur peut enchaîner jusqu'à trois ou quatre requêtes (avec et sans `www`, `http` après `https`, page d'accueil après un 404) sans aucune attente.

Pour la version Rust :

- 8 analyses en parallèle ;
- par nom de domaine enregistrable (`exemple.fr`) : une requête à la fois et 1,5 s entre deux requêtes ;
- par adresse IP (hébergements mutualisés, Wix, Google) : 2 requêtes à la fois au plus ;
- les adresses identiques ne sont téléchargées qu'une fois ;
- écritures en base par un seul fil ; `done` compte les commerces terminés ; l'annulation arrête les analyses en attente.

1000 sites passeraient d'environ 42 min à 2 ou 3 min, sans charger davantage un hébergeur donné.
Nominatim (1 requête par seconde) et Overpass (une requête par recherche) restent strictement en série.

## Envoi automatique vers Notion (`_auto_sync`)

1. Ignoré si le jeton manque, si `notion_database_id` est vide, ou si aucun commerce n'est gardé : journal `Notion non configuré : envoi automatique ignoré.` et `{"error": "Notion non configuré (Réglages)"}`.
   Voulu : accepter aussi une page parente configurée (la base est alors créée), et ne pas parler de réglages quand la liste est vide [B107](../audit/BUGS.md#b107).
2. Phase `notion`, journal `Envoi des commerces dans Notion…`, `sync.sync` limité aux commerces gardés.
3. Succès : journal `Notion : {créés} fiches créées, {mis à jour} mises à jour.` et `{"created", "updated", "errors": nombre}`.
4. Erreur Notion ou de configuration : journal `Notion : envoi automatique impossible ({phrase}).` et `{"error": phrase}`. La recherche se termine normalement.

Voulu : une annulation pendant cette phase finit la tâche en `cancelled`, et les fiches en échec sont comptées dans le message [B105](../audit/BUGS.md#b105).

## Priorités

`recompute_priorities` recalcule la priorité et la raison de **tous** les commerces, puis les enregistre en une transaction. Appelée à la fin d'une recherche ou d'une reprise, et après une annulation. Voulu : aussi après une erreur [B108](../audit/BUGS.md#b108).

`reanalyze_one(id)` : si le commerce a un site, analyse immédiate (sans délai, sans condition d'âge) et enregistrement ; dans tous les cas, recalcul de sa seule priorité. Commerce inconnu : 404.

## Fin d'une recherche dans l'historique (`searches`)

| Statut | Quand | `found`, `new`, `gone` |
|---|---|---|
| `en cours` | départ | vides |
| `terminée` | fin normale | valeurs réelles |
| `à confirmer` | grande zone ; `message` = `{n} commerces` | 0 |
| `annulée` | annulation ; les priorités sont recalculées | 0 ; voulu : les valeurs déjà connues [B110](../audit/BUGS.md#b110) |
| `erreur` | exception ; `message` = son texte | 0 ; voulu : idem |
| `interrompue` | au démarrage suivant ; `message` = `app fermée pendant la recherche` | 0 |

Après une erreur ou une annulation, la ligne n'est jamais laissée « en cours » et la place est libérée (testé). Ce qui a été enregistré et analysé est conservé.

## Reprise après interruption

Au démarrage de l'app :

1. toute recherche `en cours` devient `interrompue`. Voulu : pas si un autre processus vivant la mène [B112](../audit/BUGS.md#b112) ;
2. s'il y en avait au moins une et s'il reste des sites jamais analysés, `pending_job` démarre seul, **toutes zones confondues**. Il analyse donc aussi les sites d'une recherche que l'utilisateur avait annulée ;
3. l'envoi automatique vers Notion demandé pour la recherche interrompue n'est pas repris.

## Tests

`tests/audit/test_synchro.py` : `test_b36…12` (bugs), `test_une_seule_tache_a_la_fois`, `test_erreur_et_annulation_ferment_la_recherche`, `test_un_maximum_ne_fait_rien_disparaitre`, `test_attente_entre_sites`,
`test_reanalyse_selon_l_age` (règles à conserver).
