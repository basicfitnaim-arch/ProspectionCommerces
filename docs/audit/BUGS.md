# Bugs de Prospection Commerces 1.1

Audit du 21 décembre 2026, avant la réécriture en Rust. 174 bugs : **12 bloquants, 57 majeurs, 105 mineurs**. 83 comportements douteux sont à part, à la fin.

- **Code lu.** Les sources `app.py` et `prospection/` n'étaient pas sur ce poste. L'audit porte sur le code compilé contenu dans `ProspectionCommerces.exe` (Python 3.14), exécuté tel quel. Les numéros de ligne sont ceux des sources d'origine, conservés dans l'exe. `templates/` et `static/` ont été lus directement.
- **Preuves.** Chaque bug a un test dans `tests/audit/`, marqué `xfail(strict=True)`. Le test ne compte comme preuve que si son message d'échec contient l'identifiant du bug (contrôle dans `tests/conftest.py`).
- **Lancer les tests.** `python -m pip install -r tests/requirements.txt`, puis `python -m pytest tests/audit` (Python 3.14 ; node pour les tests de l'interface, ignorés s'il est absent). Ajouter `--runxfail` pour lire chaque échec.
- **Cas de référence pour Rust.** `python tests/fixtures/generer.py` les réécrit, `--verifier` les compare sans rien changer. Un cas avec une clé `bug` donne aussi le résultat voulu en Rust (`attendu_rust`).
- **Relecture automatique.** `ruff check` et `compileall` demandent les sources. Un contrôle équivalent a été fait sur le code compilé : aucun nom indéfini, seulement des imports et deux variables inutilisés (`zone_name` dans jobs.py:210, `i` dans osm.py:169).

## Gravités

- **Bloquant** : en usage normal, perte d'une donnée enregistrée, faille exploitable, ou email envoyé à tort à un vrai commerce.
- **Majeur** : résultat faux ou fonction qui ne marche pas dans un cas courant ; ou effet grave, mais seulement après un incident ou une manipulation particulière.
- **Mineur** : cas rare, ou simple gêne.

## Verdict sur les pistes de départ

| Piste | Verdict |
|---|---|
| Requêtes POST venant d'une autre page | **Écartée sans rebinding** : dans un vrai navigateur (Edge), `fetch`, `sendBeacon`, formulaires et cadre isolé sont tous refusés. **Confirmée avec un rebinding DNS** : B01, et par lui B03. Le contrôle compare `Origin` à `Host`, mais ne vérifie jamais `Host`. |
| Mise à jour sans signature ni empreinte | **Confirmée** : B15, B03. Une copie ratée n'est pas rattrapée : B16, B17. |
| Masquage des secrets du diagnostic | **Confirmée** pour les trois formes : B54, B55. Aucun chemin du code actuel n'écrit ces secrets dans le journal : c'est une protection absente, pas une fuite constatée. |
| Plafond de 40 emails compté par poste | **Confirmée** : B28. Trois postes peuvent envoyer 120 emails par jour. |
| Sites analysés en série, 1,5 s d'attente | **Confirmée, mais c'est une politesse voulue**, pas un bug : 25 min d'attente pour 1000 sites. En Rust : 8 sites en parallèle, 1,5 s d'écart par nom de domaine (`docs/spec/jobs.md`). |
| Base SQLite partagée entre threads | **Écartée** pour les méthodes de `Database`, protégées par un verrou. **Confirmée** pour trois lectures directes : B146. |
| Leaflet depuis unpkg, sans `integrity` | **Confirmée** : B60. Hors ligne, seule la carte manque ; le reste de l'app fonctionne. |
| Tâche `schtasks` | Chemins avec espaces : **écartée**, les guillemets sont corrects. Exe déplacé : **confirmée**, B56. |
| `contact` vide | **Confirmée en partie** : B118. L'outil envoie son nom et sa version, mais aucun moyen de contact. |

## Liste

| N° | Gravité | Module | Bug |
|---|---|---|---|
| [B01](#b01) | bloquant | web | Un site web peut piloter l'app en faisant pointer son nom de domaine vers 127.0.0.1 (rebinding DNS) |
| [B02](#b02) | bloquant | web | Le nom d'un commerce dans OpenStreetMap est inséré comme du HTML dans la carte de la tournée |
| [B03](#b03) | bloquant | updater | Une page web peut faire installer l'exe de n'importe quel dépôt GitHub |
| [B04](#b04) | bloquant | sync | Un potentiel et une note saisis dans l'app sont effacés par la synchro |
| [B05](#b05) | bloquant | sync | Une note saisie sans potentiel n'est jamais envoyée, puis elle est effacée |
| [B06](#b06) | bloquant | sync | La synchro ne transmet jamais la date d'envoi des emails : un associé peut réécrire au même commerce |
| [B07](#b07) | bloquant | sync | Un téléphone ou un email complété à la main dans Notion est effacé |
| [B08](#b08) | bloquant | emails | Réactiver le mode test n'arrête pas un envoi réel en cours |
| [B09](#b09) | bloquant | emails | Un brouillon retiré du lot pendant l'envoi part quand même |
| [B10](#b10) | bloquant | emails | « Ne pas contacter » est ignoré si la fiche Notion n'est pas liée sur ce poste |
| [B11](#b11) | bloquant | emails | Notion est vérifié une seule fois, au début du lot |
| [B12](#b12) | bloquant | emails | Un commerce déjà contacté par un associé n'est pas exclu |
| [B13](#b13) | majeur | app | Fermer la fenêtre tue la tâche en cours sans prévenir |
| [B14](#b14) | majeur | app | Avec deux fenêtres, fermer la première coupe la deuxième |
| [B15](#b15) | majeur | updater | L'exe téléchargé est installé sans contrôle d'empreinte ni de signature |
| [B16](#b16) | majeur | updater | Une copie ratée laisse l'app à moitié remplacée, sans retour arrière |
| [B17](#b17) | majeur | updater | Un fichier verrouillé bloque la mise à jour sans fin |
| [B18](#b18) | majeur | updater | La mise à jour coupe une tâche en cours |
| [B19](#b19) | majeur | sync | Synchro ciblée ou automatique : les fiches lues ne sont pas reliées aux commerces locaux |
| [B20](#b20) | majeur | sync | Une analyse ancienne écrase dans Notion l'analyse plus récente d'un associé |
| [B21](#b21) | majeur | sync | Deux postes qui synchronisent en même temps créent des fiches en double |
| [B22](#b22) | majeur | sync | Fiches en double : seul le statut de la première est lu |
| [B23](#b23) | majeur | sync | Colonne « Statut » convertie en type « Statut » de Notion : tous les statuts locaux sont effacés en silence |
| [B24](#b24) | majeur | sync | Une fiche mise à la corbeille revient avec le statut « À contacter » |
| [B25](#b25) | majeur | notion | Une création rejouée après une réponse perdue crée deux fiches |
| [B26](#b26) | majeur | emails | Une confirmation donnée en mode test peut déclencher un envoi réel |
| [B27](#b27) | majeur | emails | Si la colonne Statut change de type ou de nom, les exclusions disparaissent sans bruit |
| [B28](#b28) | majeur | emails | Le plafond de 40 emails par jour est compté par poste |
| [B29](#b29) | majeur | emails | Deux commerces avec la même adresse : la même personne reçoit deux emails |
| [B30](#b30) | majeur | emails | Un email parti mais pas enregistré repart au clic suivant |
| [B31](#b31) | majeur | emails | « Préparer les emails » reprend toujours les mêmes commerces |
| [B32](#b32) | majeur | emails | Les brouillons relus sont perdus quand Claude ne répond pas |
| [B33](#b33) | majeur | emails | « Marquer Contacté » efface « Ne pas contacter » ou « Client » dans Notion |
| [B34](#b34) | majeur | jobs | Chercher « Boutiques » fait disparaître les restaurants de la zone |
| [B35](#b35) | majeur | jobs | Une seule adresse de site malformée arrête toute l'analyse, à chaque reprise |
| [B36](#b36) | majeur | osm | Une réponse partielle d'Overpass est prise pour complète |
| [B37](#b37) | majeur | osm | Un code postal fait planter « Vérifier » |
| [B38](#b38) | majeur | osm | Un bâtiment ou une rue homonyme passe avant le quartier |
| [B39](#b39) | majeur | assistant | Un aperçu ou une recherche limitée fait croire que toute la zone est déjà en base |
| [B40](#b40) | majeur | assistant | Une commune voisine est crue déjà téléchargée |
| [B41](#b41) | majeur | assistant | Des commerces de la commune voisine sont rattachés à la zone, puis marqués « disparus » |
| [B42](#b42) | majeur | assistant | Une catégorie entière cochée avec un type précis est ignorée |
| [B43](#b43) | majeur | assistant | Les zones proposées pour le suivi hebdomadaire sont introuvables |
| [B44](#b44) | majeur | analyzer | Une panne de réseau du poste transforme les bons sites en « Cassé » |
| [B45](#b45) | majeur | analyzer | Un vrai site est déclaré « pas en ligne » à cause d'un mot caché dans son code |
| [B46](#b46) | majeur | analyzer | L'app affirme que le contenu manque alors qu'elle ne peut pas le voir |
| [B47](#b47) | majeur | analyzer | La règle « restaurant sans carte ni réservation » ne se déclenche presque jamais |
| [B48](#b48) | majeur | analyzer | HTTPS n'est jamais essayé quand l'adresse OSM est en http |
| [B49](#b49) | majeur | analyzer | L'année de copyright est fausse dans plusieurs écritures courantes |
| [B50](#b50) | majeur | priority | Un site pas encore analysé est présenté comme « Aucun site trouvé dans OSM » |
| [B51](#b51) | majeur | db | Les bonnes sauvegardes sont remplacées par des copies d'une base abîmée |
| [B52](#b52) | majeur | db | Une base illisible empêche l'app de démarrer, malgré les sauvegardes |
| [B53](#b53) | majeur | queries | La recherche ne trouve pas « Épicerie » quand on tape « épicerie » ou « epicerie » |
| [B54](#b54) | majeur | maintenance | Le mot de passe SMTP n'est pas masqué dans le diagnostic |
| [B55](#b55) | majeur | maintenance | Les jetons GitHub ne sont pas masqués dans le diagnostic |
| [B56](#b56) | majeur | maintenance | La tâche hebdomadaire est dite « programmée » alors qu'elle vise un exe disparu |
| [B57](#b57) | majeur | config | Un config.json en UTF-8 avec BOM empêche l'app de démarrer |
| [B58](#b58) | majeur | config | Un fichier de réglages illisible rend toute l'app inutilisable |
| [B59](#b59) | majeur | config | Une écriture interrompue vide le .env ou config.json |
| [B60](#b60) | majeur | front | Leaflet est chargé depuis unpkg sans contrôle d'intégrité |
| [B61](#b61) | majeur | front | La fin d'une tâche rapide n'est jamais signalée |
| [B62](#b62) | majeur | front | Un critère changé pendant l'aperçu n'est pas pris en compte |
| [B63](#b63) | majeur | front | Les filtres choisis sont effacés après chaque tâche |
| [B64](#b64) | majeur | front | Un envoi d'emails en cours ne peut pas être arrêté |
| [B65](#b65) | majeur | front | Les corrections d'un brouillon sont perdues quand on agit sur un autre |
| [B66](#b66) | majeur | front | La fiche d'appel transforme un problème en « domaine expiré » |
| [B67](#b67) | majeur | front | La fiche d'appel parle d'un site qui n'a pas été regardé |
| [B68](#b68) | majeur | front | « Préparer les emails » part sur toute la base si aucun filtre n'a été choisi |
| [B69](#b69) | majeur | front | La raison d'un échec de rédaction ou d'envoi n'est jamais affichée |
| [B70](#b70) | mineur | web | L'app peut être affichée dans la page d'un autre site |
| [B71](#b71) | mineur | web | Un paramètre mal typé donne une erreur 500, ou est mal compris |
| [B72](#b72) | mineur | web | Un nom de commerce peut devenir une formule dans l'export CSV |
| [B73](#b73) | mineur | web | Les réglages sont enregistrés à moitié quand un champ est refusé |
| [B74](#b74) | mineur | web | Un port SMTP impossible est accepté |
| [B75](#b75) | mineur | web | Les listes trop longues sont coupées sans le dire |
| [B76](#b76) | mineur | web | La tournée abîme les noms de rue qui contiennent un nombre |
| [B77](#b77) | mineur | app | Deux lancements rapprochés démarrent deux serveurs sur la même base |
| [B78](#b78) | mineur | app | En mode navigateur, l'app peut s'arrêter alors que son onglet est ouvert |
| [B79](#b79) | mineur | app | Si les 20 ports sont pris, la fenêtre s'ouvre sur un autre programme |
| [B80](#b80) | mineur | app | Un port invalide dans config.json empêche l'app de s'ouvrir |
| [B81](#b81) | mineur | app | Le navigateur n'a que 60 s pour s'ouvrir, au lieu des 180 s prévues |
| [B82](#b82) | mineur | updater | Un « % » dans le dossier de l'app, ou un « & » dans celui du profil, fait échouer la mise à jour |
| [B83](#b83) | mineur | updater | Une archive sans `_internal` est acceptée et casse l'app |
| [B84](#b84) | mineur | updater | Comparaison de versions fausse pour « 1.1.0 » et les préversions |
| [B85](#b85) | mineur | updater | L'adresse du dépôt copiée du navigateur coupe les mises à jour sans message |
| [B86](#b86) | mineur | updater | Les fichiers temporaires de mise à jour ne sont jamais supprimés |
| [B87](#b87) | mineur | updater | Une adresse de dépôt refusée écrase quand même la bonne |
| [B88](#b88) | mineur | updater | Les erreurs de vérification des mises à jour ne sont jamais affichées |
| [B89](#b89) | mineur | sync | Coupure réseau pendant la synchro : l'app insiste commerce par commerce |
| [B90](#b90) | mineur | sync | Une synchro refusée par Notion s'annonce « terminée » |
| [B91](#b91) | mineur | sync | Un potentiel enregistré pendant la lecture de Notion est remplacé par l'ancien dans l'app |
| [B92](#b92) | mineur | notion | L'erreur 409 « conflit » n'est jamais réessayée |
| [B93](#b93) | mineur | notion | Une panne internet s'affiche « Erreur Notion 0 (network) » |
| [B94](#b94) | mineur | emails | Une adresse contenant un saut de ligne arrête tout le lot |
| [B95](#b95) | mineur | emails | Après une coupure, tous les emails suivants échouent |
| [B96](#b96) | mineur | emails | Adresses multiples ou invalides acceptées telles quelles |
| [B97](#b97) | mineur | emails | Notion injoignable : 15 secondes d'attente par brouillon |
| [B98](#b98) | mineur | emails | Les erreurs de connexion SMTP sont affichées sous forme technique |
| [B99](#b99) | mineur | emails | Modifier ou retirer un brouillon déjà envoyé affiche un succès |
| [B100](#b100) | mineur | emails | Un identifiant répété envoie deux fois le même email |
| [B101](#b101) | mineur | emails | Vider un réglage est ignoré, mais annoncé comme enregistré |
| [B102](#b102) | mineur | emails | Un nom de commerce peut sortir du bloc de données envoyé à Claude |
| [B103](#b103) | mineur | emails | L'en-tête Content-Language n'est jamais envoyé |
| [B104](#b104) | mineur | emails | L'estimation ignore le filtre de priorité minimale |
| [B105](#b105) | mineur | jobs | Envoi automatique annulé ou en échec annoncé comme réussi |
| [B106](#b106) | mineur | jobs | Deux commerces avec le même site reçoivent la même note, sans tenir compte de leur catégorie |
| [B107](#b107) | mineur | jobs | Envoi automatique ignoré tant que la base Notion n'est pas créée |
| [B108](#b108) | mineur | jobs | Après une erreur, les priorités ne sont pas recalculées |
| [B109](#b109) | mineur | jobs | Quand le dernier commerce d'un type ferme, il n'est jamais marqué disparu |
| [B110](#b110) | mineur | jobs | L'historique affiche 0 commerce pour une recherche annulée |
| [B111](#b111) | mineur | jobs | Une page Facebook ajoutée dans OSM n'est pas reprise dans les problèmes |
| [B112](#b112) | mineur | jobs | Ouvrir l'app pendant la mise à jour hebdomadaire la déclare interrompue et refait son travail |
| [B113](#b113) | mineur | osm | Une réponse illisible de Nominatim donne une erreur 500 |
| [B114](#b114) | mineur | osm | Une adresse portée par un bâtiment devient une zone vide |
| [B115](#b115) | mineur | osm | Un pseudo Instagram ou Facebook avec un point est pris pour un site |
| [B116](#b116) | mineur | osm | Le vrai site est perdu quand une page Facebook est indiquée avant |
| [B117](#b117) | mineur | osm | Un caractère spécial dans `contact` bloque toutes les recherches |
| [B118](#b118) | mineur | osm | Aucun moyen de contact n'est envoyé à Nominatim et Overpass |
| [B119](#b119) | mineur | categories | La catégorie d'un commerce ne correspond pas à son type |
| [B120](#b120) | mineur | assistant | La même recherche ne redonne pas le même commerce |
| [B121](#b121) | mineur | assistant | Le rayon `rayon_quartier_m` est ignoré par le contrôle de couverture |
| [B122](#b122) | mineur | assistant | L'aperçu annonce des sites qui ne seront pas analysés |
| [B123](#b123) | mineur | assistant | Les types accentués sont classés après la lettre Z |
| [B124](#b124) | mineur | analyzer | jQuery 1.x est raté dans ses formes les plus courantes, et reproché à tort ailleurs |
| [B125](#b125) | mineur | analyzer | Un vrai nom de domaine est déclaré « adresse gratuite » après redirection |
| [B126](#b126) | mineur | analyzer | Un viewport `initial-scale=1` est déclaré non adapté au mobile |
| [B127](#b127) | mineur | analyzer | Flash est reproché à des sites qui ne l'utilisent pas |
| [B128](#b128) | mineur | analyzer | Un numéro écrit en texte passe pour un numéro cliquable |
| [B129](#b129) | mineur | analyzer | « Informations légales » n'est pas reconnu comme mentions légales |
| [B130](#b130) | mineur | analyzer | Un champ de recherche compte comme formulaire de contact |
| [B131](#b131) | mineur | analyzer | Un domaine redirigé vers Facebook est déclaré « Cassé » |
| [B132](#b132) | mineur | analyzer | Des variantes d'adresse sont oubliées : un site qui répond est dit « Cassé » |
| [B133](#b133) | mineur | analyzer | La comparaison des domaines se trompe |
| [B134](#b134) | mineur | analyzer | Un seul octet invalide fait lire toute la page dans le mauvais alphabet |
| [B135](#b135) | mineur | analyzer | La taille de page annoncée est fausse |
| [B136](#b136) | mineur | analyzer | Rien ne limite la durée d'analyse d'un site |
| [B137](#b137) | mineur | analyzer | Une donnée OSM peut faire appeler une adresse du réseau local |
| [B138](#b138) | mineur | analyzer | Une redirection par balise `meta refresh` n'est pas suivie |
| [B139](#b139) | mineur | analyzer | « Domaine à vendre » n'est pas reconnu quand l'accent est écrit `&agrave;` |
| [B140](#b140) | mineur | priority | La raison est coupée au milieu d'un mot |
| [B141](#b141) | mineur | priority | Un lien mort dans OSM est résumé en « domaine expiré » |
| [B142](#b142) | mineur | priority | Un site qui redirige vers Facebook donne « Aucun site trouvé dans OSM » |
| [B143](#b143) | mineur | db | La même ville écrite avec une autre casse devient une deuxième zone |
| [B144](#b144) | mineur | db | Réduire le rayon de quartier marque disparus les commerces plus éloignés |
| [B145](#b145) | mineur | db | Le compteur « emails du jour » change de jour à minuit UTC |
| [B146](#b146) | mineur | db | La fiche d'un commerce lit la base sans le verrou commun |
| [B147](#b147) | mineur | db | « À relancer (7 jours) » compte des commerces à ne pas relancer |
| [B148](#b148) | mineur | db | La date de dernière synchronisation n'avance pas si rien n'a changé |
| [B149](#b149) | mineur | db | Le nombre affiché à côté d'une zone compte les commerces disparus |
| [B150](#b150) | mineur | db | La couverture reconstruite au démarrage prétend que toutes les catégories sont connues |
| [B151](#b151) | mineur | queries | Le tri par nom place les noms accentués après Z |
| [B152](#b152) | mineur | queries | Les caractères % et _ servent de jokers dans la recherche |
| [B153](#b153) | mineur | maintenance | Les fiches Notion en erreur pendant la tâche hebdo ne laissent aucune trace |
| [B154](#b154) | mineur | maintenance | Le journal perd les erreurs quand deux processus l'ont ouvert |
| [B155](#b155) | mineur | maintenance | Les messages de Windows sont illisibles |
| [B156](#b156) | mineur | maintenance | Une fenêtre noire peut s'ouvrir à chaque lecture de l'état de la tâche |
| [B157](#b157) | mineur | config | Deux enregistrements simultanés : l'un des réglages est perdu |
| [B158](#b158) | mineur | config | Un guillemet au début ou à la fin d'une valeur du .env est supprimé |
| [B159](#b159) | mineur | config | Un saut de ligne dans un champ des Réglages écrit une autre clé du .env |
| [B160](#b160) | mineur | config | L'adresse d'une page Notion avec « #bloc » donne l'identifiant du bloc |
| [B161](#b161) | mineur | front | La carte peut montrer un ancien filtre |
| [B162](#b162) | mineur | front | Les fiches refusées par Notion après une recherche ne sont pas signalées |
| [B163](#b163) | mineur | front | Le nom saisi dans Réglages n'arrive pas dans la fiche d'appel |
| [B164](#b164) | mineur | front | Le rayon de recherche est lu dans la fiche d'appel |
| [B165](#b165) | mineur | front | « Réanalyser le site » remplace la fiche ouverte entre-temps |
| [B166](#b166) | mineur | front | « Régénérer » reste bloqué sur « Rédaction… » après une erreur |
| [B167](#b167) | mineur | front | Le message d'annulation cite un bouton qui n'existe pas |
| [B168](#b168) | mineur | front | La liste ouverte n'est pas rechargée à la fin d'une tâche |
| [B169](#b169) | mineur | front | Rien n'indique que « Envoyer… » vérifie les brouillons |
| [B170](#b170) | mineur | front | La fiche d'un commerce ne s'ouvre qu'à la souris |
| [B171](#b171) | mineur | front | Un jeu de filtres dont le nom contient deux espaces ne se charge pas |
| [B172](#b172) | mineur | front | Une rédaction ou un envoi d'emails est annoncé comme une recherche |
| [B173](#b173) | mineur | front | Enregistrer le potentiel abîme une valeur ou une note venue de Notion |
| [B174](#b174) | mineur | front | Un lieu peut être validé alors qu'un autre est écrit |

## Bugs bloquants

<a id="b01"></a>

#### B01 — Un site web peut piloter l'app en faisant pointer son nom de domaine vers 127.0.0.1 (rebinding DNS)

- **Gravité** : bloquant
- **Fichier** : prospection/web.py:46-53
- **Symptôme** : l'app est ouverte et l'utilisateur visite une page piégée. La page lit les commerces et les réglages, désactive le mode test, change le serveur SMTP et le dépôt de mise à jour, puis lance un envoi. Le mot de passe Gmail part alors vers le serveur SMTP du pirate.
- **Cause** : `protect` compare `Origin` à l'en-tête `Host` reçu, que l'attaquant contrôle aussi. `Host` n'est jamais comparé à 127.0.0.1. Les GET ne sont pas contrôlés du tout.
- **Limite de la preuve** : le changement d'adresse DNS a été simulé en remplaçant le serveur sur le même port. Les navigateurs récents demandent parfois une autorisation avant qu'un site public accède au réseau local ; cet effet n'a pas été mesuré.
- **Reproduction** : tests `tests/audit/test_web.py::test_b01_lecture_avec_un_autre_nom_d_hote`, `::test_b01_ecriture_avec_un_autre_nom_d_hote` et `::test_b01_vol_du_mot_de_passe_smtp`. Joué aussi de bout en bout dans un vrai navigateur : le faux SMTP a reçu l'identifiant et le mot de passe (factices).
- **Correction en Rust** : refuser (403) toute requête dont `Host` n'est pas `127.0.0.1:<port>` ou `localhost:<port>`. Ajouter un jeton par lancement sur les POST. Redemander le mot de passe SMTP quand le serveur SMTP change.

<a id="b02"></a>

#### B02 — Le nom d'un commerce dans OpenStreetMap est inséré comme du HTML dans la carte de la tournée

- **Gravité** : bloquant
- **Fichier** : templates/tournee.html:52 ; prospection/web.py:281
- **Symptôme** : n'importe qui peut modifier un nom dans OSM. Un nom contenant du HTML exécute du code quand on survole le point sur la carte de la tournée. La page a la même origine que l'API : ce code peut tout faire, comme dans B01.
- **Cause** : `bindTooltip(name)` reçoit le nom brut, et Leaflet insère une chaîne comme du HTML. La carte principale (`app.js:353`) échappe bien le nom.
- **Reproduction** : test `tests/audit/test_web.py::test_b02_nom_osm_dans_la_carte_de_la_tournee`. Il vérifie que le nom brut arrive à `bindTooltip`. Leaflet vient d'internet, donc l'exécution du code n'a pas été observée ici. Vu aussi sous un autre angle : `tests/audit/test_front.py::test_b02_nom_hostile_dans_la_tournee`
- **Correction en Rust** : passer un élément texte, pas une chaîne. Ajouter une `Content-Security-Policy` sans script en ligne.

<a id="b03"></a>

#### B03 — Une page web peut faire installer l'exe de n'importe quel dépôt GitHub

- **Gravité** : bloquant
- **Fichier** : prospection/updater.py:42 (dépôt libre), prospection/web.py:514 et 531 (routes), prospection/web.py:50 (contrôle contourné)
- **Symptôme** : l'utilisateur visite une page piégée pendant que l'app est ouverte ; un programme inconnu remplace l'app et démarre.
- **Cause** : trois défauts s'enchaînent. `POST /api/update/settings` accepte tout dépôt. Le contrôle compare `Origin` à l'en-tête `Host` reçu, donc un nom de domaine qui pointe vers 127.0.0.1 (rebinding DNS) passe. Aucune signature n'est vérifiée (B15). L'installation ne demande pas de confirmation côté serveur.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b03_depot_impose_par_une_autre_page`. Il rejoue les requêtes de la page (Host et Origin `pirate.example:8765`). L'attaque n'a pas été jouée dans un vrai navigateur. Le contournement lui-même (rebinding DNS) a été joué dans un vrai navigateur pour B01 ; l'installation, non.
- **Correction en Rust** : dépôt fixé dans l'exe, non modifiable par une route. N'accepter que les `Host` `127.0.0.1:<port>` et `localhost:<port>`. Exiger un jeton de session sur les POST. Vérifier la signature.

<a id="b04"></a>

#### B04 — Un potentiel et une note saisis dans l'app sont effacés par la synchro

- **Gravité** : bloquant (perte de saisie)
- **Fichier** : prospection/sync.py:188 et 223 ; prospection/db.py:298
- **Symptôme** : l'utilisateur note « Fort, le patron veut un devis ». L'app répond « Enregistré ici ; sera envoyé dans Notion à la prochaine synchronisation ». Après la synchro, la note a disparu de l'app et n'est pas dans Notion.
- **Cause** : le relevé des colonnes manuelles remplace `potential` et `potential_note` par les valeurs de Notion (vides) et remet `potential_dirty` à 0, sans regarder si une saisie attendait. L'envoi d'une saisie en attente n'existe que pour une fiche à créer.
  Il suffit qu'un associé ait déjà envoyé ce commerce, cas courant puisque les postes partagent la base. B19 rend le cas plus fréquent. Même perte si la saisie a lieu sans jeton Notion, ou pendant la synchro qui crée la fiche.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b04_potentiel_local_efface`. Vu aussi sous un autre angle : `tests/audit/test_base.py::test_b04_potentiel_saisi_conserve`
- **Correction en Rust** : une saisie en attente gagne sur Notion. L'envoyer (fiche créée ou existante) et ne lever la marque qu'après une écriture réussie.

<a id="b05"></a>

#### B05 — Une note saisie sans potentiel n'est jamais envoyée, puis elle est effacée

- **Gravité** : bloquant
- **Fichier** : prospection/sync.py:223-232
- **Symptôme** : une note seule (« Rappeler mardi, demander Paul »), sur un commerce pas encore dans Notion, disparaît à la deuxième synchro.
- **Cause** : à la création, la condition est `potential_dirty` **et** potentiel renseigné. La marque est quand même retirée, et la synchro suivante recopie le vide de Notion.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b05_note_seule_perdue`
- **Correction en Rust** : envoyer la note dès qu'une saisie est en attente, avec ou sans potentiel.

<a id="b06"></a>

#### B06 — La synchro ne transmet jamais la date d'envoi des emails : un associé peut réécrire au même commerce

- **Gravité** : bloquant (deuxième email à un vrai commerce)
- **Fichier** : prospection/sync.py:77-92 et 221-226
- **Symptôme** : un associé écrit à un commerce qui n'est pas encore dans Notion, puis synchronise. Deux jours plus tard, un autre poste propose ce commerce à l'envoi et rien ne l'arrête. LISEZ-MOI promet l'exclusion pendant 30 jours. Même effet quand Notion ne répond pas juste après l'envoi : l'email est parti, la date reste vide et personne n'est averti.
- **Cause** : la fiche est créée sans « Email envoyé le », alors que la date est connue en local. Si l'écriture faite juste après l'envoi a échoué, aucune synchro ne la rattrape.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b06_date_email_non_transmise` (deux cas, jusqu'au contrôle avant envoi du second poste). Vu aussi sous un autre angle : `tests/audit/test_emails.py::test_b06_date_d_envoi_perdue`
- **Correction en Rust** : à la création, envoyer la date locale ; à chaque synchro, l'envoyer si elle est plus récente que celle de Notion. Écrire la date dans Notion avant l'envoi, et garder en attente celles qui n'ont pas pu l'être.

<a id="b07"></a>

#### B07 — Un téléphone ou un email complété à la main dans Notion est effacé

- **Gravité** : bloquant
- **Fichier** : prospection/sync.py:82-84 et 218
- **Symptôme** : un associé ajoute dans Notion l'email obtenu au téléphone. À la prochaine mise à jour de la fiche, la case redevient vide.
- **Cause** : la mise à jour envoie toutes les colonnes, y compris `null` quand OpenStreetMap ne connaît pas l'information. L'interface ne cite que Statut, Assigné à et Notes comme protégées : l'effacement n'est annoncé nulle part.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b07_saisie_manuelle_videe`
- **Correction en Rust** : en mise à jour, ne pas envoyer Téléphone, Email et Adresse quand la valeur locale est vide.

<a id="b08"></a>

#### B08 — Réactiver le mode test n'arrête pas un envoi réel en cours

- **Gravité** : bloquant
- **Fichier** : prospection/emails.py:342 (et 355)
- **Symptôme** : l'utilisateur voit une erreur, clique sur « Réactiver le mode test ». Le bandeau affiche « aucun commerce ne reçoit rien », mais le reste du lot part aux vrais commerces, pendant 13 à 23 minutes pour 40 emails.
- **Cause** : `send` lit les réglages une fois au début et garde cette copie pour tout le lot.
- **Reproduction** : test `tests/audit/test_emails.py::test_b08_mode_test_reactive_pendant_envoi`
- **Correction en Rust** : relire le mode test avant chaque email et arrêter le lot s'il a changé depuis la confirmation.

<a id="b09"></a>

#### B09 — Un brouillon retiré du lot pendant l'envoi part quand même

- **Gravité** : bloquant
- **Fichier** : prospection/emails.py:354
- **Symptôme** : pendant l'envoi, « Retirer du lot » reste cliquable et fait disparaître le brouillon. Le commerce reçoit quand même l'email.
- **Cause** : la boucle relit le brouillon, mais pas son statut. `mark_email_sent` remplace ensuite « retiré » par « envoyé ».
- **Reproduction** : test `tests/audit/test_emails.py::test_b09_retire_pendant_envoi`
- **Correction en Rust** : n'envoyer que si le statut est encore « brouillon » au moment de l'envoi, avec un changement de statut atomique.

<a id="b10"></a>

#### B10 — « Ne pas contacter » est ignoré si la fiche Notion n'est pas liée sur ce poste

- **Gravité** : bloquant
- **Fichier** : prospection/emails.py:255
- **Symptôme** : un associé a mis un commerce en « Ne pas contacter ». Un autre poste a trouvé le même commerce sans synchroniser : l'email part, sans avertissement.
- **Cause** : sans `notion_page_id` local, la lecture de Notion est sautée en silence. La fiche existe pourtant, avec le même `ID OSM`.
- **Reproduction** : test `tests/audit/test_emails.py::test_b10_fiche_notion_non_liee`
- **Correction en Rust** : chercher la fiche par `ID OSM`. Si Notion est configuré et que la fiche reste introuvable, la créer ou exclure le commerce avec une raison.

<a id="b11"></a>

#### B11 — Notion est vérifié une seule fois, au début du lot

- **Gravité** : bloquant
- **Fichier** : prospection/emails.py:344
- **Symptôme** : deux postes qui envoient en même temps écrivent au même commerce. De même, un « Ne pas contacter » posé pendant le lot est ignoré. Le cas est probable : la sélection par défaut est la même sur les trois postes.
- **Cause** : `check_before_send` contrôle tout le lot d'avance, alors que la date « Email envoyé le » n'est écrite qu'après chaque email.
- **Reproduction** : tests `tests/audit/test_emails.py::test_b11_deux_postes_en_meme_temps` et `::test_b11_statut_change_pendant_le_lot`
- **Correction en Rust** : refaire le contrôle avant chaque email, et écrire la date dans Notion avant l'envoi SMTP pour réserver le commerce.

<a id="b12"></a>

#### B12 — Un commerce déjà contacté par un associé n'est pas exclu

- **Gravité** : bloquant
- **Fichier** : prospection/emails.py:30
- **Symptôme** : un associé a appelé un commerce et mis « Contacté », « Relancé » ou « Intéressé ». Ce commerce reçoit quand même un email de prospection.
- **Cause** : seuls « Ne pas contacter », « Pas intéressé » et « Client » sont exclus. LISEZ-MOI.txt promet que tout commerce déjà contacté (Statut dans Notion) l'est aussi. L'interface, elle, n'annonce que les trois statuts.
- **Reproduction** : test `tests/audit/test_emails.py::test_b12_statut_deja_contacte` (trois statuts)
- **Correction en Rust** : exclure aussi ces trois statuts et mettre l'interface d'accord avec LISEZ-MOI. À confirmer par l'équipe : faut-il permettre une relance par email d'un « Contacté » après 30 jours ?

## Bugs majeurs

<a id="b13"></a>

#### B13 — Fermer la fenêtre tue la tâche en cours sans prévenir

- **Gravité** : majeur
- **Fichier** : app.py:176-182
- **Symptôme** : une recherche, une synchro ou un envoi s'arrête net. Pour un envoi, un email parti mais pas enregistré peut repartir (B30).
- **Cause** : `os._exit(0)` dès la fermeture, sans regarder si une tâche tourne.
- **Reproduction** : test `tests/audit/test_web.py::test_b13_fermeture_pendant_une_tache`
- **Correction en Rust** : demander confirmation, annuler la tâche, attendre la fin de l'étape en cours, puis quitter. Au redémarrage, signaler un lot d'emails interrompu.

<a id="b14"></a>

#### B14 — Avec deux fenêtres, fermer la première coupe la deuxième

- **Gravité** : majeur
- **Fichier** : app.py:143-148 et 179-182
- **Symptôme** : un deuxième double-clic sur l'exe ouvre une deuxième fenêtre. Si on ferme la première, la deuxième reste affichée mais plus rien ne répond.
- **Cause** : le serveur vit dans le premier processus, qui s'arrête avec sa fenêtre.
- **Reproduction** : test `tests/audit/test_web.py::test_b14_deux_fenetres`
- **Correction en Rust** : le deuxième lancement met la fenêtre existante au premier plan et quitte.

<a id="b15"></a>

#### B15 — L'exe téléchargé est installé sans contrôle d'empreinte ni de signature

- **Gravité** : majeur
- **Fichier** : prospection/updater.py:83
- **Symptôme** : aucun. Un zip modifié sur GitHub est installé et lancé sur les postes qui acceptent la mise à jour.
- **Cause** : `download_and_install` vérifie seulement que le zip s'ouvre et contient l'exe. Le champ `digest` renvoyé par GitHub est ignoré et rien n'est signé. Il suffit donc d'un accès au dépôt, par exemple avec le `GITHUB_TOKEN_PUBLICATION` stocké en clair dans un `.env`.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b15_archive_modifiee_refusee`
- **Correction en Rust** : signer chaque archive hors ligne (ed25519), mettre la clé publique dans l'exe, vérifier signature et SHA-256 avant toute extraction. Refuser si l'une manque.

<a id="b16"></a>

#### B16 — Une copie ratée laisse l'app à moitié remplacée, sans retour arrière

- **Gravité** : majeur
- **Fichier** : prospection/updater.py:103
- **Symptôme** : après la mise à jour, l'app ne démarre plus ou reste dans l'ancienne version, sans message.
- **Cause** : le script remplace les fichiers en place, `_internal` puis l'exe. Il ne teste aucun code de retour, ne garde pas l'ancienne version et relance l'exe dans tous les cas. Observé avec un exe verrouillé : `_internal` neuf, exe ancien, puis relance.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b16_echec_de_copie_detecte` (il cherche un contrôle d'erreur dans le script)
- **Correction en Rust** : préparer la nouvelle version à côté, renommer l'ancienne, mettre la nouvelle à sa place, vérifier qu'elle démarre, sinon remettre l'ancienne. Écrire le résultat dans le journal.

<a id="b17"></a>

#### B17 — Un fichier verrouillé bloque la mise à jour sans fin

- **Gravité** : majeur
- **Fichier** : prospection/updater.py:103
- **Symptôme** : l'app se ferme, une fenêtre noire reste ouverte, l'app ne revient jamais.
- **Cause** : `robocopy` est appelé sans `/R` ni `/W`, donc avec 1 000 000 d'essais espacés de 30 s. Le script n'attend que le processus du serveur. Or un second double-clic sur l'exe ouvre une fenêtre dans un autre processus (app.py:146), qui garde les DLL de `_internal` ouvertes. La tâche hebdomadaire aussi. Observé avec une DLL chargée : script toujours bloqué après 12 s, `a.txt` remplacé, `z.txt` et l'exe anciens.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b17_essais_bornes`
- **Correction en Rust** : une seule instance (mutex nommé). Avant de remplacer, attendre la fin de tous les processus de l'app, 30 s au plus, puis abandonner sans rien toucher et l'afficher.

<a id="b18"></a>

#### B18 — La mise à jour coupe une tâche en cours

- **Gravité** : majeur
- **Fichier** : prospection/web.py:530
- **Symptôme** : un envoi d'emails, une synchro ou une recherche s'arrête au milieu, sans avertissement.
- **Cause** : la route ne regarde pas `jobs.busy()`, puis appelle `os._exit(0)` au bout de 1,5 s. Si l'arrêt tombe entre l'envoi SMTP et l'écriture en base, l'email est parti mais reste un brouillon.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b18_tache_en_cours`
- **Correction en Rust** : répondre 409 « Une tâche est en cours, réessayez après. », puis arrêter proprement.

<a id="b19"></a>

#### B19 — Synchro ciblée ou automatique : les fiches lues ne sont pas reliées aux commerces locaux

- **Gravité** : majeur
- **Fichier** : prospection/sync.py:184-198
- **Symptôme** : un commerce affiche le statut lu dans Notion, mais « Marquer Contacté » répond « Ce commerce n'est pas encore dans Notion ». Le statut n'est pas relu avant un envoi d'email et la date d'envoi n'est pas écrite dans Notion.
- **Cause** : toute la base est lue et le statut est enregistré pour tous, mais `notion_page_id` n'est écrit que pour les commerces de la sélection (`only_ids`). L'envoi automatique après une recherche est toujours ciblé.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b19_fiche_non_reliee`
- **Correction en Rust** : enregistrer l'identifiant de fiche pour tous les commerces lus, en même temps que leur statut.

<a id="b20"></a>

#### B20 — Une analyse ancienne écrase dans Notion l'analyse plus récente d'un associé

- **Gravité** : majeur
- **Fichier** : prospection/sync.py:213-219
- **Symptôme** : le score, l'état, les problèmes et la « Dernière analyse » d'une fiche reviennent en arrière quand un poste moins à jour synchronise.
- **Cause** : l'app compare seulement son empreinte à celle de son dernier envoi. Elle ne lit pas la « Dernière analyse » de Notion et envoie toutes ses colonnes. Un poste neuf réécrit ainsi toute la base à sa première synchro.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b20_analyse_ancienne_ecrase`
- **Correction en Rust** : lire « Dernière analyse » ; si elle est plus récente que l'analyse locale, ne pas envoyer les colonnes issues de l'analyse.

<a id="b21"></a>

#### B21 — Deux postes qui synchronisent en même temps créent des fiches en double

- **Gravité** : majeur
- **Fichier** : prospection/sync.py:178-228
- **Symptôme** : doublons dans la base partagée, alors que l'interface annonce « Pas de doublon ».
- **Cause** : Notion n'a pas de clé unique. L'app lit la base une fois au début, puis crée pendant toute la boucle (0,35 s au moins par fiche : 6 minutes pour 1000). Tout ce qu'un autre poste crée entre-temps est créé une seconde fois.
  Cas probable : la mise à jour hebdomadaire part le lundi à 8 h sur chaque poste qui l'a activée.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b21_course_entre_deux_postes`
- **Correction en Rust** : redemander « ID OSM = … » à Notion juste avant chaque création (par lots), puis vérifier après création et mettre à la corbeille la fiche la plus récente. Décaler au hasard l'heure de la tâche hebdomadaire.

<a id="b22"></a>

#### B22 — Fiches en double : seul le statut de la première est lu

- **Gravité** : majeur
- **Fichier** : prospection/sync.py:185 et 214
- **Symptôme** : un associé met « Ne pas contacter » sur une fiche ; s'il existe un doublon « À contacter » lu avant, l'app retient « À contacter » et le commerce reste proposé à l'envoi d'emails.
- **Cause** : les colonnes manuelles et l'identifiant viennent de la première fiche renvoyée par Notion. Les autres sont seulement comptées. L'app crée elle-même des doublons (B25, B21).
- **Reproduction** : test `tests/audit/test_synchro.py::test_b22_statut_du_doublon_ignore`
- **Correction en Rust** : retenir le statut le plus prudent parmi toutes les fiches du commerce, et proposer de supprimer les doublons.

<a id="b23"></a>

#### B23 — Colonne « Statut » convertie en type « Statut » de Notion : tous les statuts locaux sont effacés en silence

- **Gravité** : majeur
- **Fichier** : prospection/sync.py:100-115 et 142-150
- **Symptôme** : si un associé change le type de la colonne dans Notion, la synchro suivante vide le statut de tous les commerces dans l'app, sans message. « Ne pas contacter » n'est plus respecté. Les créations échouent une par une.
- **Cause** : `_value` ne connaît pas le type `status` et renvoie « vide ». `ensure_database` vérifie le nom des colonnes, pas leur type.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b23_type_de_colonne_change`
- **Correction en Rust** : vérifier le type des colonnes attendues ; accepter `status`, ou s'arrêter en nommant la colonne. Ne jamais remplacer un statut connu par une valeur illisible.

<a id="b24"></a>

#### B24 — Une fiche mise à la corbeille revient avec le statut « À contacter »

- **Gravité** : majeur
- **Fichier** : prospection/sync.py:221-222
- **Symptôme** : l'équipe supprime la fiche d'un commerce « Ne pas contacter ». La synchro suivante, de n'importe quel poste, la recrée « À contacter », et le statut local suit à la synchro d'après. Même effet si on change de base Notion.
- **Cause** : les fiches à la corbeille ne sont pas renvoyées par Notion ; l'app croit le commerce nouveau et ignore le dernier statut qu'elle connaît.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b24_corbeille`
- **Correction en Rust** : si le commerce avait déjà une fiche, ne pas la recréer sans demander ; si on la recrée, reprendre le dernier statut connu.

<a id="b25"></a>

#### B25 — Une création rejouée après une réponse perdue crée deux fiches

- **Gravité** : majeur
- **Fichier** : prospection/notion.py:56-70
- **Symptôme** : après une coupure ou une lenteur de Notion, un commerce apparaît deux fois dans la base partagée. La même chose peut créer deux bases entières à la première synchro.
- **Cause** : `request` rejoue toutes les méthodes, dont `POST /pages` et `POST /databases`, après un délai dépassé ou un 5xx. Or Notion a pu exécuter la première demande.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b25_creation_rejouee` (délai dépassé, puis 504)
- **Correction en Rust** : ne pas rejouer une création. Chercher d'abord la fiche par « ID OSM » ; ne recréer que si elle est absente. Les lectures et les mises à jour peuvent être rejouées.

<a id="b26"></a>

#### B26 — Une confirmation donnée en mode test peut déclencher un envoi réel

- **Gravité** : majeur
- **Fichier** : prospection/web.py:454
- **Symptôme** : la fenêtre annonce « Mode test : […] pas vers les commerces ». Si le mode test est désactivé dans une autre fenêtre avant le clic, les vrais commerces reçoivent l'email.
- **Cause** : la demande d'envoi ne contient que `ids` et `confirmed`. Le serveur ne compare pas le mode confirmé au mode actuel.
- **Reproduction** : test `tests/audit/test_emails.py::test_b26_confirmation_liee_au_mode`
- **Correction en Rust** : envoyer le mode affiché avec la confirmation ; répondre 409 s'il a changé.

<a id="b27"></a>

#### B27 — Si la colonne Statut change de type ou de nom, les exclusions disparaissent sans bruit

- **Gravité** : majeur
- **Fichier** : prospection/emails.py:258-259
- **Symptôme** : la colonne « Statut » passe au type natif « Status » de Notion, ou est renommée. Les commerces « Ne pas contacter » redeviennent joignables, sans message.
- **Cause** : seul le type `select` est lu. Tout le reste donne « aucun statut », qui remplace même le statut local.
- **Reproduction** : test `tests/audit/test_emails.py::test_b27_colonne_statut_illisible` (deux cas)
- **Correction en Rust** : lire `select` et `status`. Si la colonne manque ou a un autre type, exclure le commerce et l'expliquer.

<a id="b28"></a>

#### B28 — Le plafond de 40 emails par jour est compté par poste

- **Gravité** : majeur
- **Fichier** : prospection/emails.py:248 et prospection/db.py:462
- **Symptôme** : les trois postes peuvent envoyer 120 emails par jour depuis la même adresse Gmail, alors que LISEZ-MOI fixe 40 au total.
- **Cause** : `emails_sent_today` compte les lignes de la base SQLite du poste.
- **Reproduction** : test `tests/audit/test_emails.py::test_b28_plafond_commun`
- **Correction en Rust** : compter dans Notion les fiches dont « Email envoyé le » est du jour, avant chaque email (spec, §7.3).

<a id="b29"></a>

#### B29 — Deux commerces avec la même adresse : la même personne reçoit deux emails

- **Gravité** : majeur
- **Fichier** : prospection/emails.py:249-280
- **Symptôme** : un commerce présent deux fois dans OSM (point et bâtiment), ou deux boutiques du même gérant, donnent deux emails à la même adresse, dans le même lot ou le lendemain.
- **Cause** : la règle des 30 jours porte sur l'identifiant OSM, jamais sur l'adresse.
- **Reproduction** : test `tests/audit/test_emails.py::test_b29_adresse_en_double` (deux cas)
- **Correction en Rust** : appliquer les règles à l'adresse normalisée, dans le lot et dans l'historique.

<a id="b30"></a>

#### B30 — Un email parti mais pas enregistré repart au clic suivant

- **Gravité** : majeur
- **Fichier** : prospection/emails.py:357-362
- **Symptôme** : l'app plante, la base est verrouillée ou la fenêtre est fermée juste après l'envoi. Le brouillon reste « à envoyer », et le commerce reçoit l'email deux fois.
- **Cause** : rien n'est écrit avant l'envoi SMTP. Même effet, vu dans le code mais non testé, si la connexion tombe après l'envoi du texte : l'email est compté en échec alors qu'il a pu partir.
- **Reproduction** : test `tests/audit/test_emails.py::test_b30_ecriture_impossible_apres_envoi`
- **Correction en Rust** : enregistrer « envoi en cours » avant l'envoi. Au redémarrage, afficher ces emails comme « résultat inconnu » et ne pas les renvoyer sans décision de l'utilisateur.

<a id="b31"></a>

#### B31 — « Préparer les emails » reprend toujours les mêmes commerces

- **Gravité** : majeur
- **Fichier** : prospection/web.py:330-344
- **Symptôme** : le lendemain d'un envoi, la sélection par défaut (10 commerces « Fort ») rédige de nouveau pour les 10 mêmes. Claude est payé, puis tous sont exclus à l'envoi. Les commerces suivants ne sont jamais proposés.
- **Cause** : la sélection ignore la date du dernier email et les statuts exclus, sauf « Ne pas contacter ».
- **Reproduction** : test `tests/audit/test_emails.py::test_b31_ne_reprend_pas_les_deja_ecrits`
- **Correction en Rust** : appliquer les règles d'exclusion dès la sélection et l'estimation, avant la limite de nombre.

<a id="b32"></a>

#### B32 — Les brouillons relus sont perdus quand Claude ne répond pas

- **Gravité** : majeur
- **Fichier** : prospection/emails.py:206 et prospection/db.py:405
- **Symptôme** : on relance « Préparer » sans Internet ou avec une clé refusée. Résultat : 0 nouveau brouillon, et les anciens, corrigés à la main, ont disparu.
- **Cause** : l'ancien lot passe à « retiré » avant la première rédaction. Les textes restent dans la base, mais aucun écran ne les montre.
- **Reproduction** : test `tests/audit/test_emails.py::test_b32_brouillons_gardes_si_claude_echoue`
- **Correction en Rust** : ne retirer l'ancien lot qu'après la première rédaction réussie.

<a id="b33"></a>

#### B33 — « Marquer Contacté » efface « Ne pas contacter » ou « Client » dans Notion

- **Gravité** : majeur
- **Fichier** : prospection/emails.py:390 et static/emails.js (loadHistory)
- **Symptôme** : un commerce a répondu STOP et sa fiche est en « Ne pas contacter ». Dans l'historique, le bouton « Marquer Contacté » est toujours proposé ; un clic remplace le statut. Le commerce pourra être recontacté après 30 jours. Le bouton est aussi proposé pour Intéressé et Relancé, dont le statut recule.
- **Cause** : `mark_contacted` écrit sans relire le statut. Le bouton est affiché pour tout statut différent de « Contacté ».
- **Reproduction** : test `tests/audit/test_emails.py::test_b33_marquer_contacte` (deux statuts). Vu aussi sous un autre angle : `tests/audit/test_front.py::test_b33_marquer_contacte`
- **Correction en Rust** : relire le statut et n'écrire que s'il est vide ou « À contacter ».

<a id="b34"></a>

#### B34 — Chercher « Boutiques » fait disparaître les restaurants de la zone

- **Gravité** : majeur
- **Fichier** : prospection/jobs.py:230 et 237
- **Symptôme** : une zone a été cherchée pour les restaurants, puis pour les boutiques. Les restaurants sont marqués disparus et passent à la priorité 0, puis la synchro l'écrit dans Notion.
- **Cause** : les catégories comparées sont celles demandées **plus** celles de tous les commerces reçus. Une librairie-café répond au filtre « Boutiques » mais est classée « Restaurants » : tous les restaurants absents de la réponse sont alors jugés disparus.
  Autres mélanges réels : `shop=tailor` avec `craft=tailor` (artisans), `shop=herbalist` avec `healthcare` (santé).
- **Reproduction** : test `tests/audit/test_synchro.py::test_b34_autre_categorie_disparue`. Vu aussi sous un autre angle : `tests/audit/test_recherche.py::test_b34_autre_categorie_disparue`, `tests/audit/test_base.py::test_b34_autre_categorie_non_disparue`
- **Correction en Rust** : ne juger disparus que les commerces qui répondraient à la requête envoyée (catégories ou types demandés).

<a id="b35"></a>

#### B35 — Une seule adresse de site malformée arrête toute l'analyse, à chaque reprise

- **Gravité** : majeur
- **Fichier** : prospection/jobs.py:186
- **Symptôme** : la recherche s'arrête avec « Failed to parse: 'www.boulangerie..fr', label empty or too long ». « Reprendre l'analyse » échoue au même commerce à chaque fois : les sites suivants ne sont jamais analysés. Même effet quand un serveur redirige vers une adresse mal écrite (accent brut comme `/présentation.html`, adresse impossible) ou annonce un encodage inconnu.
- **Cause** : l'analyseur laisse passer cette exception (deux points de suite, ou un mot de plus de 63 caractères dans le nom de domaine), et la boucle n'isole pas les sites. Le commerce fautif n'est pas marqué, il revient en tête à chaque reprise. L'analyseur n'attrape que les erreurs `RequestException` (prospection/analyzer.py:117-124), pas `UnicodeDecodeError` ni `ValueError`.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b35_adresse_malformee`. Vu aussi sous un autre angle : `tests/audit/test_analyseur.py::test_b35_redirection_mal_ecrite`
- **Correction en Rust** : une erreur sur un site est enregistrée comme résultat de ce site (« L'adresse du site indiquée est invalide. ») et l'analyse continue. Un accent brut dans une redirection est encodé (`%E9`) et suivi.

<a id="b36"></a>

#### B36 — Une réponse partielle d'Overpass est prise pour complète

- **Gravité** : majeur
- **Fichier** : prospection/osm.py:183 (et :196, :116)
- **Symptôme** : sur une zone chargée, une partie des commerces manque et ceux déjà connus passent en « Disparu d'OSM ». La zone incomplète est ensuite réutilisée pendant 30 jours. L'estimation peut aussi donner 0 commerce, ce qui saute la demande de confirmation. La synchro suivante écrit « N'apparaît plus dans OpenStreetMap (fermé ou déplacé ?) » et une priorité 0 dans les fiches Notion de l'équipe. La tâche du lundi peut le faire sans témoin (19 commerces sur 20 marqués disparus dans un test).
- **Cause** : quand Overpass manque de temps ou de mémoire, il peut répondre 200 avec un champ `remark` (`runtime error: Query timed out…`) et des éléments incomplets. Ce champ n'est jamais lu.
- **Reproduction** : tests `tests/audit/test_recherche.py::test_b36_reponse_partielle` et `::test_b36_comptage_partiel`. Vu aussi sous un autre angle : `tests/audit/test_synchro.py::test_b36_reponse_partielle`, `tests/audit/test_base.py::test_b36_reponse_overpass_incomplete`
- **Correction en Rust** : traiter `remark` avec `runtime error` comme un échec du serveur et passer au suivant. Une réponse de comptage sans élément `count` est une erreur. Ne jamais marquer de disparus ni écrire de couverture sur une réponse incomplète. Par prudence, ne rien marquer non plus si la réponse est vide alors que la zone était peuplée.

<a id="b37"></a>

#### B37 — Un code postal fait planter « Vérifier »

- **Gravité** : majeur
- **Fichier** : prospection/osm.py:75
- **Symptôme** : « 42000 » donne une erreur 500 au lieu d'une zone.
- **Cause** : Nominatim ne donne ni `osm_type` ni `osm_id` pour un code postal calculé (documenté par Nominatim). `int(None)` lève une exception que personne n'attrape.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b37_code_postal`
- **Correction en Rust** : sans objet OSM, utiliser le point (`around`).

<a id="b38"></a>

#### B38 — Un bâtiment ou une rue homonyme passe avant le quartier

- **Gravité** : majeur
- **Fichier** : prospection/osm.py:68
- **Symptôme** : pour « Bellevue, Saint-Étienne », l'app retient « Hôpital Bellevue » et cherche les commerces dans l'enceinte de l'hôpital. Pour un quartier réduit à un point, elle retient la rue du même nom.
- **Cause** : le tri fait passer tout objet de type `relation` ou `way` avant un `node`, quelle que soit son importance. Beaucoup de quartiers français sont de simples points dans OSM.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b38_quartier_avant_batiment` (réponse Nominatim plausible, non relevée en réel)
- **Correction en Rust** : préférer seulement les contours administratifs et les lieux, puis suivre l'importance donnée par Nominatim.

<a id="b39"></a>

#### B39 — Un aperçu ou une recherche limitée fait croire que toute la zone est déjà en base

- **Gravité** : majeur
- **Fichier** : prospection/assistant.py:233 (et prospection/jobs.py:228)
- **Symptôme** : l'utilisateur fait un aperçu à 1 km, puis réduit le rayon à 500 m, comme l'app le conseille au-delà de 500 commerces. Il obtient « Aperçu instantané », 0 commerce, et « Aucun commerce à garder ». Pareil s'il attend plus de 15 minutes entre l'aperçu et le lancement. Après une recherche limitée à 200, la même zone « sans limite » ne montre que ces 200, pendant 30 jours. Seul le bouton « Actualiser depuis OpenStreetMap » en sort.
- **Cause** : `download` enregistre la zone comme couverte dès l'aperçu, alors que rien n'est encore écrit en base. Au lancement, `jobs` n'enregistre que les commerces gardés par les critères. La demande suivante lit donc une base vide ou incomplète.
- **Reproduction** : tests `tests/audit/test_recherche.py::test_b39_apercu_puis_rayon_reduit` et `::test_b39_recherche_limitee_puis_complete`. Vu aussi sous un autre angle : `tests/audit/test_synchro.py::test_b39_couverture_tronquee`, `tests/audit/test_base.py::test_b39_couverture_sans_les_commerces`
- **Correction en Rust** : enregistrer tous les objets téléchargés dans la même transaction que la couverture, avec une marque « non retenu » qui les cache des Résultats.

<a id="b40"></a>

#### B40 — Une commune voisine est crue déjà téléchargée

- **Gravité** : majeur
- **Fichier** : prospection/assistant.py:126 (et :121 pour un rayon)
- **Symptôme** : après une recherche sur une grande ville, l'aperçu d'une petite commune limitrophe affiche 0 commerce, « déjà téléchargée ».
- **Cause** : la couverture est comparée par rectangles englobants. Le rectangle d'une commune contient des morceaux des communes voisines, qui n'ont pas été téléchargées.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b40_ville_voisine`
- **Correction en Rust** : un contour ne couvre que lui-même (même `area_id`), ou comparer avec le vrai polygone. Dans le doute, interroger OpenStreetMap.

<a id="b41"></a>

#### B41 — Des commerces de la commune voisine sont rattachés à la zone, puis marqués « disparus »

- **Gravité** : majeur
- **Fichier** : prospection/assistant.py:250 (et prospection/jobs.py:228, :237)
- **Symptôme** : après des recherches sur deux communes limitrophes, une relance de la grande ville ajoute à sa liste les commerces de la petite. L'actualisation suivante les marque « Disparu d'OSM » : ils quittent les Résultats alors qu'ils existent toujours.
- **Cause** : la reprise depuis la base prend tout ce qui est dans le rectangle de la ville et l'enregistre sous le nom de la ville. Au téléchargement suivant, OpenStreetMap ne les renvoie pas pour cette ville et `mark_gone` les retire.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b41_voisins_disparus`
- **Correction en Rust** : pour un contour, reprendre les commerces rattachés à ce contour lors d'un téléchargement, pas ceux du rectangle. Une reprise depuis la base ne crée aucun rattachement.

<a id="b42"></a>

#### B42 — Une catégorie entière cochée avec un type précis est ignorée

- **Gravité** : majeur
- **Fichier** : prospection/assistant.py:53
- **Symptôme** : l'utilisateur coche « Boulangerie » et toute la catégorie Restaurants. L'interface affiche « 1 type + 1 catégorie entière choisi(s) », mais seules les boulangeries sont cherchées, sans avertissement. L'écran compte pourtant les deux (static/assistant.js:41).
- **Cause** : `filters_for` s'arrête aux types dès qu'il y en a un. `local_items` et `_tags_requested` font de même.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b42_type_et_categorie`. Vu aussi sous un autre angle : `tests/audit/test_front.py::test_b42_types_et_categorie`
- **Correction en Rust** : demander l'union des types et des catégories, dans la requête, dans la base et dans la couverture.

<a id="b43"></a>

#### B43 — Les zones proposées pour le suivi hebdomadaire sont introuvables

- **Gravité** : majeur
- **Fichier** : prospection/assistant.py:82 (et prospection/web.py:304)
- **Symptôme** : Réglages propose « Zones déjà recherchées : Place Jacquard (500 m) ». Recopiée dans les zones suivies, cette zone échoue chaque lundi. L'erreur n'est écrite que dans le journal.
- **Cause** : le nom enregistré d'une recherche par rayon contient « (500 m) ». La mise à jour hebdomadaire l'envoie tel quel à Nominatim. Le rayon est pourtant l'étendue conseillée par l'interface.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b43_zone_suivie_avec_rayon`. Le test suppose que Nominatim ne trouve rien pour ce texte (non vérifié en réel).
- **Correction en Rust** : enregistrer le texte, l'étendue et le rayon dans des champs séparés, et relancer la zone suivie avec les mêmes valeurs.

<a id="b44"></a>

#### B44 — Une panne de réseau du poste transforme les bons sites en « Cassé »

- **Gravité** : majeur
- **Fichier** : prospection/analyzer.py:315-327
- **Symptôme** : le wifi coupe pendant une analyse. Chaque site passe à « Cassé », avec « L'adresse du site n'existe plus (nom de domaine introuvable) : il a probablement expiré. », et monte en tête des priorités. L'ancienne note est perdue.
- **Cause** : toute erreur DNS est lue comme un domaine expiré, même quand le DNS n'a pas répondu ou que le poste est hors ligne.
- **Reproduction** : tests `tests/audit/test_analyseur.py::test_b44_dns_en_panne` et `tests/audit/test_analyseur.py::test_b44_poste_hors_ligne`
- **Correction en Rust** : distinguer « le nom n'existe pas » de « pas de réponse ». Vérifier la connexion avec un nom témoin avant de conclure. Hors ligne : garder l'ancienne analyse et arrêter la tâche avec un message clair.

<a id="b45"></a>

#### B45 — Un vrai site est déclaré « pas en ligne » à cause d'un mot caché dans son code

- **Gravité** : majeur
- **Fichier** : prospection/analyzer.py:175-176
- **Symptôme** : un site complet de moins de 1 500 caractères de texte est noté « Cassé », 0/100, « page en construction ou domaine à vendre ».
- **Cause** : les marqueurs (« coming soon », « under construction », « domaine réservé »…) sont cherchés dans tout le code source, scripts et commentaires compris. Une traduction « Coming soon » dans un script suffit.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b45_faux_site_en_construction`
- **Correction en Rust** : chercher les phrases dans le texte visible. Garder la recherche dans le code pour les seuls marqueurs techniques (`sedoparking`, `parkingcrew`, `bodis.com`, `dan.com/buy`, `afternic`).

<a id="b46"></a>

#### B46 — L'app affirme que le contenu manque alors qu'elle ne peut pas le voir

- **Gravité** : majeur
- **Fichier** : prospection/analyzer.py:225-227, 238-256
- **Symptôme** : un restaurant dont le site est en React reçoit « Aucun lien vers les mentions légales », « Pas de numéro cliquable », « Pas de formulaire de contact » et « Ni carte ni réservation », même si tout est sur le site. Même chose pour un site en cadres.
- **Cause** : l'app n'exécute pas le JavaScript et ne lit pas les cadres. Elle le sait pour la règle « peu de texte », pas pour les autres. Nuxt, Gatsby et Angular ne sont pas reconnus du tout.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b46_contenu_non_visible` (React, Nuxt, cadres)
- **Correction en Rust** : si le contenu n'est pas dans la page reçue, ne pas appliquer les règles copyright, texte, téléphone, mentions, contact et restaurant.

<a id="b47"></a>

#### B47 — La règle « restaurant sans carte ni réservation » ne se déclenche presque jamais

- **Gravité** : majeur
- **Fichier** : prospection/analyzer.py:254-256
- **Symptôme** : un restaurant sans carte ni réservation en ligne n'a pas le reproche de 10 points prévu pour lui.
- **Cause** : l'expression cherche `r[ée]serv`, présent dans « Tous droits réservés », et le mot `menu`, présent dans le bouton « Menu » de la navigation.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b47_restaurant_sans_carte`
- **Correction en Rust** : `r[ée]serv(er|ez|ation)`, et ne compter « menu » que dans un vrai lien ou suivi de « du jour », « midi », « enfant »…

<a id="b48"></a>

#### B48 — HTTPS n'est jamais essayé quand l'adresse OSM est en http

- **Gravité** : majeur
- **Fichier** : prospection/analyzer.py:114-133 et 182
- **Symptôme** : un site qui marche en https reçoit « pas de HTTPS » (-20) s'il ne redirige pas, ou « Cassé : injoignable » si son port http est fermé.
- **Cause** : le repli va de https vers http, jamais dans l'autre sens. Les navigateurs, eux, essaient https d'abord.
- **Reproduction** : tests `tests/audit/test_analyseur.py::test_b48_https_disponible_sans_redirection` et `tests/audit/test_analyseur.py::test_b48_http_ferme`
- **Correction en Rust** : si l'adresse finale est en http, ou si rien ne répond, essayer la même en https. Si elle répond avec un certificat valide, c'est elle qui est notée.

<a id="b49"></a>

#### B49 — L'année de copyright est fausse dans plusieurs écritures courantes

- **Gravité** : majeur
- **Fichier** : prospection/analyzer.py:305-312
- **Symptôme** : le site reçoit « Le bas de page indique « © 1998 » : le site semble ne plus être mis à jour depuis 28 ans » alors qu'il est à jour (-15).
- **Cause** : trois écritures sont mal lues. `© 2015 — 2026` (tiret cadratin) donne 2015. `2026 © Martin, fondée en 1998` donne 1998. `© Martin, 20200 Bastia` donne 2020, pris dans le code postal.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b49_annee_du_copyright`
- **Correction en Rust** : année de quatre chiffres isolée, tiret cadratin et « au » acceptés, année placée avant le ©, et années précédées de « depuis » ou « fondée en » ignorées.

<a id="b50"></a>

#### B50 — Un site pas encore analysé est présenté comme « Aucun site trouvé dans OSM »

- **Gravité** : majeur
- **Fichier** : prospection/priority.py:28-32
- **Symptôme** : après une recherche annulée, les commerces dont le site reste à analyser affichent « Aucun site trouvé dans OSM » et une priorité de 85, devant presque tous les sites faibles. Cette raison part aussi dans Notion.
- **Cause** : l'absence d'état est traitée comme « site non trouvé », sans regarder si une adresse est connue.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b50_site_non_analyse`
- **Correction en Rust** : avec une adresse et sans état, base 30 et « Site pas encore analysé » (valeurs proposées, à valider).

<a id="b51"></a>

#### B51 — Les bonnes sauvegardes sont remplacées par des copies d'une base abîmée

- **Gravité** : majeur
- **Fichier** : prospection/db.py:176-187
- **Symptôme** : si une partie du fichier est abîmée, l'app s'ouvre comme d'habitude. Cinq ouvertures plus tard, les cinq sauvegardes sont toutes abîmées.
- **Cause** : `backup` copie les pages sans les contrôler, puis supprime les plus anciens fichiers. Une copie interrompue peut aussi laisser un fichier incomplet, que la rotation compterait comme une sauvegarde (vu seulement avec une panne simulée, pas avec un vrai disque plein).
- **Reproduction** : test `tests/audit/test_base.py::test_b51_bonnes_sauvegardes_conservees`
- **Correction en Rust** : copier sous un nom temporaire, contrôler (`PRAGMA quick_check`), renommer, et ne supprimer d'anciennes sauvegardes que si la nouvelle est saine. Prévenir l'utilisateur si la base est abîmée.

<a id="b52"></a>

#### B52 — Une base illisible empêche l'app de démarrer, malgré les sauvegardes

- **Gravité** : majeur
- **Fichier** : app.py:153, prospection/db.py:112
- **Symptôme** : fichier vidé ou tronqué (coupure de courant, copie interrompue) : l'app s'arrête au démarrage. Rien ne dit que `data/sauvegardes` contient des copies ; LISEZ-MOI.txt n'en parle pas non plus.
- **Cause** : `Database()` est appelé hors de tout bloc de gestion d'erreur ; `sqlite3.DatabaseError` remonte jusqu'en haut.
- **Reproduction** : test `tests/audit/test_base.py::test_b52_demarrage_avec_base_illisible`
- **Correction en Rust** : détecter l'erreur, garder le fichier abîmé sous un autre nom, proposer de restaurer la dernière sauvegarde saine.

<a id="b53"></a>

#### B53 — La recherche ne trouve pas « Épicerie » quand on tape « épicerie » ou « epicerie »

- **Gravité** : majeur
- **Fichier** : prospection/queries.py:62-63
- **Symptôme** : tout nom qui commence par une majuscule accentuée (Épicerie, École, Électricité, Église) est introuvable en minuscules, et aucun nom accentué n'est trouvé sans son accent.
- **Cause** : `LIKE` de SQLite n'ignore la casse que pour les lettres sans accent, et ne retire jamais les accents.
- **Reproduction** : test `tests/audit/test_base.py::test_b53_recherche_et_accents` (3 saisies)
- **Correction en Rust** : comparer des textes sans accents et en minuscules, des deux côtés.

<a id="b54"></a>

#### B54 — Le mot de passe SMTP n'est pas masqué dans le diagnostic

- **Gravité** : majeur
- **Fichier** : prospection/maintenance.py:45
- **Symptôme** : si le journal contient ce mot de passe, il part en clair dans le texte à envoyer à une autre personne. L'interface promet pourtant « Il ne contient aucun mot de passe ni token ».
- **Cause** : le filtre cherche `mot de passe` avec des espaces, donc pas `SMTP_MOT_DE_PASSE`. Il s'arrête au premier espace, donc un mot de passe Gmail `abcd efgh ijkl mnop` ne perd que `abcd`. La forme `'password': '…'` passe aussi.
- **Limite de la preuve** : je n'ai trouvé aucun chemin du code actuel qui écrive ce mot de passe dans le journal. Le filtre est la seule protection si cela arrive.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b54_mot_de_passe_masque`
- **Correction en Rust** : remplacer d'abord les valeurs réelles des secrets connus (avec et sans espaces), puis appliquer des motifs par forme. Utiliser un type `Secret` qui ne s'affiche jamais.

<a id="b55"></a>

#### B55 — Les jetons GitHub ne sont pas masqués dans le diagnostic

- **Gravité** : majeur
- **Fichier** : prospection/maintenance.py:44
- **Symptôme** : même risque que B54 avec `github_pat_…` et `ghp_…`, par exemple dans `Authorization: Bearer …` ou dans une URL.
- **Cause** : la liste des préfixes ne contient que `ntn_`, `secret_` et `sk-ant-`. Même limite que B54 : aucun chemin d'écriture trouvé.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b55_jeton_github_masque`
- **Correction en Rust** : ajouter `github_pat_`, `ghp_`, `gho_`, `ghu_`, `ghs_`, `ghr_`, tout ce qui suit `Bearer` ou `Basic`, et les identifiants dans les URL.

<a id="b56"></a>

#### B56 — La tâche hebdomadaire est dite « programmée » alors qu'elle vise un exe disparu

- **Gravité** : majeur
- **Fichier** : prospection/maintenance.py:132
- **Symptôme** : après déplacement du dossier ou installation dans un nouveau dossier, les Réglages affichent « programmée (chaque lundi à 8 h) » mais plus rien ne tourne.
- **Cause** : seul le code de retour de `schtasks /Query` est lu. Ni le chemin visé, ni l'état activé, ni le dernier résultat ne sont regardés.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b56_tache_vers_un_exe_absent`
- **Correction en Rust** : lire la tâche (`/XML` ou API Task Scheduler), comparer son chemin à l'exe courant, la recréer ou le signaler, et afficher la date et le résultat du dernier passage.

<a id="b57"></a>

#### B57 — Un config.json en UTF-8 avec BOM empêche l'app de démarrer

- **Gravité** : majeur
- **Fichier** : prospection/config.py:67
- **Symptôme** : après modification de `config.json` avec un outil qui ajoute un BOM (`Set-Content -Encoding utf8` de PowerShell 5.1 par exemple), l'app ne s'ouvre plus. Dix-huit réglages n'ont pas d'écran et se changent donc à la main.
- **Cause** : lecture en `utf-8` strict, alors que le `.env` est lu en `utf-8-sig`. `main()` lit le port avant d'ouvrir la fenêtre, sans gestion d'erreur.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b57_config_avec_bom`
- **Correction en Rust** : ignorer un BOM en tête.

<a id="b58"></a>

#### B58 — Un fichier de réglages illisible rend toute l'app inutilisable

- **Gravité** : majeur
- **Fichier** : prospection/config.py:67 et 92
- **Symptôme** : `config.json` vide, une virgule en trop, ou un `.env` enregistré en ANSI avec un accent : `/api/state` répond 500. Avec `config.json`, l'app ne démarre plus.
- **Cause** : aucune erreur de lecture n'est gérée, et aucune copie de secours n'existe.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b58_reglages_illisibles`
- **Correction en Rust** : garder le fichier fautif sous un autre nom, reprendre la dernière copie valide ou les valeurs par défaut, et l'afficher.

<a id="b59"></a>

#### B59 — Une écriture interrompue vide le .env ou config.json

- **Gravité** : majeur
- **Fichier** : prospection/config.py:76 et 114
- **Symptôme** : disque plein ou coupure pendant un enregistrement : toutes les clés du `.env` (Notion, Claude, SMTP) sont perdues, ou `config.json` est vide et l'app ne démarre plus (B58).
- **Cause** : `write_text` vide le fichier avant d'écrire.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b59_ecriture_interrompue`
- **Correction en Rust** : écrire un fichier temporaire dans le même dossier, le synchroniser, puis le renommer sur l'ancien. Garder une copie `.bak`.

<a id="b60"></a>

#### B60 — Leaflet est chargé depuis unpkg sans contrôle d'intégrité

- **Gravité** : majeur
- **Fichier** : templates/index.html:8, templates/index.html:357, templates/tournee.html:8, templates/tournee.html:45
- **Symptôme** : sans internet, la carte affiche « Carte indisponible (pas de connexion Internet ?) » et la tournée n'a pas de carte. Si unpkg sert un fichier modifié, il s'exécute dans l'app avec tous ses droits.
- **Cause** : trois feuilles de style et deux scripts externes, sans attribut `integrity`.
- **Reproduction** : test `tests/audit/test_front.py::test_b60_bibliotheques_externes`
- **Correction en Rust** : embarquer Leaflet 1.9.4 et markercluster 1.5.3 dans l'exe et les servir en local. Seules les tuiles restent en ligne.

<a id="b61"></a>

#### B61 — La fin d'une tâche rapide n'est jamais signalée

- **Gravité** : majeur
- **Fichier** : static/app.js:73
- **Symptôme** : « Synchroniser avec Notion » sans token ne montre rien, alors que la tâche a échoué avec « Aucun token Notion. Allez dans Réglages pour le renseigner. ». Une recherche rapide se termine sans bilan, et l'historique comme les résultats ne bougent pas. Mesuré sans attente forcée : 8 synchros sur 8 et 2 recherches sur 8 muettes (Overpass simulé, donc instantané).
- **Cause** : la fin n'est annoncée que si un relevé précédent a vu la tâche en cours (`lastJobStatus === "running"`). Une tâche finie avant le premier relevé est ignorée.
- **Reproduction** : tests `tests/audit/test_front.py::test_b61_synchro_sans_token` et `::test_b61_recherche_rapide`
- **Correction en Rust** : donner un identifiant à chaque tâche et le renvoyer au démarrage. L'interface annonce la fin de toute tâche qu'elle a lancée et pas encore annoncée.

<a id="b62"></a>

#### B62 — Un critère changé pendant l'aperçu n'est pas pris en compte

- **Gravité** : majeur
- **Fichier** : static/assistant.js:148, static/assistant.js:161
- **Symptôme** : on lance l'aperçu, on coche « Seulement ceux qui ont un téléphone », l'aperçu se termine : « Lancer la recherche » redevient actif et part avec les anciens critères. Autre cas : redemander l'aperçu pendant le premier affiche le résultat des anciens critères sous les nouveaux.
- **Cause** : la fin de l'aperçu réactive le lancement avec les critères du départ, sans vérifier qu'ils sont encore ceux de l'écran. Sur un refus 409, l'aperçu en cours est suivi comme s'il portait les nouveaux critères.
- **Reproduction** : tests `tests/audit/test_front.py::test_b62_critere_change_pendant_l_apercu` et `::test_b62_apercu_redemande_pendant_l_apercu`
- **Correction en Rust** : renvoyer dans le résultat de l'aperçu les critères utilisés. N'activer « Lancer » que s'ils sont égaux à ceux de l'écran ; sinon demander un nouvel aperçu.

<a id="b63"></a>

#### B63 — Les filtres choisis sont effacés après chaque tâche

- **Gravité** : majeur
- **Fichier** : static/app.js:178, static/app.js:273
- **Symptôme** : on filtre les Résultats, on lance une synchro ou une analyse, on revient : les filtres sont remplacés par la zone de la dernière recherche. « Seulement les résultats filtrés » (Notion) et « Les résultats filtrés » (Emails) portent alors sur une autre sélection.
- **Cause** : `refreshState` remet `resultsZone = last_zone` à la fin de chaque tâche, et `loadResults` écrase les filtres.
- **Reproduction** : test `tests/audit/test_front.py::test_b63_filtres_conserves_apres_une_tache`
- **Correction en Rust** : appliquer la dernière zone une seule fois à l'ouverture de l'app, puis seulement après une nouvelle recherche terminée.

<a id="b64"></a>

#### B64 — Un envoi d'emails en cours ne peut pas être arrêté

- **Gravité** : majeur
- **Fichier** : static/emails.js:50
- **Symptôme** : pendant l'envoi réel, aucun bouton « Annuler » n'est visible, sur aucun écran. Il faut fermer l'app, alors que le serveur sait annuler.
- **Cause** : le bouton n'est montré que pour la rédaction (`job.kind === "emails"`), pas pour l'envoi (`send`).
- **Reproduction** : test `tests/audit/test_front.py::test_b64_annuler_un_envoi`
- **Correction en Rust** : afficher « Arrêter l'envoi » à côté de la barre de progression, puis le bilan des emails déjà partis. L'arrêt doit agir aussi pendant l'attente entre deux emails.

<a id="b65"></a>

#### B65 — Les corrections d'un brouillon sont perdues quand on agit sur un autre

- **Gravité** : majeur
- **Fichier** : static/emails.js:73, static/emails.js:93
- **Symptôme** : on corrige le brouillon B sans l'enregistrer, puis on clique sur Enregistrer, Régénérer ou Retirer du brouillon A : le texte de B revient à la version de Claude. Si on ne le voit pas, l'ancien texte est envoyé.
- **Cause** : chaque action recharge et réécrit toute la liste. Revenir sur l'onglet Emails fait la même chose (lecture du code, static/emails.js:159).
- **Reproduction** : test `tests/audit/test_front.py::test_b65_corrections_non_enregistrees` (3 cas)
- **Correction en Rust** : ne remplacer que la carte concernée, ou enregistrer automatiquement chaque champ modifié.

<a id="b66"></a>

#### B66 — La fiche d'appel transforme un problème en « domaine expiré »

- **Gravité** : majeur
- **Fichier** : static/extras.js:21
- **Symptôme** : pour un certificat invalide, ou pour un lien qui mène à une page disparue, la phrase à lire au commerçant devient « l'adresse du site ne répond plus, le nom de domaine a peut-être expiré ». C'est faux : le site répond.
- **Cause** : la règle `/n'existe plus|expiré/` attrape aussi « invalide ou expiré » (certificat) et « une page qui n'existe plus » (lien). La raison affichée dans la liste a le même défaut (B141).
- **Reproduction** : test `tests/audit/test_front.py::test_b66_fiche_appel_probleme_deforme` (2 cas)
- **Correction en Rust** : donner un code à chaque problème côté analyseur et associer l'accroche au code, pas à des mots de la phrase.

<a id="b67"></a>

#### B67 — La fiche d'appel parle d'un site qui n'a pas été regardé

- **Gravité** : majeur
- **Fichier** : static/extras.js:43, static/extras.js:47, static/app.js:440
- **Symptôme** : pour un commerce « Non analysé », même sans site, la fiche dit « Nous avons regardé votre site, il est plutôt réussi » et « Aucun problème détecté. ». Pour « Non vérifiable », elle fait lire au commerçant « le site existe mais bloque les visites automatiques (code 403, protection anti-robots) ».
- **Cause** : le texte positif sert de cas par défaut dès qu'il n'y a pas de problème, sans regarder l'état du site.
- **Reproduction** : tests `tests/audit/test_front.py::test_b67_fiche_appel_site_non_analyse` (2 cas) et `::test_b67_fiche_appel_site_non_verifiable`
- **Correction en Rust** : une accroche par état. « Non analysé » et « Non vérifiable » : phrase neutre qui ne dit rien du site, et « Site pas encore analysé. » à la place de « Aucun problème détecté. ».

<a id="b68"></a>

#### B68 — « Préparer les emails » part sur toute la base si aucun filtre n'a été choisi

- **Gravité** : majeur
- **Fichier** : static/emails.js:18, static/emails.js:31
- **Symptôme** : on choisit « Les résultats filtrés » sans avoir ouvert Résultats. Le message dit « Ouvrez d'abord l'onglet Résultats pour choisir vos filtres. », mais le bouton reste actif. Il demande « Faire rédiger 0 brouillon(s) » puis lance la rédaction payante sur les commerces les plus prioritaires de toute la base (dans la limite du maximum choisi) et remplace les brouillons précédents.
- **Cause** : ce cas sort de l'estimation sans désactiver le bouton.
- **Reproduction** : test `tests/audit/test_front.py::test_b68_resultats_filtres_jamais_ouverts`
- **Correction en Rust** : bouton inactif tant que l'estimation n'est pas faite ou vaut 0. Confirmer avec le nombre calculé par le serveur.

<a id="b69"></a>

#### B69 — La raison d'un échec de rédaction ou d'envoi n'est jamais affichée

- **Gravité** : majeur
- **Fichier** : static/emails.js:58, static/emails.js:62
- **Symptôme** : clé Anthropic refusée → « 0 brouillons prêts. 1 erreur(s). », sans dire pourquoi. Pour un envoi, `failed` est réduit à un nombre et les commerces exclus au dernier moment ne sont pas cités (lecture du code).
- **Cause** : les détails ne vont que dans la console, invisible dans la fenêtre de l'app.
- **Reproduction** : test `tests/audit/test_front.py::test_b69_raison_des_echecs`. Vu aussi sous un autre angle : `tests/audit/test_emails.py::test_b69_raison_de_l_echec`
- **Correction en Rust** : afficher un bilan qui reste à l'écran : commerce, raison. Le serveur a déjà ces raisons (prospection/web.py:406 et 473) : il suffit de les transmettre et de les montrer.

## Bugs mineurs

<a id="b70"></a>

#### B70 — L'app peut être affichée dans la page d'un autre site

- **Gravité** : mineur (il faut viser juste, à l'aveugle, et les actions sensibles demandent une confirmation)
- **Fichier** : prospection/web.py:46-53
- **Symptôme** : une page étrangère affiche l'app, invisible, sous ses propres boutons. L'utilisateur croit cliquer sur la page et clique dans l'app. La requête part alors avec la bonne origine et passe le contrôle.
- **Cause** : ni `X-Frame-Options` ni `frame-ancestors`.
- **Reproduction** : test `tests/audit/test_web.py::test_b70_affichage_dans_un_cadre_interdit`. Dans un vrai navigateur, l'app se charge entièrement dans un cadre d'un autre site ; aucun clic piégé n'a été joué.
- **Correction en Rust** : `X-Frame-Options: DENY` et `frame-ancestors 'none'` sur toutes les réponses.

<a id="b71"></a>

#### B71 — Un paramètre mal typé donne une erreur 500, ou est mal compris

- **Gravité** : mineur (l'interface envoie de bons types)
- **Fichier** : prospection/web.py:123-137 (assistant), 182, 377, 385, 417, 445, 579, et tous les POST qui lisent un champ
- **Symptôme** : `Erreur 500` sans explication. Pire : `{"ids": "12"}` désigne les brouillons 1 et 2, et `{"zones": "Lyon"}` enregistre les zones L, y, o, n.
- **Cause** : `int()`, `.strip()` et les boucles s'appliquent sans vérifier le type. Un corps JSON qui n'est pas un objet fait planter toutes les routes qui le lisent.
- **Reproduction** : tests `tests/audit/test_web.py::test_b71_parametre_mal_type` (19 cas) et `::test_b71_texte_lu_lettre_par_lettre`
- **Correction en Rust** : une structure typée par route, 400 avec un message en JSON, bornes sur les entiers.

<a id="b72"></a>

#### B72 — Un nom de commerce peut devenir une formule dans l'export CSV

- **Gravité** : mineur (il faut un nom piégé dans OSM)
- **Fichier** : prospection/web.py:211-229
- **Symptôme** : une cellule qui commence par `=`, `+`, `-` ou `@` est lue par Excel comme une formule, par exemple un lien vers un faux site.
- **Cause** : les valeurs sont écrites telles quelles.
- **Reproduction** : test `tests/audit/test_web.py::test_b72_formule_dans_l_export` (4 cas). Le fichier n'a pas été ouvert dans Excel.
- **Correction en Rust** : ajouter une apostrophe devant ces valeurs, sauf pour un vrai numéro de téléphone (règle dans `docs/spec/web.md`).

<a id="b73"></a>

#### B73 — Les réglages sont enregistrés à moitié quand un champ est refusé

- **Gravité** : mineur
- **Fichier** : prospection/web.py:352-375 et 600-620
- **Symptôme** : l'app affiche une erreur, mais le nouveau jeton Notion ou le nouveau nom d'expéditeur a déjà remplacé l'ancien.
- **Cause** : chaque champ est vérifié puis écrit aussitôt, l'un après l'autre.
- **Reproduction** : test `tests/audit/test_web.py::test_b73_reglages_enregistres_a_moitie` (2 routes)
- **Correction en Rust** : tout vérifier, puis écrire en une fois.

<a id="b74"></a>

#### B74 — Un port SMTP impossible est accepté

- **Gravité** : mineur
- **Fichier** : prospection/web.py:366
- **Symptôme** : `0` et `99999` sont enregistrés, l'envoi échouera. Avec `²`, les réglages des emails répondent 500 à chaque ouverture ; il faut corriger le `.env` à la main.
- **Cause** : le contrôle est `isdigit()`, vrai pour `²`, que `int()` refuse. Aucune borne.
- **Reproduction** : test `tests/audit/test_web.py::test_b74_port_smtp`
- **Correction en Rust** : entier entre 1 et 65535. Une valeur illisible dans le fichier donne 587, avec un avertissement.

<a id="b75"></a>

#### B75 — Les listes trop longues sont coupées sans le dire

- **Gravité** : mineur
- **Fichier** : prospection/web.py:130 (60 types) et 311 (20 zones)
- **Symptôme** : on coche 70 types, la recherche en utilise 60. On suit 25 zones, 5 disparaissent.
- **Cause** : `[:60]` et `[:20]`, sans message.
- **Reproduction** : test `tests/audit/test_web.py::test_b75_liste_coupee_en_silence`. Vu aussi sous un autre angle : `tests/audit/test_front.py::test_b75_plus_de_60_types`
- **Correction en Rust** : tout accepter (185 types existent), ou répondre 400 avec la limite.

<a id="b76"></a>

#### B76 — La tournée abîme les noms de rue qui contiennent un nombre

- **Gravité** : mineur
- **Fichier** : prospection/web.py:276-277
- **Symptôme** : « 12 Rue du 11 Novembre 1918 » est rangé sous « Rue du Novembre ». « 12 bis Rue Jacquard » forme un groupe « bis Rue Jacquard ».
- **Cause** : tous les mots qui commencent par un chiffre sont retirés, pas seulement le numéro en tête.
- **Reproduction** : test `tests/audit/test_web.py::test_b76_nom_de_rue_de_la_tournee` (4 adresses). Vu aussi sous un autre angle : `tests/audit/test_front.py::test_b76_rues_de_la_tournee`
- **Correction en Rust** : retirer seulement le numéro de tête et son complément (`bis`, `ter`, `B`, `10-12`).

<a id="b77"></a>

#### B77 — Deux lancements rapprochés démarrent deux serveurs sur la même base

- **Gravité** : mineur
- **Fichier** : app.py:42-51 et 143-169
- **Symptôme** : si on double-clique encore pendant le démarrage, deux processus ouvrent la base et chacun peut reprendre les analyses en attente. Les deux prennent souvent le même port : seul le premier serveur reçoit les requêtes, et l'autre prend la suite quand il s'arrête.
- **Cause** : `instance.txt` n'est écrit qu'à la fin du démarrage. `free_port` ferme la socket avant que le serveur la rouvre, et waitress utilise `SO_REUSEADDR`, qui permet ce partage sous Windows (mesuré avec deux waitress).
- **Reproduction** : test `tests/audit/test_web.py::test_b77_lancements_simultanes`. Il ralentit la sauvegarde du premier lancement pour ouvrir la fenêtre de temps.
- **Correction en Rust** : verrou pris avant d'ouvrir la base ; une seule socket, exclusive, gardée du début à la fin.

<a id="b78"></a>

#### B78 — En mode navigateur, l'app peut s'arrêter alors que son onglet est ouvert

- **Gravité** : mineur (seulement avec `--navigateur` ou sans WebView2)
- **Fichier** : prospection/web.py:21-28
- **Symptôme** : on revient sur l'onglet après une pause, plus rien ne répond. Une tâche en cours a été coupée.
- **Cause** : l'app s'arrête si le dernier signal date de 60 s. Or Edge ne laisse partir qu'un signal par minute quand l'onglet est caché depuis 5 minutes (écarts mesurés : 59,99 à 60,01 s), pile la limite. Mesuré avec la vraie boucle de l'app et 20 onglets cachés : 7 ont été jugés fermés en 3 minutes (délai de 5 minutes d'Edge ramené à 10 s pour l'essai). Après une veille du PC, l'heure a sauté et l'app peut conclure avant que la page ait émis.
- **Reproduction** : test `tests/audit/test_web.py::test_b78_onglet_cache_ou_veille`, en temps simulé : pings en retard d'une seconde, puis veille de 10 minutes. La vraie veille du PC n'a pas été testée.
- **Correction en Rust** : délai de 180 s, horloge qui ne compte pas la veille, jamais d'arrêt pendant une tâche.

<a id="b79"></a>

#### B79 — Si les 20 ports sont pris, la fenêtre s'ouvre sur un autre programme

- **Gravité** : mineur
- **Fichier** : app.py:42-51 et 70-78
- **Symptôme** : l'app affiche la page d'un autre logiciel, ou une page vide, sans message.
- **Cause** : `free_port` renvoie le port préféré quand aucun n'est libre. Le serveur ne démarre pas, et `wait_ready` accepte n'importe quelle réponse 200.
- **Reproduction** : test `tests/audit/test_web.py::test_b79_ports_tous_pris`
- **Correction en Rust** : laisser Windows choisir un port, vérifier que la réponse vient de l'app, sinon afficher une erreur.

<a id="b80"></a>

#### B80 — Un port invalide dans config.json empêche l'app de s'ouvrir

- **Gravité** : mineur (le port ne se change qu'à la main ; le fichier illisible est traité par B57 et B58)
- **Fichier** : app.py:140
- **Symptôme** : aucune fenêtre de l'app, et rien d'utile dans le journal.
- **Cause** : `int()` sans contrôle, puis `bind` refuse un port hors bornes (`OverflowError`, non attrapée).
- **Reproduction** : test `tests/audit/test_web.py::test_b80_config_invalide_au_lancement` (5 contenus, dont 3 ports)
- **Correction en Rust** : reprendre 8765 et le dire dans l'app.

<a id="b81"></a>

#### B81 — Le navigateur n'a que 60 s pour s'ouvrir, au lieu des 180 s prévues

- **Gravité** : mineur
- **Fichier** : app.py:167 ; prospection/web.py:25
- **Symptôme** : sur un PC lent, en mode navigateur, l'app s'arrête avant que la page soit chargée.
- **Cause** : l'attente du serveur appelle `/api/ping`, qui compte comme premier signal de la page.
- **Reproduction** : test `tests/audit/test_web.py::test_b81_premiere_attente`
- **Correction en Rust** : une route de santé pour le lanceur, une autre pour la page.

<a id="b82"></a>

#### B82 — Un « % » dans le dossier de l'app, ou un « & » dans celui du profil, fait échouer la mise à jour

- **Gravité** : mineur
- **Fichier** : prospection/updater.py:103 et 118
- **Symptôme** : l'app se ferme. Avec `%`, l'ancienne version revient et un dossier parasite apparaît à côté. Avec `&` dans le chemin de TEMP, rien ne redémarre.
- **Cause** : les chemins sont écrits dans le `.bat` sans doubler les `%`. Observé : pour `100% commerces`, la copie part dans `100 commerces\_internal`. Le chemin du `.bat` est passé à `cmd /c`, qui coupe la commande au `&` (observé avec `R&D`). Les espaces, accents, parenthèses et `!` passent (observé).
- **Reproduction** : test `tests/audit/test_systeme.py::test_b82_pourcent_dans_le_chemin` (cas du `%`)
- **Correction en Rust** : pas de script. Un petit programme de mise à jour reçoit les chemins en arguments et utilise les API de fichiers.

<a id="b83"></a>

#### B83 — Une archive sans `_internal` est acceptée et casse l'app

- **Gravité** : mineur
- **Fichier** : prospection/updater.py:93
- **Symptôme** : après la mise à jour, le nouvel exe tourne avec les anciennes bibliothèques, ou sans aucune.
- **Cause** : seule la présence de `ProspectionCommerces.exe` est vérifiée. Observé : `_internal` absent, seul l'exe change ; `_internal` vide, `/MIR` vide le dossier installé.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b83_archive_incomplete_refusee`
- **Correction en Rust** : mettre dans l'archive un manifeste signé (liste des fichiers, tailles, empreintes) et refuser tout écart.

<a id="b84"></a>

#### B84 — Comparaison de versions fausse pour « 1.1.0 » et les préversions

- **Gravité** : mineur
- **Fichier** : prospection/updater.py:26
- **Symptôme** : avec un tag `v1.1.0` et une app en `1.1`, la mise à jour est proposée à chaque démarrage, même après installation. `v1.1-beta2` est proposée à qui a déjà la 1.1.
- **Cause** : les trois premiers nombres du texte sont comparés comme un tuple. `(1,1,0) > (1,1)`, et le « 2 » de « beta2 » compte comme un numéro. « 1.10 » contre « 1.9 » est juste.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b84_versions`
- **Correction en Rust** : comparaison semver, zéros manquants ajoutés, préversions ignorées, tag illisible refusé.

<a id="b85"></a>

#### B85 — L'adresse du dépôt copiée du navigateur coupe les mises à jour sans message

- **Gravité** : mineur
- **Fichier** : prospection/updater.py:45
- **Symptôme** : avec `https://github.com/compte/depot?tab=readme-ov-file`, l'adresse est acceptée mais aucune mise à jour n'est jamais proposée.
- **Cause** : l'expression régulière garde `?tab=…` dans le nom du dépôt. L'app interroge alors `/repos/compte/depot`, reçoit une réponse 200 sans `tag_name` et conclut qu'il n'y a rien.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b85_adresse_avec_parametres`
- **Correction en Rust** : sans objet si le dépôt est fixé dans l'exe. Sinon, analyser l'URL, garder les deux premiers segments et traiter une réponse sans `tag_name` comme une erreur.

<a id="b86"></a>

#### B86 — Les fichiers temporaires de mise à jour ne sont jamais supprimés

- **Gravité** : mineur
- **Fichier** : prospection/updater.py:80
- **Symptôme** : chaque mise à jour, réussie ou non, laisse un dossier `prospection-maj-…` dans TEMP. L'app décompressée pèse environ 57 Mo, sans compter le zip.
- **Cause** : ni `download_and_install` en cas d'erreur, ni le script à la fin, ne suppriment le dossier.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b86_temporaires_supprimes` (cas d'un échec). Cas réussi observé : le dossier de travail reste.
- **Correction en Rust** : supprimer le dossier en cas d'erreur, et au démarrage suivant après une réussite.

<a id="b87"></a>

#### B87 — Une adresse de dépôt refusée écrase quand même la bonne

- **Gravité** : mineur
- **Fichier** : prospection/web.py:518
- **Symptôme** : l'app répond « Adresse de dépôt non reconnue », mais l'ancienne adresse est perdue et les mises à jour s'arrêtent.
- **Cause** : `save_config_value` est appelé avant la validation.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b87_adresse_refusee_non_enregistree`
- **Correction en Rust** : valider toute la requête avant d'écrire.

<a id="b88"></a>

#### B88 — Les erreurs de vérification des mises à jour ne sont jamais affichées

- **Gravité** : mineur
- **Fichier** : static/maintenance.js:45
- **Symptôme** : token expiré, dépôt privé sans token ou GitHub injoignable : l'utilisateur ne voit rien et croit être à jour.
- **Cause** : `/api/update` renvoie `error`, mais le front fait `if (!u.available) return;` sans le lire.
- **Reproduction** : test `tests/audit/test_front.py::test_b88_erreur_de_mise_a_jour_affichee`
- **Correction en Rust** : afficher dans Réglages la date et le résultat de la dernière vérification.

<a id="b89"></a>

#### B89 — Coupure réseau pendant la synchro : l'app insiste commerce par commerce

- **Gravité** : mineur
- **Fichier** : prospection/sync.py:233-236
- **Symptôme** : internet coupé, la synchro continue pendant des heures (15 s par commerce : 15 min pour 60, plus de 4 h pour 1000) et produit une erreur identique par commerce. Aucune autre tâche ne peut démarrer, sauf si l'utilisateur annule.
- **Cause** : seuls 401 et 403 arrêtent la boucle.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b89_coupure_reseau`
- **Correction en Rust** : s'arrêter après 3 échecs réseau de suite, avec un seul message.

<a id="b90"></a>

#### B90 — Une synchro refusée par Notion s'annonce « terminée »

- **Gravité** : mineur
- **Fichier** : prospection/web.py:572-577 ; prospection/sync.py:235
- **Symptôme** : l'intégration n'a pas le droit d'écrire. L'app affiche « Synchronisation Notion terminée. » et « 0 créés, 0 mis à jour, 0 ignorés ». L'erreur n'est visible que dans la liste sous le bilan.
- **Cause** : l'arrêt sur 401 ou 403 rend un résultat normal, et le message final ne compte pas les erreurs.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b90_echec_annonce_termine`
- **Correction en Rust** : finir en erreur sur un arrêt forcé ; citer le nombre de commerces en échec dans le message final.

<a id="b91"></a>

#### B91 — Un potentiel enregistré pendant la lecture de Notion est remplacé par l'ancien dans l'app

- **Gravité** : mineur
- **Fichier** : prospection/sync.py:178-188
- **Symptôme** : l'utilisateur enregistre un potentiel pendant une synchro. Notion a la bonne valeur, l'app affiche l'ancienne jusqu'à la synchro suivante. Même effet pour « Marquer Contacté ».
- **Cause** : les valeurs lues (jusqu'à plusieurs dizaines de secondes plus tôt sur une grande base) sont enregistrées sans vérifier si le commerce a changé depuis.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b91_saisie_pendant_la_synchro`
- **Correction en Rust** : noter l'heure de la dernière saisie locale et ignorer une valeur lue avant elle.

<a id="b92"></a>

#### B92 — L'erreur 409 « conflit » n'est jamais réessayée

- **Gravité** : mineur
- **Fichier** : prospection/notion.py:72-73
- **Symptôme** : quand deux postes écrivent en même temps, des commerces finissent dans la liste des erreurs avec « Erreur Notion 409 (conflict_error) ».
- **Cause** : seuls 429, 5xx et les erreurs réseau sont réessayés. Un 409 est passager.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b92_conflit_409`
- **Correction en Rust** : traiter 409 comme un 5xx (attente croissante, 5 essais).

<a id="b93"></a>

#### B93 — Une panne internet s'affiche « Erreur Notion 0 (network) »

- **Gravité** : mineur
- **Fichier** : prospection/notion.py:33 et 59
- **Symptôme** : sans connexion, l'interface affiche « Erreur Notion 0 (network) : Notion injoignable : HTTPSConnectionPool(host='api.notion.com', port=443)… ».
- **Cause** : `friendly` n'a pas de cas pour le statut 0, et le message contient le texte de la bibliothèque réseau.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b93_message_reseau`
- **Correction en Rust** : phrase dédiée (« Notion est injoignable : vérifiez la connexion internet ») ; détail technique dans le journal seulement.

<a id="b94"></a>

#### B94 — Une adresse contenant un saut de ligne arrête tout le lot

- **Gravité** : mineur
- **Fichier** : prospection/emails.py:355
- **Symptôme** : la tâche s'arrête sur « Header values may not contain linefeed or carriage return characters ». Les commerces suivants ne reçoivent rien, et le lot s'arrête au même endroit à chaque essai.
- **Cause** : le message est construit hors du bloc qui traite les erreurs, et seules les erreurs SMTP sont prévues.
- **Reproduction** : test `tests/audit/test_emails.py::test_b94_adresse_avec_saut_de_ligne`
- **Correction en Rust** : compter cet email en échec et continuer.

<a id="b95"></a>

#### B95 — Après une coupure, tous les emails suivants échouent

- **Gravité** : mineur
- **Fichier** : prospection/emails.py:346 et 358
- **Symptôme** : une coupure de quelques secondes au milieu du lot met tout le reste en échec d'un coup. Les brouillons restent disponibles.
- **Cause** : une seule connexion pour le lot, jamais rouverte. Il n'y a pas non plus de pause après un échec.
- **Reproduction** : test `tests/audit/test_emails.py::test_b95_connexion_perdue`
- **Correction en Rust** : se reconnecter une fois ; si cela échoue, arrêter le lot avec un message clair.

<a id="b96"></a>

#### B96 — Adresses multiples ou invalides acceptées telles quelles

- **Gravité** : mineur
- **Fichier** : prospection/osm.py:245-250 et prospection/emails.py:273
- **Symptôme** : « a@x.fr / b@x.fr » produit un destinataire vide en plus du premier. « contact(at)x.fr » passe pour une adresse : le brouillon est payé, puis l'envoi demande au serveur d'écrire à « contact x.fr ».
- **Cause** : seul le premier `;` est traité, et l'adresse n'est jamais validée.
- **Reproduction** : test `tests/audit/test_emails.py::test_b96_adresse_mal_formee` (deux cas)
- **Correction en Rust** : extraire une adresse valide, sinon considérer que le commerce n'a pas d'email.

<a id="b97"></a>

#### B97 — Notion injoignable : 15 secondes d'attente par brouillon

- **Gravité** : mineur
- **Fichier** : prospection/emails.py:257 et prospection/notion.py:49-60
- **Symptôme** : sans Internet, « Envoyer… » reste sans réponse près de 3 minutes pour 10 brouillons. L'attente recommence au moment de l'envoi.
- **Cause** : chaque fiche refait ses 5 essais (1 + 2 + 4 + 8 s d'attente), même quand la précédente vient d'échouer.
- **Reproduction** : test `tests/audit/test_emails.py::test_b97_attente_si_notion_injoignable`
- **Correction en Rust** : arrêter le contrôle au premier échec réseau et le dire.

<a id="b98"></a>

#### B98 — Les erreurs de connexion SMTP sont affichées sous forme technique

- **Gravité** : mineur
- **Fichier** : prospection/emails.py:346
- **Symptôme** : mot de passe refusé : l'utilisateur lit « (535, b'5.7.8 Username and Password not accepted.') ».
- **Cause** : les exceptions de `smtplib` ne sont pas traduites.
- **Reproduction** : test `tests/audit/test_emails.py::test_b98_message_mot_de_passe_refuse`
- **Correction en Rust** : un message en français par cas : mot de passe refusé, serveur injoignable, certificat invalide, STARTTLS absent.

<a id="b99"></a>

#### B99 — Modifier ou retirer un brouillon déjà envoyé affiche un succès

- **Gravité** : mineur
- **Fichier** : prospection/web.py:420-429 et 442
- **Symptôme** : pendant un lot, on corrige un brouillon qui vient de partir : « Brouillon enregistré. » s'affiche, alors que l'ancien texte est déjà envoyé.
- **Cause** : la mise à jour SQL ne touche aucune ligne, et la route répond 200 sans le vérifier.
- **Reproduction** : test `tests/audit/test_emails.py::test_b99_brouillon_deja_envoye` (deux routes)
- **Correction en Rust** : répondre 409 « Cet email est déjà parti ».

<a id="b100"></a>

#### B100 — Un identifiant répété envoie deux fois le même email

- **Gravité** : mineur
- **Fichier** : prospection/emails.py:249
- **Symptôme** : une demande avec `ids: [5, 5]` envoie deux emails. L'interface actuelle ne le fait pas.
- **Cause** : la liste n'est pas dédoublonnée, et le statut n'est pas revérifié avant l'envoi.
- **Reproduction** : test `tests/audit/test_emails.py::test_b100_identifiant_repete`
- **Correction en Rust** : dédoublonner ; la correction de B09 suffit aussi.

<a id="b101"></a>

#### B101 — Vider un réglage est ignoré, mais annoncé comme enregistré

- **Gravité** : mineur
- **Fichier** : prospection/web.py:362
- **Symptôme** : on efface l'adresse de test ou son nom, on enregistre : « Réglages des emails enregistrés. », puis l'ancienne valeur revient. L'entreprise et les coordonnées, elles, s'effacent bien.
- **Cause** : les valeurs vides sont ignorées pour tous les champs du `.env`, pas seulement pour les secrets.
- **Reproduction** : test `tests/audit/test_emails.py::test_b101_vider_un_reglage` (trois champs). Vu aussi sous un autre angle : `tests/audit/test_front.py::test_b101_vider_un_reglage`
- **Correction en Rust** : effacer les champs ordinaires ; garder « vide = ne pas changer » pour la clé et le mot de passe.

<a id="b102"></a>

#### B102 — Un nom de commerce peut sortir du bloc de données envoyé à Claude

- **Gravité** : mineur
- **Fichier** : prospection/emails.py:160
- **Symptôme** : un nom OSM contenant `</commerce>` ferme la balise, et la suite du nom se présente comme une consigne. L'effet réel sur Claude n'a pas été mesuré. Le nom est limité à 120 caractères, et une personne relit le brouillon.
- **Cause** : le JSON est placé entre des balises sans échapper `<` et `>`.
- **Reproduction** : test `tests/audit/test_emails.py::test_b102_balise_dans_le_nom`
- **Correction en Rust** : écrire `<` et `>` sous la forme `\u003c` et `\u003e` dans le JSON.

<a id="b103"></a>

#### B103 — L'en-tête Content-Language n'est jamais envoyé

- **Gravité** : mineur
- **Fichier** : prospection/emails.py:311-312
- **Symptôme** : aucun effet visible ; l'en-tête `Content-Language: fr` prévu manque dans tous les emails.
- **Cause** : `set_content` efface les en-têtes `Content-*` posés avant lui.
- **Reproduction** : test `tests/audit/test_emails.py::test_b103_content_language`
- **Correction en Rust** : ajouter l'en-tête au message final.

<a id="b104"></a>

#### B104 — L'estimation ignore le filtre de priorité minimale

- **Gravité** : mineur
- **Fichier** : prospection/web.py:381 et static/emails.js (emEstimate)
- **Symptôme** : avec « Les résultats filtrés » et une priorité minimale, l'écran annonce plus de brouillons (et un coût plus élevé) que ce qui sera rédigé.
- **Cause** : le même paramètre `pmin` sert au mode « Priorité » et au filtre. L'interface écrase le filtre, puis le serveur l'enlève des filtres.
- **Reproduction** : test `tests/audit/test_emails.py::test_b104_estimation_egale_preparation`. Vu aussi sous un autre angle : `tests/audit/test_web.py::test_b104_estimation_selon_les_filtres`, `tests/audit/test_front.py::test_b104_estimation_et_preparation`
- **Correction en Rust** : utiliser la même entrée et la même fonction pour l'estimation et la préparation.

<a id="b105"></a>

#### B105 — Envoi automatique annulé ou en échec annoncé comme réussi

- **Gravité** : mineur
- **Fichier** : prospection/jobs.py:271-277 et 246-249
- **Symptôme** : annulation pendant l'envoi vers Notion : « Recherche terminée. Notion : 1 fiches créées » au lieu de « Annulé ». Fiches toutes refusées : « Notion : 0 fiches créées, 0 mises à jour », sans parler d'erreur.
- **Cause** : `_auto_sync` ne regarde pas `cancelled`, et ne met le nombre d'erreurs que dans un champ que l'interface n'affiche pas.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b105_envoi_automatique_incomplet` (deux cas)
- **Correction en Rust** : finir en « annulé » si l'envoi est interrompu ; afficher « N fiches refusées par Notion » avec les raisons.

<a id="b106"></a>

#### B106 — Deux commerces avec le même site reçoivent la même note, sans tenir compte de leur catégorie

- **Gravité** : mineur
- **Fichier** : prospection/jobs.py:183-187
- **Symptôme** : un hôtel et son restaurant partagent un site. Selon l'ordre d'analyse, il manque au restaurant « Ni carte ni réservation en ligne » (10 points), ou l'hôtel est pénalisé à tort.
- **Cause** : le résultat est gardé par adresse, alors que le barème dépend de la catégorie.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b106_cache_par_adresse`
- **Correction en Rust** : garder la page téléchargée, pas la note ; refaire le barème pour chaque commerce.

<a id="b107"></a>

#### B107 — Envoi automatique ignoré tant que la base Notion n'est pas créée

- **Gravité** : mineur
- **Fichier** : prospection/jobs.py:264-267
- **Symptôme** : jeton et page parente configurés, l'interface dit « La base sera créée automatiquement à la première synchronisation », mais l'envoi automatique répond « Notion non configuré (Réglages) ». Le même message apparaît quand aucun commerce n'a été gardé.
- **Cause** : la condition exige `notion_database_id`, et regroupe trois cas différents sous un seul message.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b107_base_a_creer`
- **Correction en Rust** : même condition que `notion_ready` (jeton, et base ou page parente) ; liste vide = « Aucun commerce à envoyer ».

<a id="b108"></a>

#### B108 — Après une erreur, les priorités ne sont pas recalculées

- **Gravité** : mineur
- **Fichier** : prospection/jobs.py:139-141 et 254-256
- **Symptôme** : la recherche s'arrête en erreur. Les commerces trouvés restent à la priorité 0 : en bas de liste, et exclus de Notion si une priorité minimale est réglée.
- **Cause** : le recalcul n'est fait qu'en fin normale ou après une annulation.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b108_priorites_apres_erreur`
- **Correction en Rust** : recalculer dans tous les cas avant de clore la recherche.

<a id="b109"></a>

#### B109 — Quand le dernier commerce d'un type ferme, il n'est jamais marqué disparu

- **Gravité** : mineur
- **Fichier** : prospection/jobs.py:230 ; prospection/db.py:230-231
- **Symptôme** : la seule boulangerie du quartier n'est plus dans OSM ; une nouvelle recherche « Boulangerie » ne renvoie rien et la laisse active, avec sa priorité.
- **Cause** : pour une recherche par types, les catégories comparées sont déduites des commerces reçus. Sans résultat, la liste est vide et `mark_gone` ne fait rien.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b109_dernier_du_type`. Vu aussi sous un autre angle : `tests/audit/test_base.py::test_b109_dernier_du_type`
- **Correction en Rust** : comparer sur les types demandés, pas sur la réponse. À combiner avec B36 (être sûr que la réponse est complète).

<a id="b110"></a>

#### B110 — L'historique affiche 0 commerce pour une recherche annulée

- **Gravité** : mineur
- **Fichier** : prospection/jobs.py:137 et 252
- **Symptôme** : 5 commerces enregistrés, puis annulation : l'historique indique « annulée, 0, 0, 0 ». Même chose après une erreur.
- **Cause** : `finish_search` est appelé sans les nombres, et les remplace par 0.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b110_historique_apres_annulation`. Vu aussi sous un autre angle : `tests/audit/test_base.py::test_b110_historique_d_une_recherche_annulee`
- **Correction en Rust** : enregistrer les nombres dès qu'ils sont connus.

<a id="b111"></a>

#### B111 — Une page Facebook ajoutée dans OSM n'est pas reprise dans les problèmes

- **Gravité** : mineur
- **Fichier** : prospection/jobs.py:152
- **Symptôme** : la fiche affiche « Aucun site indiqué dans OpenStreetMap » alors que la raison de la priorité dit « seulement une page sur les réseaux sociaux ».
- **Cause** : un commerce sans site déjà classé « Site non trouvé » n'est plus jamais réexaminé.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b111_reseau_social_ajoute`
- **Correction en Rust** : recalculer ce classement à chaque recherche (il ne coûte aucune requête).

<a id="b112"></a>

#### B112 — Ouvrir l'app pendant la mise à jour hebdomadaire la déclare interrompue et refait son travail

- **Gravité** : mineur
- **Fichier** : prospection/web.py:39-43
- **Symptôme** : le lundi, l'app ouverte pendant la tâche planifiée marque sa recherche « interrompue » et lance une analyse en parallèle : chaque site est visité deux fois, sans l'espacement prévu.
- **Cause** : toute recherche « en cours » au démarrage est jugée abandonnée, et la règle « une seule tâche » ne vaut que dans un processus.
- **Reproduction** : test `tests/audit/test_synchro.py::test_b112_recherche_d_un_autre_processus`. Vu aussi sous un autre angle : `tests/audit/test_systeme.py::test_b112_app_ouverte_pendant_la_tache`
- **Correction en Rust** : verrou de tâche entre processus (fichier verrouillé dans `data/`), ou identifiant de processus et battement dans `searches`.

<a id="b113"></a>

#### B113 — Une réponse illisible de Nominatim donne une erreur 500

- **Gravité** : mineur
- **Fichier** : prospection/osm.py:63
- **Symptôme** : pendant une maintenance de Nominatim, « Vérifier » échoue sans message utile.
- **Cause** : la lecture du JSON est faite hors du bloc qui attrape les erreurs.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b113_reponse_nominatim_illisible`
- **Correction en Rust** : transformer toute réponse inattendue en erreur affichable.

<a id="b114"></a>

#### B114 — Une adresse portée par un bâtiment devient une zone vide

- **Gravité** : mineur
- **Fichier** : prospection/osm.py:79
- **Symptôme** : une adresse précise donne « zone de taille raisonnable », l'étendue « Toute la zone trouvée » est choisie d'office, et la recherche ne trouve rien.
- **Cause** : un bâtiment est un `way` de catégorie `place`. Le code le prend pour un quartier délimité et cherche les commerces à l'intérieur du bâtiment.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b114_adresse_sur_un_batiment` (la plupart des adresses françaises sont des points dans OSM, sans ce problème)
- **Correction en Rust** : un résultat de type `house` est un point.

<a id="b115"></a>

#### B115 — Un pseudo Instagram ou Facebook avec un point est pris pour un site

- **Gravité** : mineur
- **Fichier** : prospection/osm.py:282
- **Symptôme** : `contact:instagram=@le.petit.cafe` donne le lien cassé `https://@le.petit.cafe`. Le problème affiché parle d'une « page réseau social » au lieu d'Instagram.
- **Cause** : toute valeur qui contient un point avant le premier `/` est traitée comme une adresse.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b115_pseudo_avec_un_point`
- **Correction en Rust** : ne traiter comme adresse qu'une valeur avec `://` ou qui commence par un domaine de réseau social connu.

<a id="b116"></a>

#### B116 — Le vrai site est perdu quand une page Facebook est indiquée avant

- **Gravité** : mineur
- **Fichier** : prospection/osm.py:269
- **Symptôme** : un commerce avec une page Facebook dans `website` et son site dans `contact:website` (ou après un `;`) est présenté comme n'ayant pas de site. Le texte « pas de site à son nom » peut finir dans un email.
- **Cause** : seule la première valeur remplie est lue. Si c'est un réseau social, la recherche d'un site s'arrête.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b116_site_apres_facebook`
- **Correction en Rust** : parcourir toutes les valeurs, garder le premier vrai site et la première page de réseau social.

<a id="b117"></a>

#### B117 — Un caractère spécial dans `contact` bloque toutes les recherches

- **Gravité** : mineur
- **Fichier** : prospection/osm.py:216 (et :51)
- **Symptôme** : avec `"contact": "Atelier Exemple – …"` (tiret long, œ, ’), la recherche s'arrête avec le message `'r'`.
- **Cause** : l'en-tête User-Agent n'est pas encodable. Le fil d'envoi n'attrape que les erreurs réseau et meurt sans laisser de réponse ; `box['r']` lève `KeyError`.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b117_contact_hors_latin1`. Vu aussi sous un autre angle : `tests/audit/test_systeme.py::test_b117_contact_non_latin1`
- **Correction en Rust** : nettoyer la valeur de l'en-tête (ASCII) et transformer toute erreur d'envoi en message lisible.

<a id="b118"></a>

#### B118 — Aucun moyen de contact n'est envoyé à Nominatim et Overpass

- **Gravité** : mineur
- **Fichier** : prospection/config.py:81 et config.json (contact vide)
- **Symptôme** : rien de visible. En cas d'abus supposé, les serveurs publics ne peuvent que bloquer l'outil, pour les trois postes à la fois.
- **Cause** : `contact` est livré vide, et ni l'interface, ni le diagnostic, ni LISEZ-MOI ne le demandent. Le nom et la version de l'outil sont bien envoyés.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b118_contact_livre`
- **Correction en Rust** : livrer un contact par défaut (adresse ou site de Atelier Exemple).

<a id="b119"></a>

#### B119 — La catégorie d'un commerce ne correspond pas à son type

- **Gravité** : mineur
- **Fichier** : prospection/categories.py:143 à 158
- **Symptôme** : un théâtre qui porte aussi `tourism=attraction` est rangé dans « Hôtels & hébergement ». Une boulangerie-café a le libellé « Boulangerie » et la catégorie « Restaurants ». La priorité et la reprise depuis la base utilisent cette catégorie.
- **Cause** : le libellé et la catégorie sont calculés séparément, avec deux ordres différents. Tout `tourism=*` vaut hébergement, et tout `office=*` vaut services.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b119_categorie_du_type`
- **Correction en Rust** : déduire la catégorie du tag principal, celui qui donne le libellé.

<a id="b120"></a>

#### B120 — La même recherche ne redonne pas le même commerce

- **Gravité** : mineur
- **Fichier** : prospection/assistant.py:257 (et :259)
- **Symptôme** : une recherche « Café » trouve « Le Fournil Café », une boulangerie-café. Refaite plus tard, elle ne le trouve plus.
- **Cause** : OpenStreetMap cherche dans tous les tags du commerce, mais la base ne garde que le tag principal (`shop=bakery`) et une seule catégorie.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b120_meme_recherche_deux_fois`
- **Correction en Rust** : garder les tags utiles en base et appliquer les mêmes filtres des deux côtés.

<a id="b121"></a>

#### B121 — Le rayon `rayon_quartier_m` est ignoré par le contrôle de couverture

- **Gravité** : mineur
- **Fichier** : prospection/assistant.py:114
- **Symptôme** : avec un autre rayon que 700 m dans config.json, un quartier réduit à un point peut être déclaré couvert alors qu'une partie seulement a été téléchargée.
- **Cause** : la valeur 700 est écrite en dur dans `_inside`, alors que la requête et la lecture de la base utilisent la configuration.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b121_rayon_configure`
- **Correction en Rust** : fixer le rayon une seule fois, au moment où la zone est résolue.

<a id="b122"></a>

#### B122 — L'aperçu annonce des sites qui ne seront pas analysés

- **Gravité** : mineur
- **Fichier** : prospection/assistant.py:268
- **Symptôme** : l'aperçu d'une zone déjà analysée annonce « 1 site à analyser » et une durée, mais la recherche en analyse 0.
- **Cause** : l'aperçu compte tous les commerces avec un site, sans retirer ceux analysés depuis moins de `reanalyse_apres_jours` (7 jours).
- **Reproduction** : test `tests/audit/test_recherche.py::test_b122_sites_a_analyser`
- **Correction en Rust** : utiliser la même règle dans l'aperçu et dans la recherche.

<a id="b123"></a>

#### B123 — Les types accentués sont classés après la lettre Z

- **Gravité** : mineur
- **Fichier** : prospection/assistant.py:42
- **Symptôme** : « Épicerie », « Électronique », « Électricien » ou « École de danse » sont tout en bas de leur liste.
- **Cause** : tri par code de caractère.
- **Reproduction** : test `tests/audit/test_recherche.py::test_b123_ordre_alphabetique`
- **Correction en Rust** : trier sans tenir compte des accents ni de la casse.

<a id="b124"></a>

#### B124 — jQuery 1.x est raté dans ses formes les plus courantes, et reproché à tort ailleurs

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:208
- **Symptôme** : `jquery/1.12.4/jquery.min.js` (Google, cdnjs) et `jquery.js?ver=1.12.4` (WordPress) ne sont pas signalés. À l'inverse, un site en jQuery 3 est pénalisé pour un vieux fichier réservé à Internet Explorer dans un commentaire.
- **Cause** : l'expression n'accepte que `jquery-1.x.js`, et elle est appliquée au code brut, commentaires compris.
- **Reproduction** : tests `tests/audit/test_analyseur.py::test_b124_jquery_1_non_vu` et `tests/audit/test_analyseur.py::test_b124_commentaire_conditionnel`
- **Correction en Rust** : lire l'attribut `src` des balises `script` de la page et reconnaître les trois formes.

<a id="b125"></a>

#### B125 — Un vrai nom de domaine est déclaré « adresse gratuite » après redirection

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:213-216
- **Symptôme** : « Le site est sur une adresse gratuite Wix (www.boulangerie-martin.fr) au lieu d'un nom de domaine à son nom », -15.
- **Cause** : la règle regarde aussi l'adresse d'origine. Un commerce passé de wixsite.com à son propre domaine est donc pénalisé.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b125_adresse_gratuite_redirigee`
- **Correction en Rust** : ne regarder que l'hôte final.

<a id="b126"></a>

#### B126 — Un viewport `initial-scale=1` est déclaré non adapté au mobile

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:190
- **Symptôme** : -20 et « il s'affiche en tout petit sur mobile », ce qui est faux.
- **Cause** : seul `device-width` est cherché. `initial-scale=1` seul a le même effet sur les téléphones.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b126_viewport_initial_scale`
- **Correction en Rust** : accepter l'un ou l'autre.

<a id="b127"></a>

#### B127 — Flash est reproché à des sites qui ne l'utilisent pas

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:204
- **Symptôme** : -15 et « Le site utilise Flash » pour un `.swf` dans un commentaire ou dans la configuration de repli d'un lecteur vidéo HTML5.
- **Cause** : `.swf` est cherché dans tout le code source.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b127_faux_flash`
- **Correction en Rust** : ne compter que les balises `object`, `embed` et `param`.

<a id="b128"></a>

#### B128 — Un numéro écrit en texte passe pour un numéro cliquable

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:238
- **Symptôme** : une page avec « Tel: 04 77… » sans lien n'a pas le reproche prévu. « Hôtel: » suffit aussi.
- **Cause** : la suite `tel:` est cherchée n'importe où dans le code.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b128_telephone_non_cliquable`
- **Correction en Rust** : chercher un lien `<a>` dont le `href` commence par `tel:`.

<a id="b129"></a>

#### B129 — « Informations légales » n'est pas reconnu comme mentions légales

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:246
- **Symptôme** : « Aucun lien vers les mentions légales : elles sont obligatoires » (-10) alors que le lien existe sous le nom « Informations légales », « Mention légale » ou « Notice légale ».
- **Cause** : seul « mentions légales » au pluriel est accepté avec l'accent. Le bug ne se voit que si l'adresse du lien ne contient pas `legal`.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b129_libelle_des_mentions`
- **Correction en Rust** : `(mentions?|informations?|notices?)[\s_-]*l[ée]gales?|legal|cgv|…`

<a id="b130"></a>

#### B130 — Un champ de recherche compte comme formulaire de contact

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:250
- **Symptôme** : un site sans aucun moyen d'écrire au commerce n'a pas le reproche prévu.
- **Cause** : n'importe quelle balise `form` suffit, même la recherche ou l'inscription à une lettre d'information.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b130_formulaire_sans_rapport`
- **Correction en Rust** : ne compter que les formulaires avec un `textarea`.

<a id="b131"></a>

#### B131 — Un domaine redirigé vers Facebook est déclaré « Cassé »

- **Gravité** : mineur (dépend de la réponse de Facebook aux robots, non vérifiée hors ligne)
- **Fichier** : prospection/analyzer.py:150-173
- **Symptôme** : le domaine redirige vers une page Facebook qui répond 400 au robot. L'app affiche « Le site affiche une erreur (400) » au lieu de « renvoie vers un réseau social ».
- **Cause** : le code d'erreur est testé avant l'hôte final.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b131_facebook_refuse_le_robot`
- **Correction en Rust** : tester l'hôte final en premier.

<a id="b132"></a>

#### B132 — Des variantes d'adresse sont oubliées : un site qui répond est dit « Cassé »

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:268-273 (majuscules), 130 (http), 138-139 (accueil)
- **Symptôme** : « injoignable » ou « erreur 404 » dans quatre cas : adresse en majuscules (`http://WWW.Site.fr`), site qui ne répond qu'en `http://www.`, page morte sur l'adresse `www.` trouvée en variante, page morte en `/?p=12`.
- **Cause** : la variante est fabriquée par un remplacement sensible aux majuscules. Le repli http oublie `www.`. L'accueil est demandé à l'adresse d'origine, pas à celle qui a répondu.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b132_variantes` (4 cas)
- **Correction en Rust** : construire les variantes à partir de l'adresse découpée, et repartir de l'adresse qui a répondu.

<a id="b133"></a>

#### B133 — La comparaison des domaines se trompe

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:177 et 300-302
- **Symptôme** : `https://pâtisserie-martin.fr` reçoit « renvoie vers un autre domaine (xn--…) » sans aucune redirection. À l'inverse, `boulangerie.asso.fr` vers `garage.asso.fr` n'est pas signalé.
- **Cause** : l'adresse avec accents est comparée à sa forme punycode, et le domaine est réduit à ses deux dernières parties.
- **Reproduction** : tests `tests/audit/test_analyseur.py::test_b133_domaine_accentue` et `tests/audit/test_analyseur.py::test_b133_suffixe_a_deux_niveaux`
- **Correction en Rust** : comparer en punycode, avec la Public Suffix List.

<a id="b134"></a>

#### B134 — Un seul octet invalide fait lire toute la page dans le mauvais alphabet

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:295-296
- **Symptôme** : une page UTF-8 annoncée par sa balise `meta` est lue en hp-roman8, japonais ou autre. L'app reproche alors l'absence de mentions légales et ne voit plus le `© 2015`.
- **Cause** : sans encodage dans l'en-tête, le Python devine à partir des octets et écarte UTF-8 dès qu'un octet est faux.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b134_encodage_de_la_balise_meta`
- **Correction en Rust** : suivre l'ordre des navigateurs (en-tête, BOM, balise `meta`, puis UTF-8, puis windows-1252) et remplacer les octets invalides.

<a id="b135"></a>

#### B135 — La taille de page annoncée est fausse

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:259-260
- **Symptôme** : une page de 1,9 Mo est « très lourde (1 Mo de code) ». Une page de 8 Mo est annoncée à 3 Mo.
- **Cause** : arrondi à l'entier inférieur, et lecture coupée à 3 Mo sans le dire.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b135_taille_annoncee`
- **Correction en Rust** : une décimale (« 1,9 Mo »), et « plus de 3 Mo » quand la lecture est coupée.

<a id="b136"></a>

#### B136 — Rien ne limite la durée d'analyse d'un site

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:286-294
- **Symptôme** : un serveur qui envoie sa page au compte-gouttes, ou une adresse de webradio, bloque la tâche pendant plusieurs minutes ou plus. « Annuler » n'agit qu'après.
- **Cause** : le délai de 15 s s'applique entre deux paquets, pas au total. Le type de contenu n'est contrôlé qu'après le téléchargement.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b136_reponse_au_goutte_a_goutte`
- **Correction en Rust** : limite sur la durée totale, contrôle du type dès les en-têtes, et annulation pendant la lecture.

<a id="b137"></a>

#### B137 — Une donnée OSM peut faire appeler une adresse du réseau local

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:103-117 et 287
- **Symptôme** : invisible. Un site OSM en `http://192.168.1.1/…` ou `http://127.0.0.1:…`, ou une redirection vers ces adresses, fait envoyer une requête GET à la box ou à un service du poste.
- **Cause** : aucune vérification de l'adresse, alors que n'importe qui peut modifier OSM. Portée limitée : GET seulement, et la réponse ne revient pas à l'auteur.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b137_adresse_locale`
- **Correction en Rust** : refuser les adresses locales et privées après résolution DNS, à chaque redirection. Option réservée aux tests pour 127.0.0.1.

<a id="b138"></a>

#### B138 — Une redirection par balise `meta refresh` n'est pas suivie

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:286-297
- **Symptôme** : un vieux site dont l'accueil renvoie vers `/fr/` est noté sur une page vide : 40/100 en HTTPS et 7 reproches faux.
- **Cause** : seules les redirections HTTP sont suivies.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b138_meta_refresh`
- **Correction en Rust** : suivre la balise si son délai est de 5 s au plus, 3 fois au plus.

<a id="b139"></a>

#### B139 — « Domaine à vendre » n'est pas reconnu quand l'accent est écrit `&agrave;`

- **Gravité** : mineur
- **Fichier** : prospection/analyzer.py:168 et 175
- **Symptôme** : une page « Ce nom de domaine est à vendre » est notée « Faible », 45/100, avec des reproches sur le téléphone et le contact.
- **Cause** : la phrase est cherchée dans le code brut, où l'accent est une entité HTML.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b139_domaine_a_vendre_avec_entites`
- **Correction en Rust** : la même que pour B45, chercher dans le texte visible.

<a id="b140"></a>

#### B140 — La raison est coupée au milieu d'un mot

- **Gravité** : mineur
- **Fichier** : prospection/priority.py:63-86
- **Symptôme** : la colonne « Pourquoi » affiche « Site faible (65/100) : pas de HTTPS, Aucun lien vers les mentions légales : e ».
- **Cause** : six phrases de l'analyseur n'ont pas de libellé court (mentions légales, contact, carte du restaurant, page lourde, page non web, adresse invalide). Les 40 premiers caractères sont alors recopiés. Les mentions légales valent 10 points, donc arrivent souvent en deuxième place.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b140_raison_coupee`
- **Correction en Rust** : un libellé par règle (liste dans docs/spec/priority.md).

<a id="b141"></a>

#### B141 — Un lien mort dans OSM est résumé en « domaine expiré »

- **Gravité** : mineur
- **Fichier** : prospection/priority.py:63-84
- **Symptôme** : la raison dit « domaine expiré » alors que le site répond. La fiche d'appel (static/extras.js) fait la même confusion.
- **Cause** : le texte `n'existe plus` figure dans les deux phrases, « une page qui n'existe plus » et « l'adresse du site n'existe plus ».
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b141_lien_mort`
- **Correction en Rust** : se fonder sur un code de règle, pas sur un morceau de phrase.

<a id="b142"></a>

#### B142 — Un site qui redirige vers Facebook donne « Aucun site trouvé dans OSM »

- **Gravité** : mineur
- **Fichier** : prospection/priority.py:29-32
- **Symptôme** : la raison contredit le problème affiché (« renvoie vers un réseau social »), et la priorité a 5 points de moins qu'une page Facebook indiquée directement.
- **Cause** : seul le champ `social` est regardé. Il reste vide quand la redirection est découverte à l'analyse.
- **Reproduction** : test `tests/audit/test_analyseur.py::test_b142_redirection_reseau_social`
- **Correction en Rust** : traiter ce cas comme `social` : base 75, « Pas de site, seulement une page sur les réseaux sociaux ».

<a id="b143"></a>

#### B143 — La même ville écrite avec une autre casse devient une deuxième zone

- **Gravité** : mineur
- **Fichier** : prospection/db.py:222
- **Symptôme** : « Saint-Étienne » et « saint-étienne » apparaissent séparément dans le filtre « Zone ». Un commerce fermé, rattaché à la première écriture, n'est pas repéré par une recherche faite avec la seconde.
- **Cause** : le nom de zone est stocké tel que tapé, alors que le cache de géocodage ignore la casse.
- **Reproduction** : test `tests/audit/test_base.py::test_b143_casse_de_la_zone`. Vu aussi sous un autre angle : `tests/audit/test_recherche.py::test_b143_casse_de_la_zone`
- **Correction en Rust** : comparer les zones sans tenir compte de la casse, garder la première écriture pour l'affichage, fusionner les doublons existants.

<a id="b144"></a>

#### B144 — Réduire le rayon de quartier marque disparus les commerces plus éloignés

- **Gravité** : mineur (le réglage `rayon_quartier_m` n'est modifiable que dans config.json)
- **Fichier** : prospection/jobs.py:122, prospection/db.py:233
- **Symptôme** : rayon ramené de 1000 à 300 m, même quartier : les commerces situés entre les deux passent en « disparus ».
- **Cause** : `mark_gone` compare au nom de la zone, sans savoir que son emprise a changé.
- **Reproduction** : test `tests/audit/test_base.py::test_b144_rayon_reduit`
- **Correction en Rust** : ne juger disparus que les commerces situés dans l'emprise réellement interrogée.

<a id="b145"></a>

#### B145 — Le compteur « emails du jour » change de jour à minuit UTC

- **Gravité** : mineur
- **Fichier** : prospection/db.py:463
- **Symptôme** : en France, la limite de 40 emails repart à zéro à 1 h ou 2 h du matin, pas à minuit. À 0 h 30, les envois de la veille comptent encore.
- **Cause** : comparaison des 10 premiers caractères de `sent_at` (UTC) avec la date UTC.
- **Reproduction** : test `tests/audit/test_base.py::test_b145_emails_du_jour_en_heure_locale` (sauté sur un poste réglé en UTC). Vu aussi sous un autre angle : `tests/audit/test_emails.py::test_b145_jour_francais`
- **Correction en Rust** : calculer le début du jour à l'heure du poste, le convertir en UTC, puis compter à partir de cet instant.

<a id="b146"></a>

#### B146 — La fiche d'un commerce lit la base sans le verrou commun

- **Gravité** : mineur (il faut deux ouvertures de fiche au même instant)
- **Fichier** : prospection/web.py:208 (même défaut dans maintenance.py:61 et emails.py:391)
- **Symptôme** : zones vides ou mélangées dans une fiche, ou erreur 500, de temps en temps.
- **Cause** : `db.conn.execute(…)` est appelé directement. Deux threads partagent alors la même requête préparée. Mesuré avec 6 lecteurs pendant 6 s : 50 à 60 réponses fausses et environ 20 erreurs (`IndexError`, `InterfaceError: bad parameter or other API misuse`) sur 11 500 lectures. Avec un seul lecteur : aucune erreur.
- **Reproduction** : test `tests/audit/test_base.py::test_b146_connexion_partagee_sous_verrou` (détecte l'utilisation simultanée de la connexion, sans dépendre du hasard)
- **Correction en Rust** : aucun accès à la connexion hors du module de base ; un verrou ou un groupe de connexions.

<a id="b147"></a>

#### B147 — « À relancer (7 jours) » compte des commerces à ne pas relancer

- **Gravité** : mineur
- **Fichier** : prospection/db.py:390
- **Symptôme** : le tableau de bord annonce 3 relances, le filtre « À relancer (7 j) » en montre 1.
- **Cause** : le compteur inclut les commerces disparus, les enseignes et ceux au statut « Ne pas contacter ».
- **Reproduction** : test `tests/audit/test_base.py::test_b147_relances_du_tableau_de_bord`
- **Correction en Rust** : utiliser la même requête que le filtre, avec ses valeurs par défaut.

<a id="b148"></a>

#### B148 — La date de dernière synchronisation n'avance pas si rien n'a changé

- **Gravité** : mineur
- **Fichier** : prospection/db.py:392
- **Symptôme** : le tableau de bord affiche « Données Notion relues à la dernière synchronisation : 5 janvier » juste après une synchro faite en mars.
- **Cause** : la date est le maximum de `notion_synced_at`, écrit seulement quand une fiche est créée ou modifiée.
- **Reproduction** : test `tests/audit/test_base.py::test_b148_date_de_derniere_synchro`
- **Correction en Rust** : enregistrer la date de chaque lecture réussie de Notion.

<a id="b149"></a>

#### B149 — Le nombre affiché à côté d'une zone compte les commerces disparus

- **Gravité** : mineur
- **Fichier** : prospection/db.py:371
- **Symptôme** : le filtre annonce « Testville 2 », la liste montre 1 commerce. Les catégories, elles, excluent bien les disparus.
- **Cause** : la requête compte les lignes de `business_zones` sans regarder `gone`.
- **Reproduction** : test `tests/audit/test_base.py::test_b149_compteur_de_zone`
- **Correction en Rust** : joindre `businesses` et ne compter que `gone=0`.

<a id="b150"></a>

#### B150 — La couverture reconstruite au démarrage prétend que toutes les catégories sont connues

- **Gravité** : mineur (il faut une base sans aucune couverture : ancienne version, ou poste qui n'a servi qu'à la tâche hebdomadaire, et des catégories limitées)
- **Fichier** : prospection/db.py:157
- **Symptôme** : seuls les restaurants d'une ville ont été cherchés. Après un redémarrage, l'aperçu « Boulangerie » annonce 0 commerce sans interroger OpenStreetMap.
- **Cause** : `_seed_coverage` écrit `["*"]` (tout) pour chaque zone connue, sans lire les catégories de la recherche.
- **Reproduction** : test `tests/audit/test_base.py::test_b150_couverture_initiale_limitee_aux_categories_cherchees`. Vu aussi sous un autre angle : `tests/audit/test_recherche.py::test_b150_ancienne_recherche_partielle`
- **Correction en Rust** : reprendre les catégories dans `searches.groups`, ou ne pas créer de couverture pour les anciennes zones.

<a id="b151"></a>

#### B151 — Le tri par nom place les noms accentués après Z

- **Gravité** : mineur
- **Fichier** : prospection/queries.py:9 et 110
- **Symptôme** : tri par « Commerce » croissant : « Zorba », puis « Épicerie du Marché ». La Tournée terrain, triée par nom, a le même défaut.
- **Cause** : `COLLATE NOCASE` compare les octets des lettres accentuées.
- **Reproduction** : test `tests/audit/test_base.py::test_b151_tri_par_nom_et_accents`
- **Correction en Rust** : trier sur le nom sans accents et en minuscules (noms et catégories).

<a id="b152"></a>

#### B152 — Les caractères % et _ servent de jokers dans la recherche

- **Gravité** : mineur
- **Fichier** : prospection/queries.py:62
- **Symptôme** : chercher « 100% » donne aussi « Les 1001 Fleurs ». Chercher « _ » donne tout.
- **Cause** : le texte est placé dans un motif `LIKE` sans échapper ces caractères.
- **Reproduction** : test `tests/audit/test_base.py::test_b152_pourcent_et_souligne`
- **Correction en Rust** : échapper `%`, `_` et le caractère d'échappement, avec `LIKE … ESCAPE`.

<a id="b153"></a>

#### B153 — Les fiches Notion en erreur pendant la tâche hebdo ne laissent aucune trace

- **Gravité** : mineur
- **Fichier** : prospection/maintenance.py:112
- **Symptôme** : des fiches ne sont pas envoyées, mais la tâche finit avec le code 0 et le journal ne dit que « x créés, y mis à jour ».
- **Cause** : `res['errors']` n'est ni journalisé ni compté.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b153_erreurs_de_synchro_signalees`
- **Correction en Rust** : journaliser chaque erreur et renvoyer le code 1.

<a id="b154"></a>

#### B154 — Le journal perd les erreurs quand deux processus l'ont ouvert

- **Gravité** : mineur
- **Fichier** : prospection/maintenance.py:26
- **Symptôme** : quand `app.log` atteint 1 Mo et qu'un autre processus de l'app est ouvert, plus rien n'est écrit et les anciens journaux disparaissent.
- **Cause** : Windows refuse de renommer un fichier ouvert ailleurs. Chaque message relance la rotation, qui décale et supprime `app.log.1` à `.3` avant d'échouer.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b154_rotation_a_deux_processus` (messages perdus ; la perte des anciens fichiers a été observée à part)
- **Correction en Rust** : un fichier par processus (`app.log`, `hebdo.log`), et continuer à écrire si la rotation échoue.

<a id="b155"></a>

#### B155 — Les messages de Windows sont illisibles

- **Gravité** : mineur
- **Fichier** : prospection/maintenance.py:148
- **Symptôme** : « Windows a refusé de créer la tâche : Erreur : AccŠs refus‚. »
- **Cause** : la sortie de `schtasks` est en page de codes OEM (850), lue en cp1252.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b155_message_lisible` (sortie OEM simulée)
- **Correction en Rust** : passer par l'API Task Scheduler, ou décoder avec `GetOEMCP`.

<a id="b156"></a>

#### B156 — Une fenêtre noire peut s'ouvrir à chaque lecture de l'état de la tâche

- **Gravité** : mineur
- **Fichier** : prospection/maintenance.py:132 et 148
- **Symptôme** : une console clignote à l'ouverture des Réglages et au lancement du diagnostic.
- **Cause** : `schtasks` est lancé sans `CREATE_NO_WINDOW` par une app sans console. Le clignotement lui-même n'a pas été vu : l'exe n'a pas été lancé.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b156_sans_console` (options de lancement)
- **Correction en Rust** : `CREATE_NO_WINDOW`, ou l'API Task Scheduler.

<a id="b157"></a>

#### B157 — Deux enregistrements simultanés : l'un des réglages est perdu

- **Gravité** : mineur
- **Fichier** : prospection/config.py:71 et 104
- **Symptôme** : rare. Un réglage enregistré revient à son ancienne valeur, par exemple l'identifiant de la base Notion.
- **Cause** : lecture, modification puis écriture sans verrou, alors que le serveur a 8 threads et que la tâche hebdo est un autre processus.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b157_ecritures_simultanees`
- **Correction en Rust** : un verrou dans le processus et un verrou de fichier entre processus.

<a id="b158"></a>

#### B158 — Un guillemet au début ou à la fin d'une valeur du .env est supprimé

- **Gravité** : mineur
- **Fichier** : prospection/config.py:97
- **Symptôme** : un mot de passe SMTP qui finit par `'` ou `"` est enregistré, puis refusé par le serveur.
- **Cause** : la lecture retire tous les guillemets aux deux bouts, même non appariés. L'écriture ne les protège pas.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b158_guillemets`
- **Correction en Rust** : n'enlever qu'une paire identique, et entourer de guillemets à l'écriture quand il le faut.

<a id="b159"></a>

#### B159 — Un saut de ligne dans un champ des Réglages écrit une autre clé du .env

- **Gravité** : mineur
- **Fichier** : prospection/config.py:110, prospection/web.py:363
- **Symptôme** : une valeur collée avec une tabulation verticale ou U+2028 est coupée. Une valeur fabriquée peut changer une autre clé : le champ « adresse de test » peut couper le mode test sans la confirmation « DESACTIVER ».
- **Cause** : la route n'enlève que `\n`, alors que la lecture (`splitlines`) coupe aussi sur `\r`, `\x0b`, `\x0c`, `\x1c` à `\x1e`, `\x85`, U+2028 et U+2029. `write_env_value` ne vérifie rien. La dernière occurrence d'une clé l'emporte.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b159_saut_de_ligne_dans_une_valeur`. Vu aussi sous un autre angle : `tests/audit/test_emails.py::test_b159_retour_chariot_dans_un_reglage`
- **Correction en Rust** : refuser les caractères de contrôle et les séparateurs de ligne dans `write_env_value`. Ne couper le `.env` que sur `\n` et `\r\n`.

<a id="b160"></a>

#### B160 — L'adresse d'une page Notion avec « #bloc » donne l'identifiant du bloc

- **Gravité** : mineur
- **Fichier** : prospection/config.py:125
- **Symptôme** : avec un lien copié vers un bloc, l'app enregistre l'identifiant du bloc au lieu de celui de la page.
- **Cause** : seul ce qui suit `?` est retiré, puis le dernier identifiant trouvé est gardé.
- **Reproduction** : test `tests/audit/test_systeme.py::test_b160_identifiant_notion_avec_ancre`
- **Correction en Rust** : retirer aussi le fragment `#…`.

<a id="b161"></a>

#### B161 — La carte peut montrer un ancien filtre

- **Gravité** : mineur
- **Fichier** : static/app.js:295, static/app.js:332
- **Symptôme** : si la réponse d'un ancien filtre arrive après la nouvelle, la carte affiche d'autres commerces que le tableau.
- **Cause** : le tableau vérifie que sa réponse est la plus récente (`refreshSeq`), pas la carte.
- **Reproduction** : test `tests/audit/test_front.py::test_b161_carte_et_reponse_tardive`
- **Correction en Rust** : même garde pour `/api/points`, ou une seule réponse pour le tableau et la carte.

<a id="b162"></a>

#### B162 — Les fiches refusées par Notion après une recherche ne sont pas signalées

- **Gravité** : mineur
- **Fichier** : static/app.js:151
- **Symptôme** : 3 fiches sur 3 refusées → « Recherche terminée. … Notion : 0 fiches créées, 0 mises à jour. ».
- **Cause** : le champ `notion.errors` est renvoyé par le serveur mais jamais lu.
- **Reproduction** : test `tests/audit/test_front.py::test_b162_erreurs_notion_apres_recherche`
- **Correction en Rust** : ajouter « , 3 en erreur » et le détail.

<a id="b163"></a>

#### B163 — Le nom saisi dans Réglages n'arrive pas dans la fiche d'appel

- **Gravité** : mineur
- **Fichier** : templates/index.html:359, static/extras.js:32
- **Symptôme** : après avoir enregistré son nom, la fiche dit encore « Bonjour, [votre prénom] de … » jusqu'au redémarrage.
- **Cause** : le nom est écrit dans la page au chargement (`window.APP.sender`) et jamais mis à jour.
- **Reproduction** : test `tests/audit/test_front.py::test_b163_nom_enregistre_puis_fiche`
- **Correction en Rust** : mettre à jour cette valeur après l'enregistrement, ou la lire dans `/api/state`.

<a id="b164"></a>

#### B164 — Le rayon de recherche est lu dans la fiche d'appel

- **Gravité** : mineur
- **Fichier** : static/extras.js:35, static/app.js:425
- **Symptôme** : « Nous créons des sites web pour les commerces de Place Jacquard, Saint-Étienne (500 m). ». Le « (500 m) » part aussi dans la recherche Google (lecture du code).
- **Cause** : le nom de zone enregistré contient le rayon.
- **Reproduction** : test `tests/audit/test_front.py::test_b164_rayon_dans_la_fiche`
- **Correction en Rust** : garder le lieu et le rayon dans deux champs.

<a id="b165"></a>

#### B165 — « Réanalyser le site » remplace la fiche ouverte entre-temps

- **Gravité** : mineur
- **Fichier** : static/app.js:464
- **Symptôme** : on réanalyse Alpha, on ouvre Beta, on tape une note : à la fin de l'analyse, la fiche Alpha remplace Beta et la note est perdue. Si le panneau était fermé, il se rouvre (même code).
- **Cause** : la fin de l'analyse rouvre toujours la fiche, sans regarder ce qui est affiché.
- **Reproduction** : test `tests/audit/test_front.py::test_b165_reanalyse_lente`
- **Correction en Rust** : ne rafraîchir la fiche que si elle est encore ouverte sur ce commerce.

<a id="b166"></a>

#### B166 — « Régénérer » reste bloqué sur « Rédaction… » après une erreur

- **Gravité** : mineur
- **Fichier** : static/emails.js:95, static/emails.js:99
- **Symptôme** : l'erreur s'affiche, le bouton redevient cliquable mais garde le texte « Rédaction… ».
- **Cause** : le texte du bouton n'est pas remis.
- **Reproduction** : test `tests/audit/test_front.py::test_b166_regenerer_en_erreur`
- **Correction en Rust** : remettre « Régénérer » dans tous les cas.

<a id="b167"></a>

#### B167 — Le message d'annulation cite un bouton qui n'existe pas

- **Gravité** : mineur
- **Fichier** : static/app.js:157
- **Symptôme** : « Le bouton « Reprendre l'analyse » permet de continuer plus tard. », mais ce bouton n'existe pas. La reprise se fait par les boutons de zone du bandeau « Reprendre pour : ».
- **Cause** : le texte ne correspond pas à l'écran.
- **Reproduction** : test `tests/audit/test_front.py::test_b167_bouton_reprendre`
- **Correction en Rust** : « Pour continuer plus tard, choisissez une zone dans le bandeau « Reprendre pour ». »

<a id="b168"></a>

#### B168 — La liste ouverte n'est pas rechargée à la fin d'une tâche

- **Gravité** : mineur
- **Fichier** : static/app.js:147, static/app.js:155, static/app.js:165
- **Symptôme** : si l'onglet Résultats est affiché quand la recherche finit, les nouveaux commerces n'apparaissent pas tant qu'on n'a pas changé d'onglet ou de filtre.
- **Cause** : la fin de tâche marque les données comme périmées, mais ne recharge pas l'écran visible.
- **Reproduction** : test `tests/audit/test_front.py::test_b168_resultats_ouverts_pendant_la_tache`
- **Correction en Rust** : recharger la liste, sans toucher aux filtres, si l'onglet est visible.

<a id="b169"></a>

#### B169 — Rien n'indique que « Envoyer… » vérifie les brouillons

- **Gravité** : mineur
- **Fichier** : static/emails.js:102
- **Symptôme** : pendant la vérification, le bouton reste actif. Un double clic ouvre deux fenêtres de confirmation, et un texte corrigé à ce moment-là n'est pas celui qui part.
- **Cause** : ni le bouton ni les champs ne sont bloqués pendant l'enregistrement et le contrôle.
- **Reproduction** : tests `tests/audit/test_front.py::test_b169_double_clic_sur_envoyer` et `::test_b169_correction_pendant_la_verification`
- **Correction en Rust** : bouton « Vérification… » inactif et champs en lecture seule jusqu'à la fermeture de la fenêtre.

<a id="b170"></a>

#### B170 — La fiche d'un commerce ne s'ouvre qu'à la souris

- **Gravité** : mineur
- **Fichier** : static/app.js:308, static/app.js:366, templates/index.html:155
- **Symptôme** : au clavier, aucune ligne du tableau ne prend le focus : la fiche et la fiche d'appel sont inaccessibles. Les en-têtes de tri ont le même défaut (lecture du code).
- **Cause** : clics posés sur `<tr>` et `<th>`, sans bouton ni `tabindex`.
- **Reproduction** : test `tests/audit/test_front.py::test_b170_fiche_au_clavier`
- **Correction en Rust** : mettre le nom du commerce et les titres de colonne dans des `<button>`.

<a id="b171"></a>

#### B171 — Un jeu de filtres dont le nom contient deux espaces ne se charge pas

- **Gravité** : mineur
- **Fichier** : static/app.js:391
- **Symptôme** : « Restos  sans site » (deux espaces) est enregistré et listé, mais le choisir ne fait rien. Il ne peut pas non plus être supprimé (même recherche par nom).
- **Cause** : l'`<option>` n'a pas d'attribut `value` ; le navigateur réduit alors les espaces et le nom ne correspond plus.
- **Reproduction** : test `tests/audit/test_front.py::test_b171_nom_de_filtre`
- **Correction en Rust** : identifier un jeu par un numéro, et réduire les espaces à l'enregistrement.

<a id="b172"></a>

#### B172 — Une rédaction ou un envoi d'emails est annoncé comme une recherche

- **Gravité** : mineur
- **Fichier** : static/app.js:90
- **Symptôme** : si on recharge la page (ou ouvre une deuxième fenêtre) pendant un envoi, le menu affiche « Recherche : … ». Même chose pour un aperçu.
- **Cause** : « Recherche : » est le libellé de tous les types de tâche non prévus.
- **Reproduction** : test `tests/audit/test_front.py::test_b172_libelle_de_la_tache` (3 cas)
- **Correction en Rust** : un libellé par type (« Aperçu : », « Rédaction : », « Envoi : »).

<a id="b173"></a>

#### B173 — Enregistrer le potentiel abîme une valeur ou une note venue de Notion

- **Gravité** : mineur
- **Fichier** : static/extras.js:62, static/extras.js:64
- **Symptôme** : sans rien changer, « Enregistrer » colle les lignes d'une note (« Gérant intéresséRappeler mardi ») et vide un Potentiel ajouté à la main dans Notion (« Très fort »).
- **Cause** : champ d'une seule ligne, et liste limitée à Fort, Moyen, Faible.
- **Reproduction** : test `tests/audit/test_front.py::test_b173_enregistrer_sans_rien_changer` (2 cas)
- **Correction en Rust** : zone de texte sur plusieurs lignes, valeur inconnue gardée comme choix, et n'envoyer que ce qui a changé.

<a id="b174"></a>

#### B174 — Un lieu peut être validé alors qu'un autre est écrit

- **Gravité** : mineur
- **Fichier** : static/assistant.js:50, static/assistant.js:76
- **Symptôme** : on vérifie « Lyon », on tape « Marseille » pendant l'attente : l'écran valide « Lyon : zone de taille raisonnable. » avec « Marseille » dans le champ. L'aperçu partira sur Marseille, sans contrôle de taille.
- **Cause** : la réponse n'est pas comparée au texte présent dans le champ.
- **Reproduction** : test `tests/audit/test_front.py::test_b174_zone_changee_pendant_la_verification`
- **Correction en Rust** : ignorer la réponse si le champ a changé.

## Comportements douteux

Ce ne sont pas forcément des bugs. Chaque point demande une décision avant la version Rust.

### Analyse et priorité

- **D01** — **Page blanche.** Une réponse 200 vide est notée comme une page normale (40/100 en HTTPS). Une vraie page blanche est plutôt un site cassé. À trancher : la classer « Cassé » ?
- **D02** — **Erreur passagère.** Un seul 500 ou un seul délai dépassé donne « Cassé » et une priorité de 85 à 100. Faut-il un second essai avant de l'annoncer à un commerçant ?
- **D03** — **Sites qui bloquent les robots.** Seuls 401, 403, 429 et le 503 de Cloudflare sont reconnus. 405, 406 et 999 donnent « Cassé ». Une page d'attente anti-robot servie en 200 ou 202 est notée comme le vrai site. Faut-il élargir la liste ?
- **D04** — **Adresse OSM vers un PDF ou une image.** Le site est dit « Cassé », 0/100, priorité jusqu'à 100. C'est souvent la carte d'un restaurant dont le site marche. Essayer l'accueil, comme pour un 404 ?
- **D05** — **Certificat incomplet.** Une chaîne sans certificat intermédiaire est annoncée « invalide ou expiré : les navigateurs affichent un avertissement ». Chrome sait souvent la compléter. Non vérifiable hors ligne.
- **D06** — **Mots visibles.** « Nouvelle carte : coming soon ! » dans le texte d'un petit site complet le classe encore « Cassé », même après correction de B45. À l'inverse, « Page en construction » et « Site en cours de construction » ne sont pas reconnus. Le seuil de 1 500 caractères est-il le bon ?
- **D07** — **Lenteur.** La durée comprend le téléchargement et dépend de la connexion du poste, mais la phrase dit « pour répondre ». Les décimales ont un point (« 3.5 secondes »).
- **D08** — **Description courte.** Une description de 29 caractères donne « Pas de description », ce qui est inexact.
- **D09** — **Autre domaine.** -5 même si le commerce passe simplement de `.com` à `.fr`. Est-ce un vrai problème à lui signaler ?
- **D10** — **Hébergeurs gratuits.** Il manque par exemple `wixstudio.com`, `canalblog.com`, `sitew.fr` et `wifeo.com`. Liste à compléter ?
- **D11** — **Réseau social sans nom.** Pour X, YouTube, LinkedIn ou `www.fb.com`, la phrase devient « Nous n'avons trouvé qu'une page réseau social ».
- **D12** — **Début d'année.** Au 1er janvier, un site marqué « © » de l'avant-dernière année perd 5 points du jour au lendemain. Voulu ?
- **D13** — **HTML très mal fermé.** 5 000 liens jamais fermés prennent 6 s à lire, et le temps croît au carré. La limite de B136 doit aussi couvrir la lecture du HTML.
- **D14** — **Priorité et statut Notion.** Un commerce « Client », « Pas intéressé » ou « Ne pas contacter » garde sa priorité haute. Seuls les filtres de la liste l'écartent. Voulu ?

### Mises à jour, maintenance, réglages

- **D15** — **Tâche hebdo sur batterie.** À ma connaissance, une tâche créée par `schtasks /Create` ne démarre pas sur batterie, et l'interface dit seulement « si le PC est allumé ». Non vérifié pendant l'audit, qui n'a pas touché au planificateur du poste. À contrôler : `schtasks /Query /TN "Prospection commerces - mise a jour hebdo" /XML`, balise `DisallowStartIfOnBatteries`. Question : faut-il lancer sur batterie, et rattraper un lundi manqué (`StartWhenAvailable`) ?
- **D16** — **Variables d'environnement prioritaires.** `NOTION_TOKEN`, `NOTION_PARENT_PAGE_ID` et `ANTHROPIC_API_KEY` de Windows passent avant le `.env`. Une clé saisie dans les Réglages est alors ignorée sans avertissement, et l'usage peut être facturé à un autre compte. Question : garder cette priorité en Rust ? Je propose que non.
- **D17** — **Dossier non inscriptible (Program Files).** `ensure_user_files` ou la création de `data/` lève `PermissionError` avant l'ouverture du journal. Lu dans le code, non exécuté. Procédure : extraire le zip dans `C:\Program Files` et lancer l'exe sans droits d'administrateur. Question : garder les données à côté de l'exe, ou passer à `%LOCALAPPDATA%` ?
- **D18** — **Commentaire en fin de ligne dans le .env.** `SMTP_PORT=587 # Gmail` donne la valeur `587 # Gmail`, puis `int()` échoue dans `emails.settings()`. Question : gérer ces commentaires, sachant qu'un mot de passe peut contenir `#` ?
- **D19** — **`categories_defaut` vide par défaut.** Si la clé manque dans `config.json`, la tâche hebdo part avec une requête sans catégorie. Le fichier livré liste les 8 groupes. Question : vide doit-il vouloir dire « toutes » ? Je propose que oui.
- **D20** — **Catégories de la tâche hebdo.** Elle utilise toujours `categories_defaut`, pas les catégories choisies lors des recherches, et aucun écran ne le dit. Elle passe aussi outre `seuil_confirmation`.
- **D21** — **Cache d'une heure de `/api/update`.** Une erreur passagère est gardée une heure. Sans effet visible aujourd'hui, car le front n'interroge qu'au chargement.
- **D22** — **Réponse 200 non JSON de GitHub.** `check()` lit le JSON hors du `try` : la route répond 500. Peu probable en HTTPS.
- **D23** — **`find` du PATH.** Le script appelle `find` sans chemin. Si un `find` Unix passe avant celui de Windows, l'attente de la fermeture est sautée (observé depuis Git Bash). Le PATH normal de Windows n'a pas ce problème.
- **D24** — **`schtasks` trop lent ou absent dans `set_schedule`.** `TimeoutExpired` et `FileNotFoundError` ne sont pas gérées, donc la route répond 500.
- **D25** — **Tokens impossibles à effacer.** Dans les Réglages, un champ vide veut dire « ne pas changer ». Il faut modifier le `.env` à la main.

### Recherche et OpenStreetMap

- **D26** — **Réponse vide d'un serveur de secours.** Un 200 avec zéro élément marque tous les commerces de la zone « disparus » (vérifié en simulation). Un miroir sans index des zones (`area`) ou en retard sur OSM pourrait répondre ainsi ; ce n'est pas démontré pour les deux serveurs livrés. Question : refuser de marquer des disparus quand la réponse est vide, ou perd plus de la moitié des commerces connus ? Recommandé : oui.
- **D27** — **Cache de géocodage sans expiration.** Un mauvais résultat reste pour toujours, et « Actualiser » ne le refait pas. Question : expiration de 6 mois, ou bouton pour relocaliser ?
- **D28** — **Enseignes.** Un `operator:wikidata` suffit à classer « enseigne nationale », donc à exclure par défaut, un théâtre géré par une ville. À l'inverse, `brand=Vival` sans `brand:wikidata` n'est pas une enseigne. Question : quelle règle pour « enseigne nationale » ?
- **D29** — **Libellés de repli.** `shop=yes` donne « Boutique (yes) », `shop=no` est accepté comme boutique, et une valeur inconnue s'affiche en anglais. Question : retirer `no`, et n'afficher que « Boutique » pour `yes` ?
- **D30** — **Valeurs multiples.** `shop=bakery;pastry` n'est pas trouvé par le type « Boulangerie », et `amenity=restaurant;bar` n'est trouvé par aucune catégorie. Question : accepter les listes dans les filtres ?
- **D31** — **Types en double.** Caviste, Pharmacie et Dentiste figurent deux fois dans la même liste, pour deux tags différents. En cocher un seul oublie l'autre. Question : fusionner les tags sous un même choix ?
- **D32** — **Relation OSM sans surface.** Toute `relation` est traitée comme une zone. Pour une relation qui n'est pas un contour, la recherche donnerait 0 commerce sans explication.
- **D33** — **Annulation.** La requête abandonnée continue côté serveur. Une relance immédiate peut donc recevoir un 429.
- **D34** — **Durée maximale.** Si tous les serveurs acceptent la connexion sans répondre, une recherche de ville peut durer environ 17 minutes (3 serveurs × 2 tours × 170 s) avant le secours local.
- **D35** — **Villages.** Toute commune (rang 16) est annoncée comme « une ville entière : cela peut représenter des milliers de commerces ».
- **D36** — **En-tête du fichier osm.py.** Il annonce « une seule requête par recherche » et « 3 fois max ». Le code peut en envoyer 12, plus le comptage. La spécification suit le code.

### Base de données

- **D37** — **Cinq sauvegardes par ouverture, pas par jour.** Ouvrir l'app cinq fois dans la journée efface celles des jours d'avant. Une erreur vue le lendemain n'est plus rattrapable. Même effet si la base a été vidée. Question : garder une sauvegarde par jour sur une ou deux semaines ?
- **D38** — **Pagination pendant qu'une tâche tourne.** « Afficher 200 de plus » utilise `OFFSET`. Si les priorités changent entre deux pages, des commerces sont en double (50 sur 200 dans un essai où 50 priorités ont changé) et d'autres manquent. Question : recharger la liste quand la tâche se termine, ou paginer par dernière valeur vue ?
- **D39** — **Recherche enregistrée sans transaction.** L'enregistrement groupé peut être validé à moitié par un autre thread, et une erreur au milieu garde la première moitié (aucun `rollback` dans l'app). Vérifié, mais sans dégât visible aujourd'hui : les commerces enregistrés sont valides. À corriger en Rust avec une vraie transaction.
- **D40** — **`last_zone` ne remonte pas en arrière.** Si la dernière recherche terminée n'a gardé aucun commerce, Résultats s'ouvre sur toute la base. Voulu ?
- **D41** — **Dates Notion comparées comme des textes** (`email_sent_at`). Avec un autre décalage horaire, l'erreur possible est de quelques heures, pour une règle de 30 jours.

### Notion, synchronisation et tâches

- **D42** — **Identifiant OSM instable.** Quand un contributeur remplace le point d'un commerce par le contour du bâtiment, `node/1` devient `way/2`. L'app voit un disparu et un nouveau : seconde fiche « À contacter », même si l'ancienne dit « Ne pas contacter ».
  C'est la limite de la clé choisie, pas une erreur de code. Question : reconnaître un commerce déplacé (même nom à moins de 100 m, ou même téléphone, email ou site) et reprendre son statut ?
- **D43** — **Seuil de confirmation inutilisé.** `seuil_confirmation` (3000) ne sert que dans `search_job`. L'interface ne l'appelle qu'avec `confirmed: true` et la tâche hebdomadaire aussi : l'état « confirm » ne peut plus se produire. L'aperçu avertit au-delà de 500. Question : supprimer le réglage ou l'appliquer à l'assistant ?
- **D44** — **Reprise automatique trop large.** Après une fermeture en pleine recherche, l'app analyse tous les sites en attente de toutes les zones, dont ceux d'une recherche annulée exprès, et n'envoie pas à Notion comme l'utilisateur l'avait demandé. Question : reprendre seulement la recherche interrompue, avec ses options ?
- **D45** — **Potentiel hors connexion.** Avec une fiche connue et Notion injoignable, la saisie est refusée après 15 s (« Potentiel non enregistré »), alors que le mécanisme d'attente existe. Même refus, définitif, si la fiche est à la corbeille. Question : garder en attente ?
- **D46** — **Attente inutile après le cinquième essai** : 16 à 17 s sur un 5xx, un `Retry-After` entier sur un 429, avant d'afficher l'erreur. Une réponse 200 illisible est prise pour `{}` : si cela arrivait sur la lecture de la base, toutes les fiches seraient recréées. Je n'ai pas trouvé de cas réel.
- **D47** — **Limite de 3 requêtes par seconde** : elle vaut par intégration. Trois postes avec le même jeton font jusqu'à 8,6 requêtes/s, plus celles des routes web. Le 429 régule, mais cinq 429 de suite sur un commerce le mettent en erreur.
- **D48** — **`elapsed`** continue d'augmenter après la fin : en rouvrant l'app, une recherche finie sans site à analyser affiche le temps écoulé depuis son départ.
- **D49** — **Enseignes analysées** : la recherche hebdomadaire et `search_job` analysent aussi les sites des enseignes nationales, que l'app juge sans intérêt et n'envoie pas à Notion.

### Emails

- **D50** — **Les emails de test usent les brouillons.** Après un envoi en mode test, les brouillons passent à « envoyé ». Pour l'envoi réel, il faut repayer la rédaction et tout relire. À trancher : garder le brouillon disponible après un test ?
- **D51** — **Les emails de test ne comptent pas dans le plafond réel.** Ils partent pourtant de la même adresse Gmail. À trancher : les compter ?
- **D52** — **Les avertissements ne bloquent rien.** Un brouillon signalé « affirme que le commerce n'a pas de site » part sans confirmation de plus. Certaines formulations échappent au contrôle (« votre commerce n'a pas de site »). À trancher : bloquer certaines règles ?
- **D53** — **L'adresse est figée à la préparation.** Si l'adresse du commerce est corrigée ensuite, l'ancienne reçoit l'email. À trancher : reprendre l'adresse actuelle, ou signaler la différence ?
- **D54** — **Coût estimé.** L'estimation compte 600 tokens de sortie. Selon la documentation Claude API embarquée dans Claude Code (novembre 2026), Haiku 5.5 réfléchit par défaut et ces tokens sont facturés. Écart non mesuré.
- **D55** — **Textes contradictoires.** L'interface et `.env.example` disent que chacun envoie depuis son propre compte ; LISEZ-MOI dit que les trois partagent la même adresse Gmail. À trancher : quel est le bon ?
- **D56** — **Pas de pause après un échec.** Une adresse refusée est suivie aussitôt de l'email suivant, alors que la confirmation annonce un espacement. À trancher : garder la pause dans tous les cas (recommandé) ?

### Serveur local et lancement

- **D57** — **GET coûteux déclenchables par une autre page.** `/api/diagnostic`, `/api/settings`, `/api/update` et `/api/weekly` interrogent Notion, Overpass, GitHub ou `schtasks`. Une page étrangère peut les appeler en boucle sans lire la réponse (vu dans un vrai navigateur). Le serveur n'a que 8 fils.
- **D58** — **Aucun jeton contre les autres programmes du PC.** Une requête sans `Origin` est acceptée. Tout programme ou autre session Windows du poste peut piloter l'app. Habituel pour une app locale, mais elle détient un mot de passe SMTP.
- **D59** — **`Origin` : schéma ignoré, casse non.** `https://` passe, `HTTP://LOCALHOST` est refusé. Sans effet connu.
- **D60** — **Un corps JSON illisible vaut `{}`.** Sur `/api/sync`, cela lance une synchro complète.
- **D61** — **`max_results` négatif** : -1 retire le dernier commerce et annonce « au-delà du maximum : 6 » pour 5 commerces.
- **D62** — **`pmin: 0` en nombre devient 90** dans `/api/emails/prepare`, alors que `"0"` reste 0. L'interface envoie du texte.
- **D63** — **`synchro_auto_apres_recherche` est enregistré même si la recherche est refusée** (409).
- **D64** — **`problems` est toujours vide dans `/api/businesses`** : la colonne n'est pas lue. Seules la fiche et l'export la donnent.
- **D65** — **Coupures sans message** : zone à 150 caractères, coordonnées à 200, objet d'email à 150, tournée à 400 commerces (annoncée dans la page).
- **D66** — **`charset=utf-8` en double** dans l'en-tête de l'export. Sans effet connu.
- **D67** — **`--navigateur` est ignoré si l'app est déjà ouverte** : la fenêtre native s'ouvre quand même.
- **D68** — **`running_instance` plante** si un autre programme répond une liste JSON sur `/api/ping`. Très improbable.
- **D69** — **Port déjà pris sur `0.0.0.0` par un autre programme** : jugé libre par `free_port`.
- **D70** — **`wait_ready` n'annonce pas l'échec** : passé 20 s, une fenêtre vide s'ouvre.
- **D71** — **Le ping de démarrage passe par `requests`**, qui suit les réglages de proxy du système. Un proxy sans exception pour 127.0.0.1 pourrait gêner ; non testé.

### Interface

- **D72** — **Données envoyées à Claude.** L'onglet Emails dit « Claude ne reçoit que le nom, la catégorie, la zone et la liste des problèmes ». L'état du site part aussi. Compléter la phrase ?
- **D73** — **Tournée avec le filtre « A un téléphone ».** Toujours 0 commerce, car la tournée ne garde que ceux sans téléphone (mesuré). Le titre imprimé ne dit pas « sans téléphone ». Ignorer ce filtre, ou prévenir ?
- **D74** — **Tournée coupée à 400.** Les 400 premiers par ordre alphabétique, sans dire combien manquent. Trier par priorité ?
- **D75** — **Durée d'envoi.** Deux arrondis vers le haut : « environ 2 min » pour un seul email. Calculer sur n − 1 attentes ?
- **D76** — **Recherche de type.** Sensible aux accents : « hotel » ne trouve pas « Hôtel ». Ignorer les accents ?
- **D77** — **Dates.** « Relancer le » est affiché au format 2026-01-05. Les autres dates n'ont pas d'année : ambigu pour un historique de plus d'un an.
- **D78** — **Panne du serveur local.** Le message est celui du navigateur, en anglais (« Failed to fetch »). Les refus 403 et 415 donnent « Erreur 403 » et « Erreur 415 ».
- **D79** — **Tableau de bord.** « État des sites (tous les commerces locaux) » ne compte ni les disparus ni les enseignes. Corriger le titre ?
- **D80** — **Filtre Catégorie « (vide) ».** Il est proposé si une catégorie est vide, mais la valeur envoyée est vide, donc sans effet (lecture du code).
- **D81** — **Aperçu après rechargement.** Un aperçu lancé avant le rechargement n'a plus de bouton « Annuler » tant qu'on ne reclique pas sur « Voir l'aperçu » (lecture du code).
- **D82** — **Tuiles OpenStreetMap.** L'attribution de la tournée n'a pas de lien vers la licence, et l'adresse `{s}.tile…` est une ancienne forme. À comparer avec la politique d'usage d'OSM, que je n'ai pas pu relire (hors ligne).
- **D83** — **Clic sur une ligne pendant le chargement de la carte.** `zoomToShowLayer` est appelé avant l'affichage de la fiche ; s'il échoue, la fiche ne s'ouvre pas. Non vérifié : il faut le vrai Leaflet.

## Non vérifié

- **Services réels.** Aucun test n'appelle Notion, Claude, Gmail, GitHub, Nominatim ni Overpass. Leurs réponses sont simulées d'après leur documentation : la limite de Notion pour un texte avec emojis et le comportement de Gmail avec un destinataire vide restent à observer.
- **B01.** Le changement d'adresse DNS a été simulé sur le même port. Les navigateurs récents peuvent demander une autorisation avant qu'un site public accède au réseau local ; cet effet n'a pas été mesuré.
- **B03.** L'enchaînement complet jusqu'à l'installation n'a pas été joué dans un navigateur, seulement ses requêtes.
- **B02.** Le nom brut arrive bien à Leaflet. L'exécution a été vue avec un Leaflet simulé, pas avec le vrai.
- **B72.** Le fichier CSV n'a pas été ouvert dans Excel.
- **B78.** La vraie mise en veille du PC n'a pas été testée ; elle est simulée par un saut d'horloge.
- **Interface.** Les scripts tournent dans node avec un DOM réduit : la mise en page et l'accessibilité au lecteur d'écran ne sont pas testées.
