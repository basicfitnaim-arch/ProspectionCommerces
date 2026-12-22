# Le cœur : `crates/core` et `crates/app`

Guide pour un Claude qui arrive sans contexte. Il dit où est chaque chose, comment ajouter une fonction, et ce qui casse sans prévenir.

- `crates/core` contient toute la logique. Il ne dépend pas de Tauri et se teste sans fenêtre.
- `crates/app` ouvre la fenêtre et passe les demandes. Pas de logique métier ici.
- Ce fichier explique. Les marches à suivre, demande par demande, sont dans [RECETTES.md](RECETTES.md).
- `docs/spec/` et `docs/audit/` décrivent l'**ancienne** app, écrite en Python. N'y cherche pas comment marche celle-ci.
- Les chemins sont relatifs à la racine du dépôt. Un chemin sans `crates/` est relatif à `crates/core/src/`.
- Les codes dans les commentaires (`B30`, `P1`, `D49`, `OSM-10`, `MAIL-3`) renvoient à `docs/audit/BUGS.md` (B et D), `docs/produit/DECISIONS.md` (P) et `docs/public/EXIGENCES.md` (les autres). Un code signale une règle voulue : lis-la avant de « simplifier ».

Sommaire : [trajet d'un clic](#1-le-trajet-dun-clic), [recette complète](#2-recette--ajouter-une-fonction), [modules](#3-carte-des-modules), [base](#4-base-sqlite), [réglages](#5-réglages), [secrets](#6-secrets), [tâches](#7-tâches-longues), [recherche](#8-déroulé-dune-recherche), [analyse](#9-analyse-dun-site), [trouver le site](#10-recherche-automatique-du-site), [potentiel](#11-potentiel), [suivi](#12-suivi), [emails](#13-emails), [Notion](#14-notion), [erreurs](#15-erreurs), [tests](#16-écrire-un-test), [fenêtre](#17-la-fenêtre-cratesapp), [pièges](#18-pièges-connus).

## 1. Le trajet d'un clic

```
composant Svelte (front/src/…)
  │  api.noterResultat(…)
  ▼
front/src/lib/api.ts            demander("noter_resultat", { osm_id, … })
  │  window.__TAURI__.core.invoke
  ▼
crates/app/src/coquille.rs      recevoir()
  │  traite lui-même 7 commandes de fenêtre, passe toutes les autres
  ▼
crates/core/src/commandes/mod.rs     executer(&app, nom, parametres)
  │  la macro table! trouve la fonction, lit les paramètres typés
  ▼
crates/core/src/commandes/suivi.rs   noter_resultat(app, a)
  ▼
crates/core/src/suivi.rs             noter(tx, &n)      règle métier
  ▼
crates/core/src/base/mod.rs          Base::ecrire       une transaction SQLite
  │
  └── retour : struct → JSON → promesse résolue dans api.ts
      erreur : { "code": "saisie", "error": "phrase en français" } → ErreurApp(message, code)
```

Une tâche longue ne rend que son numéro. La suite arrive par l'événement `tache` (partie 7).

À savoir :

- `front/src/lib/api.ts` est le seul fichier du front qui parle à Tauri.
- Les paramètres gardent leur nom tel quel, en `snake_case` : `osm_id`, pas `osmId`. Tauri ne les convertit pas ici, car `recevoir` lit le JSON brut.
- Le front ne peut pas appeler internet : la CSP de `crates/app/tauri.conf.json` l'interdit. Tout appel réseau se fait dans `crates/core`.
- Une nouvelle commande ne demande aucune permission Tauri. Ne touche pas à `crates/app/capabilities/principale.json`.

## 2. Recette : ajouter une fonction

Exemple complet, compilé et testé : épingler un commerce. Il touche toutes les couches.

**1. La colonne.** Crée `crates/core/src/base/schema_3.sql` :

```sql
-- Commerces que l'utilisateur veut garder en vue.
ALTER TABLE followups ADD COLUMN epingle INTEGER NOT NULL DEFAULT 0;
```

Ce que l'utilisateur choisit va dans `followups`, pas dans `businesses`. Quand OpenStreetMap change le numéro d'un commerce, `renommer` (`recherche.rs`) peut supprimer une ligne de `businesses` qui n'a pas de suivi : un choix rangé là serait perdu.

Ajoute le fichier à la fin de `MIGRATIONS`, dans `base/mod.rs` :

```rust
const MIGRATIONS: &[&str] = &[include_str!("schema_1.sql"), include_str!("schema_2.sql"), include_str!("schema_3.sql")];
```

**2. La lecture.** Trois endroits dans `base/commerces.rs` : le champ `pub epingle: bool` de `Commerce`, `f.epingle` dans `COLONNES`, et `epingle: l.get::<_, Option<bool>>("epingle")?.unwrap_or_default()` dans la fonction `commerce`. L'`Option` est obligatoire : un commerce peut ne pas avoir encore de ligne dans `followups`.

**3. La commande.** Dans `commandes/suivi.rs` :

```rust
#[derive(Deserialize)]
pub(super) struct Epingle {
    osm_id: String,
    oui: bool,
}

pub(super) async fn epingler(app: &Arc<App>, a: Epingle) -> Res<Detail> {
    app.base.ecrire(|tx| {
        commerces::exiger(tx, &a.osm_id)?;
        tx.execute(
            "INSERT INTO followups (osm_id, epingle, updated_at) VALUES (?1,?2,?3)
             ON CONFLICT(osm_id) DO UPDATE SET epingle=excluded.epingle",
            (&a.osm_id, a.oui, temps::maintenant()),
        )?;
        Ok(())
    })?;
    detail(app, &a.osm_id)
}
```

Une commande qui change un commerce rend sa fiche, `detail(...)` : l'écran a la fiche à jour sans second appel. `exiger` refuse un `osm_id` inconnu avant d'écrire. Un simple `UPDATE followups` ne changerait rien, sans erreur, pour un commerce encore sans suivi. `dirty=1` manque exprès : l'épingle ne part pas dans Notion. Imports à ajouter : `crate::base::commerces` et `crate::temps`.

Pour un champ de plus dans la fiche, une commande n'est pas nécessaire : `modifier_suivi` suffit ([RECETTES.md](RECETTES.md), recette 5).

**4. La table.** Ajoute `epingler` à la ligne `suivi:` de `table!`, dans `commandes/mod.rs`. Sans cela, l'app répond « Commande inconnue ».

**5. Le front.** Une méthode dans `front/src/lib/api.ts`, le champ dans `front/src/lib/types.ts`, et la commande dans `front/src/lib/simule.ts`, la version simulée qui sert à dessiner les écrans dans un navigateur. Puis le bouton : [RECETTES.md](RECETTES.md), recette 2.

**6. Un test** (partie 16), puis :

```
cargo fmt
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd front
npm run check
```

`cargo test -p prospection-core` suffit pendant le travail et ne demande pas de construire le front. L'espace de travail entier demande `front/dist`, donc `npm ci` puis `npm run build` dans `front/` d'abord : le front est inscrit dans l'exe.

Cas particuliers :

| Ce que tu ajoutes | À faire en plus |
|---|---|
| Une commande sans paramètre | Paramètre `_: Rien` |
| Une commande sur un commerce | Paramètre `a: UnCommerce` |
| Un travail de plus d'une seconde ou deux | Une tâche (partie 7) |
| Un nouveau service internet | Une ligne dans `qui_recoit_quoi` (`commandes/entretien.rs`), qui dit à l'utilisateur ce qui sort de son ordinateur. Son nom dans `APPELES` (`crates/core/tests/adresses.rs`) |
| Un simple lien vers un site | Son nom dans `CITES`, même fichier |
| Un changement de site, de contact ou de suivi | `potentiel::recalculer` dans la même transaction |
| Un champ de suivi à garder dans Notion | Partie 14 |

## 3. Carte des modules

### Socle

| Module | Rôle | Points d'entrée |
|---|---|---|
| `app.rs` | Assemble tout : base, réglages, secrets, réseau, tâches | `App::ouvrir`, `App::arreter`, `App::avertir`, `App::d_essai` |
| `commandes/` | Seule porte d'entrée de l'interface | `executer`, `NOMS`, `surveiller` |
| `base/mod.rs` | SQLite, migrations, sauvegardes | `Base::lire`, `Base::ecrire`, `meta`, `noter_meta` |
| `base/commerces.rs` | Lire et écrire un commerce | `Commerce`, `lire`, `exiger`, `choisir`, `enregistrer`, `changer_site` |
| `base/filtres.rs` | Filtres et tri, partagés par la liste, la carte, l'export, la tournée, les emails et Notion | `Filtres`, `page`, `commerces`, `identifiants`, `points` |
| `reglages.rs` | Réglages et leurs contrôles | `Reglages`, `Magasin::lire`, `Magasin::modifier` |
| `secrets.rs` | Clés dans le trousseau du système | `Cle`, `Secrets`, `Secret::reveler` |
| `taches.rs` | Une tâche longue à la fois | `Gestionnaire::lancer`, `Tache`, `Genre` |
| `reseau.rs` | Clients HTTP, DNS, politesse par hébergeur | `Reseau`, `Politesse::tour`, `cause` |
| `erreur.rs` | L'erreur unique | `Erreur`, `Res` |
| `journal.rs` | Journal sans clé ni adresse email | `info`, `erreur`, `masquer` |
| `chemins.rs` | Dossier des données, écriture sûre d'un fichier | `Chemins`, `ecrire_atomique` |
| `temps.rs`, `texte.rs`, `adresse.rs` | Dates, accents et pluriels, adresses postales | `maintenant`, `jours_depuis`, `plier`, `pluriel` |
| `essais.rs` | Serveur simulé pour les tests | `Serveur`, `Reponse`, `Requete` |

### Métier

| Module | Rôle | Points d'entrée |
|---|---|---|
| `deroule.rs` | Enchaîne recherche, sites, analyse et Notion | `rechercher`, `analyser`, `lancer_hebdomadaire` |
| `recherche.rs` | Trouve les commerces d'un lieu et les enregistre | `Criteres`, `rechercher`, `relancer`, `apercu`, `interrompues` |
| `osm/lieux.rs` | Lieu tapé vers coordonnées (Nominatim) | `chercher`, `connus`, `retenir` |
| `osm/regions.rs` | Fichiers régionaux de Geofabrik | `telecharger`, `annoncer`, `couverture` |
| `osm/pbf.rs` | Lit un fichier `.osm.pbf` | `lire`, `enregistrer` |
| `osm/overpass.rs` | Serveur Overpass personnel, facultatif | `chercher` |
| `osm/convertir.rs`, `osm/geometrie.rs`, `osm/refus.rs` | Objet OSM vers commerce, contours, attente après un refus | `convertir`, `Contour`, `noter`, `attente` |
| `categories/` | Types de commerces et étiquettes OSM (`tables.rs` se modifie à la main) | `Selection`, `classer`, `choix` |
| `trouver_site.rs` | Cherche le site d'un commerce qui n'en a pas | `lot`, `ailleurs`, `confirmer`, `ecarter`, `ajouter` |
| `analyse/` | Juge un site | `lot`, `un_seul`, `regles::juger` |
| `pagespeed.rs` | Vitesse mesurée par Google, à la demande | `mesurer_sur` |
| `potentiel.rs`, `priorite.rs` | Qui contacter d'abord | `recalculer`, `situation` |
| `suivi.rs` | Statuts, résultats d'appel, exclusions | `noter`, `annuler`, `modifier`, `exclure` |
| `fiche.rs` | Phrases à dire au commerçant, constat imprimable | `fiche`, `constats`, `constat` |
| `tableau.rs`, `tournee.rs`, `export.rs` | Tableau de bord, visites par rue, CSV | `calculer`, `preparer`, `csv` |
| `emails/` | Du choix des destinataires à l'envoi | `choix`, `preparation`, `controles`, `envoi` |
| `notion/` | Synchronisation facultative | `synchroniser`, `verifier` |
| `hebdo.rs` | Quand lancer la mise à jour hebdomadaire | `est_due` |
| `tuiles.rs`, `publie.rs` | Fond de carte gardé sur le disque, adresses par défaut signées | `Tuiles::lire`, `lire` |

## 4. Base SQLite

Tout passe par deux fonctions de `Base`. Elles sont synchrones : pas de `.await` à l'intérieur.

```rust
let nombre: i64 = app.base.lire(|c| Ok(c.query_row("SELECT count(*) FROM businesses", [], |l| l.get(0))?))?;
app.base.ecrire(|tx| suivi::modifier(tx, &osm_id, &changements))?;
```

- `lire` utilise une connexion en lecture seule.
- `ecrire` ouvre une transaction. Une erreur annule tout.
- **Jamais de `lire` dans un `lire`, ni d'`ecrire` dans un `ecrire`.** Chaque connexion est derrière un verrou simple : l'app se fige, sans message.
- Un `lire` dans un `ecrire` ne bloque pas, mais voit l'état d'avant la transaction. Dans un `ecrire`, lis avec `tx`.
- Une fonction qui prend `&Transaction` ou `&Connection` se combine avec les autres. Préfère cette forme à une fonction qui prend `&Base`.

### Tables

| Table | Contenu |
|---|---|
| `businesses` | Les commerces. Clé `osm_id`, par exemple `node/123` |
| `zones`, `business_zones` | Lieux cherchés, et lien avec les commerces |
| `followups` | Suivi de l'utilisateur. `dirty=1` : pas encore envoyé à Notion |
| `interactions` | Appels, visites, emails. Une ligne ne change plus, elle s'annule avec `annulee_le` |
| `notion_links` | Page Notion de chaque commerce, et dernières valeurs lues |
| `searches` | Historique des recherches |
| `geocode_cache` | Lieux déjà demandés à Nominatim |
| `regions`, `catalogue` | Régions téléchargées, et tous leurs commerces, même jamais cherchés |
| `email_drafts` | Brouillons et emails partis |
| `envois` | Un par message parti ou peut-être parti : sert à la limite du jour |
| `exclusions` | Adresses à ne plus contacter |
| `saved_filters`, `meta` | Filtres enregistrés, petites valeurs clé et valeur |
| `coverage` | Sans usage, gardée pour ne pas changer un schéma publié |

### Ajouter une migration

1. Crée `schema_N.sql` dans `crates/core/src/base/`, avec le numéro suivant.
2. Ajoute son `include_str!` à la fin de `MIGRATIONS`.

La version est dans `PRAGMA user_version`. Chaque script passe une fois, dans sa transaction. Deux règles :

- **Ne modifie jamais un `schema_*.sql` existant.** Les bases déjà installées ne le rejoueront pas : l'app marcherait chez toi et casserait chez les autres.
- Une nouvelle colonne est `NOT NULL DEFAULT …`, ou accepte le vide et se lit en `Option`. Les lignes existantes doivent rester lisibles.

Une base plus récente que l'app est refusée. Pour essayer une migration sans toucher à tes données, ouvre l'app sur un autre dossier avec la variable `PROSPECTION_DONNEES`.

### Une recherche ne doit pas écraser l'utilisateur

`commerces::enregistrer` réécrit un commerce à chaque recherche, mais seulement les colonnes citées dans son `ON CONFLICT`. Une colonne remplie par l'utilisateur ne doit pas y figurer. Le téléphone et l'email saisis à la main sont dans `phone_manuel` et `email_manuel`, qui l'emportent sur OpenStreetMap. Pour le site, c'est `website_source` : `osm`, `app` ou `manuel`.

### Sauvegardes

`App::sauvegarder` fait une copie par jour, cinq secondes après le démarrage, et en garde 14 dans `sauvegardes/`. Au démarrage, une base abîmée est mise de côté (`prospection-abimee-…`) et la dernière copie saine est reprise.

## 5. Réglages

`Reglages` (`reglages.rs`) est gardé dans `reglages.json`. Lire : `app.reglages.lire()`, qui rend une copie. Écrire : `app.reglages.modifier(|r| { …; Ok(()) })`, qui contrôle avant d'enregistrer.

Ajouter un réglage : [RECETTES.md](RECETTES.md), recette 1. Grâce à `#[serde(default)]`, un ancien fichier sans le nouveau champ reste lisible. Aucune commande à écrire : `enregistrer_reglages` reçoit seulement ce qui change, `{"changements": {"ville": "Lyon"}}`, et refuse un nom inconnu.

Pièges :

- **N'appelle jamais `app.reglages.lire()` dans la fonction donnée à `modifier`.** Même verrou : l'app se fige.
- **Ne durcis pas une règle existante sans réfléchir.** Un fichier qui ne passe plus `verifier()` est jugé abîmé au démarrage, et l'utilisateur perd ses réglages.
- Pas de vraie valeur personnelle dans les valeurs de départ : nom, ville, adresse, email restent vides. Un test le vérifie.
- Une tâche prend sa copie des réglages au départ. Un changement en route ne la touche pas. L'envoi d'emails fait exception : il s'arrête si le mode ou le serveur change.
- `mode_test` vaut `true` au départ. Le couper demande `"confirmation": "ENVOYER"`.

Le thème clair ou sombre n'est pas ici : il est dans le front, `front/src/lib/preferences.svelte.ts`.

## 6. Secrets

Les clés sont dans le Gestionnaire d'identification de Windows ou le Trousseau du Mac, jamais dans un fichier ni dans la base. Cinq clés, dans `secrets::Cle` : `Notion`, `Anthropic`, `Smtp`, `Overpass`, `PageSpeed`.

- `app.secrets.lire(Cle::Notion)` rend `Option<Secret>`. `present(cle)` suffit pour savoir si elle existe.
- `Secret` ne s'affiche pas : son `Debug` est masqué. `reveler()` ne s'appelle qu'au moment de parler au service.
- L'interface reçoit l'état d'une clé (`absent`, `enregistre`, `en_memoire`), jamais sa valeur. Ne change pas cela.
- Sans trousseau disponible, la clé reste en mémoire jusqu'à la fermeture.
- Après un changement, `app.journal.proteger(app.secrets.valeurs())` retire les clés du journal. `enregistrer_cle` le fait déjà.

Ajouter une clé : [RECETTES.md](RECETTES.md), recette 11, étape 4. Ne renomme pas une valeur de `nom()` : c'est le nom de l'entrée Windows, la clé déjà enregistrée serait perdue.

## 7. Tâches longues

Une seule tâche tourne à la fois. Une seconde reçoit `Erreur::Occupe`.

```rust
pub(super) async fn verifier_tout(app: &Arc<App>, _: Rien) -> Res<u64> {
    // Les refus se disent ici, avant de prendre la place.
    let ids = app.base.lire(|c| filtres::identifiants(c, &Filtres::default()))?;
    let app_ = app.clone();
    app.taches.lancer(Genre::Pending, |t| async move {
        t.phase("analyse");
        for (n, id) in ids.iter().enumerate() {
            t.progres(n, ids.len());
            t.ou_annuler(analyse::un_seul(&app_.base, &app_.reseau, &app_.reglages.lire(), id)).await??;
        }
        t.resultat("verifies", ids.len());
        t.noter("Vérification terminée.");
        Ok(())
    })
}
```

| Méthode de `Tache` | Effet |
|---|---|
| `phase("…")` | Nouvelle étape, remet l'avancement à zéro |
| `progres(fait, total)` | Avancement. `total` à 0 : inconnu |
| `dire("…")` | Message du moment, non gardé |
| `noter("…")` | Ligne gardée dans le compte rendu |
| `resultat("cle", valeur)` | Donnée rendue à l'interface |
| `continuer()?` | S'arrête ici si l'utilisateur a annulé |
| `ou_annuler(futur).await?` | Attend, ou s'arrête dès l'annulation |
| `dormir(duree).await?` | Pause qui s'interrompt |

Cet exemple suppose les imports `Genre`, `filtres` et `Filtres`. L'annulation doit agir en moins d'une seconde. Tout appel réseau d'une tâche passe donc par `ou_annuler`. Il rend un résultat dans un résultat, d'où le `await??`.

`crates/app/src/main.rs` (`demarrer`) envoie l'état à l'interface par l'événement `tache`, dix fois par seconde au plus. L'interface l'écoute avec `suivre("tache", …)`. L'objet reçu est `Instantane` : `id`, `kind`, `status` (`running`, `done`, `cancelled`, `error`), `phase`, `message`, `code`, `done`, `total`, `log`, `result`. Un échec se lit donc dans `status`, `message` et `code`, pas dans la promesse de la commande.

Ajouter un genre : [RECETTES.md](RECETTES.md), recette 13. Il touche aussi quatre fichiers du front.

## 8. Déroulé d'une recherche

Commande `chercher`, dans `commandes/recherche.rs`. Tâche `Search`.

1. Contrôles : types de commerces valables, Notion prêt si `auto_notion`.
2. Si `telecharger` vaut vrai, `deroule::telecharger_regions` télécharge les régions qui manquent.
3. `recherche::rechercher` situe le lieu : cache `geocode_cache`, sinon Nominatim. Un lieu trop grand (département, pays) est refusé sans rayon. Un quartier sans contour devient un cercle de `rayon_quartier_m`.
4. Les commerces viennent, dans cet ordre, du serveur Overpass personnel s'il y en a un, du catalogue de la région, ou de ce que l'app connaît déjà.
5. Région absente : la tâche échoue avec le code `region`. L'interface montre la taille (`regions_necessaires`), demande l'accord, puis relance avec `telecharger: true`. Rien ne se télécharge sans accord : un fichier pèse des centaines de Mo.
6. Une transaction enregistre tout : commerces dont le numéro OSM a changé rattachés, disparus marqués `gone`, critères appliqués, potentiels recalculés. Si plus de la moitié d'une zone manque, rien n'est marqué disparu : c'est plus sûrement une panne.
7. `deroule::analyser` cherche les sites inconnus (partie 10), puis analyse (partie 9).
8. `recherche::clore` finit la ligne de `searches`.
9. Avec `auto_notion`, envoi à Notion. Un échec s'écrit dans `notion_error`, la recherche reste réussie.

Sans internet pendant l'étape 7, les commerces trouvés restent et `analyse_error` explique. La commande `analyser_en_attente` reprend plus tard.

`apercu` fait les étapes 1 à 5 sans rien écrire dans les commerces. La mise à jour hebdomadaire passe par `relancer` : même chemin, mais sans jamais appeler Nominatim. Une recherche coupée par la fermeture de l'app est proposée à nouveau (`interrompues`).

## 9. Analyse d'un site

`analyse/telecharger.rs` lit l'adresse, `analyse/page.rs` en tire des faits, `analyse/regles.rs` les juge. `juger` est une fonction pure, sans réseau : ajoute une règle là, avec un test.

| État (texte gardé en base) | Quand |
|---|---|
| `Site non trouvé (à vérifier)` | Aucune adresse connue, ou seulement une page de réseau social |
| `Cassé` | Deux essais séparés de trois secondes échouent : domaine inconnu, connexion refusée, certificat inutilisable, erreur HTTP, page vide, domaine à vendre. Score 0 |
| `Faible` | Score sous 70 |
| `Correct` | Score de 70 ou plus |
| `Non vérifiable (à regarder)` | L'app ne peut pas conclure : protection contre les robots, délai dépassé, maintenance, page en JavaScript seul. Pas de score |

- Le score part de 100 et chaque problème retire des points.
- **« Cassé » est une accusation.** Dans le doute, l'état est `NonVerifiable`. Avant de dire « Cassé », `analyse/lot.rs` (`douter`) cherche si le commerce a changé d'adresse.
- Une panne de la connexion de l'utilisateur (`du_poste`, `hors_ligne`) n'efface jamais ce qui était connu.
- **Chaque phrase doit rester vraie si on la lit au commerçant.** Elle sert dans la fiche d'appel, le constat imprimé et les emails.
- Les sites d'un même hébergeur passent l'un après l'autre, espacés de `delai_hote_s`. Garde cette politesse : sans elle, les hébergeurs bloquent l'utilisateur et l'app voit de faux « Cassé ».
- Les textes d'état sont des données. Ils sont dans la base, les requêtes SQL, le front et Notion. Ne les reformule pas.
- `priorite::libelle_court` reconnaît certaines phrases par leur texte. Après un changement de phrase, relance `cargo test -p prospection-core`.

Une analyse est refaite après `reanalyse_apres_jours` (7), ou si l'adresse a changé, ou si l'état est `Cassé` ou `Non vérifiable`. Une enseigne nationale n'est analysée que sur demande (`analyse::est_a_analyser`).

## 10. Recherche automatique du site

`trouver_site::lot` essaie jusqu'à huit adresses par commerce : domaine de son email, sites d'homonymes, `nom.fr`, `nom.com`, `restaurant-nom.fr`. Chaque page est lue pour y chercher une preuve (`Preuve`).

| Preuve | Suite |
|---|---|
| `Telephone`, `Adresse` | Sûre : le site est adopté, `website_source` vaut `app` |
| `NomEtVille`, `MemeNom` | Pas sûre : l'adresse va dans `site_possible`, l'utilisateur répond (`repondre_site_possible`) |

Un site refusé va dans `sites_rejetes` et n'est plus proposé. « Pas de site, vérifié » (`verifier_sans_site`) vaut 180 jours. Le réglage `analyse.chercher_sites` coupe tout.

**Écart connu.** `est_a_chercher` décrit la règle voulue : pas de nouvelle recherche avant 180 jours, ou 7 jours si elle était incomplète. Mais seuls des tests l'appellent. `preparer`, utilisé par `lot`, garde tout commerce indépendant sans site. Chaque recherche et chaque mise à jour hebdomadaire réinterroge donc les mêmes adresses, même pour un commerce déjà vérifié par l'utilisateur (le résultat n'est alors pas écrit). Pour corriger, filtre avec `est_a_chercher` dans `preparer`, et décide si `ecarter` doit effacer `site_cherche_le` : le test `p1_un_site_ecarte_n_est_plus_propose` attend une nouvelle recherche juste après un refus.

## 11. Potentiel

`Fort`, `Moyen`, `Faible`, `Aucun` : la seule note montrée pour choisir qui appeler. Règles dans `potentiel::calculer` :

- `Aucun` : client, pas intéressé, ne pas contacter, ou disparu d'OpenStreetMap.
- `Fort` : site cassé ou faible et un moyen de le joindre. Ou pas de site vérifié, ou seulement une page de réseau social, avec un téléphone.
- `Faible` : site correct, non vérifiable, pas encore analysé, enseigne nationale.
- `Moyen` : le reste, sauf un commerce sans site ni contact, qui est `Faible`.

Le choix fait à la main (`potential_manuel`) l'emporte. Pour afficher, utilise `Commerce::potentiel()`, jamais `potential_auto`.

La valeur est gardée en base. **Après tout changement de site, de contact ou de statut, appelle `potentiel::recalculer(tx, Some(&osm_id))` dans la même transaction.** Rien ne le fait à ta place. Avec `None`, il recalcule toute la base.

`priorite.rs` donne un nombre de 0 à 100. Il ne s'affiche plus dans l'app, mais départage les ex æquo et remplit une colonne de Notion.

## 12. Suivi

Statuts (`suivi::Statut`) : `a_contacter`, `contacte`, `relance`, `interesse`, `client`, `pas_interesse`, `ne_pas_contacter`. L'utilisateur peut changer leur libellé (`Reglages::statuts`). Le code compare toujours le statut, jamais le libellé.

- `suivi::noter` enregistre un résultat d'appel ou de visite : il ajoute une ligne à `interactions`, change le statut et pose un rappel.
- `suivi::annuler` revient au suivi d'avant.
- `suivi::modifier` sert aux changements directs dans la fiche.
- Un résultat ne fait jamais reculer un statut. « Ne pas contacter » ne se lève qu'à la main, et ajoute l'email aux `exclusions`.
- Toute écriture met `dirty=1`, pour la prochaine synchronisation Notion. Un `UPDATE followups` écrit à la main doit le faire aussi.

## 13. Emails

Des emails partent vers de vrais commerces, au nom de l'utilisateur. C'est la partie où une erreur ne se rattrape pas.

1. **Choix** (`emails/choix.rs`). `Regles::examiner` écarte un commerce et dit pourquoi : statut, enseigne, disparu, adresse absente, exclusion, email de moins de 30 jours, site encore à vérifier. 200 destinataires par lot au plus.
2. **Rédaction** (`emails/preparation.rs`). Claude écrit si une clé existe (`emails/claude.rs`), sinon le modèle des réglages est rempli (`emails/redaction.rs`). Variables : `{nom}`, `{categorie}`, `{ville}`, `{constat}`, `{activite}`. Un nouveau lot retire les brouillons du précédent.
3. **Contrôle du texte** (`emails/controles.rs`). Des avertissements, et un seul blocage : affirmer que le commerce n'a pas de site. L'app sait seulement qu'elle n'en a pas trouvé.
4. **Confirmation** (`Postier::controler`). Liste ce qui partira et ce qui est écarté, sans rien envoyer.
5. **Envoi** (`Postier::envoyer`). Demande `confirmed`, et un `test_mode` égal au réglage actuel, sinon code `mode_change`. Avant chaque email, tout est contrôlé de nouveau dans la transaction qui le marque `en cours`.

États d'un brouillon : `brouillon`, `retiré`, `en cours`, `envoyé`, `incertain`.

Ne contourne pas ces protections :

- **Mode test.** Actif au départ. Le message va à `adresse_test`, avec `[TEST → adresse du commerce]` dans l'objet, et le brouillon reste disponible.
- **Limites.** `max_par_jour` (40), essais compris, compté dans `envois`. Pause de 1 à 1,8 fois `delai_s` (20 s) entre deux emails.
- **Incertain.** Connexion coupée au mauvais moment : l'email est peut-être parti. L'app ne le renvoie jamais seule. L'utilisateur tranche avec `emails_trancher`.
- **Site changé.** `site_vu` garde ce que l'app savait à la rédaction. S'il a changé, l'email ne part pas.
- **Pied de page.** `message::pied` ajoute l'identité et la désinscription. Il ne se modifie pas dans le brouillon.
- **Chiffrement.** Le mot de passe ne part jamais sur une connexion en clair (`emails/smtp.rs`).

## 14. Notion

Facultatif : l'app marche entièrement sans. Le suivi vit dans l'app, Notion en est une copie que d'autres personnes peuvent modifier.

`notion::synchroniser` lit toute la base Notion, fusionne, puis écrit ce qui a changé. Un commerce égale une fiche, reconnue par la colonne `ID OSM`.

La fusion (`notion/fusion.rs`) compare trois valeurs : l'app, Notion, et la dernière lue dans Notion. Notion l'emporte si l'utilisateur n'a rien saisi depuis. Une case vide n'efface rien. « Ne pas contacter » l'emporte toujours.

- Les 20 colonnes sont dans `notion/colonnes.rs` (`COLONNES`). L'utilisateur peut renommer les siennes : passe par `Structure`, jamais par un nom écrit en dur.
- `notion/avant_envoi.rs` relit le statut dans Notion avant chaque email. Si Notion est connecté mais ne répond pas, aucun email ne part.
- Trois requêtes par seconde au plus. `notion/client.rs` s'en charge.
- Une création dont la réponse se perd n'est pas rejouée à l'aveugle : le client cherche d'abord la fiche.

## 15. Erreurs

Une seule erreur, `Erreur`, dans `erreur.rs`. L'interface reçoit `{ "code": "…", "error": "…" }`.

| Variante | Code | Usage |
|---|---|---|
| `Saisie` | `saisie` | Valeur refusée |
| `Introuvable` | `introuvable` | Objet inconnu |
| `Occupe` | `occupe` | Une tâche tourne déjà |
| `Annule` | `annule` | Arrêt demandé |
| `Service` | `service` | Un service extérieur a échoué |
| `Accord { code, message }` | au choix | L'interface doit demander quelque chose : `region`, `mode_change`, `deja_parti`, `notion_incomplet`… |
| `Interne` | `interne` | Disque, base ou bug |

- Le message est montré tel quel. Écris une phrase française complète, qui dit quoi faire.
- L'interface réagit au code, jamais au texte.
- N'y mets ni clé ni adresse avec clé. Pour une erreur `reqwest`, utilise `reseau::cause(&e)`.
- `?` transforme une erreur de base, de disque ou de JSON en `Interne`. C'est juste pour un bug, pas pour une saisie : contrôle les paramètres avant.

## 16. Écrire un test

`App::d_essai` ouvre une vraie app dans un dossier temporaire, avec un trousseau en mémoire et un réseau fermé. Seuls les noms donnés répondent. Aucun test ne doit toucher internet.

Dans un module de `crates/core/src`, avec les outils internes :

```rust
#[cfg(test)]
mod tests {
    use crate::app::{Adresses, App};
    use crate::base::commerces::tests::{ajouter, donnees};
    use crate::commandes::executer;
    use serde_json::json;

    #[tokio::test]
    async fn noter_ne_plus_contacter() {
        let (_d, app) = App::d_essai(&[], Adresses::default());
        ajouter(&app.base, &donnees("node/1", "Le Fournil"), "Lyon");
        let demande = json!({"osm_id": "node/1", "canal": "appel", "resultat": "ne_plus_contacter"});
        let note = executer(&app, "noter_resultat", demande).await.unwrap();
        assert_eq!(note["commerce"]["status"], "ne_pas_contacter");
    }
}
```

Écris `(_d, app)`, pas `(_, app)`. Avec `_`, le dossier temporaire est effacé tout de suite.

Avec un faux site, dans `crates/core/tests/` :

```rust
use prospection_core::app::{Adresses, App};
use prospection_core::base::commerces::{self, DonneesOsm};
use prospection_core::commandes::executer;
use prospection_core::essais::{Reponse, Serveur};
use prospection_core::temps;
use serde_json::json;

#[tokio::test]
async fn un_site_qui_repond_est_analyse() {
    let page = include_str!("../../../tests/fixtures/analyseur/pages/reference.html");
    let serveur = Serveur::nouveau(move |_| Reponse::html(page)).await;
    let (_d, app) = App::d_essai(&[("fournil.test", serveur.adresse)], Adresses::default());
    let fournil = DonneesOsm {
        osm_id: "node/1".into(),
        name: "Le Fournil".into(),
        website: "http://fournil.test".into(),
        ..Default::default()
    };
    app.base
        .ecrire(|tx| {
            let zone = commerces::zone(tx, "Lyon")?;
            commerces::enregistrer(tx, &fournil, &zone, &temps::maintenant())
        })
        .unwrap();

    let vu = executer(&app, "analyser", json!({"osm_id": "node/1"})).await.unwrap();
    assert_eq!(vu["site_state"], "Correct");
    assert!(serveur.recues().iter().any(|q| q.hote() == "fournil.test"));
}
```

| Besoin | Outil |
|---|---|
| Répondre selon la demande | `Serveur::nouveau(\|q\| …)` avec `q.hote()`, `q.chemin`, `q.json()` |
| Une panne, une lenteur | `Reponse::coupure()`, `.apres(duree)` |
| Attendre la fin d'une tâche | `app.taches.attendre_la_fin(duree).await`, puis la commande `tache` |
| Une recherche complète | `crates/core/tests/parcours.rs`, avec un faux Nominatim et un faux Geofabrik |
| Notion | `FauxNotion` (`notion/faux.rs`), `crates/core/tests/notion.rs` |
| Un serveur d'envoi | `crates/core/tests/emails/smtp.rs` et `outils.rs` |

`b71_d61_aucun_parametre_ne_fait_planter` (`commandes/mod.rs`) appelle chaque commande avec des paramètres absurdes et refuse toute erreur `Interne`. Une nouvelle commande y passe d'office. S'il échoue, contrôle mieux les paramètres.

Les tests utilisent des noms inventés et des domaines en `.test`. Jamais de vrai commerce, de vraie personne ni de vraie clé.

## 17. La fenêtre (`crates/app`)

- `src/main.rs` : ouvre l'app, transmet l'événement `tache`, lance la sauvegarde du jour et la surveillance hebdomadaire. Un second lancement montre la fenêtre déjà ouverte.
- `src/coquille.rs` : traite `ouvrir_lien`, `enregistrer_fichier`, `quitter`, `rester`, `tout_effacer`, `chercher_mise_a_jour`, `installer_mise_a_jour`. Le reste va à `commandes::executer`. N'ajoute ici que ce qui a besoin de la fenêtre ou du système.
- `src/maj.rs` : mises à jour signées, cherchées au démarrage (`proposerMiseAJour`, réglage `maj_auto`) ou sur demande. Le dépôt vient de la variable de compilation `PROSPECTION_DEPOT`.

À la fermeture, `coquille::prevenir_la_fermeture` retient la fenêtre et envoie l'événement `fermeture`. L'interface enregistre la saisie en cours, puis appelle `quitter`. Si une tâche tourne, elle demande d'abord, et `rester` annule. Sans réponse en trois secondes et sans tâche, l'app se ferme.

`ouvrir_lien` n'accepte que `http`, `https`, `mailto` et `tel`. Les liens viennent d'OpenStreetMap, que tout le monde peut modifier : n'élargis pas cette liste.

Données de l'utilisateur : dossier de l'app dans `%APPDATA%`, sous l'identifiant `org.prospectioncommerces.app`. Il contient `prospection.sqlite3`, `reglages.json`, `journal.log`, `sauvegardes/`, `regions/`, `tuiles/`. **Ne change pas l'identifiant** de `crates/app/tauri.conf.json` dans l'app de quelqu'un : elle s'ouvrirait vide. Seule exception, une app à part, distribuée à côté de celle-ci : [CONSTRUIRE.md](CONSTRUIRE.md), partie 5.

La feature `essais` de `prospection-app` remplace tous les services par des simulations. Elle n'entre jamais dans une version publiée.

## 18. Pièges connus

**L'app se fige**

- `lire` dans `lire`, `ecrire` dans `ecrire`, ou `reglages.lire()` dans `reglages.modifier`.

**L'app se ferme d'un coup, seulement en version publiée**

- Le profil `release` de `Cargo.toml` a `panic = "abort"`. `taches.rs` rattrape une panique et l'affiche comme une erreur, mais cela ne marche qu'en développement et en test. Chez l'utilisateur, toute panique ferme l'app. Hors des tests : pas d'`unwrap()`, pas d'index `liste[i]` non garanti, pas de découpe de texte par octets (`&texte[..10]` casse sur un accent). Utilise `?`, `get`, `texte::couper`.

**Un résultat faux, sans erreur**

- `recalculer` oublié : le potentiel affiché est l'ancien.
- `dirty=1` oublié : le changement n'arrive pas dans Notion.
- Un commerce peut avoir une adresse et être « Site non trouvé » : c'est une page de réseau social (`osm::est_reseau_social`).
- `Filtres::default()` cache les enseignes et les « Ne pas contacter ».
- La règle « à analyser » existe deux fois : `A_ANALYSER` (`commandes/entretien.rs`, en SQL, pour le compteur) et `analyse::est_a_analyser` (en Rust). Elles diffèrent exprès : la première ne compte que les sites jamais regardés ou changés.
- `types.ts` est écrit à la main. Rien ne signale un écart avec les structures Rust.

**Dates**

- Elles sont en UTC dans la base et s'affichent à l'heure locale. Écris avec `temps::maintenant()`, compare avec `temps::lire` ou `temps::jours_depuis`, jamais deux textes. Un rappel (`relance`) est un simple jour, `AAAA-MM-JJ`.

**Réseau**

- Utilise les clients de `app.reseau`, jamais `reqwest::Client::new()` : sinon les tests sortent sur internet, et l'app perd son nom, sa politesse et son refus des adresses du réseau local.
- Au plus huit résolutions de noms à la fois : au-delà, Windows invente des « domaine inconnu ».
- Nominatim accepte une requête par seconde, après une action de l'utilisateur. Pas de recherche à chaque lettre tapée.
- `crates/core/tests/adresses.rs` lit le code de `crates/` et de `front/src`, et échoue sur toute adresse internet absente de ses listes. Ce n'est pas un test cassé : l'app promet de dire à qui elle parle. Ajoute l'adresse à la liste si elle est voulue.
- L'adresse de contact de l'utilisateur ne va qu'aux services OpenStreetMap, jamais aux sites des commerces.

**Restes sans usage**

- `Genre::Import` et la table `coverage` ne servent plus. L'import d'une ancienne version a été retiré : des commentaires et des documents de `docs/` en parlent encore. Le code fait foi.
