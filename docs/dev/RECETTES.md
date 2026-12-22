# Recettes : changer l'app sans rien oublier

Pour un Claude à qui on demande d'ajouter ou de changer quelque chose. Chaque recette donne les fichiers à toucher, dans l'ordre, et la vérification.

Les chemins partent de la racine du dépôt. Pour comprendre une partie avant de la changer : [COEUR.md](COEUR.md) (Rust), [FRONT.md](FRONT.md) (interface). Pour compiler : [CONSTRUIRE.md](CONSTRUIRE.md).

| Demande | Recette |
|---|---|
| Une option dans Réglages | [1. Un réglage](#1-ajouter-un-réglage) |
| Un bouton qui fait quelque chose | [2. Une commande et un bouton](#2-ajouter-une-commande-et-un-bouton) |
| Voir ou trier autrement la liste | [3. Un filtre](#3-ajouter-un-filtre-dans-résultats), [4. Une colonne](#4-ajouter-une-colonne-dans-résultats) |
| Noter une information de plus sur un commerce | [5. Un champ enregistré](#5-ajouter-un-champ-enregistré-sur-un-commerce) |
| Marquer des commerces, puis n'afficher qu'eux | Recette 5, puis 4 (la valeur dans `Ligne`), puis 3 (le filtre) |
| Une nouvelle page | [6. Un écran](#6-ajouter-un-écran) |
| Repérer un défaut de plus sur les sites | [7. Une règle d'analyse](#7-ajouter-une-règle-danalyse-de-site) |
| Chercher un métier absent de la liste | [8. Un type de commerce](#8-ajouter-un-type-de-commerce) |
| Refuser ou signaler un texte d'email | [9. Un contrôle d'email](#9-ajouter-un-contrôle-demail) |
| D'autres emails, un autre modèle Claude | [10. Modèles](#10-changer-le-modèle-demail-ou-le-modèle-claude) |
| Brancher un service internet | [11. Un service extérieur](#11-ajouter-un-service-extérieur) |
| Personnaliser l'app | [12. Nom, icône, couleurs](#12-changer-le-nom-licône-ou-les-couleurs) |
| Un travail long, avec avancement | [13. Une tâche longue](#13-ajouter-une-tâche-longue) |

## Vérifier, pour toutes les recettes

```
cd front
npm run check
npm run build
cd ..
cargo fmt
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`npm run build` compte : l'interface est inscrite dans l'exe au moment où Rust compile `crates/app`.

Pour voir le résultat sans compiler l'app : `npm run dev` dans `front/`, puis `http://127.0.0.1:5173`. Les données sont simulées par `front/src/lib/simule.ts`. **C'est pourquoi presque chaque recette touche ce fichier** : sans lui, l'app marche mais l'écran ne peut plus être essayé dans le navigateur. Rien ne signale l'oubli d'une commande, sauf l'erreur « Commande inconnue » au clic.

Pour des photos de l'écran, en clair et en sombre, sans fenêtre visible : `node tests/app/captures.mjs resultats`. Regarde ensuite les images dans `docs/design/captures/`.

## 1. Ajouter un réglage

Exemple : un nombre de jours, à côté du rayon d'un quartier. Suis `rayon_quartier_m` partout.

**1.** `crates/core/src/reglages.rs`, trois endroits :

- le champ dans sa structure, ici `Analyse` : `pub alerte_jours: u32,`
- sa valeur de départ dans `impl Default for Analyse` : `alerte_jours: 30,`
- ses limites dans `verifier_analyse` :

```rust
if !(100..=5000).contains(&a.rayon_quartier_m) {
    return Err(Erreur::saisie("Le rayon d'un quartier va de 100 à 5000 mètres."));
}
```

Un texte court se contrôle dans `verifier_textes`, un réglage d'email dans `verifier_emails`.

**2.** `front/src/lib/types.ts` : le champ dans `Reglages`.

**3.** `front/src/lib/simule.ts` : sa valeur dans la constante `reglages`.

**4.** Le champ à l'écran, dans `front/src/composants/reglages/`. Pour l'analyse, `RechercheAnalyse.svelte` :

```svelte
<Champ libelle="Analyse ancienne après" type="number" min={1} max={365} unite="jours" valeur={r.analyse.alerte_jours}
  enregistrer={(v) => reglages.enregistrer({ analyse: { alerte_jours: Number(v) } })} />
```

`Champ` n'accepte que des nombres entiers. Pour oui ou non : `Interrupteur`, dans le même dossier.

**5.** Le code qui s'en sert : `app.reglages.lire().analyse.alerte_jours`.

Aucune commande à écrire : `enregistrer_reglages` reçoit seulement ce qui change.

Pièges :

- Un fichier de réglages déjà enregistré doit rester valable. Si tu resserres les limites d'un réglage **existant**, l'app juge le fichier abîmé et repart des valeurs de départ.
- Laisse vides les valeurs de départ personnelles (nom, ville, email). Un test le vérifie.
- Une clé ou un mot de passe n'est pas un réglage : voir la recette 11.

Vérifier : changer la valeur à l'écran, fermer, rouvrir, la retrouver. Essayer une valeur hors limites.

## 2. Ajouter une commande et un bouton

Exemple : compter les enseignes nationales.

**1.** La fonction, dans le fichier du bon thème de `crates/core/src/commandes/` (`entretien`, `recherche`, `resultats`, `sites`, `suivi`, `emails`, `notion`, `services`). Ici `resultats.rs` :

```rust
/// Nombre d'enseignes nationales en base.
pub(super) async fn compter_enseignes(app: &Arc<App>, _: Rien) -> Res<i64> {
    app.base.lire(|c| Ok(c.query_row("SELECT count(*) FROM businesses WHERE is_chain=1 AND gone=0", [], |l| l.get(0))?))
}
```

Paramètres : `Rien`, `UnCommerce { osm_id }`, ou une structure à toi avec `#[derive(Deserialize)]`. Une commande qui change un commerce écrit avec `app.base.ecrire(|tx| …)` et rend `detail(app, &a.osm_id)`.

**2.** `crates/core/src/commandes/mod.rs` : son nom dans `table!`, sur la ligne de **ce** fichier (`resultats: commerces, points, facettes, …;`).

**3.** `front/src/lib/api.ts` :

```ts
compterEnseignes: () => demander<number>("compter_enseignes"),
```

**4.** `front/src/lib/types.ts` si la réponse est un nouvel objet. `front/src/lib/simule.ts` : une entrée du même nom dans `COMMANDES`.

**5.** Le bouton, sur le modèle du diagnostic dans `front/src/composants/reglages/Donnees.svelte` :

```svelte
<button class="btn btn-sm btn-lens" type="button" aria-busy={occupe} onclick={compter}>Compter</button>
```

```ts
async function compter() {
  occupe = true;
  nombre = (await essayer(api.compterEnseignes)) ?? nombre;
  occupe = false;
}
```

`essayer` (`front/src/lib/messages.svelte.ts`) affiche l'erreur à ta place. Pour demander confirmation : `confirmer`, du même fichier. Jamais `alert` ni `confirm`.

À savoir :

- Aucune permission Tauri à ajouter. Ne touche pas à `crates/app/capabilities/`.
- Seules les commandes qui ont besoin de la fenêtre ou d'un dialogue de Windows vont dans `recevoir`, de `crates/app/src/coquille.rs`.
- Plus d'une seconde ou deux de travail : c'est une tâche longue (recette 13).
- Le test `b71_d61_aucun_parametre_ne_fait_planter` appelle toutes les commandes avec des paramètres absurdes. S'il échoue sur la tienne, elle rend une erreur `Interne` là où il faut un `Erreur::saisie("phrase claire")`.

## 3. Ajouter un filtre dans Résultats

Les mêmes filtres servent à la liste, à la carte, à l'export, à la tournée, aux emails et à Notion. Un filtre s'écrit donc une seule fois en Rust.

Exemple : seulement les commerces dont on connaît les horaires.

**1.** `crates/core/src/base/filtres.rs`, trois endroits :

```rust
// Dans la structure Filtres. Autres lecteurs : texte, liste, entier.
#[serde(deserialize_with = "drapeau")]
pub avec_horaires: bool,

// Dans impl Default for Filtres.
avec_horaires: false,

// Dans conditions().
c.si(self.avec_horaires, "b.opening_hours<>''");
```

Pour une valeur choisie par l'utilisateur, `c.avec(sql, valeur)` ou `c.parmi(colonne, &liste, …)`. Jamais de `format!` avec une saisie : ce serait une injection SQL.

**2.** `front/src/lib/types.ts` : `avec_horaires?: boolean;` dans `Filtres`.

**3.** `front/src/composants/Filtres.svelte` : la case.

```svelte
<label class="check-row"><input class="check" type="checkbox" checked={f.avec_horaires ?? false} onchange={(e) => (f.avec_horaires = e.currentTarget.checked)}>Avec des horaires</label>
```

**4.** `front/src/ecrans/Resultats.svelte` : l'étiquette du filtre actif, là où sont remplis les `jetons`.

```ts
if (f.avec_horaires) tous.push(["", "Avec des horaires", ["avec_horaires"]]);
```

**5.** `front/src/lib/liste.svelte.ts` : le nom dans `nombreDeFiltres`, qui compte les filtres actifs sur le bouton.

**6.** `front/src/lib/simule.ts` : la condition dans `filtrer`.

**7.** Pour l'avoir en un clic au-dessus du tableau, à côté de « Tous » : une ligne dans `DE_BASE`, de `Resultats.svelte`. La place manque vite : à 1280 px avec la fiche ouverte, les derniers sont coupés.

Pièges :

- Un filtre oublié à l'étape 4 ou 5 agit sans se voir : l'utilisateur croit que des commerces ont disparu.
- Au départ, l'app masque les enseignes, « Ne pas contacter » et les disparus (`hide_chains`, `hide_dnc`, `show_gone`). Un filtre sur un choix de l'utilisateur doit passer outre, sinon une partie de ce qu'il a marqué manque sans explication. Modèle : `demande`, dans `conditions()`. Les emails gardent leurs propres refus.
- `liste.filtrer` retire les valeurs `false`, sauf pour `hide_chains` et `hide_dnc`, qui sont vraies au départ. Si ton filtre est vrai au départ, ajoute-le à cette exception. Sinon, le décocher ne fait rien.

Un tri de plus : l'enum `Tri` et sa fonction `ordre()` dans `filtres.rs`, `Tri` dans `types.ts`, `CLES_TRI` dans `simule.ts`, puis `tri: "…"` sur la colonne dans `ENTETES`.

## 4. Ajouter une colonne dans Résultats

**D'abord, regarde si la donnée arrive déjà.** `Ligne`, dans `front/src/lib/types.ts`, contient plus que ce qui est affiché : `email`, `relance`, `assigned`, `note` et d'autres. Dans ce cas, seule la partie interface est à faire.

### Si la donnée n'arrive pas encore

`crates/core/src/base/filtres.rs`, trois endroits, **toujours à la fin** :

```rust
pub opening_hours: String,        // fin de la structure Ligne
b.opening_hours                   // fin du texte SQL COLONNES_LIGNE, après n.page_id et une virgule
opening_hours: l.get(29)?,        // fin de la lecture, dans page()
```

Les colonnes sont lues **par numéro**. Une colonne insérée au milieu décale toutes les suivantes, et le compilateur ne voit rien. La dernière actuelle est `n.page_id`, numéro 28.

Pour une colonne de `followups`, écris `COALESCE(f.ma_colonne, '')` (ou `0`). Un commerce sans suivi rend une case nulle, et une seule case nulle non prévue fait échouer toute la liste.

Puis `Ligne` dans `types.ts`, la fonction `ligne()` dans `simule.ts`, et `enLigne` dans `front/src/lib/liste.svelte.ts` si la fiche peut modifier cette valeur : sans cela, la ligne garde l'ancienne jusqu'au prochain chargement.

### L'affichage

Tout est dans `front/src/ecrans/Resultats.svelte`. Le tableau suppose 8 colonnes à plusieurs endroits :

1. `ENTETES` : le titre et la largeur. Les largeurs font 100 % : reprends de la place ailleurs.
2. La cellule, au même rang que l'en-tête : `<td class="muted" title={l.opening_hours}>{l.opening_hours}</td>`.
3. Les trois `colspan="8"`.
4. Le tableau de 8 largeurs du squelette de chargement.
5. Les règles CSS `nth-child`, en bas du fichier. Quand la fiche est ouverte dans une fenêtre moyenne, les colonnes 2, 3 et 6 sont cachées et les autres élargies. **Ajoute ta colonne à celles qui se cachent** : à 1280 px, une neuvième colonne visible coupe déjà le statut.

Mets la nouvelle colonne en dernier. Ailleurs, tous les numéros `nth-child` suivants changent.

### L'export CSV

`crates/core/src/export.rs` : un titre dans `TITRES`, dont la taille est écrite (`[&str; 21]`), et la valeur dans le `vec![…]`, au même rang. Tout texte passe par `sans_formule`. Un nom de commerce qui commence par `=` serait sinon exécuté par Excel.

Vérifier : `node tests/app/captures.mjs resultats`, et regarder `resultats` et `resultats-fiche` à 1280 px.

## 5. Ajouter un champ enregistré sur un commerce

Exemple : « Prochaine action », saisie dans la fiche. Suis `contact_name` partout, c'est le même trajet.

Choisis la table :

| Donnée | Table | Préfixe SQL |
|---|---|---|
| Ce que l'utilisateur décide ou saisit | `followups` | `f.` |
| Ce que l'app apprend du commerce | `businesses` | `b.` |

**1. La migration.** Crée `crates/core/src/base/schema_3.sql` (ou le numéro suivant) :

```sql
-- Ce que l'utilisateur prévoit de faire ensuite.
ALTER TABLE followups ADD COLUMN prochaine_action TEXT NOT NULL DEFAULT '';
```

Ajoute-la à la fin de `MIGRATIONS`, dans `crates/core/src/base/mod.rs` :

```rust
const MIGRATIONS: &[&str] = &[include_str!("schema_1.sql"), include_str!("schema_2.sql"), include_str!("schema_3.sql")];
```

**Ne modifie jamais un `schema_*.sql` qui existe.** Une base déjà installée l'a déjà passé et ne le rejouera pas : l'app marcherait chez toi et planterait chez les autres.

**2. La lecture.** `crates/core/src/base/commerces.rs` : le champ dans `Commerce`, `f.prochaine_action` dans `COLONNES`, et dans la fonction `commerce` :

```rust
prochaine_action: l.get::<_, Option<String>>("prochaine_action")?.unwrap_or_default(),
```

Ici, la lecture se fait par nom : l'ordre est libre. L'`Option` est obligatoire pour `followups`, car un commerce peut ne pas avoir encore de suivi. La fiche reçoit alors le champ sans autre code Rust.

**3. L'écriture.** `crates/core/src/suivi.rs` : `pub prochaine_action: Option<String>` dans `Changements`, puis une ligne dans la boucle à la fin de `modifier` :

```rust
("prochaine_action", &ch.prochaine_action),
```

**4. L'interface.** `Detail` dans `front/src/lib/types.ts`. Dans `simule.ts` : `Commerce`, sa valeur de départ, `detail`, et la liste de `modifier_suivi`. Puis la ligne dans `front/src/composants/Fiche.svelte` :

```svelte
<div class="row"><label class="row-label" for="{id}-action">Prochaine action</label><input class="champ-discret" id="{id}-action" value={f.prochaine_action} placeholder="Aucune" onchange={(e) => changer({ prochaine_action: e.currentTarget.value })}></div>
```

**Pour un oui ou non**, quatre différences :

- colonne `INTEGER NOT NULL DEFAULT 0` ;
- lecture : `l.get::<_, Option<bool>>("ma_colonne")?.unwrap_or_default()` ;
- écriture : `Option<bool>` dans `Changements`, et son propre `UPDATE` dans `modifier`, avant la boucle, qui ne prend que des textes : `if let Some(oui) = ch.ma_colonne { tx.execute("UPDATE followups SET ma_colonne=? WHERE osm_id=?", params![oui, osm_id])?; }` ;
- dans `simule.ts`, une ligne à part dans `modifier_suivi` : la liste des textes ferait de `false` le texte « false ».

Dans la fiche, un bouton : `aria-pressed={f.ma_colonne}` et `onclick={() => changer({ ma_colonne: !f.ma_colonne })}`.

**5. Au besoin** : l'export (recette 4), un filtre (recette 3), Notion (partie 14 de COEUR.md).

### Si la donnée vient d'OpenStreetMap

1. Le nom de l'étiquette dans `GARDEES`, et sa lecture dans `convertir`, de `crates/core/src/osm/convertir.rs`.
2. Le champ dans `DonneesOsm`, et la fonction `enregistrer`, de `base/commerces.rs`. Ses paramètres sont numérotés (`?n`) : ajoute le tien à la fin, dans l'`INSERT` et dans le `ON CONFLICT`.
3. `depuis_la_fiche`, dans `crates/core/src/recherche.rs`.

Le catalogue local ne garde que les étiquettes de `GARDEES`. La nouvelle n'arrive donc qu'après un nouveau téléchargement de la région.

Pièges :

- Une app ancienne refuse une base plus récente. **Dès que ta version a ouvert la vraie base, l'app installée ne peut plus l'ouvrir.** Essaie toujours sur un autre dossier : variable `PROSPECTION_DONNEES` (voir CONSTRUIRE.md).
- Une colonne de `businesses` remplie par l'utilisateur ne doit pas figurer dans le `ON CONFLICT` d'`enregistrer` : la recherche suivante l'écraserait.

Vérifier : `cargo test -p prospection-core`, puis saisir, fermer, rouvrir. Ajoute un test dans `suivi.rs` sur le modèle de celui qui contient `Mme Roche`.

## 6. Ajouter un écran

**1.** `front/src/lib/appli.svelte.ts` : son nom dans `ECRANS`.

**2.** `front/src/ecrans/Rapports.svelte` :

```svelte
<script lang="ts">
  import EnTete from "../composants/EnTete.svelte";
  import { api } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { essayer } from "../lib/messages.svelte";

  let enseignes = $state(0);
  async function lire() {
    enseignes = (await essayer(api.compterEnseignes)) ?? enseignes;
  }
  // Relu à l'arrivée, puis à chaque changement des données.
  $effect(() => { void appli.version; void lire(); });
</script>

<main class="page">
  <EnTete titre="Rapports" sousTitre="Ce que contient votre base" />
  <div class="page-body"><p>Enseignes nationales : <span class="num">{enseignes}</span></p></div>
</main>
```

`api.compterEnseignes` est la commande de la recette 2.

**3.** `front/src/App.svelte` : l'import, puis la branche **avant** le `{:else}` final.

```svelte
{:else if appli.ecran === "rapports"}<Rapports />
```

Le `{:else}` affiche Réglages. Si ton écran montre Réglages, cette ligne manque.

**4.** `front/src/composants/BarreLaterale.svelte` : une entrée dans `LIENS`.

```ts
{ ecran: "rapports", libelle: "Rapports", icone: "chart" },
```

Une autre icône s'ajoute dans `ICONES`, de `front/src/lib/icones.ts` (tracés Lucide, 24 x 24). Les icônes sont au trait ; pour une forme pleine, ajoute `fill="currentColor"` au tracé.

**5.** `tests/app/captures.mjs` : `{ nom: "rapports", ecran: "rapports" },` dans `ECRANS`.

Vérifier : `npm run check`, puis `node tests/app/captures.mjs rapports`.

## 7. Ajouter une règle d'analyse de site

Exemple : un titre de page trop long.

**1. La règle.** Fonction `bareme` de `crates/core/src/analyse/regles.rs` :

```rust
si(
    titre.chars().count() > 120,                 // vrai : il y a un problème
    5,                                           // points retirés sur 100
    "titre_long",                                // code, jamais affiché
    "titre trop long",                           // libellé court, dans la fiche
    "Le titre de la page est si long que Google n'en montre que le début.",
);
```

La phrase est lue au commerçant, imprimée et mise dans des emails. Elle doit être vraie, vérifiable par lui, et sans jargon.

Si la règle dit qu'une chose **manque**, ajoute `page_entiere &&` (ou `contenu_visible &&`). L'app ne voit pas toujours toute la page : sans cette garde, elle accuse à tort.

**2. Le fait, si besoin.** Une information qui n'est pas encore lue dans la page s'ajoute à `Faits`, dans `crates/core/src/analyse/page.rs`.

**3. L'ordre à l'oral.** `crates/core/src/fiche.rs` : le code dans `A_DIRE`, du plus parlant au moins parlant. Sa taille est écrite : `[&str; 31]` devient `[&str; 32]`. Un code absent est dit en dernier.

**4. Un test** dans `regles.rs`, avec les aides déjà présentes (`codes`, `avec`, `sans`).

Tests qui peuvent échouer, et ce qu'ils veulent dire :

| Test | Sens |
|---|---|
| `la_page_de_reference_est_parfaite` | Ta règle se déclenche sur une page sans défaut. Elle est trop large |
| `les_libelles_courts_sont_ceux_d_avant` | Le libellé court doit être aussi celui que rend `libelle_court`, dans `crates/core/src/priorite.rs` |
| `crates/core/tests/parite_analyse.rs` | 87 pages dont le résultat est figé. Si le changement est voulu, ajoute le cas à `ECARTS`, avec la raison. Ne change pas les fichiers de `tests/fixtures/` |

Les sites déjà analysés gardent leur ancien résultat jusqu'à leur prochaine analyse.

## 8. Ajouter un type de commerce

**1.** Regarde d'abord s'il existe : `TYPES`, dans `crates/core/src/categories/tables.rs`, en contient 185.

**2.** Trouve la bonne étiquette OpenStreetMap, par exemple `craft=bookbinder`. Une étiquette inventée ne trouvera jamais rien.

**3.** Ajoute la ligne dans `TYPES`, à côté de ses voisins :

```rust
TypeCommerce { tag: "craft=bookbinder", libelle: "Relieur", groupe: "artisans" },
```

**4.** L'étiquette doit être acceptée par le filtre de son groupe, dans `GROUPES`, et par lui seul. `artisans` accepte tout `craft=*`. `boutiques` accepte tout `shop=*` qui n'est pas pris par un autre groupe. Dans ces deux cas, rien d'autre à changer, et les régions déjà téléchargées contiennent déjà ces commerces.

S'il faut élargir un filtre de `GROUPES`, chaque utilisateur devra télécharger à nouveau sa région. Le test `les_huit_categories_et_leurs_filtres` est alors à revoir aussi.

**5. Les tests figés.** Ils comparent la liste à celle de l'app d'origine :

- `crates/core/tests/parite_categories.rs` : 185 devient 186, dans les trois tests qui le citent.
- `tests/fixtures/overpass.json`, objet `types` : copie l'entrée d'un voisin (`craft=pottery`), puis remplace l'étiquette dans la clé et dans les requêtes, et change `libelle`.

**6.** `front/src/lib/simule.ts` a sa propre liste `TYPES`. Facultatif.

Vérifier : `cargo test -p prospection-core --test parite_categories --test parite_osm`.

## 9. Ajouter un contrôle d'email

`crates/core/src/emails/controles.rs`. Un motif de plus dans `REGLES`, dont la taille est écrite (`; 6]` devient `; 7]`) :

```rust
("telephone", motif(r"\b0[1-9](?:[ .]?\d\d){4}\b"), "contient un numéro (la signature donne déjà le vôtre)"),
```

Pour un contrôle qui dépend du commerce, appelle `ajouter(code, texte, bloquant)` dans `controler`.

- `bloquant` à `false` : l'utilisateur voit la remarque et peut envoyer.
- `bloquant` à `true` : l'envoi est refusé partout, sans autre code à écrire. Un seul contrôle bloque aujourd'hui, `affirme_sans_site` : l'app ne peut pas prouver qu'un commerce n'a pas de site. **Ne l'enlève pas.**

Pour refuser un **destinataire** plutôt qu'un texte : `Refus`, son `libelle` et `Regles::examiner`, dans `crates/core/src/emails/choix.rs`.

Le même contrôle dans le navigateur : `avertir`, dans `simule.ts`.

Vérifier : `cargo test -p prospection-core emails`, puis `cargo test -p prospection-core --test emails`. Le test `opt2_modele_local_complet_et_sans_alerte` échoue si ta règle vise le modèle de départ.

## 10. Changer le modèle d'email ou le modèle Claude

**Sans code, d'abord.** Le texte et l'objet se changent dans Réglages, Emails. Le modèle Claude aussi, dans les réglages de Claude. Le code ne sert qu'à changer les valeurs de départ, pour tout le monde.

### Le modèle d'email

- Texte de départ : `modele_objet` et `modele_corps`, dans `impl Default for Emails` de `crates/core/src/reglages.rs`, et dans `simule.ts`. Un utilisateur qui a déjà des réglages garde les siens.
- Variables : `{nom}`, `{categorie}`, `{ville}`, `{constat}`, `{activite}`. Une nouvelle demande un champ dans `Faits` et une ligne dans `remplir`, de `crates/core/src/emails/redaction.rs`. **`Faits` est envoyé à Claude** quand l'utilisateur le choisit : mets `#[serde(skip)]` sur un champ qui ne doit pas partir.
- Signature et désinscription : `pied`, dans `crates/core/src/emails/message.rs`. La loi les demande, ne les retire pas.
- Consignes données à Claude : `INVITE`, dans `crates/core/src/emails/claude.rs`.

### Le modèle Claude de départ

1. `MODELE_CLAUDE`, dans `crates/core/src/reglages.rs`.
2. `tarif`, dans `crates/core/src/emails/claude.rs` : prix en dollars du million de jetons, en entrée puis en sortie. Prends-les dans la documentation d'Anthropic. Un modèle absent marche, mais son coût n'est pas annoncé.
3. `accepte_effort`, dans le même fichier : la liste des modèles qui refusent ce paramètre.
4. L'identifiant est aussi écrit dans `crates/core/examples/monde.rs`, `crates/core/tests/emails/redaction.rs`, `crates/core/tests/parcours.rs`, le test de coût de `claude.rs` et `front/src/lib/simule.ts`.

Aucun test n'appelle la vraie API : ils passent tous par un serveur simulé.

## 11. Ajouter un service extérieur

Modèle à suivre : la mesure de vitesse de Google, `crates/core/src/pagespeed.rs`. Exemple ici : un service nommé Meteo.

La règle de l'app : **rien ne sort de l'ordinateur sans que l'utilisateur le demande, et l'écran « Qui reçoit quoi » le dit.** L'interface ne peut pas appeler internet elle-même, la CSP de `crates/app/tauri.conf.json` l'interdit. Ne l'élargis pas : l'appel se fait en Rust.

**1. Le module.** `crates/core/src/meteo.rs`, déclaré dans `lib.rs`. Une constante `ADRESSE` et une fonction qui reçoit l'adresse du service, pour pouvoir la remplacer dans les tests :

```rust
pub async fn mesurer_sur(reseau: &Reseau, service: &str, cle: &Secret, url: &str) -> Res<Mesure>
```

- Le client est `reseau.services`. `reseau.sites` est pour les sites des commerces. Jamais `reqwest::Client::new()`.
- La clé va dans un en-tête, avec `cle.reveler()`. Pas dans l'adresse : une adresse finit dans des journaux.
- Donne un délai (`.timeout(…)`), et retire l'adresse des erreurs (`e.without_url()`).

**2. L'adresse permise.** `crates/core/tests/adresses.rs` : le nom du serveur dans `APPELES`, et la taille du tableau. Sans cela, `ano1_ano2_aucune_adresse_inconnue_dans_le_code` échoue. Ce test est voulu : il oblige à décider de chaque nouvelle adresse.

**3. L'adresse remplaçable.** `crates/core/src/app.rs` : un champ dans `Adresses` et sa valeur dans `Default`. Puis `crates/app/src/main.rs`, dans la fonction `ouvrir` marquée `feature = "essais"` :

```rust
meteo: format!("{base}/meteo"),
```

Ni `cargo test` ni `cargo clippy --workspace` ne compilent cette fonction. Vérifie-la à part :

```
cargo clippy -p prospection-app --features essais -- -D warnings
```

**4. La clé, s'il en faut une.** `crates/core/src/secrets.rs` : la variante de `Cle`, le tableau `TOUTES` et sa taille, `nom()`, et une règle dans `verifier` si la clé a une forme connue. Le texte de `nom()` est le nom de l'entrée dans Windows : ne le change plus ensuite, la clé enregistrée serait perdue.

Côté interface : `NomCle` dans `types.ts`, `NOMS_CLES` dans `front/src/ecrans/Assistant.svelte`, `cles` dans `simule.ts`, et le champ dans un écran de réglages :

```svelte
<Cle cle="meteo" libelle="Clé Météo" aide="Facultative. Gardée dans le trousseau du système." suite="La météo ne sera plus affichée." />
```

`suite` dit ce que l'app ne pourra plus faire une fois la clé effacée.

**5. « Qui reçoit quoi ».** Fonction `qui_recoit_quoi` de `crates/core/src/commandes/entretien.rs`, sur ce modèle :

```rust
ligne("Google PageSpeed", "Vous mesurez la vitesse d'un site", "L'adresse du site", app.secrets.present(Cle::PageSpeed)),
```

La même ligne dans `simule.ts`. **Aucun test ne signale cet oubli** : c'est une promesse faite à l'utilisateur, vérifie-la toi-même.

**6. La commande et le bouton** : recette 2. Sans clé, rends une phrase utile, comme `mesurer_vitesse` dans `commandes/sites.rs` : « Ajoutez une clé Google PageSpeed dans Réglages, Recherche et analyse. »

**7. Un bouton « Tester »**, facultatif : une variante de `Service` et son essai dans `crates/core/src/commandes/services.rs`, `Service` dans `types.ts`, `SERVICES` dans `simule.ts`.

**8. Les tests**, avec un serveur simulé et jamais le vrai service :

```rust
let serveur = Serveur::nouveau(|_| Reponse::json(200, &json!({"ok": true}))).await;
let r = mesurer_sur(&Reseau::d_essai(&[]), &serveur.url(), &cle, "https://a.test/").await;
```

Essaie aussi une clé refusée, une réponse illisible et une coupure (`Reponse::coupure()`). Pour l'app d'essai, ajoute la route dans `crates/core/examples/monde.rs`.

## 12. Changer le nom, l'icône ou les couleurs

### Le nom

Trois noms différents, à ne pas confondre :

| Nom | Où | Ce qu'il commande |
|---|---|---|
| Nom affiché | `title` dans `crates/app/tauri.conf.json`, `<title>` de `front/index.html`, `sidebar-title` dans `front/src/composants/BarreLaterale.svelte`, titres de `front/src/ecrans/Assistant.svelte` | Rien. Se change sans risque |
| Nom du produit | `productName` et `publisher` dans `tauri.conf.json`, `[[bin]] name` dans `crates/app/Cargo.toml` | L'installeur, le dossier d'installation, l'exe |
| Nom interne | `NOM_APP`, dans `crates/core/src/lib.rs` | Le tiroir des clés dans Windows, et le nom donné aux sites visités |

Pour un simple changement d'habillage, touche seulement la première ligne.

Si tu changes le nom de l'exe : aussi `crates/controle/fichiers-autorises.txt` et le chemin par défaut dans `tests/app/piloter.mjs`.

Si tu changes `NOM_APP` : les clés déjà enregistrées ne sont plus trouvées, il faut les saisir à nouveau. Des tests citent aussi l'ancien nom (`ProspectionCommerces/2.0`) : `crates/core/src/reseau.rs`, `tuiles.rs`, `osm/lieux.rs`, `osm/overpass.rs`, `osm/regions.rs`, et `crates/core/tests/parite_analyse.rs`.

Pour diffuser ta version à côté de l'originale, il faut aussi changer l'identifiant : voir CONSTRUIRE.md.

### L'icône

Une image carrée, au moins 1024 x 1024, fond transparent. Depuis `crates/app` :

```
node ../../front/node_modules/@tauri-apps/cli/tauri.js icon C:/chemin/icone.png
```

La commande remplit `crates/app/icons/`. Elle crée aussi des images pour d'autres systèmes. L'app n'utilise que les cinq de `tauri.conf.json` : `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.icns`, `icon.ico`. Supprime les autres.

### Les couleurs

`front/src/styles/tokens.css` contient toutes les couleurs : `:root` pour le clair, `:root[data-theme="dark"]` pour le sombre. Change toujours les deux.

- Accent (boutons principaux) : `--ink`, et `--on-ink` pour le texte posé dessus.
- Fond : `--base`. Le fond sombre est répété dans `backgroundColor` de `tauri.conf.json`, pour éviter un éclair à l'ouverture.
- `--state-*` : réservées à l'état du site d'un commerce. Ne les réutilise pas ailleurs, elles perdraient leur sens.

Recopie le fichier dans `design/tokens.css`, qui doit rester identique.

Thème de départ (sombre) : `lire()` dans `front/src/lib/preferences.svelte.ts`, `data-theme="dark"` dans `front/index.html`, et `backgroundColor`. Change les trois ensemble.

Vérifier : `node tests/app/captures.mjs`, et regarder le clair et le sombre. Le texte doit rester lisible sur son fond.

## 13. Ajouter une tâche longue

Pour tout ce qui dure plus d'une seconde ou deux. L'utilisateur voit l'avancement et peut annuler. Une seule tâche tourne à la fois : une deuxième reçoit « occupé ».

**1.** `crates/core/src/taches.rs` : une variante de `Genre` et son texte dans `nom()`.

**2.** La commande, sur ce modèle de `crates/core/src/commandes/recherche.rs` :

```rust
pub(super) async fn telecharger_region(app: &Arc<App>, a: UneRegion) -> Res<u64> {
    let app_ = app.clone();
    app.taches.lancer(Genre::Region, |t| async move {
        let r = app_.reglages.lire();
        let n = fichiers::telecharger(&app_.base, &app_.chemins, &app_.reseau, &r, &t, &a.region).await?;
        t.resultat("commerces", n);
        t.noter(format!("Région prête : {}.", pluriel(n, "commerce")));
        Ok(())
    })
}
```

Elle rend tout de suite le numéro de la tâche. Contrôle les paramètres **avant** `lancer` : un refus s'affiche alors au clic.

Dans une boucle :

- `t.progres(fait, total)` pour l'avancement ;
- `t.continuer()?` à chaque tour, pour que l'annulation agisse ;
- `t.ou_annuler(appel).await?` autour de chaque appel réseau, et `t.dormir(duree).await?` pour une pause ;
- enregistre au fur et à mesure : une annulation garde ce qui est fait.

**3.** Son nom dans `table!` et dans `api.ts`, comme à la recette 2. La méthode rend `demander<number>(…)`.

**4.** Dans l'interface :

- `GenreTache`, dans `front/src/lib/types.ts` ;
- `TITRES`, dans `front/src/lib/taches.ts` : le titre pendant le travail ;
- `SIMPLES`, dans `front/src/lib/annonces.ts` : le message de fin et celui d'annulation, `region: ["Région à jour.", "Téléchargement arrêté."]` ;
- dans le composant qui montre le résultat : `appli.quandFinie(["region"], () => void lire());`

**5.** `front/src/lib/simule.ts` : la commande appelle `demarrer(…)`, et `panneDe` donne le message d'erreur simulé.

Commence par `GenreTache` : `npm run check` signale ensuite `TITRES` et `SIMPLES` s'ils manquent.

Vérifier : lancer, voir l'avancement, annuler en moins d'une seconde, relancer. Un test attend la fin avec `app.taches.attendre_la_fin(duree).await`.

En version finale, une panique (`unwrap()` sur une valeur absente, index hors limites) ferme toute l'app. En développement, elle s'affiche comme une simple erreur de tâche. N'en laisse aucune.
