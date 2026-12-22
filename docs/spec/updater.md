# Module `updater`

## Rôle

Cherche une version plus récente sur GitHub, la télécharge et remplace l'app. Ne marche que dans l'exe. Livré désactivé : `depot_github` est vide.

Dépendances : `config`, HTTP, `cmd`, `robocopy`.

## Réglages

| Réglage | Où | Usage |
|---|---|---|
| `depot_github` | `config.json` | dépôt à surveiller |
| `GITHUB_TOKEN` | `.env` | lecture d'un dépôt privé, facultatif |
| `GITHUB_TOKEN_PUBLICATION` | `.env` | non utilisé par ce module |

Formes acceptées pour le dépôt, après retrait des espaces aux deux bouts :

1. `github\.com[/:]([^/\s]+)/([^/\s]+?)(?:\.git)?/?$`, cherchée n'importe où dans le texte ;
2. sinon le texte entier doit correspondre à `[\w.-]+/[\w.-]+`.

| Entrée | Dépôt |
|---|---|
| `https://github.com/a/b`, `github.com/a/b.git`, `git@github.com:a/b.git`, `a/b` | `a/b` |
| `https://github.com/a/b/releases`, `https://GitHub.com/a/b` | refusé |
| `https://github.com/a/b?tab=readme` | voulu : `a/b` [B85](../audit/BUGS.md#b85) |

## Vérification : `check()`

`GET https://api.github.com/repos/<dépôt>/releases/latest`, délai de 10 s, avec :

- `Accept: application/vnd.github+json`
- `User-Agent` : celui de `config`
- `Authorization: Bearer <GITHUB_TOKEN>` si le token existe

Réponse de base : `current` (version de l'app), `available` (faux), `configured` (dépôt reconnu), `frozen`. Sans dépôt, elle est renvoyée telle quelle, sans requête.

| Cas | Champ `error` |
|---|---|
| erreur réseau | `GitHub injoignable` |
| 404 | `aucune version publiée (ou dépôt privé sans GITHUB_TOKEN)` |
| autre code que 200 | `GitHub a répondu <code>` |

Sur un 200, la réponse ajoute :

| Champ | Valeur |
|---|---|
| `latest` | `tag_name` sans les `v` ou `V` de tête |
| `notes` | 1500 premiers caractères de `body` (non affichés aujourd'hui) |
| `asset_api_url` | `url` du premier fichier nommé exactement `ProspectionCommerces.zip`, sinon `null` |
| `available` | vrai si ce fichier existe et si le tag est plus récent que l'app |

Comparaison actuelle : les trois premiers nombres du texte, comparés comme une liste. `1.10` est plus récent que `1.9`. Voulu : `1.1.0` égale `1.1`, et une préversion n'est jamais proposée [B84](../audit/BUGS.md#b84).

## Installation : `download_and_install(info)`

1. Hors de l'exe : `La mise à jour automatique ne concerne que la version .exe. En version Python, faites « git pull » (ou récupérez le dossier à jour).`
2. Rien à installer : `Aucune mise à jour disponible.`
3. Créer un dossier temporaire `prospection-maj-…`.
4. Télécharger `asset_api_url` avec `Accept: application/octet-stream`, le même token, un délai de 60 s, par blocs de 1 Mio. GitHub redirige vers un autre domaine : le token ne doit pas y être envoyé.
5. Refuser l'archive si un nom commence par `/` ou contient `..` : `Archive de mise à jour invalide.`
6. Extraire dans `nouveau/`.
7. Chercher `ProspectionCommerces.exe` à toute profondeur. Absent : `Archive de mise à jour incomplète (exe introuvable).`
8. Écrire le script, puis le lancer dans une nouvelle console : `cmd /c <script>`.

Un zip tronqué ou une connexion coupée échoue avant l'étape 8 : l'app installée n'est pas touchée.

### Script actuel, mot à mot

Fichier `installer_maj.bat`, UTF-8 sans BOM, fins de ligne `\r\n`. `<SRC>` est le dossier de l'exe extrait, `<APP>` est `ROOT`, `<PID>` le processus du serveur.

    @echo off
    chcp 65001 >nul
    echo Mise a jour de Prospection commerces...
    :attente
    tasklist /FI "PID eq <PID>" | find "<PID>" >nul && (timeout /t 1 >nul & goto attente)
    robocopy "<SRC>\_internal" "<APP>\_internal" /MIR /NFL /NDL /NJH /NJS >nul
    copy /Y "<SRC>\ProspectionCommerces.exe" "<APP>\ProspectionCommerces.exe" >nul
    start "" "<APP>\ProspectionCommerces.exe"
    exit

Ce script n'est pas à reproduire : [B16](../audit/BUGS.md#b16), [B17](../audit/BUGS.md#b17), [B82](../audit/BUGS.md#b82), [B86](../audit/BUGS.md#b86).

| Remplacé | Préservé |
|---|---|
| `_internal\` (copie miroir : les fichiers en trop sont supprimés) | `.env`, `config.json`, `.env.example` |
| `ProspectionCommerces.exe` | `data\` et tout autre fichier du dossier |

Un `.env`, un `config.json` ou un `data\` présents dans l'archive ne sont jamais copiés. Règle à garder.

## Routes

| Route | Entrée | Réponse |
|---|---|---|
| `GET /api/update` | — | résultat de `check()`, gardé 1 h en mémoire |
| `GET /api/update/settings` | — | `repo`, `read_token` et `publish_token` (booléens), `version` |
| `POST /api/update/settings` | `repo`, `read_token`, `publish_token`, facultatifs | comme le GET ; vide le cache |
| `POST /api/update/install` | `{}` | `ok`, `version` ; l'app s'arrête 1,5 s après |

| Erreur | Code | Message |
|---|---|---|
| dépôt non reconnu | 400 | `Adresse de dépôt non reconnue (ex. https://github.com/compte/depot).` |
| token sans `github_pat_` ni `ghp_` en tête | 400 | `Ce token ne ressemble pas à un token GitHub (github_pat_… ou ghp_…).` |
| installation refusée (étapes 1, 2, 5, 7) ou erreur de fichier ou de réseau | 400 | texte de l'erreur |
| autre erreur, zip abîmé par exemple | 502 | `Téléchargement impossible : <classe d'erreur>` |

Un token vide veut dire « ne pas changer ». Un dépôt vide désactive les mises à jour.

Voulu : ne rien écrire si la requête est refusée [B87](../audit/BUGS.md#b87) ; répondre 409 si une tâche est en cours [B18](../audit/BUGS.md#b18).

## Interface

Au chargement de la page, le front appelle `GET /api/update`. Si `available` est vrai, un bandeau « Nouvelle version x » propose « Mettre à jour », puis demande : `Installer la version x ? L'app va se fermer et se relancer toute seule. Vos réglages et vos données sont conservés.` Voulu : les erreurs de vérification apparaissent dans les Réglages [B88](../audit/BUGS.md#b88).

## Conception voulue en Rust

**Confiance**
- Le dépôt est fixé dans l'exe. Aucune route ne peut le changer [B03](../audit/BUGS.md#b03).
- Chaque version contient l'archive, un manifeste (version, fichiers, tailles, SHA-256) et une signature ed25519 du manifeste. La clé publique est dans l'exe. La clé privée reste hors du dépôt et hors de tout `.env`.
- Signature, empreintes et liste des fichiers sont vérifiées avant l'extraction. Un écart arrête tout [B15](../audit/BUGS.md#b15), [B83](../audit/BUGS.md#b83).
- La version du manifeste signé doit être plus récente que l'app, pour empêcher un retour à une ancienne version.

**Remplacement**
1. Refuser si une tâche est en cours [B18](../audit/BUGS.md#b18).
2. Extraire dans un dossier voisin de l'app, sur le même disque, après contrôle de l'espace libre.
3. Fermer proprement l'app. Un petit programme séparé attend la fin de tous ses processus, 30 s au plus. Au-delà, il abandonne sans rien modifier [B17](../audit/BUGS.md#b17).
4. Renommer l'ancienne version, puis mettre la nouvelle à sa place par renommage. Ne jamais copier par-dessus.
5. Lancer la nouvelle version. Si elle ne confirme pas son démarrage dans un délai fixé, remettre l'ancienne et l'afficher [B16](../audit/BUGS.md#b16).
6. Au démarrage suivant réussi, supprimer l'ancienne version et les fichiers temporaires [B86](../audit/BUGS.md#b86).

Les chemins passent en arguments de programme, jamais dans un script [B82](../audit/BUGS.md#b82).
