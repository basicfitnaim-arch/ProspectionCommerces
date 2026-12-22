# Vitesse : ancienne app et nouvelle app

Mesures des 21 et 22 décembre 2026 sur le même poste (Windows 11, 16 cœurs), nouvelle app compilée en version livrée.

| Mesure | Ancienne app (Python) | Nouvelle app (Rust) | Objectif |
|---|---|---|---|
| Analyser 300 sites, serveur local à latence simulée | 607,3 s | 9,7 s (deux essais : 9,75 et 9,73) | |
| Première page des résultats, triée par priorité | 21,8 ms | 29,3 ms | moins de 30 ms |
| Recherche « boulangerie », triée par nom | 19,3 ms | 6,0 ms | moins de 30 ms |
| Sites cassés ou faibles avec téléphone | 0,5 ms | 4,0 ms | moins de 30 ms |
| Points de la carte | 26,2 ms | 22,0 ms | moins de 30 ms |
| Lancement jusqu'à la fenêtre utilisable (médiane de quatre) | 3,28 s | 0,57 s | moins de 1 s |
| Tout premier lancement sur un poste | 3,61 s | 1,88 s | |
| Taille de l'exe | 57 Mo (exe et `_internal`) | 16,9 Mo, installeur de 5,8 Mo | |

## À savoir

- **Le tout premier lancement dépasse 1 s** : WebView2 crée alors son profil.
- Lancement mesuré avec une base de 14 318 commerces, avant le retrait de l'import, sur un bureau Windows à part, pendant que le poste servait à autre chose.
- Les requêtes et l'analyse ont été mesurées avant la dernière passe de corrections, et pas refaites depuis.
- **Deux requêtes sont plus lentes qu'avant.** La première page triée par priorité est à la limite de l'objectif.
- Les requêtes sont mesurées sur une copie de la vraie base (14 318 commerces). Chaque valeur est une médiane.
- L'analyse des 300 sites a été mesurée avant l'ajout de la recherche d'une autre adresse pour les sites en panne. Les 300 sites simulés répondent tous : cette recherche ne s'y déclenche pas. Sur une vraie liste, chaque site en panne prend plus de temps qu'avant cet ajout.
- Lecture d'un fichier OpenStreetMap de 60 000 commerces : 2,2 s et 110 Mo de mémoire, en version de développement.

## Refaire les mesures

- Analyse : `tests/perf/analyse.mjs` pour la nouvelle app, `tests/perf/ancienne.py` pour l'ancienne.
- Lancement : `node tests/perf/demarrage.mjs nouvelle <exe> <dossier de données>`. Pour l'ancienne, donner l'exe d'une copie sans `.env`.
