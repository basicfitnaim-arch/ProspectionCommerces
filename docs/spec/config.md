# Module `config`

## Rôle

Donne les chemins de l'app, lit et écrit les deux fichiers de réglages, fabrique le User-Agent et extrait les identifiants Notion.

- `config.json` : réglages sans secret, livrés avec l'app.
- `.env` : secrets et réglages propres à chaque poste.

Dépendances : aucune autre partie de l'app. Aucun accès réseau. Rien n'est gardé en mémoire : chaque appel relit le fichier.

## Constantes et chemins

| Nom | Valeur |
|---|---|
| `APP_NAME` | `ProspectionCommerces` |
| `APP_VERSION` | `1.1` |
| `FROZEN` | vrai dans l'exe, faux depuis les sources |
| `ROOT` | dossier de l'exe (chemin résolu), ou racine des sources |
| `RESOURCES` | dossier `_internal` de l'exe, ou racine des sources |
| `CONFIG_PATH` | `ROOT/config.json` |
| `ENV_PATH` | `ROOT/.env` |
| `DATA_DIR` | `ROOT/data` |
| `DB_PATH` | `ROOT/data/prospection.sqlite3` |

Autres fichiers de `data/`, écrits par d'autres modules : `app.log` (et `.1` à `.3`), `instance.txt` (port de l'app ouverte), `sauvegardes/`, `fenetre/` (profil WebView2), `edge-profil/`.

## `config.json`

Objet JSON à un seul niveau. Une clé absente prend la valeur par défaut. Une clé inconnue est gardée. Les types ne sont pas contrôlés.

| Clé | Type | Défaut du code | Valeur livrée | Lue par | Écrite par |
|---|---|---|---|---|---|
| `zone_defaut` | texte | `Saint-Étienne` | idem | page d'accueil (champ zone) | à la main |
| `pays` | texte | `fr` | idem | jobs, assistant, web (géocodage) | à la main |
| `categories_defaut` | liste de textes | `[]` | les 8 groupes ci-dessous | maintenance (tâche hebdo) | à la main |
| `rayon_quartier_m` | entier, mètres | `700` | idem | jobs, assistant, db | à la main |
| `delai_entre_sites_s` | nombre, secondes | `1.5` | idem | jobs, assistant, page d'accueil | à la main |
| `timeout_site_s` | nombre, secondes | `15` | idem | analyzer | à la main |
| `reanalyse_apres_jours` | entier, jours | `7` | idem | jobs, page d'accueil | à la main |
| `notion_database_id` | texte | `""` | un identifiant de base | sync, jobs, maintenance, web | `/api/settings`, sync à la création de la base |
| `notion_exclure_chaines` | booléen | `true` | idem | sync | à la main |
| `notion_priorite_min` | entier | `0` | idem | sync | à la main |
| `port` | entier | `8765` | idem | app | à la main |
| `overpass_url` | URL | `https://overpass-api.de/api/interpreter` | idem | osm, maintenance | à la main |
| `overpass_secours` | liste d'URL | `https://overpass.private.coffee/api/interpreter`, `https://overpass.kumi.systems/api/interpreter` | idem | osm | à la main |
| `contact` | texte | `""` | idem | config (User-Agent) | à la main |
| `seuil_confirmation` | entier | `3000` | idem | jobs | à la main |
| `zones_suivies` | liste de textes | `[]` | idem | maintenance, web | `/api/weekly` (20 au plus) |
| `hebdo_synchro_notion` | booléen | `true` | idem | maintenance | à la main |
| `claude_modele` | texte | `claude-haiku-5-5` | idem | emails | à la main |
| `entreprise_nom` | texte | `""` | `Atelier Exemple` | emails, web | `/api/email-settings` (200 caractères au plus) |
| `entreprise_coordonnees` | texte | `""` | idem | emails | `/api/email-settings` (200 caractères au plus) |
| `delai_entre_emails_s` | nombre, secondes | `20` | idem | emails | à la main |
| `emails_max_par_jour` | entier | `40` | idem | emails | à la main |
| `synchro_auto_apres_recherche` | booléen | `false` | `true` | page d'accueil, web | web, quand la case change de valeur |
| `depot_github` | texte | `""` | idem | updater, web | `/api/update/settings` |

Groupes livrés dans `categories_defaut` : `boutiques`, `restaurants`, `artisans`, `beaute`, `sante`, `services`, `hebergement`, `loisirs`.

L'app essaie les ports `port` à `port + 19` et prend le premier libre (module `app`).

### Lecture

`load_config()` part des valeurs par défaut et les remplace par celles du fichier. Fichier absent : valeurs par défaut seules.

Comportement voulu en cas de fichier abîmé :

- un BOM UTF-8 en tête est ignoré [B57](../audit/BUGS.md#b57) ;
- un fichier illisible n'arrête pas l'app : il est mis de côté, l'app reprend la dernière copie valide ou les valeurs par défaut, et le dit [B58](../audit/BUGS.md#b58).

### Écriture

`save_config_value(clé, valeur)` relit le fichier, remplace la clé et réécrit le tout.

- Seules les clés déjà présentes et la nouvelle sont écrites, pas les valeurs par défaut.
- Format : UTF-8 sans BOM, accents non échappés, retrait de 2 espaces, saut de ligne final. L'ordre des clés est gardé. Les fins de ligne sont `\r\n` sous Windows.
- Voulu : écriture dans un fichier temporaire puis renommage [B59](../audit/BUGS.md#b59), sous verrou [B157](../audit/BUGS.md#b157).

## `.env`

| Clé | Contenu | Lue par | Écrite par |
|---|---|---|---|
| `NOTION_TOKEN` | `ntn_…` ou `secret_…`, 30 caractères au moins à la saisie | config, sync, web | `/api/settings` |
| `NOTION_PARENT_PAGE_ID` | identifiant ou URL d'une page | sync, web | `/api/settings` (identifiant normalisé) |
| `ANTHROPIC_API_KEY` | `sk-ant-…` | emails | `/api/email-settings` |
| `EXPEDITEUR_NOM` | nom qui signe les emails | emails, web | `/api/email-settings` |
| `SMTP_HOTE` | serveur d'envoi | emails | `/api/email-settings` |
| `SMTP_PORT` | entier ; `587` si absent ou vide | emails | `/api/email-settings` |
| `SMTP_ADRESSE` | adresse d'envoi | emails | `/api/email-settings` |
| `SMTP_MOT_DE_PASSE` | mot de passe d'application, espaces possibles | emails | `/api/email-settings` |
| `EMAIL_MODE_TEST` | `0` = envoi réel ; toute autre valeur, ou absence = mode test | emails | `/api/email-settings` |
| `EMAIL_ADRESSE_TEST` | boîte qui reçoit tout en mode test | emails | `/api/email-settings` |
| `GITHUB_TOKEN` | `github_pat_…` ou `ghp_…`, lecture du dépôt privé | updater, web | `/api/update/settings` |
| `GITHUB_TOKEN_PUBLICATION` | même forme ; l'app l'enregistre et indique s'il existe, rien de plus | web | `/api/update/settings` |

Les deux clés GitHub ne figurent pas dans `.env.example`.

### Lecture : `read_env()`

1. Fichier absent : aucune valeur.
2. Décodage UTF-8, BOM accepté.
3. Pour chaque ligne, espaces retirés aux deux bouts. Ligne ignorée si elle est vide, commence par `#` ou ne contient pas `=`.
4. Coupure au premier `=`. Espaces retirés autour de la clé et de la valeur.
5. Si une clé est répétée, la dernière ligne l'emporte. Les clés sont sensibles à la casse.
6. `NOTION_TOKEN`, `NOTION_PARENT_PAGE_ID` et `ANTHROPIC_API_KEY` sont remplacées par la variable d'environnement du même nom si elle n'est pas vide. Les autres clés ne le sont pas. Cette priorité est à trancher pour la version Rust.

| Valeur écrite | Valeur lue |
|---|---|
| `a=b=c` | `a=b=c` |
| `a#b`, `a # b` | inchangées : pas de commentaire en fin de ligne |
| `abcd efgh` | `abcd efgh` |
| `"abc"`, `'abc'` | `abc` |
| `abc'` | voulu : `abc'` [B158](../audit/BUGS.md#b158) |
| `export K=2` | clé `export K`, donc sans effet |

Voulu : ne retirer qu'une paire de guillemets identiques [B158](../audit/BUGS.md#b158) ; ne couper les lignes que sur `\n` et `\r\n` [B159](../audit/BUGS.md#b159) ; un `.env` qui n'est pas en UTF-8 ne doit pas bloquer l'app [B58](../audit/BUGS.md#b58).

### Écriture : `write_env_value(clé, valeur)`

- Toutes les lignes qui correspondent à `^\s*CLE\s*=` deviennent `CLE=valeur`. Sinon la ligne est ajoutée à la fin.
- Commentaires, ordre et autres lignes sont gardés. Une ligne `# CLE=` n'est pas touchée.
- Écriture en UTF-8 sans BOM.
- Voulu : refuser les caractères de contrôle et les séparateurs de ligne [B159](../audit/BUGS.md#b159), protéger les guillemets [B158](../audit/BUGS.md#b158), écrire de façon atomique [B59](../audit/BUGS.md#b59) et sous verrou [B157](../audit/BUGS.md#b157).

## `ensure_user_files()`

Appelée au tout début du programme. Ne fait rien hors de l'exe. Dans l'exe :

1. `config.json` et `.env.example` sont copiés de `RESOURCES` vers `ROOT` s'ils manquent ;
2. `.env` est créé par copie de `.env.example` s'il manque.

Un fichier existant n'est jamais remplacé. Si le dossier n'est pas inscriptible, l'erreur n'est pas gérée et le journal n'est pas encore ouvert. Voulu : un message clair.

## `user_agent()`

    ProspectionCommerces/1.1 (outil interne de prospection, requetes espacees)
    ProspectionCommerces/1.1 (outil interne de prospection, requetes espacees; contact: <contact>)

La seconde forme sert quand `contact` n'est pas vide. « requetes espacees » s'écrit sans accent. `contact` est livré vide. Voulu : `contact` en ASCII uniquement [B117](../audit/BUGS.md#b117).

## `extract_notion_id(valeur)`

1. Valeur vide ou nulle : renvoie `""`.
2. Garde ce qui précède le premier `?`. Voulu : retirer aussi ce qui suit `#` [B160](../audit/BUGS.md#b160).
3. Cherche `[0-9a-fA-F]{32}|[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}` et prend la dernière occurrence. Aucune : renvoie `""`.
4. Renvoie la forme `8-4-4-4-12` en minuscules.

| Entrée | Sortie |
|---|---|
| `0F1E2D3C4B5A69788796A5B4C3D2E1F0` | `0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0` |
| `https://www.notion.so/x/Titre-0f1e2d3c4b5a69788796a5b4c3d2e1f0?v=…` | `0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0` |
| 31 caractères hexadécimaux, ou un autre texte | `""` |

`notion_token()` renvoie `NOTION_TOKEN` d'après `read_env()`, ou `""`.
