# ProspectionCommerces : consignes pour Claude

App Windows et macOS (Tauri 2, Rust, Svelte 5) qui trouve les commerces d'une ville, regarde leur site web et dit lesquels contacter en premier. Tout est en français : code, commentaires, textes, documents. Garde cette langue.

La personne qui te parle n'est sans doute pas développeuse. Elle a reçu ce dossier, elle veut ajouter ou changer des choses, et elle ne lira pas le code. C'est toi qui vérifies.

## Ce que cherche l'utilisateur

Des **rendez-vous** avec des commerçants à qui il peut vendre un site. Pas des emails envoyés, pas des listes longues.

**Une phrase fausse dite à un commerçant coûte plus cher qu'un prospect manqué.** « Vous n'avez pas de site » alors qu'il en a un, et l'appel est fini. D'où la règle qui explique la moitié du code : dans le doute, l'app dit qu'elle ne sait pas.

## Où lire

Lis la partie utile avant de coder. Ces guides donnent les fichiers exacts et les pièges.

| Je veux | Je lis |
|---|---|
| Ajouter un réglage, un bouton, une commande | `docs/dev/RECETTES.md`, recettes 1 et 2 |
| Un filtre, une colonne dans Résultats | Recettes 3 et 4 |
| Enregistrer une information de plus sur un commerce | Recette 5. Pour filtrer dessus : 5, 4, puis 3 |
| Un nouvel écran | Recette 6, puis `docs/dev/FRONT.md` |
| Repérer un défaut de plus sur les sites | Recette 7, puis `docs/dev/COEUR.md`, partie 9 |
| Un type de commerce de plus | Recette 8 |
| Changer les emails, le modèle Claude, un contrôle de texte | Recettes 9 et 10, puis COEUR, partie 13 |
| Brancher un service internet, ajouter une clé | Recette 11 |
| Changer le nom, l'icône, les couleurs | Recette 12 |
| Un travail long avec avancement | Recette 13, puis COEUR, partie 7 |
| Comprendre une recherche, le potentiel, le suivi, Notion | COEUR, parties 8, 11, 12 et 14 |
| Dessiner ou corriger l'interface | `docs/dev/FRONT.md`, `design/DESIGN.md` |
| Installer les outils, compiler, faire un installeur, publier | `docs/dev/CONSTRUIRE.md` |
| Une erreur de compilation ou de lancement | CONSTRUIRE, partie 8. Pièges : COEUR, partie 18, et FRONT, partie 15 |
| Savoir pourquoi un choix a été fait | `docs/produit/DECISIONS.md`, `docs/rust/DECISIONS.md` |
| Savoir ce que l'utilisateur voit et fait | `docs/guide/GUIDE.md` |

Le code fait foi sur les documents. `docs/spec/`, `docs/audit/` et `tests/audit/` décrivent l'**ancienne** app en Python : n'en déduis rien sur celle-ci. Un code comme `B30`, `P1` ou `MAIL-3` dans un commentaire signale une règle voulue : cherche-le dans `docs/` avant de « simplifier ».

## Carte du dépôt

| Dossier | Contenu |
|---|---|
| `crates/core/src/` | Toute la logique. Ne dépend pas de Tauri, se teste sans fenêtre |
| `crates/core/src/commandes/` | Seule porte d'entrée de l'interface. `mod.rs` contient la liste `table!` |
| `crates/core/src/base/` | SQLite, migrations `schema_*.sql`, filtres |
| `crates/core/src/{osm,analyse,emails,notion}/` | Recherche des commerces, jugement des sites, emails, Notion |
| `crates/core/tests/` | Tests d'ensemble, avec des serveurs simulés |
| `crates/app/` | Fenêtre Tauri. Seulement ce qui a besoin du système. `nsis/` : l'installateur Windows |
| `crates/controle/` | Cherche des secrets avant une publication |
| `front/src/` | Interface : `ecrans/`, `composants/`, `lib/`, `styles/` |
| `front/src/lib/simule.ts` | Fausse app en mémoire, pour travailler dans un navigateur |
| `tests/app/` | Captures d'écran et parcours de la vraie fenêtre |

Trajet d'un clic : composant Svelte, `front/src/lib/api.ts`, `crates/app/src/coquille.rs`, `crates/core/src/commandes/`, puis le module métier et la base. Le chemin inverse rend du JSON, ou une erreur `{ code, error }`.

## Commandes

Outils manquants : `docs/dev/CONSTRUIRE.md`, partie 2. Depuis la racine :

```
cd front
npm ci                 # une fois
npm run dev            # interface seule, données simulées : http://127.0.0.1:5173
npm run check          # types et accessibilité, 0 avertissement permis
npm run build          # obligatoire avant de compiler l'app, et après chaque changement d'interface
cd ..
cargo test -p prospection-core      # pendant le travail
cargo fmt
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
node tests/app/captures.mjs resultats    # photos d'un écran, sans fenêtre visible, dans docs/design/captures/
```

- Un état ou un thème précis dans le navigateur : `http://127.0.0.1:5173/?etat=vide&theme=clair#resultats`. États : `normal`, `vide`, `premier`, `long`, `encours`, `erreur`.
- Arrête `npm run dev` avant `captures.mjs` : Vite refuse deux serveurs pour le même projet.
- Première compilation : plusieurs minutes, presque sans rien afficher. Lance-la en arrière-plan.
- `npm test` ne contient aucun test : il réussit toujours. `npx tsc` échoue ici, et `tauri dev` n'est pas configuré.

La vraie app, sans toucher aux données de l'utilisateur (PowerShell). Préviens-le : une fenêtre s'ouvre. L'app installée doit être fermée, sinon c'est elle qui s'affiche.

```powershell
cargo build -p prospection-app
$env:PROSPECTION_DONNEES = "$env:TEMP\prospection-essai"
.\target\debug\ProspectionCommerces.exe
```

Sur Mac :

```bash
cargo build -p prospection-app
PROSPECTION_DONNEES="$TMPDIR/prospection-essai" ./target/debug/ProspectionCommerces
```

Cette version lit les **vraies clés** du trousseau du système. Laisse le mode test des emails actif.

Un installeur, dans `target/release/bundle/nsis/` :

```
cd crates/app
node ../../front/node_modules/@tauri-apps/cli/tauri.js build --no-sign
```

L'app Mac se construit seulement sur un Mac : `docs/dev/CONSTRUIRE.md`, partie 9.

## Règles à ne jamais casser

Si une demande en contredit une, dis-le en une phrase simple, explique le risque et propose autre chose.

**Dire vrai**

1. L'app n'affirme jamais qu'un commerce n'a pas de site : elle n'en a « pas trouvé ». Le contrôle `affirme_sans_site` (`emails/controles.rs`) bloque l'email qui l'affirme.
2. « Cassé » est une accusation. Dans le doute, l'état est « Non vérifiable ». Chaque phrase de `analyse/regles.rs` doit rester vraie, lue à voix haute devant le commerçant.
3. Un nombre inconnu reste vide. Pas de 0 inventé.

**Emails : ils partent chez de vraies personnes, au nom de l'utilisateur**

4. Garde le mode test actif au départ, le mot ENVOYER pour le couper, la confirmation avant chaque envoi, la limite par jour et les 30 jours entre deux emails.
5. « Ne pas contacter », la liste d'exclusion et les réponses STOP l'emportent sur tout. Le pied d'email garde l'identité et la désinscription : la loi les demande.
6. Un email `incertain` est peut-être parti : l'app ne le renvoie jamais seule.

**Vie privée**

7. Les clés vont dans le trousseau du système (`secrets.rs`), nulle part ailleurs : ni code, ni réglages, ni journal, ni `localStorage`, ni adresse. L'interface sait si une clé existe, jamais sa valeur.
8. Aucun pistage : pas de statistiques, pas d'identifiant, pas de rapport d'erreur envoyé. L'auteur ne peut pas savoir qui utilise l'app, et c'est voulu.
9. L'interface n'appelle jamais internet. Tout passe par Rust et `app.reseau`. Une nouvelle adresse se déclare dans `crates/core/tests/adresses.rs` **et** dans `qui_recoit_quoi` (`commandes/entretien.rs`), que l'utilisateur lit. Aucun test ne rattrape l'oubli du second.
10. Pas de nom, d'email, de ville ou de clé réels dans le code, les valeurs de départ ou les tests.

**Données de l'utilisateur**

11. Ne modifie jamais un `schema_*.sql` existant : ajoute le suivant à la fin de `MIGRATIONS`. Une base installée ne rejoue pas un ancien script : l'app marcherait chez toi et casserait chez lui.
12. Une app plus ancienne n'ouvre pas une base plus récente. Essaie une migration avec `PROSPECTION_DONNEES`, jamais sur la vraie base.
13. Ne change pas `identifier` dans `crates/app/tauri.conf.json`, sauf pour une app à part : l'app s'ouvrirait vide.
14. Une recherche ne doit pas écraser une saisie de l'utilisateur (`ON CONFLICT` dans `base/commerces.rs`).

**Code**

15. Une commande s'écrit à cinq endroits : son fichier dans `commandes/`, `table!`, `types.ts`, `api.ts`, `simule.ts`. Rien ne signale un écart. Noms en `snake_case` des deux côtés. Aucune permission Tauri à ajouter.
16. Jamais `base.lire` dans `lire`, `ecrire` dans `ecrire`, ni `reglages.lire()` dans `reglages.modifier` : l'app se fige sans message.
17. Pas d'`unwrap()` ni d'index non garanti hors des tests : dans la version installée, une panique ferme toute l'app.
18. Après un changement de site, de contact ou de statut : `potentiel::recalculer` dans la même transaction. Un `UPDATE followups` écrit à la main met aussi `dirty=1`, sauf pour une colonne que Notion ne reçoit pas.
19. Plus d'une seconde ou deux de travail : une tâche (`app.taches.lancer`), annulable. Une seule à la fois.
20. Jamais `confirm`, `alert` ni `prompt` : dans Tauri, `confirm` rend une promesse, donc « oui » à chaque fois. Utilise `confirmer`, `dire`, `essayer` (`front/src/lib/messages.svelte.ts`).
21. Les noms de commerces viennent d'OpenStreetMap, que tout le monde peut modifier : jamais dans `{@html}`, `innerHTML` ou une requête SQL assemblée à la main.
22. Svelte 5 seulement : pas de `export let`, `on:click`, `<slot>`, `$:`. Couleurs par les jetons de `tokens.css`. La couleur dit l'état d'un site, rien d'autre.
23. Les textes d'état (« Cassé », « Site non trouvé (à vérifier) ») sont des données, présentes dans la base et dans Notion. Ne les reformule pas.

**Essais**

24. Les tests utilisent `App::d_essai` et des serveurs simulés. Jamais de vrai email, de vraie base Notion ni d'appel payant à Claude.
25. Un test qui échoue a souvent raison. Ne le supprime pas et ne l'affaiblis pas pour finir : comprends ce qu'il protège. Ne régénère pas `tests/fixtures/`.

## Travailler avec un ami qui ne code pas

1. **Avant le tout premier changement**, vérifie que `git status` marche. Sinon : `git init`, `git add -A`, `git commit -m "Version reçue"`. Sur un PC neuf, ce commit échoue : git veut une identité. Règle-la pour ce dossier seulement, avec le nom que la personne choisit : `git config user.name "…"` et `git config user.email "…"`, sans `--global`. L'email peut être inventé, en `.test`. Puis refais le commit. Sans ce point de départ, aucun retour en arrière.
2. **Comprends le besoin**, pas seulement la demande. Une question courte si deux lectures donnent deux résultats différents. Sinon, choisis le plus simple et dis-le.
3. **Regarde si ça existe déjà** : un réglage, un filtre, un champ déjà envoyé à l'interface.
4. **Trouve la recette**, lis le code voisin et copie son style. Le plus petit changement qui répond à la demande.
5. **Code, puis vérifie** (liste ci-dessous). Regarde toi-même les captures.
6. **Enregistre** avec `git commit` quand ça marche, un sujet par commit, avec une phrase claire. Une grosse idée se fait en plusieurs étapes qui marchent.
7. **Explique en français simple** : ce qui change à l'écran, où cliquer, ce qui n'a pas été essayé. Pas de noms de fonctions sauf si on te les demande.
8. **Montre comment essayer** : `npm run dev` et l'adresse pour l'apparence, la vraie app avec `PROSPECTION_DONNEES` pour le reste. Dis que le navigateur montre des commerces inventés.
9. **Pour l'installer chez lui** : augmente `version` dans `Cargo.toml` (`2.0.1`), fais l'installeur, ferme l'app, puis il le lance. S'il y a une migration, copie d'abord `%APPDATA%\org.prospectioncommerces.app` : l'ancienne version ne relira plus la base.
10. **« Reviens en arrière »** : montre `git log --oneline`, puis `git revert`. Pas de `git reset --hard` sans son accord : ce qui n'est pas enregistré serait perdu.

Demande avant : installer un programme, ouvrir une fenêtre, envoyer un email même en test, écrire dans Notion, pousser ou publier du code, toucher à `%APPDATA%`. Ne demande jamais une clé ou un mot de passe dans la conversation : ils se saisissent dans les Réglages de l'app.

Textes affichés : vouvoiement, phrases courtes, « email », apostrophe `’`, ni tiret cadratin ni emoji. Une erreur dit la cause, puis quoi faire.

## C'est fini quand

- [ ] `npm run check` : 0 erreur, 0 avertissement. `npm run build` passe.
- [ ] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` et `cargo test --workspace` passent.
- [ ] Une règle ajoutée ou un bug corrigé a son test.
- [ ] L'écran a été regardé en sombre (thème de départ) et en clair, avec les états `normal`, `vide`, `erreur`.
- [ ] La commande est aussi dans `simule.ts`, le nouveau service dans `qui_recoit_quoi`.
- [ ] Si `Adresses` ou `crates/app/src/main.rs` a changé : `cargo clippy -p prospection-app --features essais -- -D warnings`.
- [ ] Le guide concerné (`docs/dev/`, `docs/guide/GUIDE.md`) dit encore vrai.
- [ ] C'est enregistré dans git, et tu as dit ce qui n'a été essayé qu'avec des données simulées.

## À savoir

- **Jamais essayé avec un vrai compte** : envoi d'emails, rédaction par Claude, Notion, PageSpeed. Si l'un d'eux échoue chez l'utilisateur, soupçonne le code avant l'utilisateur.
- **Deux écarts connus, non corrigés** : une panique ferme l'app publiée alors que `taches.rs` devait la rattraper (COEUR, partie 18) ; la recherche automatique de sites refait les mêmes essais à chaque recherche (COEUR, partie 10).
- L'app ne lit aucun fichier `.env`. Le genre de tâche `import` et la table `coverage` ne servent plus.
- Les workflows de `.github/` ne servent qu'à publier sur GitHub. Sans le secret `IDENTIFIANTS_EQUIPE`, `verifier.yml` saute le contrôle des secrets et `publier.yml` échoue.
- Licence MIT. Les données des commerces viennent d'OpenStreetMap, licence ODbL : garde la mention sur les cartes (`front/src/lib/leaflet.ts`), dans l'export (`crates/core/src/export.rs`) et dans `README.md`.
