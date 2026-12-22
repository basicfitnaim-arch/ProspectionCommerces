# Écarts avec les maquettes

Ce que le front de `front/` fait autrement que `design/maquettes/`, et pourquoi. Relevé le 21 décembre 2026 sur les captures de `docs/design/captures/`, faites par `node tests/app/captures.mjs` avec des données simulées.

Quand la maquette et [DECISIONS.md](../produit/DECISIONS.md) se contredisent, DECISIONS.md l'emporte.

## Voulus

| Écran | Maquette | App | Raison |
|---|---|---|---|
| Premier lancement | 5 étapes | 6 étapes : identité, ville, offres, Claude, emails, Notion | L'assistant demande ce que vous vendez. Le contact pour OpenStreetMap est avec la ville, car la recherche d'un lieu en a besoin. |
| Recherche | Rayon de 0,5 à 10 km | De 200 m à 5 km | Le cœur limite le rayon à 5 km (`crates/core/src/recherche.rs`). Un curseur plus long mentirait. |
| Recherche | Interrupteur « Les plus proches d'abord » | Pas d'interrupteur, une phrase sous le maximum | Le cœur garde toujours les plus proches du centre. |
| Recherche | Des types cochés au départ | Aucun type coché | L'app ne choisit pas à la place de l'utilisateur. « Voir l'aperçu » attend un type. |
| Résultats | Toutes les colonnes, fiche ouverte | Catégorie, adresse et score masqués entre 1280 et 1640 px quand la fiche est ouverte, « Tournée terrain » et « Exporter en CSV » réduits à leur icône | À 1280 px, il reste 590 px pour le tableau : tout était coupé. Les colonnes masquées sont dans la fiche. |
| Résultats | Un halo coloré en permanence | Halo seulement quand une fiche est ouverte | La maquette a toujours une fiche ouverte. Sans fiche, le halo faisait une tache grise. |
| Tournée terrain | Une liste à imprimer | « Noter la visite » à l'écran sur chaque commerce, et un choix « Sans téléphone » ou « Tous » | Les visites se notent dans l'app (DECISIONS.md, décision 9 et P6). |
| Emails | Une seule sélection | Fort potentiel, filtres de Résultats ou commerces à relancer, et un modèle sans clé Claude | L'app doit marcher sans clé, et une relance suit d'autres règles qu'un premier email. |
| Emails | Pas de saisie de refus | Un champ « Réponses STOP » avant l'envoi | L'app ne lit pas la boîte de réception. |
| Tableau de bord | Commence par les statuts | Commence par les rendez-vous, puis les contacts par rendez-vous, les appels, les visites et les emails | DECISIONS.md : le rendez-vous est la mesure qui compte. |
| Notion | « 8 sur 8 » colonnes reconnues | Le nombre de colonnes absentes et leur nom | C'est ce qu'il faut savoir pour agir. |
| Réglages | « Exporter toute la base » | Absent | Résultats exporte déjà en CSV ce qui est filtré. |
| Réglages | Mises à jour de l'app installées seules | Recherche au clic seulement | EXIGENCES.md, ANO-2 : la page des versions n'est contactée que si l'utilisateur le demande. |
| Résultats et Recherche | Une seule mise en page | Sous 1200 px, la colonne Téléphone s'élargit et Adresse se resserre. Sous 1180 px, l'aperçu passe à 320 px | Les numéros étaient coupés, et le choix du type de zone passait sous l'aperçu. |
| Thème sombre | Texte secondaire `#a3a3a8` partout, halo d'état à pleine force | `#b8b8bd` sur les fonds gris clair (contrôles segmentés, étiquette « Test »), halo d'état à 40 % | Le contraste descendait à 3,6:1. Il est à 5 sur les contrôles segmentés et l'étiquette « Test », et à 4,48 pour « Cassé » dans la fiche. |
| Impression de la tournée | Plan à la taille de l'écran | Plan de 182 x 90 mm, cadré à cette taille avant l'impression | Plus de la moitié des commerces sortait du papier. |
| Partout | 1 284 commerces | 27 commerces, 15 000 dans l'état `long` | Les compteurs des captures sont calculés sur les données simulées. |

## À revoir

- **Fenêtre de moins de 1280 px** : la fiche passe par-dessus le tableau et cache les boutons de droite. La taille minimale est 1100 x 700. Le tableau et Recherche ont été vérifiés à 1100 x 700, sans capture.
- **Filtres enregistrés** : quand il y en a beaucoup, la ligne est coupée à droite, sans moyen de la faire défiler à la souris.
- **Halo de la fiche** : son bord se voit à la hauteur de l'en-tête du tableau, entre le tableau et la fiche.
- **Assistant** : la carte change de hauteur d'une étape à l'autre, sans animation.
- **Messages** : ils passent devant tout. Pendant quelques secondes, ils peuvent cacher « Appliquer » dans Filtres.
- **Notion en erreur** : « Comptage… » reste affiché si la base locale ne répond pas.
