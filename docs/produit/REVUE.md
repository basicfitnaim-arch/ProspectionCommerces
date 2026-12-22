# Revue produit

Faite le 21 décembre 2026, avant la réécriture. Critère de jugement : le nombre de rendez-vous, et d'abord un diagnostic juste. Les choix qui en découlent sont dans [DECISIONS.md](DECISIONS.md).

## 1. En bref

- **Un « Site non trouvé » sur trois avait un site** dans l'échantillon vérifié à la main (10 sur 30). L'app dit seulement qu'OpenStreetMap n'a pas de lien.
- **Moins d'une phrase sur deux peut être dite telle quelle** au commerçant sur les sites « Faible » : 20 exactes sur 44.
- **« Cassé » est fiable** : 9 sur 10. Le dixième est une grande marque dont le site marche.
- **La priorité ne trie rien** : 43 % des indépendants ont 80 ou plus. Le potentiel, lui, n'a jamais été rempli (0 sur 14 318).
- **Le frein suivant est le contact** : 55 % des indépendants n'ont ni téléphone ni email. Ceux-là ne se démarchent qu'en visite.
- **Personne ne sait combien de rendez-vous l'app a donnés** : aucun résultat d'appel n'est enregistré. Il y a 555 fiches dans Notion, dont 2 « Contacté ».

## 2. Les chiffres

Base de test : copie de la base de l'équipe, 9 recherches du 7 au 23 novembre 2026, sur Lyon et Saint-Étienne.

### Contact et site

| | Tous | Indépendants |
|---|---|---|
| Commerces | 14 318 | 12 011 |
| Avec téléphone | | 5 251 (43,7 %) |
| Avec email | | 1 634 (13,6 %) |
| Avec téléphone ou email | | 5 377 (44,8 %) |
| Avec site dans OSM | | 4 445 (37,0 %) |
| Sans site dans OSM | 8 413 | 7 566 (63,0 %) |
| Sans site, avec téléphone | | 1 848 (15,4 %) |
| Sans site, avec email | | 240 (2,0 %) |

L'email ne peut donc pas être le canal principal : il touche 2 % des commerces sans site. Le téléphone et la visite comptent bien plus.

### États de site

| État | Tous | Indépendants | Score moyen |
|---|---|---|---|
| Site non trouvé | 8 413 | 7 566 | |
| Pas encore analysé | 5 430 | 4 042 | |
| Correct | 419 | 351 | 92 |
| Cassé | 35 | 33 | |
| Faible | 15 | 15 | 49 |
| Non vérifiable | 6 | 4 | |

L'analyse, à un site toutes les quelques secondes, n'a traité que 475 sites sur 5 900 : c'est la lenteur, plus que le manque de prospects, qui limite les « Cassé » et les « Faible ». Sur les sites analysés, 1 sur 10 est cassé ou faible.

### Priorité et potentiel

| Priorité des indépendants | Commerces |
|---|---|
| 90 à 100 | 354 |
| 80 à 89 | 4 776 |
| 70 à 79 | 112 |
| 60 à 69 | 5 530 |
| moins de 60 | 1 239 |

## 3. Le diagnostic est-il juste ?

### 30 commerces « Site non trouvé »

Tirage au hasard (15 avec téléphone, 15 sans), recherche sur le web puis lecture de la page.

| Résultat | Nombre |
|---|---|
| A son propre site, ou la page de son réseau | 10 |
| Seulement une fiche sur une plateforme (annuaire, réservation, livraison) | 5 |
| Seulement un réseau social | 1 |
| Rien trouvé | 14 |

La recherche à la main en a d'abord trouvé 6. Une recherche automatique (paragraphe suivant) en a trouvé 4 de plus. « Rien trouvé » reste incertain : pour la moitié, on n'a même pas pu confirmer que le commerce existe encore. Sur 30 tirages, la vraie proportion peut aller de 19 à 51 % : l'ordre de grandeur est sûr, pas le chiffre.

### Trouver le site sans service payant

Idée testée : essayer le domaine de l'email, le site d'un commerce du même nom, puis le nom suivi de `.fr` et `.com`. On ne garde que les pages qui prouvent qu'il s'agit du bon commerce.

| Essai | Résultat |
|---|---|
| 150 commerces dont le site est connu | Le vrai domaine est deviné pour 82, confirmé par le contenu pour 61 |
| Erreurs : l'app aurait retenu un autre domaine que le vrai | 0 sur 27 comparés |
| 298 commerces « Site non trouvé » | 23 sites proposés (8 %), en moins d'une minute |
| Ces 23, relus à la main | 19 à 20 semblent bons, 2 faux certains (même nom, autre activité ou autre ville) |

Deux leçons :
- **La preuve doit être forte.** Le téléphone ou l'adresse dans la page ne s'est jamais trompé. Le nom et la ville seuls se sont trompés au moins 2 fois sur 22. Sans preuve du tout, la plupart des domaines devinés appartiennent à quelqu'un d'autre.
- **Trop de requêtes DNS à la fois donnent de faux « domaine inconnu ».** Le même essai, trop chargé, trouvait deux à cinq fois moins de sites. L'app ne doit jamais annoncer un domaine mort sur une seule réponse.

L'écart entre 10 sur 30 et 23 sur 298 n'est pas expliqué par la méthode seule. À retenir : **au moins 8 %**, et sans doute plus.

### 10 sites « Faible », 44 phrases

| Verdict | Phrases |
|---|---|
| Exacte | 20 |
| Trompeuse (vraie, mais fausse une fois dite) | 13 |
| Fausse | 6 |
| N'est plus vraie | 5 |

| Règle | Ce qui ne va pas |
|---|---|
| Pas de HTTPS | L'app n'essaie pas `https://`. Deux sites sur quatre y répondent très bien |
| « © 2012 : plus mis à jour depuis 14 ans » | C'est l'année du gabarit. Un site en « © 2018 » peut être à jour |
| Accueil presque sans texte | Le JavaScript n'est pas exécuté : un blog riche est dit vide |
| Certificat, titre, description, mobile | Écrits même quand le domaine n'a plus de site : le vrai problème est « le site a disparu » |
| Ni carte ni réservation | Une pizzeria a deux pages de prix dans son menu |
| Seulement une page Facebook | L'adresse est un vrai site hébergé chez une plateforme, dont le nom finit par « eatbu.com » |
| Téléphone cliquable, mentions légales, mobile, version de jQuery | Exactes à chaque fois |

Deux de ces dix commerces ont en fait un bon site à une autre adresse, ou sont une franchise.

### 10 sites « Cassé »

9 exacts, 1 faux. Les causes réelles : domaine expiré (3), certificat ou serveur en panne (3), page « site introuvable » de l'hébergeur (3). Le faux est un 404 passager ou réservé aux robots. Un second essai, avec et sans `www`, l'aurait évité.

## 4. Outils comparables

| | Vendasta Snapshot | Insites | Pharow (France) | D7 Lead Finder |
|---|---|---|---|---|
| Ce que ça fait | Audit de présence en ligne envoyé au prospect | Trouve et audite des commerces, rapports à la marque de l'agence | Base d'entreprises françaises avec dirigeants, emails et mobiles | Listes de commerces par métier et ville |
| Prix vu le 21/12/2026 | 99 à 1 419 $ par mois | Sur devis | 105 à 329 € HT par mois | Non affiché [à vérifier] |
| Ce qui nous manque | Rapport au nom du commerce, suivi des relances | Rapport à montrer, comparaison avec des concurrents | Nom du dirigeant | Repérage de ceux qui paient déjà de la publicité |

Ce qu'on en retient, par effet probable sur les rendez-vous :
1. un constat d'une page, au nom du commerce, à montrer ou à laisser ;
2. le suivi de chaque appel, avec une date de rappel ;
3. le nom de la personne à demander.

Aucun de ces outils ne publie de taux de rendez-vous. L'ordre est donc une hypothèse. Sources : [Vendasta](https://www.vendasta.com/partners/snapshot/), [ses prix](https://vendasta.com/pricing), [Insites](https://www.insites.com/), [Pharow](https://www.pharow.com/), [ses prix](https://www.pharow.com/tarifs), [D7 Lead Finder](https://www.d7leadfinder.com/).

## 5. Revue de chaque fonction

| Fonction | Verdict | Pourquoi |
|---|---|---|
| Recherche | Garder, changer la source | L'assistant en quatre questions avec aperçu marche bien. Les commerces viennent d'un fichier régional sur le poste (EXIGENCES, OSM-5) |
| Analyse | Garder, corriger | Le score classe bien (Correct 92, Faible 49), mais les phrases doivent être sûres |
| Site non trouvé | **Remplacer** | Une absence de lien devient une vraie recherche de site, puis une vérification par l'utilisateur |
| Priorité, potentiel | **Simplifier** | Une seule notion visible, calculée et expliquée, que l'utilisateur peut corriger |
| Fiche d'appel | Garder, compléter | Elle s'arrête au moment utile : il manque le résultat de l'appel et le commerce suivant |
| Tournée terrain | Garder, intégrer | Seul moyen de toucher 55 % des indépendants. Une page à part n'a plus de sens sans serveur local |
| Carte | Garder | Sert à choisir une rue |
| Emails | Garder, durcir | 2 % des commerces sans site. Le risque de dire faux y est le plus grand, car l'écrit reste |
| Notion | Garder en option | L'équipe s'en sert. Le suivi doit exister sans lui (EXIGENCES, OPT-3) |
| Tableau de bord | Garder, recentrer | Il doit commencer par les rendez-vous |
| Mise à jour du lundi | **Remplacer** | La tâche Windows échoue en silence (batterie, chemin déplacé) et n'existe pas sur macOS |
| Mettre à jour les colonnes Notion | **Remplacer** | L'utilisateur n'a pas à savoir qu'il manque une colonne : la synchro le voit et demande |
| Diagnostic | Garder, local | Ne s'envoie à personne (EXIGENCES, ANO-5) |
| Mises à jour de l'app | Remplacer | Module de Tauri, signature vérifiée, à la demande |
| Export CSV | Garder | Ajouter la source OpenStreetMap |

## 6. Ajouts, du plus utile au moins utile pour les rendez-vous

Coût : S (moins d'un jour), M (quelques jours), L (plus d'une semaine), pour une personne.

| # | Ajout | Ce que ça change | Preuve | Coût | Il faut | Risques | Version |
|---|---|---|---|---|---|---|---|
| 1 | Recherche du vrai site | Moins d'appels gênants, et des sites de plus à analyser | 23 sites sur 298, 0 erreur quand le téléphone est dans la page | M | Rien | Lire la page d'accueil d'un tiers qui porte le même nom | 1 |
| 2 | Vérifier en un clic, et bloquer l'email avant | « Pas de site » n'est jamais écrit sans que quelqu'un ait regardé | 10 sur 30 | S | Rien | Un clic de plus par commerce | 1 |
| 3 | Phrases sûres | Le commerçant ne peut pas démentir | 24 phrases douteuses sur 44 | M | Rien | Moins de problèmes listés | 1 |
| 4 | Potentiel calculé | On sait qui appeler ce matin | Fort 389, Moyen 1 663, Faible 9 959, au lieu de 5 130 « priorités hautes » | S | Rien | Règle à ajuster à l'usage | 1 |
| 5 | Résultat d'appel, rappel, rendez-vous | Plus de rappel oublié, et le seul chiffre qui compte est enfin mesuré | 2 « Contacté » sur 555 fiches | M | Rien | Aucun | 1 |
| 6 | Constat à imprimer | Une preuve à montrer en visite | Fait par Vendasta et Insites | S | Rien | N'y mettre que du sûr | 1 |
| 7 | Vos offres selon l'état du site | La bonne proposition au bon commerce | 3 offres au moins vendues par l'équipe | S | Remplir 4 lignes | Aucun | 1 |
| 8 | Vitesse mobile mesurée par Google | Un chiffre incontestable | La lenteur est estimée depuis le poste | S | Une clé Google gratuite | Quota et conditions à relire | 1, en option |
| 9 | Nouveaux commerces de la zone | Un commerce qui ouvre a besoin de tout | Date de première vue déjà en base | S | Rien | OSM est en retard sur les ouvertures | 1 |
| 10 | Ouvertures récentes par SIRENE | Presque toutes les créations, avec leur date | API ouverte, sans clé, 7 appels par seconde | M | Rien | Ni téléphone ni email, beaucoup d'adresses de domicile, diffusion partielle | Plus tard |
| 11 | Email de relance | Une seconde chance | Aucune mesure | M | SMTP | Contredit la règle des 30 jours, risque de spam | Plus tard |
| 12 | Lecture des réponses et des STOP | Moins de saisie | Traitées à la main | L | Accès IMAP | Accès à toute la boîte | Plus tard |
| 13 | Fiche Google du commerce | Avis, photos, site | `websiteUri` à 20 $ les 1 000 fiches, 1 000 gratuites par mois | M | Compte Google avec facturation | Conservation des données interdite | Plus tard |
| 14 | Recherche web automatique | Trouverait les sites aux noms imprévisibles | Brave : 5 $ les 1 000 requêtes, 5 $ offerts par mois | M | Carte bancaire | Conditions non lues | Plus tard |

## 7. Règles et conditions vérifiées

Pages lues le 21 décembre 2026. « Non vérifié » veut dire que la page officielle n'a pas pu être lue.

**Appeler un professionnel.** Depuis le 11 août 2026, appeler un consommateur demande son accord préalable. Pour un professionnel, la CNIL retient l'intérêt légitime si l'appel est en rapport avec sa profession. Dans tous les cas, il faut dire qui appelle et permettre de refuser la suite ([CNIL](https://cnil.fr/fr/prospection-commerciale-par-telephone-hors-automate-dappel-quelles-sont-les-regles)). [Service-Public](https://entreprendre.service-public.gouv.fr/actualites/A18384?lang=fr) ne parle pas du cas entre professionnels. Non vérifié : le texte du Code de la consommation et la fiche de la DGCCRF.

**Écrire à un professionnel.** Pas d'accord préalable si le message concerne sa profession, s'il est informé et s'il peut s'opposer simplement. Une adresse générique comme contact@ n'est pas soumise à ces principes ([CNIL](https://www.cnil.fr/fr/la-prospection-commerciale-par-courrier-electronique)). Non vérifié : l'article L34-5, que Legifrance refuse d'afficher.

**Gmail.** 500 messages par jour pour un compte gratuit ([aide Google](https://support.google.com/mail/answer/22839)). Les règles des gros expéditeurs commencent à 5 000 par jour ; le taux de spam doit rester sous 0,1 % ([règles](https://support.google.com/a/answer/81126)).

**PageSpeed Insights.** L'API se lit avec une clé personnelle ([documentation](https://developers.google.com/speed/docs/insights/v5/get-started)). Les données de visiteurs réels vont en disparaître : ne pas s'appuyer dessus. Non vérifié : le quota (25 000 par jour selon des sites tiers) et les règles de conservation.

**SIRENE.** L'[API Recherche d'entreprises](https://www.data.gouv.fr/dataservices/672cf684c3488a0c533f7094) est ouverte, sans clé, à 7 appels par seconde. La [base complète](https://www.data.gouv.fr/fr/datasets/base-sirene-des-entreprises-et-de-leurs-etablissements-siren-siret/) pèse 2,7 Go compressée.

**Google Places.** [Prix](https://developers.google.com/maps/billing-and-pricing/pricing) et [règles de conservation](https://developers.google.com/maps/documentation/places/web-service/policies) : seul l'identifiant du lieu se garde sans limite.

**Brave Search.** [Prix](https://api-dashboard.search.brave.com/documentation/pricing). Conditions non lues.

**Geofabrik.** Gratuit, licence ODbL. Son [robots.txt](https://download.geofabrik.de/robots.txt) écarte les robots des fichiers régionaux. L'accord reste à demander avant la sortie.

**Nominatim et tuiles.** [Une requête par seconde pour toute l'app](https://operations.osmfoundation.org/policies/nominatim/), pas de recherche pendant la frappe. [Tuiles](https://operations.osmfoundation.org/policies/tiles/) : cache de 7 jours, pas de téléchargement en avance.

## 8. Limites de cette revue

- Deux villes seulement, et des échantillons de 10 à 30 : les tendances sont nettes, les pourcentages non.
- Les verdicts sur les phrases viennent d'une lecture par des sous-agents, relue ici sans tout refaire.
- Aucune donnée de rendez-vous n'existe : le classement des ajouts est un raisonnement, pas une mesure. L'ajout 5 permettra de le vérifier.
