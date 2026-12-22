# Plan de la réécriture en Rust

Écrit le 21 décembre 2026. Les choix techniques et leurs raisons sont dans [DECISIONS.md](DECISIONS.md).

## Structure

```
Cargo.toml              espace de travail
crates/core/            toute la logique, sans Tauri ni bureau
crates/app/             fenêtre Tauri, une commande par ancienne route
crates/controle/        contrôle du paquet (secrets, identifiants, fichiers en trop)
front/                  interface Svelte (étape 4). Celle de l'étape 3, front-actuel/, est dans l'historique git
```

`crates/core` expose une seule porte d'entrée, `commandes`. Elle reçoit un nom et des paramètres typés, et rend du JSON. La fenêtre Tauri l'appelle aujourd'hui, un serveur web pourra l'appeler plus tard.

## Des modules Python aux modules Rust

| Python | Rust (`crates/core/src`) | Ce qui change |
|---|---|---|
| `config` | `reglages.rs`, `secrets.rs`, `chemins.rs` | Réglages typés, écriture atomique, clés dans le trousseau du système |
| `db` | `base/` | WAL, migrations versionnées, vraies transactions, une connexion pour lire et une pour écrire |
| `queries` | `base/filtres.rs` | Recherche sans accents ni casse, filtres sur le suivi local |
| `categories` | `categories.rs` | Catégorie déduite du tag principal, filtres évalués sur le poste |
| `osm` | `osm/lieux.rs`, `osm/convertir.rs`, `osm/overpass.rs` | Nominatim avec cache et contour réel, Overpass seulement avec un serveur personnel |
| (nouveau) | `osm/regions.rs`, `osm/pbf.rs` | Fichier régional de Geofabrik, lu sur le poste |
| `assistant` | `recherche.rs` | Critères, aperçu et recherche partent du même ensemble |
| `analyzer` | `analyse/` | Deux essais, phrases sûres, détection des pages en JavaScript |
| (nouveau) | `trouver_site.rs` | Recherche du site d'un commerce (P1) |
| `priority` | `priorite.rs`, `potentiel.rs` | Priorité identique, potentiel calculé (P5) |
| `jobs` | `taches.rs` | Tâches tokio, annulation en moins d'une seconde, analyses en parallèle |
| (nouveau) | `suivi.rs` | Statuts, rappels, résultats d'appel, rendez-vous (P6) |
| (nouveau) | `fiche.rs` | Fiche d'appel, offres et constat (P7, P10) |
| `notion`, `sync` | `notion/` | Notion devient une copie du suivi local |
| `emails` | `emails/` | Modèle local, tout serveur SMTP, désinscription, liste d'exclusion |
| `maintenance` | `diagnostic.rs`, `hebdo.rs` | Plus de tâche Windows, journal masqué |
| `updater` | `miseajour.rs` et le module officiel de Tauri | Signature vérifiée, plus de script `.bat` |
| `web` | `commandes.rs`, puis `crates/app` | Plus de serveur local ni de port |
| `app` | `crates/app` | Une seule fenêtre, fermeture propre |

## Bibliothèques

| Besoin | Choix |
|---|---|
| Fenêtre | Tauri 2.13, modules officiels `updater`, `dialog`, `opener`, `single-instance` |
| Base | `rusqlite`, SQLite inclus |
| Réseau | `tokio`, `reqwest` avec rustls et le magasin de certificats du système |
| Page HTML | `scraper` (html5ever, temps linéaire), `encoding_rs` |
| Fichier régional | `osmpbf` |
| Emails | `lettre` |
| Clés | `keyring` |

## Phases

Un commit par phase. Chaque phase finit avec `cargo fmt --check`, `clippy -D warnings` et `cargo test`.

| Phase | Contenu |
|---|---|
| 3.1 | Plan, socle : base, réglages, secrets, catégories, filtres, import |
| 3.2 | Analyse des sites, recherche du site, priorité, potentiel. Parité avec Python |
| 3.3 | OpenStreetMap : lieux, régions, recherche, aperçu |
| 3.4 | Suivi, fiche d'appel, Notion, emails |
| 3.5 | Tâches, commandes, diagnostic, mise à jour hebdomadaire |
| 3.6 | App Tauri et front actuel adapté |
| 3.7 | Contrôle du paquet, mises à jour signées, GitHub Actions, mode d'emploi |
| 3.8 | Mesures, captures, suivi des bugs et des exigences |

## Tests

- **Parité** : `crates/core/tests/parite_*.rs` relisent `tests/fixtures/`. Un cas sans décision contraire doit donner exactement la sortie de Python. Les cas changés par une décision sont listés dans le test, avec le code de la décision et leur propre valeur.
- **Bugs** : chaque test porte l'identifiant du bug dans son nom (`b04_…`). [BUGS-SUIVI.md](BUGS-SUIVI.md) les recense.
- **Services** : Nominatim, Geofabrik, Notion, Claude, SMTP et les sites sont simulés sur `127.0.0.1`. Aucun test ne sort du poste.
