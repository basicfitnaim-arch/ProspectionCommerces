# analyzer — noter le site web d'un commerce

## Rôle

Le module télécharge **une seule page** (celle indiquée dans OpenStreetMap), sans exécuter son JavaScript, et renvoie un état, un score sur 100 et une liste de phrases à lire au commerçant.

Il ne touche ni à la base ni à Notion. `jobs` l'appelle et enregistre le résultat (voir jobs.md et db.md).

Dans ce document, « voulu » signale une règle qui diffère du Python parce que celui-ci a un bug. Le numéro du bug suit. Tout le reste décrit le comportement actuel, à reproduire.

Cas de référence : `tests/fixtures/analyseur/attendus.json`. Un cas avec une clé `bug` se compare à `attendu_rust`, les autres à `attendu`.

## Entrées et sorties

Appel : `analyser(url, session, délai, catégorie)`.

| Entrée | Sens |
|---|---|
| `url` | Adresse du site, ou vide. `osm` ajoute déjà `http://` quand le schéma manque |
| `session` | Client HTTP réutilisé d'un site à l'autre. Absent : un nouveau client |
| `délai` | Secondes. Absent : `timeout_site_s` de config.json, 15 par défaut |
| `catégorie` | Clé du groupe OSM. Seule la valeur `restaurants` change le barème |

| Sortie | Sens |
|---|---|
| `état` | Une des cinq valeurs ci-dessous |
| `score` | Entier de 0 à 100, ou rien |
| `problèmes` | Phrases, de la plus grave à la moins grave |
| `url_finale` | Adresse après redirections, ou rien |

### États

Ces textes sont enregistrés en base et dans Notion : ils ne doivent pas changer.

| Constante | Texte exact | Score |
|---|---|---|
| `STATE_NOT_FOUND` | `Site non trouvé (à vérifier)` | aucun |
| `STATE_BROKEN` | `Cassé` | 0 |
| `STATE_WEAK` | `Faible` | 0 à 69 |
| `STATE_OK` | `Correct` | 70 à 100 |
| `STATE_UNVERIFIED` | `Non vérifiable (à regarder)` | aucun |

Un commerce jamais analysé n'a pas d'état (NULL en base). L'interface affiche alors « Non analysé ».

### Constantes

| Nom | Valeur |
|---|---|
| Seuil de « Correct » | score ≥ 70 |
| Lecture maximale | 3 000 000 octets décompressés |
| Taille d'un bloc de lecture | 65 536 octets |
| Seuil de page lourde | plus de 1 500 000 octets |
| Seuil de texte pour « pas en ligne » | moins de 1 500 caractères |
| Seuil de texte pour « presque vide » | moins de 250 caractères |

## Déroulement

Les étapes se suivent dans cet ordre. Dès qu'une étape donne un résultat, l'analyse s'arrête.

1. `url` vide : `Site non trouvé (à vérifier)`, sans adresse finale. Aucun appel réseau.
2. `url` sans nom d'hôte lisible : `Cassé`. Aucun appel réseau.
3. Hôte d'un réseau social : `Site non trouvé (à vérifier)`, sans adresse finale. Aucun appel réseau.
4. Téléchargement, avec les variantes d'adresse. Rien ne répond : `Cassé`.
5. Page en 404 : nouvel essai sur l'accueil du site.
6. Hôte final d'un réseau social : `Site non trouvé (à vérifier)`. Voulu [B131](../audit/BUGS.md#b131) : ce contrôle passe **avant** les codes d'erreur. Le Python le fait après l'étape 8.
7. Codes de blocage, puis codes d'erreur.
8. Type de contenu.
9. Décodage et lecture du HTML.
10. Page « pas en ligne » : `Cassé`.
11. Barème.

Voulu [B35](../audit/BUGS.md#b35) : aucune erreur ne sort du module. Une adresse, une redirection ou un encodage que le client HTTP refuse donne un résultat `Cassé`.

### Phrases sans barème

| Cas | État | Phrase exacte | Adresse finale |
|---|---|---|---|
| Adresse vide | non trouvé | `Aucun site indiqué dans OpenStreetMap (à vérifier : le commerce peut en avoir un).` | aucune |
| Adresse invalide | Cassé | `L'adresse du site indiquée est invalide.` | l'adresse reçue |
| Adresse d'un réseau social | non trouvé | `Nous n'avons trouvé qu'une page {nom}, pas de site à son nom : le commerce dépend du réseau social et apparaît mal dans Google.` | aucune |
| Redirection vers un réseau social | non trouvé | `L'adresse indiquée renvoie vers un réseau social : nous n'avons pas trouvé de vrai site à son nom.` | adresse finale |
| 401, 403, 429, ou 503 avec un en-tête `Server` qui contient `cloudflare` | non vérifiable | `Le site existe mais bloque les visites automatiques (code {code}, protection anti-robots) : à regarder à la main avant d'appeler.` | adresse finale |
| Autre code ≥ 400 | Cassé | `Le site affiche une erreur ({code}, {libellé}) : les clients tombent sur une page cassée.` | adresse finale |
| `Content-Type` présent et sans `html` | Cassé | `L'adresse ne mène pas à une page web (contenu de type {type avant le « ; »}).` | adresse finale |
| Page pas en ligne | Cassé | `Le site n'est pas en ligne : page « en construction », « domaine à vendre » ou page par défaut de l'hébergeur.` | adresse finale |

Libellés des codes : 404 `page introuvable`, 410 `page supprimée`, 500 `erreur du serveur`, 502 `serveur en panne`, 503 `site indisponible`, tous les autres `erreur`.

`html` et `cloudflare` se cherchent sans tenir compte des majuscules. Un `Content-Type` absent ou vide est traité comme du HTML.

### Réseaux sociaux

L'hôte correspond s'il est égal à un domaine de la liste ou s'il se termine par `.` + ce domaine :

`facebook.com`, `fb.com`, `fb.me`, `instagram.com`, `linktr.ee`, `tiktok.com`, `x.com`, `twitter.com`, `linkedin.com`, `snapchat.com`, `pinterest.com`, `youtube.com`, `wa.me`.

`{nom}`, dans cet ordre : l'hôte contient `instagram` → `Instagram` ; contient `facebook` ou commence par `fb.` → `Facebook` ; contient `tiktok` → `TikTok` ; contient `linktr` → `Linktree` ; sinon `réseau social`.

`jobs` et `db` réutilisent cette phrase pour les commerces dont OSM ne donne qu'une page sociale.

## Téléchargement

### Requête

GET, redirections suivies (30 au plus), réponse décompressée. En-têtes :

| En-tête | Valeur |
|---|---|
| `User-Agent` | `ProspectionCommerces/1.1 (outil interne de prospection, requetes espacees)`, ou `…requetes espacees; contact: {contact})` si `contact` est réglé |
| `Accept` | `text/html,application/xhtml+xml;q=0.9,*/*;q=0.8` |
| `Accept-Language` | `fr-FR,fr;q=0.9` |

Le délai s'applique à la connexion, puis à chaque attente de données. Voulu [B136](../audit/BUGS.md#b136) : une limite s'applique aussi à la durée totale d'une adresse (deux fois `timeout_site_s`), et le type de contenu est contrôlé dès les en-têtes, avant de lire le corps. Une limite dépassée donne « ne répond pas ».

La lecture s'arrête dès que plus de 3 000 000 octets sont reçus. La suite est ignorée.

Voulu [B137](../audit/BUGS.md#b137) : après résolution DNS, et à chaque redirection, refuser les adresses de la machine et du réseau local (127.0.0.0/8, 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 169.254.0.0/16, ::1, fc00::/7, fe80::/10). Résultat : adresse invalide. Prévoir une option réservée aux tests, car les fixtures sont servies sur 127.0.0.1.

Les schémas autres que http et https ne sont jamais ouverts. `file:///…` n'a pas d'hôte : « adresse invalide ». `ftp://…` : « injoignable ».

### Variantes d'adresse

Variante : `www.` retiré s'il est présent, ajouté sinon. Elle n'existe que si l'hôte contient un point. Voulu [B132](../audit/BUGS.md#b132) : la comparaison ignore les majuscules (`http://WWW.site.fr` a bien une variante `site.fr`).

Ordre actuel :

1. L'adresse reçue.
2. Sa variante, seulement si la première a échoué par une erreur de connexion, de DNS, de TLS ou un délai de **connexion**. Un délai de lecture, une boucle de redirections ou un corps illisible sautent cette étape.
3. Si rien n'a répondu et que l'adresse reçue commence par `https://` : la même en `http://`.

Toute réponse HTTP arrête la recherche, même une erreur 500.

Voulu, en plus :

- [B132](../audit/BUGS.md#b132) étape 3 : essayer aussi la variante en `http://`.
- [B48](../audit/BUGS.md#b48) adresse reçue en `http://` et rien ne répond : essayer `https://` avec l'hôte puis la variante.
- [B48](../audit/BUGS.md#b48) adresse finale en `http://` : essayer la même en `https://`. Si elle répond avec un code inférieur à 400 et un certificat valide, c'est elle qui est analysée.

### Certificat

Certificat refusé : la même adresse est relue sans vérification. Si elle répond, la page est analysée et le problème « certificat » est ajouté. Sinon c'est une erreur TLS.

### Page introuvable

Conditions : code 404, et un chemin autre que vide ou `/`. L'accueil (`schéma://hôte/`) est alors demandé. S'il répond avec un code inférieur à 400, il remplace la page (adresse finale, certificat et durée compris), et le problème « lien mort » est ajouté. Sinon le 404 reste.

Voulu [B132](../audit/BUGS.md#b132) : l'accueil est celui de l'adresse qui a **répondu** (variante `www.` ou `http` comprise), et une adresse en `/?p=12` a aussi droit à cet essai.

### Rien ne répond

État `Cassé`, score 0, adresse finale = adresse reçue. La phrase dépend de la **première** erreur, testée dans cet ordre :

| Erreur | Phrase exacte |
|---|---|
| Délai de connexion ou de lecture dépassé | `Le site ne répond pas (délai dépassé) : les clients voient une page blanche.` |
| Nom de domaine introuvable | `L'adresse du site n'existe plus (nom de domaine introuvable) : il a probablement expiré.` |
| TLS impossible, même sans vérification | `Le site a un problème de sécurité (certificat) qui empêche de l'ouvrir.` |
| Plus de 30 redirections | `Le site tourne en boucle (redirections infinies) et ne s'affiche jamais.` |
| Autre (connexion refusée, coupée, corps illisible) | `Le site est injoignable : impossible de s'y connecter.` |

Un délai dépassé **pendant la lecture du corps** compte comme une erreur de connexion : la variante est essayée et la phrase est « injoignable ». En Rust, préférer la phrase « ne répond pas ».

Voulu [B44](../audit/BUGS.md#b44) : une panne de **ce poste** ne dit rien du site. Deux cas :

- le DNS ne répond pas (Windows 11002, « try again ») ;
- aucun réseau : avant de conclure à un domaine introuvable, résoudre un nom témoin (par exemple `api.notion.com`). S'il échoue aussi, le poste est hors ligne.

Résultat : `Non vérifiable (à regarder)`, sans score, avec la phrase `Le site n'a pas pu être vérifié : la connexion internet ou le DNS de ce poste n'a pas répondu. À relancer.` L'appelant garde l'ancienne analyse s'il y en a une, et arrête la tâche si le poste est hors ligne. Dans les fixtures, le nom témoin se résout partout sauf dans le cas `dns_en_panne`.

### Redirection par la page

Voulu [B138](../audit/BUGS.md#b138) : une balise `<meta http-equiv="refresh">` avec un délai de 5 secondes au plus et une adresse http(s), relative ou absolue, est suivie comme une redirection, 3 fois au plus.

## Lecture de la page

### Encodage

Actuel : jeu de caractères de l'en-tête. S'il manque, le Python le devine à partir du contenu.

Voulu [B134](../audit/BUGS.md#b134), dans cet ordre : en-tête `Content-Type` ; marque BOM ; balise `<meta charset>` ou `<meta http-equiv="Content-Type">` dans les 1 024 premiers octets ; UTF-8 si tout le corps est valide ; sinon windows-1252. `iso-8859-1` se lit comme windows-1252, comme dans les navigateurs. Un octet invalide est remplacé, il ne change pas le choix de l'encodage.

### Vocabulaire des règles

| Nom | Définition |
|---|---|
| `texte` | Texte visible : contenu de `script`, `style`, `noscript` et `template` retiré, commentaires ignorés, titre compris, morceaux joints par une espace, suites d'espaces (insécables comprises) réduites à une, bords coupés |
| `source` | Corps décodé complet, en minuscules : scripts et commentaires compris |
| `liens` | Pour chaque `<a>` : son texte, une espace, son `href`. Le tout joint par des espaces, en minuscules |
| `liens et texte` | `liens`, une espace, `texte` en minuscules |

Les longueurs se comptent en caractères Unicode, pas en octets. Les balises placées dans un `noscript` ne comptent pas.

### Page « pas en ligne »

Condition : `texte` de moins de 1 500 caractères **et** un marqueur présent. Voulu [B45](../audit/BUGS.md#b45) et [B139](../audit/BUGS.md#b139) : les phrases se cherchent dans `texte` en minuscules, et seuls les marqueurs techniques se cherchent dans `source`. Le Python cherche tout dans `source`.

- Phrases : `domain is for sale`, `this domain may be for sale`, `buy this domain`, `domaine est à vendre`, `ce nom de domaine est à vendre`, `domain parking`, `ce domaine a été réservé`, `domaine réservé`, `this domain has expired`, `le nom de domaine a expiré`, `site en construction`, `under construction`, `coming soon`, `default web site page`, `it works!`, `welcome to nginx`, `index of /`.
- Marqueurs techniques : `sedoparking`, `parkingcrew`, `bodis.com`, `dan.com/buy`, `afternic`.

## Barème

Score = 100 moins la somme des points, jamais sous 0. État : `Correct` à partir de 70, `Faible` en dessous.

Les phrases sont triées par points décroissants. À égalité, elles gardent l'ordre du tableau.

| N° | Règle | Points | Condition | Phrase exacte |
|---|---|---|---|---|
| 1 | Lien mort | 5 | Page en 404, accueil accessible | `Le lien du site indiqué dans les annuaires (OpenStreetMap) mène à une page qui n'existe plus.` |
| 2 | Autre domaine | 5 | Domaine final différent du domaine reçu | `L'adresse du site renvoie vers un autre domaine ({hôte final}).` |
| 3 | HTTPS | 20 | L'adresse finale ne commence pas par `https://` | `Le site n'est pas sécurisé (pas de HTTPS) : Chrome affiche « Non sécurisé » à côté de l'adresse.` |
| 4 | Certificat | 15 | Adresse finale en https, certificat refusé | `Le certificat de sécurité du site est invalide ou expiré : les navigateurs affichent un avertissement.` |
| 5 | Mobile | 20 | Pas de `meta viewport` adapté | `Le site n'est pas adapté aux téléphones : il s'affiche en tout petit sur mobile, alors que la majorité des clients cherchent sur leur téléphone.` |
| 6a | Copyright ancien | 15 | Année courante − année ≥ 3 | `Le bas de page indique « © {année} » : le site semble ne plus être mis à jour depuis {âge} ans.` |
| 6b | Copyright de 2 ans | 5 | Écart de 2 exactement | `Le bas de page indique « © {année} » : le site n'a pas été mis à jour récemment.` |
| 7a | Flash | 15 | Contenu Flash | `Le site utilise Flash, une technologie qui ne fonctionne plus dans aucun navigateur depuis 2021.` |
| 7b | Cadres | 15 | Balise `frameset` ou `frame`, et pas de Flash | `Le site est construit avec des « cadres » (technique des années 2000), mal lus par Google et les téléphones.` |
| 8 | jQuery 1.x | 5 | jQuery en version 1 | `Le site utilise des briques techniques très anciennes (jQuery {version}), signe qu'il n'a pas été modernisé.` |
| 9 | Adresse gratuite | 15 | Hôte final chez un hébergeur gratuit | `Le site est sur une adresse gratuite {marque} ({hôte final}) au lieu d'un nom de domaine à son nom : moins professionnel et moins bien référencé.` |
| 10a | Très lent | 15 | Durée > 6 s | `Le site est très lent : {durée} secondes pour répondre (beaucoup de visiteurs partent après 3 secondes).` |
| 10b | Lent | 10 | Durée > 3 s | `Le site est lent : {durée} secondes pour répondre.` |
| 11 | Peu de texte | 10 | `texte` de moins de 250 caractères | `La page d'accueil ne contient presque pas de texte : rien pour convaincre le client ni pour être trouvé sur Google.` |
| 12 | Titre | 5 | Titre vide ou générique | `La page n'a pas de titre clair : dans Google, le résultat n'indique pas le nom ni l'activité du commerce.` |
| 13 | Description | 5 | `meta description` absente ou de moins de 30 caractères | `Pas de description pour Google : le texte affiché sous le lien dans les résultats est choisi au hasard.` |
| 14 | Téléphone | 5 | Aucun lien `tel:` | `Pas de numéro de téléphone cliquable : sur mobile, le client ne peut pas appeler d'un simple toucher.` |
| 15 | Mentions légales | 10 | Aucune mention légale | `Aucun lien vers les mentions légales : elles sont obligatoires en France pour tout site professionnel.` |
| 16 | Contact | 5 | Ni formulaire ni lien de contact | `Pas de page ni de formulaire de contact : le client ne peut pas écrire facilement.` |
| 17 | Restaurant | 10 | Catégorie `restaurants`, ni carte ni réservation | `Ni carte ni réservation en ligne : c'est ce que les clients cherchent en premier pour un restaurant.` |
| 18 | Poids | 5 | Corps de plus de 1 500 000 octets | `La page d'accueil est très lourde ({taille} de code) : lente à charger sur mobile.` |

### Détail des règles

**2. Autre domaine.** Actuel : compare les deux dernières parties des hôtes. Voulu [B133](../audit/BUGS.md#b133) : comparer les domaines enregistrables selon la Public Suffix List (`boulangerie.asso.fr` et `garage.asso.fr` sont différents), après conversion des deux hôtes en punycode.

**5. Mobile.** Première balise `meta` dont `name` vaut `viewport`, sans tenir compte des majuscules. Son `content` en minuscules doit contenir `device-width`. Voulu [B126](../audit/BUGS.md#b126) : `initial-scale=1` suffit aussi.

**6. Copyright.** Actuel, sur `texte`, sans tenir compte des majuscules :

```
(?:©|&copy;|\(c\)|copyright)\s*(?:[^0-9]{0,30}?)((?:19|20)\d{2})(?:\s*[-–/à]\s*((?:19|20)\d{2}))?
```

Toutes les occurrences comptent. Seules les années de 1995 à l'année courante sont gardées, et la plus récente gagne. Aucune année : la règle ne s'applique pas.

Voulu [B49](../audit/BUGS.md#b49) :
- l'année ne touche pas un autre chiffre (`20200` n'est pas 2020) ;
- le tiret cadratin `—` et `au` séparent aussi un intervalle ;
- une année placée juste avant le `©` compte (`2026 © Martin`) ;
- une année précédée de `depuis`, `fondé(e) en`, `créé(e) en` ou `since` ne compte pas.

**7. Technique.** Une seule des deux phrases, Flash d'abord. Actuel : `.swf` ou `shockwave-flash` n'importe où dans `source`. Une `iframe` n'est pas un cadre. Voulu [B127](../audit/BUGS.md#b127) : Flash seulement dans une balise `object`, `embed` ou `param` de la page.

**8. jQuery.** Actuel, sur `source` : `jquery[.-]?(1\.\d+(\.\d+)?)(\.min)?\.js`. Voulu [B124](../audit/BUGS.md#b124) : chercher dans le `src` des balises `script` de la page, commentaires exclus, et reconnaître aussi `jquery/1.12.4/jquery.min.js` et `jquery.js?ver=1.12.4`.

**9. Adresse gratuite.** Même correspondance d'hôte que pour les réseaux sociaux. Le premier domaine trouvé dans cet ordre gagne :

| Domaine | Marque | Domaine | Marque |
|---|---|---|---|
| `wixsite.com` | Wix | `over-blog.com` | Over-blog |
| `jimdofree.com` | Jimdo | `pagesperso-orange.fr` | Pages perso Orange |
| `jimdo.com` | Jimdo | `free.fr` | Pages perso Free |
| `jimdosite.com` | Jimdo | `business.site` | Google Sites |
| `e-monsite.com` | e-monsite | `sites.google.com` | Google Sites |
| `site123.me` | Site123 | `weebly.com` | Weebly |
| `webnode.fr` | Webnode | `godaddysites.com` | GoDaddy |
| `webnode.com` | Webnode | `pagesjaunes.fr` | PagesJaunes |
| `wordpress.com` | WordPress.com | `solocal.com` | Solocal |
| `blogspot.com` | Blogger | `123website.fr` | 123website |

L'ordre se lit colonne de gauche, puis colonne de droite. Voulu [B125](../audit/BUGS.md#b125) : seul l'hôte **final** compte. Le Python regarde aussi l'hôte reçu.

**10. Lenteur.** Durée entre l'envoi de la requête et la fin de la lecture, pour l'adresse qui a répondu : redirections, téléchargement et seconde lecture sans certificat compris. Les essais ratés sur d'autres adresses ne comptent pas. `{durée}` a une décimale et un **point** pour « lent » (`3.5`), aucune décimale pour « très lent » (`7`).

**11. Peu de texte.** Actuel : la règle est ignorée si `source` contient un de ces marqueurs d'application JavaScript : `id="root"`, `id='root'`, `id="app"`, `__next_data__`, `ng-version`, `data-reactroot`, `wix.com`, `squarespace`.

Voulu [B46](../audit/BUGS.md#b46) : quand le contenu n'est pas dans la page reçue, ne rien affirmer sur lui. C'est le cas :
- d'une page en cadres ;
- d'une page de moins de 250 caractères qui contient un marqueur ci-dessus, ou un conteneur `__nuxt`, `___gatsby`, `__next` ou `<app-root>`.

Les règles 6, 11, 14, 15, 16 et 17 ne s'appliquent alors pas.

**12. Titre.** Texte de la première balise `title`, bords coupés. Génériques, sans tenir compte des majuscules, égalité exacte : `accueil`, `home`, `untitled`, `sans titre`, `index`, `page d'accueil`, `bienvenue`, `welcome`. `Accueil - Boulangerie Martin` est un bon titre.

**13. Description.** Première balise `meta` dont `name` vaut `description`, sans tenir compte des majuscules. La longueur se mesure sans les espaces des bords : 29 caractères est un problème, 30 non. `og:description` ne compte pas.

**14. Téléphone.** Actuel : la suite `tel:` n'importe où dans `source`. Voulu [B128](../audit/BUGS.md#b128) : une balise `<a>` dont le `href` commence par `tel:`, sans tenir compte des majuscules.

**15. Mentions légales.** Dans `liens et texte`. Une mention écrite en simple texte suffit. Actuel :

```
mentions[\s_-]*l[ée]gales|legal|cgv|conditions g[ée]n[ée]rales|impressum
```

Voulu [B129](../audit/BUGS.md#b129) :

```
(mentions?|informations?|notices?)[\s_-]*l[ée]gales?|legal|cgv|conditions g[ée]n[ée]rales|impressum
```

**16. Contact.** Pas de problème s'il y a un formulaire, ou si `liens` contient `contact|nous [ée]crire|devis|rendez-vous|mailto:`. Le mot « contact » en simple texte ne suffit pas. Voulu [B130](../audit/BUGS.md#b130) : seul un formulaire avec un `textarea` compte (ni recherche, ni lettre d'information).

**17. Restaurant.** Dans `liens et texte`. Actuel :

```
\bmenus?\b|\bla carte\b|\bnotre carte\b|nos plats|r[ée]serv|booking|thefork|lafourchette|zenchef|commander|click
```

Voulu [B47](../audit/BUGS.md#b47) :
- `r[ée]serv` devient `r[ée]serv(er|ez|ation)`, pour ignorer « Tous droits réservés » ;
- `menu` compte dans un lien `<a>` dont le `href` ne commence pas par `#`, ou suivi de `du`, `de`, `à`, `midi`, `enfant` ou `dégustation`. Un bouton « Menu » de navigation ne compte pas.

**18. Poids.** Taille du corps décompressé. Actuel : nombre entier de millions d'octets, arrondi en dessous, donc `1 Mo` pour 1,9 Mo et jamais plus de `3 Mo`. Voulu [B135](../audit/BUGS.md#b135) : une décimale avec une virgule (`1,5 Mo`), et `plus de 3 Mo` si la lecture a été coupée.

## Qui dépend des phrases

Changer une phrase casse ces reconnaissances. En Rust, mieux vaut porter un code de règle à côté du texte.

| Endroit | Ce qu'il reconnaît |
|---|---|
| `priority` | Libellés courts (voir priority.md) |
| `static/extras.js` | Fiche d'appel : `« © AAAA »`, HTTPS, téléphones, mentions légales, etc. |
| `emails` | Retire les phrases qui contiennent `Aucun site indiqué` avant d'écrire à Claude, et garde les 6 premières |
| `jobs` | Recopie la phrase « Aucun site indiqué… » pour les commerces sans site |

## Autres points

- Les commentaires du code Python annoncent « score fixe 15, état Faible » pour une page Facebook. C'est périmé : le résultat est `Site non trouvé (à vérifier)`, sans score.
- Une seule tentative par adresse : une erreur 500 passagère donne `Cassé`. `jobs` réanalyse les sites cassés ou non vérifiables à chaque recherche.
- Page vide avec un code 200 : le Python la note comme une page normale (40 en HTTPS, 20 en HTTP). Voir les comportements douteux de l'audit.
