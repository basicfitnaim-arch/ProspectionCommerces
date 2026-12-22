# Module `maintenance`

## Rôle

Journal d'erreurs, diagnostic à copier, tâche hebdomadaire et sa programmation dans Windows.

Dépendances : `config`, `sync`, `jobs`, `notion`, `db`, HTTP (état d'Overpass), `schtasks`.

## Journal

`setup_logging()` crée `data/` si besoin, puis ajoute un fichier tournant au journal racine. Un second appel ne fait rien.

| Réglage | Valeur |
|---|---|
| Fichier | `data/app.log`, UTF-8 |
| Taille maximale | 1 000 000 octets |
| Anciens fichiers | 3 (`app.log.1` à `app.log.3`) |
| Format | `%(asctime)s %(levelname)s %(name)s : %(message)s` |
| Niveau | INFO ; WARNING pour `waitress` et `urllib3` |

Messages écrits :

| Source | Message |
|---|---|
| `app` | démarrage (version, exe ou non), ouverture et fermeture de la fenêtre, échec de la sauvegarde |
| `hebdo` | déroulement de la tâche, voir plus bas |
| `jobs` | `Tâche <type> en erreur`, avec la trace |
| `emails` | `Date d'envoi non écrite dans Notion pour <osm_id>`, avec la trace |
| Flask | trace de toute erreur 500 |

Voulu : quand deux processus tournent, aucun message n'est perdu et les anciens fichiers restent [B154](../audit/BUGS.md#b154).

`log_tail(80)` renvoie les 80 dernières lignes de `app.log`. Les octets invalides sont remplacés. Fichier absent : texte vide.

## Masquage des secrets

Appliqué au journal inclus dans le diagnostic. Règles actuelles, dans cet ordre :

1. `(ntn_|secret_|sk-ant-)[A-Za-z0-9_\-]+` devient `\1•••` ;
2. `(?i)(password|mot de passe|token)\s*[=:]\s*\S+` devient `\1=•••`.

L'interface promet : « Il ne contient aucun mot de passe ni token. » Comportement voulu :

- la valeur de chaque secret du `.env` est remplacée où qu'elle soit, avec et sans espaces [B54](../audit/BUGS.md#b54) ;
- sont aussi masqués `github_pat_`, `ghp_`, `gho_`, `ghu_`, `ghs_`, `ghr_`, ce qui suit `Bearer` ou `Basic`, et les identifiants dans une URL [B55](../audit/BUGS.md#b55) ;
- les noms avec tirets bas (`SMTP_MOT_DE_PASSE`) et les formes `'password': '…'` sont reconnus [B54](../audit/BUGS.md#b54) ;
- le masquage porte sur tout le diagnostic, pas seulement sur le journal.

## Diagnostic

`GET /api/diagnostic` renvoie :

| Clé | Contenu |
|---|---|
| `app` | `ProspectionCommerces 1.1` |
| `python` | version de Python (en Rust : version de compilation) |
| `systeme` | par exemple `Windows 11` |
| `dossier` | chemin de `ROOT` |
| `base.taille_mo` | taille de la base / 1 000 000, une décimale ; 0 si absente |
| `base.commerces` | nombre de commerces |
| `base.avec_site` | commerces dont `website` n'est ni vide ni nul |
| `base.en_attente` | sites à analyser |
| `dernieres_recherches` | 5 dernières recherches : `zone`, `status`, `found`, `started_at` |
| `overpass` | texte, voir ci-dessous |
| `notion` | `ok`, `message`, `base` (titre) |
| `planification` | état de la tâche |
| `journal` | 80 dernières lignes, masquées |

État d'Overpass : `GET` sur `overpass_url` dont le dernier segment est remplacé par `status`, délai de 8 s, User-Agent de l'app. Le texte joint par `; ` les 3 premières lignes qui contiennent `Rate limit` ou `available`. Aucune ligne : `HTTP <code>`. Erreur réseau : `injoignable (<classe d'erreur>)`. Seul le premier serveur est testé.

L'interface affiche le JSON indenté de 2 espaces, puis `--- Journal (dernières lignes) ---`, puis le journal ou `(vide)`.

## Tâche hebdomadaire

Commande : `ProspectionCommerces.exe --hebdo`. Aucun écran, aucun serveur. Ordre : `ensure_user_files`, `setup_logging`, `run_weekly`, puis sortie avec le code renvoyé. Cette voie ne fait pas de sauvegarde de la base.

1. Lire `zones_suivies` (zones vides ignorées) et `categories_defaut`.
2. Aucune zone : avertissement `Aucune zone suivie : rien à faire (Réglages → Mise à jour hebdomadaire).`, code 0.
3. Pour chaque zone, dans l'ordre : recherche complète avec confirmation automatique, donc sans le seuil `seuil_confirmation`. Une erreur est journalisée (`Échec de la mise à jour de <zone>`) et comptée, puis on passe à la suivante. Pause de 5 s après chaque zone, même la dernière.
4. Si `NOTION_TOKEN` et `notion_database_id` existent et que `hebdo_synchro_notion` est vrai : synchronisation complète. Une erreur est journalisée (`Échec de la synchro Notion`) et comptée.

| Code | Sens |
|---|---|
| 0 | aucune erreur, ou aucune zone suivie |
| 1 | au moins une zone en échec, ou synchronisation en échec |

Voulu : une fiche refusée par Notion est journalisée et donne le code 1 [B153](../audit/BUGS.md#b153) ; l'app ouverte pendant la tâche ne la déclare pas interrompue et ne refait pas son travail [B112](../audit/BUGS.md#b112).

## Programmation dans Windows

Nom de la tâche : `Prospection commerces - mise a jour hebdo`.

Création (délai de 30 s) :

    schtasks /Create /F /SC WEEKLY /D MON /ST 08:00 /TN "Prospection commerces - mise a jour hebdo" /TR "\"<exe>\" --hebdo"

Suppression (délai de 30 s) :

    schtasks /Delete /F /TN "Prospection commerces - mise a jour hebdo"

État (délai de 15 s) :

    schtasks /Query /TN "Prospection commerces - mise a jour hebdo"

- Commande planifiée dans l'exe : `"<exe>" --hebdo`. Depuis les sources : `"<pythonw.exe>" "<ROOT>\app.py" --hebdo`, avec `python.exe` si `pythonw.exe` n'existe pas.
- `/TR` est limité par Windows à environ 261 caractères.
- `/F` remplace une tâche existante. `MON` est accepté par un Windows en français.

| Situation | Texte renvoyé |
|---|---|
| `/Query` renvoie 0 | `programmée (chaque lundi à 8 h)` |
| `/Query` renvoie autre chose | `non programmée` |
| `schtasks` absent ou trop lent, à la lecture de l'état | `inconnue` |
| Hors Windows | `non disponible (Windows uniquement ; voir README pour cron)` |

Création refusée : erreur 400 `Windows a refusé de créer la tâche : <message de Windows>`. Suppression refusée : pas d'erreur, l'état réel est renvoyé. Hors Windows, `set_schedule` échoue avec `La programmation automatique n'existe que sous Windows. Sous macOS/Linux, ajoutez à cron : 0 8 * * 1 <commande>`.

Voulu :

- l'état vérifie que la tâche vise l'exe courant, qu'il existe et qu'elle est activée, et montre le dernier passage [B56](../audit/BUGS.md#b56) ;
- les messages de Windows sont lus dans la page de codes OEM [B155](../audit/BUGS.md#b155) ;
- aucune console ne s'ouvre [B156](../audit/BUGS.md#b156).

## Routes

| Route | Entrée | Réponse |
|---|---|---|
| `GET /api/diagnostic` | — | objet décrit plus haut |
| `GET /api/weekly` | — | `zones`, `status`, `known_zones` (zones déjà recherchées) |
| `POST /api/weekly` | `zones` (textes ; vides retirés, 20 au plus), `schedule` (booléen) ; tous deux facultatifs | `zones`, `status` ; 400 `{error}` si Windows refuse |

Les zones sont enregistrées avant la programmation : elles restent même si Windows refuse la tâche. Seul le front exige une zone avant de programmer (« Indiquez au moins une zone suivie. »).
