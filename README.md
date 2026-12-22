# ProspectionCommerces

App Windows et Mac qui cherche les commerces d'une ville, regarde leur site et aide à les contacter. Les données restent sur l'ordinateur.

Elle s'adresse à ceux qui vendent des sites web, ou un service lié, aux commerces de leur ville. Elle répond à une question : **qui appeler en premier, et que lui dire de vrai ?**

- Mode d'emploi : [docs/guide/GUIDE.md](docs/guide/GUIDE.md)
- Pour le Claude qui modifie l'app : [CLAUDE.md](CLAUDE.md), chargé automatiquement par Claude Code
- Données des commerces : © les contributeurs d'OpenStreetMap, licence ODbL
- Licence du code : [MIT](LICENSE)

**Sommaire** : [installer](#installer), [ce que fait l'app](#ce-que-fait-lapp), [comment ça marche](#comment-ça-marche), [les écrans](#les-écrans), [données et vie privée](#données-et-vie-privée), [services utilisés](#services-utilisés), [modifier l'app avec Claude](#modifier-lapp-avec-claude), [construire](#construire-lapp), [structure](#structure-du-code), [limites](#limites-connues), [licence](#licence).

## Installer

**Sur Windows**

1. Téléchargez l'installeur dans [les versions publiées](../../releases/latest), puis lancez-le. Dans le zip reçu d'un ami, c'est **`Installer ProspectionCommerces 2.0.0.exe`**, à la racine du dossier. Sans lui, voir [Construire l'app](#construire-lapp).
2. Windows peut afficher « Windows a protégé votre ordinateur ». L'app n'a pas de certificat payant. Cliquez sur « Informations complémentaires », puis sur « Exécuter quand même ».
3. L'app s'installe pour votre compte Windows, sans mot de passe d'administrateur.

**Sur Mac**, à partir de la version 2.0.1

1. Ouvrez le Terminal (Applications, Utilitaires), collez cette commande et validez :

```
curl -fsSL https://apps.pansiot.com/prospection/installer-mac.sh | bash
```

2. L'app est téléchargée, contrôlée, rangée dans Applications, puis ouverte.

L'app n'est pas enregistrée chez Apple, ce qui est payant. Téléchargée avec le navigateur, macOS refuserait de l'ouvrir : passez par la commande.

Il faut Windows 10 ou 11, ou macOS 14.2 ou plus (Mac Apple ou Intel), et 1 Go libre pour la première région. Aucun compte ni aucune clé ne sont obligatoires.

Au premier lancement, un assistant pose six questions. Une seule est obligatoire : votre ville, avec un contact (email ou page web) pour OpenStreetMap, qui demande à pouvoir joindre ses utilisateurs.

## Ce que fait l'app

- **Trouver.** Elle liste les commerces d'une ville, d'un quartier ou autour d'une adresse, parmi 185 types.
- **Regarder.** Elle ouvre leur site et note ce qui ne va pas : panne, page illisible sur téléphone, lenteur, coordonnées absentes.
- **Trier.** Elle donne à chaque commerce un potentiel : Fort, Moyen, Faible ou Aucun.
- **Préparer l'appel.** Chaque fiche contient quoi dire, avec des constats vérifiés.
- **Suivre.** Vous notez chaque appel et chaque visite. L'app règle le statut et le rappel.
- **Écrire.** Elle prépare des emails que vous relisez avant tout envoi, avec ou sans Claude.
- **Partager**, si vous le voulez, dans une base Notion.

Elle dit seulement ce qu'elle a vu. Une phrase fausse dite à un commerçant coûte plus cher qu'un prospect manqué. Elle n'affirme donc jamais qu'un commerce n'a pas de site : elle dit qu'elle n'en a pas trouvé, et vous demande de vérifier.

## Comment ça marche

```mermaid
flowchart TD
    A[Vous choisissez un lieu et des types] --> B[OpenStreetMap : commerces de la région]
    B --> C{Site connu ?}
    C -- non --> D[L'app essaie quelques adresses probables]
    D -- preuve sûre --> E[Analyse du site]
    D -- doute ou rien --> F[À vérifier par vous]
    C -- oui --> E
    E --> G[Potentiel : qui contacter d'abord]
    F --> G
    G --> H[Appel ou visite]
    G --> I[Email relu, puis envoyé]
    H --> J[Résultat noté : statut, rappel, rendez-vous]
    I --> J
    J -. facultatif .-> K[Notion]
```

1. **Le lieu.** Nominatim, le service de lieux d'OpenStreetMap, donne la position et les limites de la ville. La réponse est gardée.
2. **Les commerces.** La première fois, l'app demande votre accord pour télécharger le fichier de votre région : 35 Mo pour la Corse, 536 Mo pour Rhône-Alpes. Les recherches suivantes lisent ce fichier sur votre ordinateur.
3. **Les sites inconnus.** Pour un commerce sans site, l'app essaie jusqu'à huit adresses. Si la page contient son téléphone ou son adresse, le site est retenu. S'il n'y a que le nom et la ville, elle vous le propose.
4. **L'analyse.** Le score part de 100 et chaque problème retire des points.

| État du site | Sens |
|---|---|
| Correct | Score de 70 ou plus |
| Faible | Score sous 70 |
| Cassé | Le site ne marche pas, après deux essais séparés |
| Non vérifiable | L'app ne peut pas conclure : le site bloque les robots, est trop lent ou en maintenance |
| Site non trouvé | Aucune adresse connue, ou seulement une page de réseau social. À vérifier |

5. **Le potentiel.** « Fort » veut dire : un site cassé ou faible et un moyen de joindre le commerce, ou bien un téléphone et une absence de site que vous avez vérifiée, ou seulement une page de réseau social. Votre choix à la main l'emporte toujours.
6. **Le contact.** Un appel, une visite ou un email. « Ne plus contacter » l'emporte sur tout le reste.
7. **La mise à jour.** Si vous l'activez, l'app relance vos zones une fois par semaine, quand elle est ouverte.

## Les écrans

L'app démarre en thème sombre. Le thème clair, ou celui de Windows, se choisit dans Réglages, « L'app ».

| Écran | Ce qu'on y fait |
|---|---|
| **Assistant** | Identité, ville, offres, clé Claude, compte d'envoi, Notion. Tout sauf la ville peut attendre |
| **Recherche** | Quatre questions : où, quels commerces, lesquels garder, combien. Un aperçu compte les commerces avant de lancer. Les dernières recherches se relancent d'un clic |
| **Résultats** | Le tableau des commerces, ou la carte. Filtres, tris, filtres enregistrés, export en CSV |
| **Fiche**, au clic sur une ligne | État du site et constats, potentiel, statut, fiche d'appel, constat d'une page à imprimer, résultat du contact, coordonnées, note, historique |
| **Tournée terrain**, depuis Résultats | Les commerces à visiter, rangés par rue, avec un plan à imprimer. Sans téléphone au départ, ou tous |
| **Emails** | Trois étapes : choisir, relire, envoyer. Puis l'historique |
| **Tableau de bord** | Rendez-vous, contacts par rendez-vous, relances dues, répartition par statut, état du site et catégorie |
| **Notion** | État de la connexion, colonnes manquantes, synchronisation et son bilan |
| **Réglages** | Votre offre, l'analyse, les emails, les clés, les services, la mise à jour hebdomadaire, vos données, l'apparence |

### Les protections des emails

- **Mode test actif au départ** : tous les emails arrivent à votre propre adresse. Pour le couper, il faut taper ENVOYER.
- Rien ne part sans relecture ni confirmation. 40 emails par jour au plus, réglable.
- Pas deux emails au même commerce en moins de 30 jours. Aucun à un client, à quelqu'un de pas intéressé ou à ne pas contacter.
- Chaque email porte votre identité et un moyen de ne plus en recevoir.
- L'app ne lit pas votre boîte de réception. **Quand quelqu'un répond STOP, ajoutez son adresse à la liste d'exclusion** avant l'envoi suivant.

Vous êtes responsable de vos envois et de vos appels. Les règles sont résumées dans le [guide](docs/guide/GUIDE.md).

## Données et vie privée

- Vos commerces, votre suivi et vos réglages sont dans `%APPDATA%\org.prospectioncommerces.app` sous Windows, dans `~/Library/Application Support/org.prospectioncommerces.app` sur Mac. L'app y garde aussi 14 sauvegardes, une par jour d'utilisation.
- Vos clés et mots de passe sont dans le Gestionnaire d'identification de Windows ou le Trousseau du Mac, jamais dans un fichier. L'app ne les affiche plus après la saisie.
- **Aucun pistage.** Pas de compte, pas de statistiques, pas de rapport envoyé. L'auteur de l'app ne reçoit rien et ne peut pas savoir qui l'utilise.
- Réglages, « Données », « Qui reçoit quoi » : la liste des services contactés, quand, et ce qu'ils reçoivent.
- « Tout effacer », au même endroit, supprime les données et les clés de l'ordinateur. C'est définitif. Ce qui est dans Notion ne change pas.

Vous manipulez des coordonnées de commerçants. Ne donnez pas votre dossier de données à d'autres, et ne le mettez pas en ligne.

## Services utilisés

| Service | Quand | Obligatoire |
|---|---|---|
| Nominatim (OpenStreetMap) | Vous cherchez un nouveau lieu | Oui |
| Geofabrik | Vous téléchargez une région | Oui, sauf avec votre propre serveur Overpass |
| Fond de carte OpenStreetMap | Vous affichez une carte | Non |
| Sites des commerces | L'app cherche ou analyse un site | Oui |
| Votre serveur d'emails (SMTP) | Vous envoyez | Non |
| API Claude (Anthropic), payante | Vous préparez des emails avec votre clé. Sans clé, l'app remplit votre modèle | Non |
| Notion | Vous synchronisez | Non |
| Google PageSpeed | Vous mesurez la vitesse d'un site, avec votre clé | Non |
| GitHub | L'app démarre (réglable), ou vous cliquez sur « Rechercher une mise à jour », si votre version a une adresse de mise à jour | Non |

La clé Claude de l'app sert à rédiger des emails. Elle n'a aucun rapport avec Claude Code, qui sert à modifier l'app. Comment obtenir chaque clé : [guide, partie 4](docs/guide/GUIDE.md#4-obtenir-les-clés).

## Modifier l'app avec Claude

Vous n'avez pas besoin de savoir coder. Vous décrivez ce que vous voulez, Claude change le code, vérifie, puis vous montre.

### Préparer, une seule fois

1. **Copiez ce dossier** dans un endroit à vous, par exemple `Documents`. Gardez le zip d'origine.
2. **Installez Claude Code.** Il faut un abonnement Claude payant ou un compte Console. Au choix :
   - l'[app de bureau Claude](https://code.claude.com/docs/en/desktop-quickstart), sans terminal ;
   - ou, dans PowerShell : `irm https://claude.ai/install.ps1 | iex` ;
   - ou, dans le Terminal du Mac : `curl -fsSL https://claude.ai/install.sh | bash`
3. **Ouvrez ce dossier dans Claude Code**, celui qui contient `CLAUDE.md`. Dans un terminal : clic droit dans le dossier, « Ouvrir dans le Terminal », puis tapez `claude`. Sur Mac : ouvrez le Terminal, tapez `cd ` avec une espace, glissez le dossier dans la fenêtre, validez, puis tapez `claude`.
4. **Envoyez ce premier message :**

> Lis CLAUDE.md. Vérifie que git, Node, Rust et les Build Tools C++ (sur Mac : les outils en ligne de commande Xcode) sont installés, et installe ce qui manque avec mon accord. Ensuite, fais `git init` et enregistre la version reçue, pour qu'on puisse toujours y revenir. Enfin, montre-moi l'interface dans le navigateur.

Si vous avez cloné le dépôt depuis GitHub, retirez `git init` de ce message : l'historique est déjà là.

Comptez 10 Go libres. Les Build Tools sont longs à installer, et la première compilation prend plusieurs minutes.

`CLAUDE.md` explique à Claude l'app, ses règles et ses pièges. Il le lit seul à chaque session : vous n'avez rien à lui réexpliquer.

### Bien demander

Dites **ce que vous voulez obtenir et pourquoi**, avec un exemple. Une demande à la fois.

| Trop vague | Mieux |
|---|---|
| « Améliore les résultats » | « Dans Résultats, je veux voir seulement les commerces ouverts le samedi, pour préparer mes tournées » |
| « Ajoute des infos » | « Dans la fiche, ajoute un champ Prochaine action, que je remplis à la main et que je retrouve dans l'export CSV » |
| « Change les emails » | « Je vends des photos, pas des sites. Adapte le modèle d'email de départ, et montre-moi le texte avant » |
| « Ça marche pas » | « Quand je clique sur Voir l'aperçu pour Lyon, j'ai ce message : (copie du message). Trouve la cause avant de corriger » |

D'autres idées qui passent bien : un nouveau type de commerce, une règle d'analyse de plus, une autre couleur, un nouvel écran de bilan, une colonne dans le tableau.

Phrases utiles :

- « Explique-moi ce que tu vas faire avant de coder. »
- « Est-ce que l'app fait déjà ça ? »
- « Montre-moi où cliquer pour essayer. »
- « Qu'est-ce que tu n'as pas pu vérifier ? »

### Voir le résultat

| Pour voir | Demandez | À savoir |
|---|---|---|
| L'apparence, tout de suite | « Montre-moi dans le navigateur » | Les commerces affichés sont inventés. Rien n'est envoyé |
| La vraie app, sans risque pour vos données | « Lance ma version avec un dossier d'essai » | Fermez d'abord l'app installée. Cette version se sert de vos vraies clés : laissez le mode test actif |
| Votre version installée | « Fais-moi un installeur » | Il remplace l'app et garde vos commerces. Faites copier vos données avant |

### Revenir en arrière

Claude enregistre chaque étape avec git. Vous pouvez demander :

- « Montre-moi la liste des changements. »
- « Annule le dernier changement. »
- « Reviens à la version reçue. »

Git garde le **code**, pas vos commerces. Si un changement a modifié la base, l'ancienne app ne pourra plus l'ouvrir. Demandez donc une copie de `%APPDATA%\org.prospectioncommerces.app` (sur Mac, `~/Library/Application Support/org.prospectioncommerces.app`) avant d'installer votre version.

### Partager votre version

Donnez l'installeur, ou le dossier avec le code. Avant, demandez : « Vérifie qu'il n'y a ni clé, ni email, ni nom dans ce que je donne. » Pour distribuer une app différente à côté de celle-ci, il faut changer son nom et son identifiant : [docs/dev/CONSTRUIRE.md](docs/dev/CONSTRUIRE.md), partie 5.

### Les guides de Claude

| Fichier | Contenu |
|---|---|
| [CLAUDE.md](CLAUDE.md) | L'essentiel : règles, commandes, méthode |
| [docs/dev/RECETTES.md](docs/dev/RECETTES.md) | 13 marches à suivre : réglage, bouton, filtre, colonne, écran, service |
| [docs/dev/COEUR.md](docs/dev/COEUR.md) | La partie Rust : base, recherche, analyse, emails, Notion |
| [docs/dev/FRONT.md](docs/dev/FRONT.md) | L'interface Svelte |
| [docs/dev/CONSTRUIRE.md](docs/dev/CONSTRUIRE.md) | Outils, compilation, installeur, publication, dépannage |

## Construire l'app

Il faut Rust et Node 24 ou plus. Sous Windows, ajoutez les Build Tools C++ de Visual Studio et WebView2. Sur Mac, les outils en ligne de commande Xcode.

**Sous Windows**

```
cd front
npm ci
npm run build
cd ../crates/app
node ../../front/node_modules/@tauri-apps/cli/tauri.js build --no-sign
```

L'installeur est rangé dans `target/release/bundle/nsis/`.

**Sur Mac**

```
cd front
npm ci
npm run build
cd ../crates/app
node ../../front/node_modules/@tauri-apps/cli/tauri.js build --bundles app --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

L'app est rangée dans `target/release/bundle/macos/`.

Installation des outils et messages d'erreur : [docs/dev/CONSTRUIRE.md](docs/dev/CONSTRUIRE.md).

Vérifier le code, depuis la racine, après `npm ci` et `npm run build` dans `front/` :

```
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Et `npm run check` dans `front/`. Les tests utilisent des serveurs simulés : ils n'envoient rien et ne demandent aucun compte.

## Structure du code

L'interface (Svelte) demande, la fenêtre (Tauri) transmet, le cœur (Rust) décide et enregistre. L'interface n'a pas accès à internet.

| Dossier | Contenu |
|---|---|
| `crates/core` | Recherche, analyse des sites, suivi, emails, Notion. Toute la logique et ses tests |
| `crates/app` | Fenêtre Tauri : dialogues, liens, fermeture, mises à jour |
| `crates/controle` | Contrôle des secrets avant publication |
| `front` | Interface Svelte 5 et TypeScript, avec une version simulée pour le navigateur |
| `design` | Règles visuelles, couleurs, maquettes |
| `docs/dev` | Guides pour modifier l'app |
| `docs/guide` | Mode d'emploi |
| `docs/produit`, `docs/rust` | Décisions prises et leurs raisons |
| `docs/spec`, `docs/audit`, `tests/audit` | Ancienne version en Python, gardée pour mémoire. Ne décrit pas cette app |
| `tests/app` | Captures d'écran et parcours automatique de la fenêtre |
| `tests/fixtures` | Cas de référence des tests |
| `publication`, `outils`, `.github` | Publication sur GitHub |

## Limites connues

**Jamais essayé avec un vrai compte.** Ces fonctions ont été testées avec des services simulés seulement :

- l'envoi d'emails ;
- la rédaction par Claude ;
- la synchronisation Notion ;
- la mesure de vitesse Google PageSpeed.

Commencez par vous envoyer un email à vous-même, en mode test. Pour Notion, essayez d'abord sur une copie de votre base.

**Autres limites :**

- La version Mac est neuve : elle est construite et testée automatiquement par GitHub, mais personne ne l'a encore utilisée au quotidien.
- La version 2.0.0 ne se met pas à jour : installez la 2.0.1 à la main. Les suivantes sont proposées au démarrage. Une version construite sans adresse de mise à jour ne les cherche pas.
- L'app ne connaît que les commerces présents dans OpenStreetMap. Il en manque, et certains ont fermé.
- L'analyse d'un site peut se tromper. Ouvrez le site avant d'appeler.
- Outlook.com et Hotmail ne marchent pas pour l'envoi : Microsoft n'y accepte plus l'envoi par mot de passe.
- L'app ne voit ni les réponses reçues, ni les emails envoyés d'ailleurs.
- La recherche automatique de sites refait les mêmes essais à chaque recherche, même pour un commerce déjà vérifié.
- Dans la version installée, une erreur interne grave ferme l'app au lieu d'afficher un message.
- Les règles françaises sur les emails et les appels commerciaux n'ont pas été relues par un juriste.
- Pour une app diffusée à beaucoup de monde, il faudrait l'accord de Geofabrik.

## Licence

Le code est sous [licence MIT](LICENSE) : vous pouvez l'utiliser, le modifier et le redistribuer, en gardant le texte de la licence. Il est fourni sans garantie.

Les données des commerces sont © les contributeurs d'OpenStreetMap, sous [licence ODbL](https://www.openstreetmap.org/copyright). Si vous publiez une liste tirée de l'app, citez OpenStreetMap et respectez cette licence. Les bibliothèques utilisées gardent leur propre licence.
