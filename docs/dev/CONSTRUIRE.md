# Construire, tester et publier l'app

Pour un Claude qui doit compiler l'app sur un PC Windows ou un Mac, ou en faire une version à diffuser. Les chemins partent de la racine du dépôt. Sur Mac, lis d'abord la partie 9 : les parties 1 à 3 donnent les commandes de Windows.

## 1. En bref

Un installeur, sur un PC déjà équipé (partie 2) :

```
cd front
npm ci
cd ../crates/app
node ../../front/node_modules/@tauri-apps/cli/tauri.js build --no-sign
```

L'installeur est dans `target/release/bundle/nsis/`, sous le nom `ProspectionCommerces_2.0.0_x64-setup.exe`. Il pèse environ 6 Mo.

Compte 6 à 10 minutes la première fois. Lance cette commande en arrière-plan ou avec un délai long : elle n'affiche presque rien pendant la compilation.

`--no-sign` est nécessaire sans la clé de signature de l'auteur, qui n'est pas dans le code. Voir la partie 4.

## 2. Installer les outils

| Outil | Version | Pourquoi |
|---|---|---|
| Rust, chaîne MSVC | 1.90 au moins, la dernière stable convient | `rust-version` dans `Cargo.toml` |
| Node | 24 ou plus | Version utilisée par les workflows GitHub |
| Build Tools de Visual Studio 2022, charge C++ | La dernière | Éditeur de liens et compilateur C (SQLite et la cryptographie sont compilés sur place) |
| Git pour Windows | La dernière | Revenir en arrière après un changement. Fournit aussi `sh`, pour `tests/app/essai.sh` |
| WebView2 | Déjà dans Windows 11 et Windows 10 à jour | Affiche l'interface |

La CLI Tauri n'est pas à installer : `npm ci` met la bonne version (2.13.1) dans `front/node_modules/`. NSIS non plus : Tauri le télécharge au premier installeur. CMake et NASM ne sont pas nécessaires.

Dans PowerShell. Windows demande une autorisation, donc préviens l'utilisateur avant :

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --id Rustlang.Rustup -e
winget install --id OpenJS.NodeJS.LTS -e
winget install --id Git.Git -e
```

**Ouvre ensuite un nouveau terminal** : l'ancien ne connaît pas encore `cargo` et `node`. Puis :

```
rustup default stable-msvc
rustup component add clippy rustfmt
cargo --version
node --version
```

Si WebView2 manque : `winget install --id Microsoft.EdgeWebView2Runtime -e`.

Prévois 10 Go libres. `target/debug/` (tests et clippy) prend environ 4 Go, `target/release/` (installeur) environ 2 Go.

## 3. Travailler au quotidien

### L'interface seule

Le plus rapide. Aucun Rust, données simulées :

```
cd front
npm ci
npm run dev
```

Puis `http://127.0.0.1:5173`. Paramètres utiles dans [FRONT.md](FRONT.md), partie 2.

### La vraie app

L'interface est inscrite dans l'exe pendant la compilation. **Après chaque changement dans `front/`, il faut donc `npm run build`, puis recompiler.** Sinon, tu regardes l'ancienne interface. Sur un dépôt neuf, `front/dist/` n'existe pas et rien ne compile sans cette étape.

```
cd front
npm run build
cd ..
cargo build -p prospection-app
```

L'exe est `target/debug/ProspectionCommerces.exe`. Pour ne pas toucher aux vraies données de l'utilisateur, lance-le sur un autre dossier :

```powershell
$env:PROSPECTION_DONNEES = "$env:TEMP\prospection-essai"
.\target\debug\ProspectionCommerces.exe
```

```bash
PROSPECTION_DONNEES="$TEMP/prospection-essai" ./target/debug/ProspectionCommerces.exe
```

Trois choses surprennent :

- **Ferme d'abord l'app installée.** Une seule peut tourner par identifiant : la seconde montre la fenêtre de la première, puis se ferme. Tu croirais essayer ta version et tu regarderais l'ancienne.
- `PROSPECTION_DONNEES` change le dossier, pas les clés. La version d'essai lit celles du trousseau Windows, donc les vrais comptes. Le mode test des emails est actif au départ : laisse-le.
- Sans cette variable, une base passée par une nouvelle migration ne s'ouvre plus dans l'app installée.

`tauri dev` n'est pas configuré ici. Utilise les commandes ci-dessus.

### L'app d'essai

La feature `essais` remplace tous les services par des simulations et le trousseau par une mémoire vide. Aucun accès à internet. Ne la mets jamais dans une version diffusée.

```
sh tests/app/essai.sh
```

Ce script compile l'app d'essai et la parcourt seul. Il ouvre une fenêtre à l'écran : préviens l'utilisateur.

## 4. Construire sans la clé de l'auteur

Deux signatures différentes :

- **Celle des mises à jour**, propre à Tauri. L'app installée refuse toute mise à jour qui n'est pas signée avec la clé privée de l'auteur. `tauri.conf.json` contient la clé publique (`plugins.updater.pubkey`), et `createUpdaterArtifacts` à `true` demande de signer.
- **Celle du système**, un certificat payant. Pour le Mac, voir la partie 9. Le projet n'en a pas. Windows affiche donc « Windows a protégé votre ordinateur » à l'installation : Informations complémentaires, puis Exécuter quand même.

Essais faits avec la CLI 2.13.1 du projet :

| Commande (depuis `crates/app`) | Résultat |
|---|---|
| `… build --no-sign` | Installeur produit, code 0. Avertissement `Updater signing is skipped due to --no-sign flag.` Pas de fichier `.sig` |
| `… build` sans clé | Installeur produit, **puis échec, code 1** : `A public key has been found, but no private key.` |
| `… build --config '{"bundle":{"createUpdaterArtifacts":false}}'` | Installeur produit, code 0, pas de `.sig` |
| `… build` avec une clé à soi, sans changer `pubkey` | Installeur et `.sig` produits, code 0, avertissement `does not match the public key`. Les apps installées refuseraient cette mise à jour |

`--no-sign` suffit donc, même avec `createUpdaterArtifacts` à `true`. D'anciennes CLI échouaient encore dans ce cas : utilise celle de `front/node_modules/`, pas une CLI installée à part. En secours, la troisième ligne.

L'installeur sans `.sig` marche normalement. Il ne peut seulement pas servir de mise à jour automatique. Pour donner l'app à quelqu'un, il suffit.

Options utiles de `build` : `--no-bundle` (l'exe sans installeur), `--debug` (compilation plus courte, exe plus lent).

## 5. Publier sa propre version

### Ce que partagent deux versions

| Si les deux ont le même… | Alors |
|---|---|
| `productName` | La tienne remplace l'app installée : même dossier d'installation, même entrée dans les programmes de Windows |
| `identifier` | Elles partagent le dossier de données `%APPDATA%\org.prospectioncommerces.app`, et une seule peut tourner à la fois |
| `NOM_APP` | Elles partagent les clés enregistrées dans Windows |

Deux cas :

- **L'utilisateur veut modifier SON app et garder ses données.** Ne change aucun des trois. Son app est remplacée, ses commerces restent. Fais d'abord copier le dossier de données si tu as ajouté une migration : le retour en arrière est impossible.
- **Il veut une app différente, à côté ou à distribuer.** Change les trois, sinon la base de l'une sera modifiée par l'autre.

Changer l'identifiant d'une app déjà utilisée la fait s'ouvrir vide. Les données ne sont pas perdues : elles sont dans l'ancien dossier.

### Ce qu'il faut changer

1. **Le nom** : `productName`, `publisher` et `title` dans `crates/app/tauri.conf.json`, `[[bin]] name` dans `crates/app/Cargo.toml`, l'exe dans `crates/controle/fichiers-autorises.txt` et `fichiers-autorises-mac.txt`, le nom affiché dans `crates/app/nsis/` et `crates/app/src/mac.rs`, `NOM_APP` dans `crates/core/src/lib.rs`. Les autres endroits et les tests concernés : [RECETTES.md](RECETTES.md), partie 12.
2. **L'identifiant** : `identifier` dans `tauri.conf.json`, par exemple `fr.monnom.prospection`. Choisis-le une fois pour toutes.
3. **La version** : `version` sous `[workspace.package]`, dans `Cargo.toml`. C'est le seul endroit. L'installeur refuse de remplacer une version par une plus ancienne : augmente-la à chaque diffusion. Au-delà de `2.0.x`, les tests qui citent `ProspectionCommerces/2.0` sont à corriger.
4. **La clé des mises à jour** : crée la tienne.

```
cd crates/app
node ../../front/node_modules/@tauri-apps/cli/tauri.js signer generate -w C:/dossier-hors-du-depot/ma-cle.key
```

   Copie le **contenu** de `ma-cle.key.pub` dans `plugins.updater.pubkey`. Garde `ma-cle.key` et son mot de passe hors du dépôt, avec une copie en lieu sûr. **Si la clé est perdue, les apps déjà installées ne pourront plus jamais se mettre à jour.** C'est à l'utilisateur de choisir le mot de passe et de garder la clé.

5. **L'adresse des versions** : elle n'est dans aucun fichier. L'app la fabrique à partir de la variable `PROSPECTION_DEPOT` (« compte/dépôt »), lue **pendant la compilation** par `crates/app/src/maj.rs`. Le workflow de publication la pose tout seul. `endpoints` reste vide dans `tauri.conf.json`, c'est normal. Une version construite à la main sans cette variable répond « Cette version de l'app n'a pas d'adresse de mise à jour. »

### Construire et signer à la main

```powershell
$env:PROSPECTION_DEPOT = "compte/depot"
$env:TAURI_SIGNING_PRIVATE_KEY = "C:\dossier-hors-du-depot\ma-cle.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "…"
cd crates/app
node ../../front/node_modules/@tauri-apps/cli/tauri.js build
```

Tauri ne lit pas ces variables dans un fichier `.env`. Le mot de passe se tape par l'utilisateur, dans son terminal, pas dans la conversation.

### Publier avec GitHub

1. Un dépôt **public** : l'app télécharge les versions sans se connecter.
2. Trois secrets, dans Settings, Secrets and variables, Actions :

| Secret | Contenu |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | Le contenu de `ma-cle.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Son mot de passe |
| `IDENTIFIANTS_EQUIPE` | Ce qui ne doit jamais être publié : noms, emails, téléphones. Un par ligne, 4 caractères au moins, `#` pour un commentaire |

3. Augmente la version dans `Cargo.toml`, lance `cargo check` pour mettre à jour `Cargo.lock`, enregistre dans git.
4. Pousse une étiquette égale à la version, avec un `v` : `v2.0.1` pour `2.0.1`. Sinon le workflow s'arrête.

Pousser ou publier est visible de tous : demande l'accord de l'utilisateur avant.

`publication/services.json` change l'adresse d'un service sans nouvelle version. Voir `publication/LISEZ-MOI.md`.

## 6. Tests et contrôles

Durées mesurées sur un PC de bureau occupé par d'autres compilations. « Ensuite » : quand les dépendances sont déjà compilées.

| Commande | Première fois | Ensuite |
|---|---|---|
| `npm run check` (dans `front/`) | 5 s | 5 s |
| `npm run build` (dans `front/`) | 2 s | 2 s |
| `cargo fmt --check` | 1 s | 1 s |
| `cargo clippy --workspace --all-targets -- -D warnings` | 3 min | 15 s |
| `cargo test --workspace` | 3 à 5 min | 40 à 70 s |
| `cargo clippy -p prospection-app --features essais -- -D warnings` | | 6 à 15 s |
| `node tests/app/captures.mjs resultats` | | 40 s |
| Installeur | 6 à 7 min | |

- `cargo test -p prospection-core` suffit pendant le travail, et ne demande pas `front/dist/`.
- Un seul fichier de tests : `--test parite_osm`. Une partie : `cargo test -p prospection-core suivi`.
- La ligne avec `--features essais` compile un morceau de `crates/app/src/main.rs` que les autres commandes ne voient pas.
- Aucun test ne touche internet ni un vrai compte. Garde cette règle.
- `npm test` ne contient aucun test : il réussit toujours. Ne t'y fie pas.
- Les fichiers Python de `tests/` visaient l'ancienne app. Ils ne servent plus.
- `outils/verifier-paquet.ps1` installe vraiment l'app dans un dossier temporaire, puis la désinstalle. Réserve-le aux machines de GitHub : sur un PC où l'app est installée, il retire son entrée dans la liste des programmes.

### Contrôle des secrets

```
cargo run --package prospection-controle -- depot
```

Il cherche des clés, et les termes de `IDENTIFIANTS_EQUIPE`, dans tous les fichiers du dépôt. **Sans cette liste, il échoue exprès** (« Contrôle impossible », code 2) : un contrôle qui ne sait pas quoi chercher ne doit pas dire que tout va bien. Il demande aussi que le dossier soit un dépôt git (`git init`). Il sert avant de publier : pour un usage personnel, tu peux t'en passer.

Une fausse clé dans un test doit porter une marque, comme `FAUX` ou `factice`. Sinon elle est prise pour une vraie.

## 7. Workflows GitHub

| Fichier | Quand | Ce qu'il fait |
|---|---|---|
| `.github/workflows/verifier.yml` | Chaque envoi et chaque demande de fusion | Interface, style, clippy, tests, sous Windows et macOS. Sur un envoi, aussi le contrôle des secrets |
| `.github/workflows/publier.yml` | Étiquette `v*` | Tests, contrôle, installeur Windows et app Mac signés, essai d'installation, puis version publiée avec `latest.json`. Si un des deux systèmes échoue, rien n'est publié |

- Sans le secret `IDENTIFIANTS_EQUIPE`, `verifier.yml` saute le contrôle des secrets et l'écrit dans son résumé. `publier.yml`, lui, échoue : crée le secret avant de publier.
- Une copie faite avec « Fork » a ses workflows arrêtés. L'utilisateur les active dans l'onglet Actions.
- Attends que « Vérifier » soit vert sous Windows et macOS avant de pousser l'étiquette.

## 8. Dépannage

| Message ou symptôme | Cause et remède |
|---|---|
| `linker link.exe not found` | Build Tools absents, ou sans la charge C++ (partie 2). Puis un nouveau terminal |
| `cargo` ou `node` introuvable après l'installation | Terminal ouvert avant. Ouvres-en un autre |
| `The frontendDist configuration is set to "../../front/dist" but this path doesn't exist` | L'interface n'est pas construite : `npm ci`, puis `npm run build` dans `front/` |
| L'app montre l'ancienne interface | `npm run build`, puis recompiler. Ou bien l'app installée était ouverte |
| `Cannot find module …/@tauri-apps/cli/tauri.js` | `npm ci` dans `front/`, et lancer la commande depuis `crates/app` |
| `A public key has been found, but no private key` | Ajouter `--no-sign`. L'installeur est déjà produit, il est utilisable |
| Échec du téléchargement de NSIS | Internet est nécessaire au premier installeur. Tauri le garde ensuite dans `%LOCALAPPDATA%\tauri` |
| `Accès refusé` sur `ProspectionCommerces.exe` | L'app compilée tourne encore. La fermer |
| `Blocking waiting for file lock` | Une autre compilation est en cours. Attendre |
| `Found another Vite dev process for this project`, ou `Port 5173 is already in use` | Un `npm run dev` tourne déjà. L'arrêter : changer de port ne suffit pas |
| « Cette base vient d'une version plus récente de l'app » | Ta version a changé la base. Essayer avec `PROSPECTION_DONNEES`, ou reprendre une copie de `sauvegardes/` |
| « Commande inconnue » | Dans l'app : le nom manque dans `table!`. Dans le navigateur : il manque dans `simule.ts` |
| `ano1_ano2_aucune_adresse_inconnue_dans_le_code` échoue | Une adresse internet a été ajoutée. Si elle est voulue, l'inscrire dans `crates/core/tests/adresses.rs` |
| `Contrôle impossible` | La liste `IDENTIFIANTS_EQUIPE` est vide ou absente, ou le dossier n'est pas un dépôt git |
| L'image d'une page externe marche dans le navigateur, pas dans l'app | La CSP de `tauri.conf.json` la bloque. C'est voulu : passer par Rust |
| Disque plein | Efface `target/debug/` avant de faire l'installeur, qui ne s'en sert pas. `cargo clean` efface tout `target/`. Ce qui est effacé se recompile ensuite |
| Avertissement SmartScreen à l'installation | Normal sans certificat Windows (partie 4) |
| Mac : « l'app est endommagée » ou « Apple n'a pas pu vérifier » | Elle vient du navigateur, donc en quarantaine. Passer par la commande d'installation (partie 9) |

## 9. Installateur Windows et version Mac

### L'installateur Windows

| Fichier de `crates/app/nsis/` | Rôle |
|---|---|
| `installateur.nsi` | Le gabarit de Tauri 2.13.1. Un seul changement, marqué `PROSPECTION` : les pages |
| `pages.nsh` | Nos écrans : accueil, avancement, fin, et les mêmes pour la désinstallation. Textes, couleurs, tailles |
| `francais.nsh` | Les messages d'erreur, corrigés à partir de ceux de Tauri |
| `fond-*.png`, `bouton-*.png` | Le décor, pour un écran à 100, 125, 150 et 200 %. Dessiné par `node outils/dessiner-installateur.mjs` |

- **Quand Tauri change de version**, reprends son gabarit (adresse en tête d'`installateur.nsi`) et remets notre bloc. Sinon l'installateur garde l'ancien.
- La mise à jour depuis l'app lance l'installateur avec `/P /UPDATE` : seul l'avancement s'affiche. Une nouvelle page doit s'effacer si `$PassiveMode` vaut 1, sinon la mise à jour attend un clic.
- `/S`, `/D=` et `_?=` servent à `outils/verifier-paquet.ps1`.
- Dans une macro NSIS, un paramètre masque la couleur du même nom, sans tenir compte des majuscules : pas de paramètre `texte` ni `fond`.
- Pour voir le résultat sans tout recompiler : `tauri.js bundle --bundles nsis --no-sign`, une fois l'exe construit.

### Travailler sur un Mac

Il faut macOS 14.2 ou plus. Demande l'accord de l'utilisateur avant d'installer, puis, dans le Terminal :

| Outil | Commande ou source |
|---|---|
| Compilateur C, éditeur de liens et git | `xcode-select --install`. Une fenêtre s'ouvre. Xcode complet n'est pas nécessaire |
| Rust | `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh`, puis un nouveau terminal |
| Node 24 ou plus | L'installeur de https://nodejs.org |

L'interface seule et les contrôles (parties 3 et 6) ont les mêmes commandes que sous Windows. La vraie app, avec un dossier d'essai :

```bash
cd front && npm ci && npm run build && cd ..
cargo build -p prospection-app
PROSPECTION_DONNEES="$TMPDIR/prospection-essai" ./target/debug/ProspectionCommerces
```

Une app à installer, sans la clé de l'auteur, pour le processeur de ce Mac :

```bash
cd crates/app
node ../../front/node_modules/@tauri-apps/cli/tauri.js build --bundles app --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

- Elle est dans `target/release/bundle/macos/ProspectionCommerces.app`. Ferme l'app installée, puis glisse la nouvelle dans Applications.
- Pas de `--no-sign` ici : la signature sur place (`signingIdentity: "-"`) reste active, et la ligne `createUpdaterArtifacts` évite de demander la clé des mises à jour.
- Les données sont dans `~/Library/Application Support/org.prospectioncommerces.app`, les clés dans le Trousseau. macOS peut demander l'accès au Trousseau à chaque nouvelle compilation.
- Construite ainsi, l'app n'a pas d'adresse de mise à jour : elle n'en cherche pas (partie 5).
- Les scripts de `tests/app/` et `outils/verifier-paquet.ps1` sont écrits pour Windows. Pour `captures.mjs`, la variable `EDGE` donne le chemin d'un autre navigateur, comme Chrome : pas encore essayé sur Mac.
- Ces commandes n'ont pas encore été suivies sur le Mac d'un particulier. Les tests, eux, passent sur ceux de GitHub à chaque envoi.

### La version Mac publiée

- Se construit seulement sur un Mac. Pour la publier, ce sont les machines de GitHub : `build --target universal-apple-darwin --bundles app`. Une seule app pour Apple et Intel.
- **Pas de compte développeur Apple.** `signingIdentity: "-"` signe sur place, ce que les Mac Apple exigent. macOS bloque quand même une telle app si elle vient du navigateur. L'installation passe donc par `curl`, qui ne met pas en quarantaine. Le script est fabriqué par le serveur d'apps.pansiot.com, pas dans ce dépôt.
- Avec un compte, mets l'identité dans `signingIdentity`, ajoute les secrets `APPLE_*` à la tâche `macos`, et `dmg` à `--bundles`.
- La signature change à chaque version : macOS peut redemander l'accès au trousseau après une mise à jour.
- `crates/app/src/mac.rs` : les menus. « Quitter » y prévient l'interface, comme la croix. Quitter depuis le Dock ne le fait pas : un champ en cours de saisie n'est pas enregistré.
- macOS 14.2 au moins : l'interface demande Safari 17.2 (`front/vite.config.ts`).
