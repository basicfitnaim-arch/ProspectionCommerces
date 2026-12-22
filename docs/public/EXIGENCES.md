# Exigences de la version publique

Version du 21 décembre 2026. Ce document fixe ce que la réécriture en Rust doit respecter pour que l'app soit utilisable par n'importe qui.

**Lecture.** Chaque exigence a un numéro et une vérification. Elle est remplie quand la vérification passe sur le paquet final, installé sur un compte Windows et un compte macOS neufs. « Doit » est obligatoire, « devrait » est recommandé.

**Rien ne bloque la réécriture.** Les choix retenus sont dans la partie 11 et peuvent changer plus tard.

**Règle générale : l'éditeur ne sait jamais qui utilise l'app, ni ce qui y est fait.** Elle est détaillée dans la partie 10 et l'emporte sur les autres exigences.

## 1. Premier lancement (PL)

**PL-1. Un assistant s'ouvre au premier lancement**, quand aucun réglage n'existe. Il doit poser ces questions, dans cet ordre :

| Étape | Questions | Obligatoire |
|---|---|---|
| 1. Vous | Votre nom, votre entreprise, votre activité en une phrase | Non, mais exigé avant un envoi réel (`ID-1`) |
| 2. Votre ville | Ville et pays | Oui |
| 3. Contact pour OpenStreetMap | Adresse email ou page web, avec l'explication de son usage | Oui |
| 4. Reprendre une base existante | Dossier de l'ancienne app | Non |
| 5. Emails | Serveur SMTP, identifiants, coordonnées de l'entreprise | Non |
| 6. Rédaction par Claude | Clé API Anthropic | Non |
| 7. Notion | Token, base existante ou page où en créer une | Non |

*Vérification :* sur un compte neuf, l'assistant s'ouvre. Remplir les étapes 2 et 3 et passer les autres suffit pour lancer une recherche.

**PL-2. Chaque étape facultative doit avoir un bouton « Plus tard »** et dire ce qui ne marchera pas sans elle.
*Vérification :* lecture des étapes 1, 4, 5, 6 et 7.

**PL-3. Aucune valeur ne doit être préremplie avec une donnée de l'équipe.** Le pays proposé est celui du système. Les autres champs sont vides, avec un exemple neutre.
*Vérification :* capture de chaque étape sur un compte neuf.

**PL-4. L'assistant doit pouvoir être interrompu et repris**, puis rouvert depuis les Réglages.
*Vérification :* fermer l'app à l'étape 3 et la relancer : elle reprend à l'étape 3, avec les réponses déjà données.

**PL-5. Les clés saisies doivent être testées sur place** (connexion Notion, API Anthropic, serveur SMTP). Un échec affiche la cause et n'empêche pas de continuer.
*Vérification :* saisir une clé fausse de chaque type.

## 2. Secrets (SEC)

**SEC-1. Le token Notion, la clé API Anthropic et le mot de passe SMTP doivent être gardés dans le trousseau du système** : Gestionnaire d'identification sous Windows, Trousseau sous macOS.
*Vérification :* les trois entrées sont visibles dans l'outil du système, au nom de l'app.

**SEC-2. Aucun secret ne doit être écrit ailleurs** : ni fichier de réglages, ni base, ni journal, ni diagnostic, ni sauvegarde, ni ligne de commande. La version publique ne lit ni n'écrit de `.env`, sauf pendant l'import (`IMP-5`).
*Vérification :* enregistrer trois valeurs témoins, utiliser toutes les fonctions, puis chercher ces valeurs dans le dossier d'installation, le dossier de données et le dossier temporaire. Résultat attendu : aucune.

**SEC-3. Si le trousseau est indisponible**, l'app doit le dire et garder la clé en mémoire jusqu'à la fermeture. Elle ne se rabat jamais sur un fichier.
*Vérification :* test automatique avec un trousseau simulé en erreur.

**SEC-4. L'interface ne doit jamais réafficher un secret**, même en partie. Elle affiche « enregistré » ou « absent », avec « Remplacer » et « Supprimer ».
*Vérification :* aucune réponse interne de l'app ne contient tout ou partie d'une valeur témoin.

**SEC-5. Le diagnostic doit masquer** les clés de tous les formats connus (Anthropic, Notion, GitHub), les adresses email et le nom du dossier utilisateur. L'app ne l'envoie jamais (`ANO-5`).
*Vérification :* placer un exemple de chaque dans le journal, puis lire le diagnostic.

## 3. Notion et Claude facultatifs (OPT)

**OPT-1. L'app doit fonctionner sans Notion ni clé API.** Comportement attendu :

| Fonction | Sans Notion | Sans clé API |
|---|---|---|
| Recherche, analyse, carte, export, tournée | Normal | Normal |
| Statut, relance, potentiel, notes | Enregistrés dans l'app | Normal |
| Tableau de bord | Calculé sur le suivi local | Normal |
| Onglet Notion et envoi automatique | Une phrase et un bouton « Connecter Notion » ; case d'envoi automatique masquée | Normal |
| Brouillons d'emails | Normal | Créés à partir d'un modèle modifiable (`OPT-2`) |
| Exclusions avant envoi | Appliquées avec le suivi local | Normal |
| Mise à jour hebdomadaire | Normale, sans synchro | Normal |

*Vérification :* parcourir chaque ligne avec Notion absent, puis la clé absente, puis les deux. Aucun message d'erreur et aucun appel réseau vers le service absent.

**OPT-2. Sans clé API, « Préparer les emails » doit utiliser un modèle local**, modifiable dans les Réglages. Variables disponibles : nom du commerce, catégorie, ville, un ou deux constats, activité de l'utilisateur. Les contrôles de contenu actuels s'appliquent aussi (pas de promesse chiffrée, jamais « vous n'avez pas de site »).
*Vérification :* préparer trois brouillons sans clé : ils sont complets, et l'interface indique qu'ils viennent du modèle.

**OPT-3. Le suivi commercial doit exister dans la base locale** : statut, date de relance, potentiel, notes. Notion en est une copie synchronisée, pas la condition.
*Vérification :* passer un commerce en « Ne pas contacter » sans Notion : il est exclu des envois.

**OPT-4. Les statuts doivent reposer sur sept rôles internes** : à contacter, contacté, relancé, intéressé, client, pas intéressé, ne pas contacter. L'utilisateur peut changer les libellés et associer ses propres colonnes Notion.
*Vérification :* connecter une base Notion dont le statut s'appelle « Étape », avec d'autres libellés. La synchro et les exclusions fonctionnent.

**OPT-5. Avec une base Notion existante, l'app doit demander avant d'ajouter une colonne.** Si un rôle qui bloque l'envoi n'est associé à aucun libellé, l'envoi réel reste bloqué.
*Vérification :* refuser l'ajout : la base Notion n'est pas modifiée.

**OPT-6. En cas de valeurs différentes**, Notion l'emporte sur l'app, avec deux exceptions. Une valeur vide dans Notion n'efface pas une valeur locale. « Ne pas contacter » l'emporte toujours, d'où qu'il vienne.
*Vérification :* test automatique des combinaisons.

**OPT-7. Si Notion est configuré mais ne répond pas**, les commerces déjà liés à une fiche doivent être exclus de l'envoi, comme aujourd'hui.
*Vérification :* couper l'accès à Notion, puis lancer un envoi en mode test.

**OPT-8. Une clé refusée, un quota atteint ou un modèle retiré** doivent donner un message qui dit quoi faire. Le modèle Claude est un réglage. Si son tarif est inconnu, l'app écrit « coût inconnu ».
*Vérification :* test automatique avec des réponses d'erreur simulées.

## 4. Envoi des emails (MAIL)

**MAIL-1. L'app doit accepter tout serveur SMTP avec identifiant et mot de passe.** Réglages séparés : serveur, port, sécurité (TLS direct ou STARTTLS), identifiant, adresse d'envoi, adresse de réponse.
*Vérification :* envoi réussi avec trois fournisseurs, dont un sans lien avec Google, un en TLS direct (465) et un en STARTTLS (587).

**MAIL-2. La connexion doit être chiffrée et le certificat vérifié.** Aucun réglage ne permet de désactiver cette vérification.
*Vérification :* un serveur de test au certificat invalide, puis un serveur sans TLS : l'app refuse avant d'envoyer le mot de passe.

**MAIL-3. Un bouton « Envoyer un email de test » doit envoyer un message à l'utilisateur.** En cas d'échec, l'app distingue serveur introuvable, chiffrement refusé, identifiants refusés et adresse refusée.
*Vérification :* provoquer chacune des quatre erreurs.

**MAIL-4. L'app doit prévenir des cas connus où un mot de passe simple ne suffit pas.** Gmail demande un mot de passe d'application, qui exige la validation en deux étapes. Outlook.com exige OAuth.
*Vérification :* saisir une adresse `@gmail.com`, puis `@outlook.com` : l'aide adaptée s'affiche avant le test.

**MAIL-5. Le nombre d'envois par jour doit être un réglage**, à 40 par défaut, compté par adresse d'envoi et en heure locale. L'interface précise que l'app ne voit pas les envois faits depuis un autre ordinateur.
*Vérification :* avec une limite de 2, le troisième commerce est reporté au lendemain.

**MAIL-6. Les garde-fous actuels doivent être conservés** : mode test activé par défaut, confirmation à taper pour le désactiver, relecture et confirmation avant chaque envoi, délai entre deux emails, 30 jours au moins avant de réécrire au même commerce.
*Vérification :* un test automatique par garde-fou.

## 5. Expéditeur et désinscription (ID)

**ID-1. Chaque email doit identifier l'expéditeur** : nom, entreprise et un moyen de contact valable (adresse postale, téléphone ou site). L'envoi réel reste bloqué tant qu'un des trois manque. L'app ajoute ce bloc elle-même et l'utilisateur ne peut pas le retirer d'un brouillon.
*Vérification :* vider un champ : l'envoi réel est refusé, avec le nom du champ. Lire un email reçu.

**ID-2. Chaque email doit contenir un lien de désinscription visible**, ajouté par l'app :

- par défaut, un lien `mailto:` vers l'adresse de réponse, avec un objet déjà rempli. Il marche avec tout serveur SMTP et sans site web ;
- si l'utilisateur en a une, l'adresse d'une page de désinscription en HTTPS.

L'email comporte une version texte et une version HTML simple, pour que le lien soit cliquable partout.
*Vérification :* recevoir l'email dans Gmail, Outlook et Apple Mail, cliquer sur le lien, et constater que la demande arrive.

**ID-3. L'en-tête `List-Unsubscribe` doit reprendre le même lien.** L'en-tête `List-Unsubscribe-Post` (désinscription en un clic) n'est ajouté que si l'utilisateur fournit une adresse HTTPS prévue pour cela : un `mailto:` seul ne suffit pas.
*Vérification :* lire la source d'un email dans les deux cas.

**ID-4. L'app doit tenir une liste locale des adresses à ne plus contacter.** Une adresse s'ajoute en un clic depuis la fiche ou l'historique, ou en la collant. La liste est vérifiée juste avant chaque envoi. Elle survit à une nouvelle recherche, à une synchro, à un import et à la suppression du commerce.
*Vérification :* ajouter une adresse, supprimer puis retrouver le commerce : l'envoi est refusé.

**ID-5. L'app doit rappeler de traiter les demandes reçues.** Elle ne lit pas la boîte de réception. L'écran d'envoi rappelle donc d'enregistrer les réponses « STOP » avant un nouvel envoi.
*Vérification :* lecture de l'écran.

**ID-6. L'email devrait indiquer d'où vient l'adresse** (« adresse publiée sur OpenStreetMap »).
*Vérification :* lire un email reçu.

**ID-7. L'activité de l'utilisateur doit remplacer toute mention codée en dur** dans la consigne de Claude, le modèle local et la fiche d'appel.
*Vérification :* avec l'activité « entretien de vitrines », ni les emails ni la fiche d'appel ne proposent de créer un site web.

## 6. Services OpenStreetMap (OSM)

Les règles des services publics visent l'app entière, pas chaque utilisateur. Celles de Nominatim additionnent le trafic de tous les utilisateurs d'une même app.

**OSM-1. Chaque requête doit porter un User-Agent propre à l'app** : `ProspectionCommerces/2.0`. Les requêtes à Nominatim et à Overpass y ajoutent le contact de l'utilisateur : `(contact: adresse-ou-page)`. Sans contact, la recherche d'un lieu est bloquée. Tous les autres serveurs reçoivent seulement le nom et la version de l'app. L'assistant précise que ce contact va à OpenStreetMap, et jamais à l'éditeur.
*Vérification :* capturer les en-têtes envoyés à un serveur de test pour chaque type de requête.

**OSM-2. Les adresses de Nominatim, des tuiles et des fichiers régionaux doivent être modifiables** dans les Réglages, avec un bouton « Tester » et un retour aux valeurs par défaut. Celle d'Overpass est vide par défaut (`OSM-12`).
*Vérification :* remplacer chaque adresse par un serveur de test : toutes les requêtes y vont, sans redémarrage.

**OSM-3. L'éditeur doit pouvoir changer les adresses par défaut sans publier de nouvelle version**, car Nominatim l'exige. L'app lit un petit fichier signé quand elle recherche une mise à jour (`ANO-3`). Une adresse choisie par l'utilisateur reste prioritaire.
*Vérification :* publier un fichier de test avec une autre adresse : une app déjà installée l'utilise à la vérification suivante.

**OSM-4. Nominatim** : une requête par seconde au maximum, seulement après une action de l'utilisateur, avec un cache conservé sur le disque. Pas de recherche pendant la frappe. La mise à jour hebdomadaire réutilise la zone enregistrée et n'appelle jamais Nominatim.
*Vérification :* dix recherches rapprochées sont espacées d'au moins une seconde. Une zone déjà connue ne déclenche aucune requête. La tâche hebdomadaire n'en déclenche aucune.

**OSM-5. Les commerces doivent être cherchés sur l'ordinateur de l'utilisateur**, dans un fichier OpenStreetMap de sa région, téléchargé directement chez Geofabrik. L'app n'utilise ni relais de l'éditeur, ni serveur Overpass public, ni par défaut, ni en secours. Une fois le fichier présent, une recherche de commerces n'envoie aucune requête, sauf pour situer un nouveau lieu (`OSM-4`), afficher la carte et analyser les sites.
*Vérification :* région téléchargée et lieu déjà connu, couper Internet : la recherche trouve les commerces.

**OSM-6. La mise à jour hebdomadaire doit être désactivée par défaut**, avec un jour et une heure tirés au hasard à l'activation, puis modifiables. Un horaire commun ferait appeler les serveurs par toutes les installations en même temps.
*Vérification :* l'activer sur dix profils neufs : les horaires diffèrent.

**OSM-7. Tuiles de la carte** : User-Agent de l'app et non celui du navigateur intégré, cache selon les en-têtes du serveur ou 7 jours au moins, pas de téléchargement pour un usage hors ligne, mention « © contributeurs OpenStreetMap » toujours visible.
*Vérification :* capturer les en-têtes ; rouvrir la même carte ne retélécharge pas les tuiles.

**OSM-8. Face à un refus (403 ou 429)**, l'app doit respecter le délai demandé, puis s'arrêter et l'expliquer. Elle ne relance pas en boucle.
*Vérification :* test automatique avec un serveur simulé.

**OSM-9. Les exports CSV et la carte imprimée doivent citer OpenStreetMap** comme source.
*Vérification :* ouvrir un export et une tournée imprimée.

**OSM-10. Le téléchargement d'une région doit être décidé par l'utilisateur.** À la première recherche, l'app propose la région de la ville choisie et affiche la taille du fichier. Le téléchargement peut être interrompu et repris, et la somme de contrôle est vérifiée. L'app garde les commerces et supprime le fichier. La mise à jour hebdomadaire ne retélécharge pas une région de moins de 30 jours.
*Vérification :* refuser le téléchargement, l'interrompre puis le reprendre, puis fournir un fichier abîmé. Lancer deux mises à jour hebdomadaires de suite : un seul téléchargement.

**OSM-11. Si Geofabrik est injoignable**, l'app doit le dire et proposer les commerces déjà présents dans la base locale, avec leur date.
*Vérification :* bloquer l'adresse, puis lancer une recherche dans une région connue et dans une région nouvelle.

**OSM-12. Un utilisateur doit pouvoir indiquer son propre serveur Overpass** (`OSM-2`). Certains fournisseurs mettent la clé dans l'adresse : l'adresse complète est alors traitée comme un secret (`SEC-1` à `SEC-5`).
*Vérification :* saisir une adresse contenant une clé témoin, puis refaire la vérification de `SEC-2`.

## 7. Reprise d'une base existante (IMP)

Pour les membres actuels de l'équipe. L'import est proposé dans l'assistant et dans les Réglages.

**IMP-1. L'app doit importer depuis le dossier de l'ancienne app** ou depuis un fichier `prospection.sqlite3`, y compris une sauvegarde. Le dossier d'origine n'est jamais modifié.
*Vérification :* l'empreinte de chaque fichier d'origine est la même avant et après.

**IMP-2. Tout doit être repris** : commerces et analyses, zones, recherches, zones déjà téléchargées, cache des lieux, filtres enregistrés, historique des emails, dates d'envoi, statuts, potentiels, notes, relances et liens vers les fiches Notion.
*Vérification :* sur la base du 21 décembre 2026, le bilan affiche 14 318 commerces, 14 386 liens commerce-zone, 9 recherches, 3 zones téléchargées, 7 lieux en cache et 555 fiches liées à Notion.

**IMP-3. Les bases plus anciennes doivent être acceptées**, même s'il leur manque des colonnes.
*Vérification :* importer une base d'essai sans les colonnes ajoutées par la suite (`notion_status`, `potential`, `email_sent_at`, `social`…).

**IMP-4. L'import doit se faire en entier ou pas du tout**, et pouvoir être relancé sans créer de doublon. Si l'app contient déjà des données, la fiche la plus récente l'emporte, et « Ne pas contacter » est toujours gardé.
*Vérification :* interrompre l'import : la base est inchangée. Le lancer deux fois : le nombre de commerces est le même.

**IMP-5. Les clés du `.env` ne doivent pas être reprises par défaut**, puisque celles de l'équipe ne doivent plus servir. Si l'utilisateur coche une clé, l'app la teste, la range dans le trousseau et propose de supprimer l'ancien `.env`, sans le faire d'elle-même.
*Vérification :* importer sans rien cocher : le trousseau reste vide.

**IMP-6. Les réglages de `config.json` doivent être montrés avant d'être repris** : ville, entreprise, base Notion, zones suivies. Les adresses Overpass ne sont pas reprises : l'app cherche dans le fichier régional.
*Vérification :* importer le `config.json` actuel et comparer les réglages obtenus.

**IMP-7. Après l'import, la synchro Notion doit retrouver les fiches existantes** grâce à la colonne « ID OSM ».
*Vérification :* sur une copie de la base Notion, la première synchro crée 0 fiche pour les 555 commerces déjà liés.

## 8. Données et textes (DON, TXT)

**DON-1. Les données doivent être rangées dans le dossier de l'utilisateur** (`%APPDATA%` sous Windows, `~/Library/Application Support` sous macOS), jamais à côté de l'app.
*Vérification :* l'app fonctionne depuis un dossier en lecture seule.

**DON-2. Une installation neuve doit démarrer avec une base vide.**
*Vérification :* 0 commerce, 0 zone et 0 recherche au premier lancement.

**DON-3. L'utilisateur doit pouvoir tout effacer** depuis les Réglages : base, sauvegardes, journaux et clés du trousseau.
*Vérification :* après l'effacement, le dossier de données est vide et le trousseau ne contient plus d'entrée de l'app.

**DON-4. L'app ne doit charger aucun script depuis Internet.** La bibliothèque de carte, prise aujourd'hui sur `unpkg.com`, est incluse dans l'app.
*Vérification :* aucune requête vers `unpkg.com` ; la liste des résultats s'affiche hors connexion.

**TXT-1. Aucun texte ne doit supposer une équipe.** Le travail à plusieurs est une option, désactivée par défaut, qui fait apparaître « Assigné à » et le tableau par personne.
*Vérification :* option désactivée, les mots « associé », « base commune » et « tous les trois » n'apparaissent nulle part.

**TXT-2. Un nouveau mode d'emploi doit remplacer `LISEZ-MOI.txt`** : installation, premier lancement, obtention de chaque clé, règles d'envoi, où demander de l'aide.
*Vérification :* une personne extérieure à l'équipe lance sa première recherche en suivant ce seul document.

## 9. Distribution et contrôle automatique (DIST)

**DIST-1. Le build doit échouer si un secret ou un identifiant de l'équipe est dans le paquet.** Le contrôle porte sur l'installateur final une fois déballé, pas seulement sur les sources. Il lit aussi les binaires, en UTF-8 et en UTF-16, et les archives incluses.
*Vérification :* `DIST-4`.

**DIST-2. Le contrôle doit utiliser trois listes :**

| Liste | Contenu | Emplacement |
|---|---|---|
| Fichiers autorisés | Liste exacte des fichiers du paquet ; tout fichier en plus fait échouer le build | Dépôt |
| Motifs de secrets | `sk-ant-`, `ntn_`, `secret_`, `github_pat_`, `ghp_` suivis d'au moins 20 caractères ; clés privées ; mot de passe SMTP renseigné | Dépôt |
| Identifiants de l'équipe | Noms, adresse Gmail et id Notion relevés dans la partie 3 de l'inventaire (id avec et sans tirets), valeurs exactes des anciennes clés | Secret de l'intégration continue, jamais dans le dépôt |

Si la troisième liste est absente ou vide, le build échoue aussi. Le message d'échec donne le fichier et le type de donnée, jamais la valeur.

Deux pièges relevés sur le paquet actuel :

- le format des mots de passe d'application Gmail (quatre groupes de quatre lettres) apparaît par hasard dans `libssl-3.dll`, `python314.dll` et `Python.Runtime.xml`. Il ne doit être cherché que dans les fichiers texte ;
- « Saint-Étienne » est une ville réelle, qui peut figurer dans une liste de communes. Le contrôle porte donc sur les valeurs par défaut et sur la position de départ de la carte, pas sur le mot.

*Vérification :* `DIST-4`.

**DIST-3. Ces fichiers doivent toujours être refusés** : `.env`, `*.sqlite3`, `*.log`, `data/`, les profils de navigateur, les scripts de publication et `INVENTAIRE.md`.
*Vérification :* `DIST-4`.

**DIST-4. Le contrôle doit être testé à chaque build.** Des paquets piégés sont fabriqués avec de fausses valeurs : une clé de chaque type, un identifiant en UTF-8, un en UTF-16, un dans une archive, un `.env`, une base SQLite et un fichier non prévu. Chacun doit être refusé, et un paquet propre accepté.
*Vérification :* le build échoue si un seul paquet piégé passe.

**DIST-5. Les mises à jour doivent venir d'une adresse publique unique, sans token** (`ANO-3`). L'installation demande l'accord de l'utilisateur. L'app vérifie la signature du paquet avant de l'installer, ce que la version actuelle ne fait pas. Réglages, base et clés ne sont pas touchés.
*Vérification :* un paquet modifié d'un octet est refusé.

**DIST-6. Les installateurs devraient être signés** pour Windows, et signés puis notariés pour macOS.
*Vérification :* installation sur un poste neuf, sans consigne pour passer outre une alerte.

**DIST-7. Le code de la version publique doit être dans un dépôt git neuf**, puisque le projet n'en a pas. Dès le premier commit, il ne contient ni `.env`, ni base, ni `config.json` de l'équipe, ni ancien zip, ni `INVENTAIRE.md`. Le contrôle des secrets y tourne à chaque envoi de code.
*Vérification :* `gitleaks git --redact .` ne trouve rien sur tout l'historique du dépôt.

**DIST-8. Les anciennes clés de l'équipe ne doivent figurer dans aucun fichier remis à quelqu'un** : ni paquet, ni dépôt, ni ancien zip.
*Vérification :* chercher la valeur exacte des trois clés dans tout ce qui est publié ou partagé. Résultat attendu : aucune.

## 10. Anonymat des utilisateurs (ANO)

**ANO-1. L'éditeur ne doit recevoir aucune information sur les utilisateurs, ni savoir que l'app est utilisée.** L'app n'a donc ni compte, ni licence à activer, ni statistiques, ni rapport d'erreur automatique, ni identifiant d'installation. Elle ne contacte aucun serveur de l'éditeur.
*Vérification :* sur un compte neuf, capturer tout le trafic pendant l'usage de chaque fonction. Aucune requête ne va vers un serveur de l'éditeur.

**ANO-2. L'app ne doit contacter que ces destinataires :**

| Destinataire | Quand | Ce qu'il voit, en plus de l'adresse Internet |
|---|---|---|
| Nominatim | Recherche d'un nouveau lieu | Le lieu et le contact de l'utilisateur |
| Tuiles OpenStreetMap | Affichage de la carte | La zone affichée |
| Geofabrik | Téléchargement d'une région | La région |
| Sites des commerces | Analyse d'un site | Le nom et la version de l'app |
| Notion, Anthropic, serveur SMTP, serveur Overpass personnel | Seulement si l'utilisateur les a configurés | Ce qu'il y envoie, avec son propre compte |
| Page des versions | Démarrage de l'app, sauf si l'utilisateur l'a coupé, ou recherche d'une mise à jour | La version demandée |

*Vérification :* le build lance un parcours complet derrière un proxy de test. Il échoue si une requête part vers un destinataire absent de la liste.

**ANO-3. La recherche de mises à jour se fait au démarrage, une fois l'assistant terminé, et doit pouvoir être coupée** dans les Réglages. Un bouton permet aussi de la lancer. Rien ne s'installe sans l'accord de l'utilisateur. Les versions sont hébergées par un tiers, comme GitHub, qui ne donne à l'éditeur que des nombres globaux, jamais une adresse ou un nom. La requête ne contient aucun identifiant.
*Vérification :* couper la recherche au démarrage, puis laisser l'app ouverte une journée sans toucher au bouton : aucune requête vers la page des versions.

**ANO-4. Les emails envoyés ne doivent rien contenir qui mène à l'éditeur** : ni lien, ni image, ni pixel de suivi, ni nom de l'app. La désinscription va chez l'utilisateur (`ID-2`).
*Vérification :* lire la source complète d'un email reçu.

**ANO-5. L'app ne doit jamais demander d'écrire à l'éditeur ni de lui envoyer un diagnostic.** Le diagnostic reste sur l'ordinateur. L'aide est une page publique, consultable sans compte.
*Vérification :* lire tous les textes de l'app et du mode d'emploi.

**ANO-6. Une page « Qui reçoit quoi » doit reprendre le tableau d'`ANO-2`** dans les Réglages, en mots simples.
*Vérification :* comparer la page à la capture d'`ANO-1`.

## 11. Décisions

### Choix retenus, modifiables plus tard

| Sujet | Choix retenu | Autre possibilité |
|---|---|---|
| Outlook.com et OAuth | Première version avec mot de passe seulement : Outlook.com n'est pas pris en charge, et l'app le dit | Ajouter la connexion OAuth de Microsoft : plus de travail, et une app à déclarer chez Microsoft |
| Signature des installateurs | Recommandée, non bloquante | Obligatoire dès la première version : évite les alertes, mais demande des certificats payants |

### Recherche locale, sans relais

Choix du 21 décembre 2026. Il remplace le relais avec overpass.ch, retenu plus tôt le même jour. Un relais reçoit l'adresse Internet et la zone cherchée de chaque utilisateur, même s'il n'enregistre rien : il ne respecte pas `ANO-1`.

| | Recherche locale | Relais et overpass.ch, abandonné |
|---|---|---|
| Ce que voit l'éditeur | Rien | Adresse Internet et zone de chaque recherche |
| Coût pour l'éditeur | Aucun serveur, aucun abonnement | 25 $ par mois hors taxes, plus l'hébergement du relais |
| Pour l'utilisateur | Un téléchargement par région : de 35 Mo (Corse) à 536 Mo (Rhône-Alpes) en métropole | Rien à télécharger |
| Fraîcheur | Fichiers mis à jour chaque jour en temps normal, repris au plus tous les 30 jours automatiquement | Données du moment |

**À confirmer avant la sortie :** l'accord de Geofabrik pour une app installée par beaucoup de monde. Le service est gratuit et les données sont sous licence ODbL, mais son `robots.txt` écarte les robots de ces fichiers. En cas de refus, héberger les fichiers chez un tiers qui ne transmet pas les adresses à l'éditeur.

### Limite de Nominatim

Elle reste un risque même si toutes les exigences sont tenues : une requête par seconde pour l'ensemble des utilisateurs. Pour la lever sans serveur de l'éditeur, l'app pourra chercher les communes, quartiers et rues dans le fichier régional.

## 12. Sources

Pages lues le 21 décembre 2026 :

- [Règles d'usage de Nominatim](https://operations.osmfoundation.org/policies/nominatim/) : `OSM-1` à `OSM-4`
- [Serveurs Overpass publics et leurs conditions](https://wiki.openstreetmap.org/wiki/Overpass_API) : `OSM-5`
- [Fichiers régionaux de Geofabrik](https://download.geofabrik.de/europe/france.html) et [leur description technique](https://download.geofabrik.de/technical.html) : `OSM-5`, `OSM-10` et partie 11
- [Tarifs overpass.ch](https://overpass.ch/pricing) : partie 11
- [Règles d'usage des tuiles OpenStreetMap](https://operations.osmfoundation.org/policies/tiles/) : `OSM-2` et `OSM-7`
- [CNIL, prospection par courrier électronique](https://www.cnil.fr/fr/la-prospection-commerciale-par-courrier-electronique) : identité de l'expéditeur et refus par un moyen simple dans chaque message. Entre professionnels, l'objet doit être en rapport avec la profession du destinataire : `ID-1` et `ID-2`
- [RFC 8058](https://www.rfc-editor.org/rfc/rfc8058) : `ID-3`
- [Mots de passe d'application Google](https://support.google.com/accounts/answer/185833) et [réglages SMTP d'Outlook.com](https://support.microsoft.com/en-us/office/pop-imap-and-smtp-settings-for-outlook-com-d088b986-291d-42b8-9564-9c414e2aa040) : `MAIL-4`

**Non vérifié :** l'article L34-5 du Code des postes et des communications électroniques, que Legifrance a refusé d'afficher. Il encadre l'identité de l'expéditeur et la désinscription : `ID-1` et `ID-2` sont à relire avec ce texte avant la sortie.
