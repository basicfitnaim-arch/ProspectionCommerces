# Guide de l'interface (`front/`)

Pour un Claude qui arrive sans contexte. Tous les chemins partent de la racine du dépôt. Ce fichier explique l'interface. Les marches à suivre pour ajouter quelque chose sont dans [RECETTES.md](RECETTES.md).

`front/` est l'interface de l'app : Svelte 5, TypeScript, Vite, sans routeur, sans bibliothèque de composants ni de CSS. Elle ne contient aucune règle métier. Elle affiche ce que Rust calcule et lui transmet ce que l'utilisateur demande.

## 1. L'essentiel

1. Tout passe par `front/src/lib/api.ts`. Aucun autre fichier n'appelle Tauri, et l'interface n'appelle jamais Internet.
2. Une commande existe à quatre endroits : Rust, `api.ts`, `types.ts`, `simule.ts`. Rien ne vérifie qu'ils sont d'accord : c'est à toi de le faire.
3. On travaille dans un navigateur avec des données simulées, sans compiler Rust.
4. `npm run check` doit finir à 0 erreur et 0 avertissement. Un avertissement fait échouer la commande.
5. Jamais `confirm`, `alert` ni `prompt`. Utiliser `confirmer`, `dire`, `reussir`, `essayer`.
6. La couleur est réservée à l'état du site d'un commerce, et le rouge aux erreurs et aux actions destructrices. Le reste est en gris.
7. Vérifier en clair et en sombre. Le sombre est le thème de départ.
8. Le navigateur n'applique pas la CSP de l'app. Un `fetch`, une police ou une image venus d'Internet marchent dans le navigateur et sont bloqués dans l'app (§ 13).

## 2. Lancer l'interface seule

Node 24 ou plus.

```
cd front
npm ci
npm run dev
```

Ouvrir `http://127.0.0.1:5173`. Le port est fixe (`strictPort` dans `front/vite.config.ts`) : s'il est pris, Vite s'arrête au lieu d'en choisir un autre.

Sans Tauri, `api.ts` charge `front/src/lib/simule.ts`, une fausse app complète en mémoire. Recharger la page efface tout ce qui a été fait, sauf ce qui est dans `localStorage` (thème, dernier bilan Notion).

| Paramètre | Valeurs | Effet |
|---|---|---|
| `?etat=` | `normal` (par défaut) | Des commerces, des brouillons, un historique |
| | `vide` | Assistant terminé, aucun commerce |
| | `premier` | Premier lancement : l'assistant s'ouvre |
| | `long` | 15 000 commerces, pour le défilement et les filtres |
| | `encours` | Une recherche tourne |
| | `erreur` | Les commandes de la table `PANNES` échouent, et les tâches s'arrêtent en route |
| `&theme=` | `clair`, `sombre` | Thème de cette page, sans changer le choix gardé |

L'écran vient après `#`. Exemple complet : `http://127.0.0.1:5173/?etat=long&theme=clair#resultats`. Changer seulement ce qui suit `#` ne recharge pas la page.

Pièges :

- `npm run build`, puis ouvrir `front/dist/` dans un navigateur, ne marche pas : « Cette page s'ouvre dans l'app. » Le simulateur n'est pas dans la version construite.
- La fenêtre de l'app affiche `front/dist/`, inscrit dans l'exe à la compilation. Après un changement d'interface : `npm run build`, puis recompiler l'app. Sinon, tu regardes l'ancienne interface.
- `front/dist/` n'est pas suivi par git. Sur un dépôt neuf, le construire avant de compiler `crates/app`.
- Vite refuse un second serveur pour le même projet, même sur un autre port. Arrêter `npm run dev` avant de lancer les captures (§ 14).

## 3. Dossiers

```
front/
  index.html             thème sombre posé dès la première image
  vite.config.ts         port, navigateurs visés (Chrome 120, Safari 17.2)
  tsconfig.json          contentMappers : obligatoire (§ 15)
  public/tuile.png       fausse image de carte, pour le navigateur
  src/
    main.ts              styles, puis App.svelte
    App.svelte           démarrage, choix de l'écran, Confirmation et Toasts
    ecrans/              un fichier par écran
    composants/          pièces partagées, et morceaux d'écran (Fiche, Filtres, Emails*)
    composants/reglages/ une section de Réglages par fichier, et leurs champs
    lib/                 magasins (*.svelte.ts) et fonctions (*.ts)
    styles/              tokens.css, commun.css, app.css, polices.css
```

Un fichier qui utilise `$state`, `$derived` ou `$effect` hors d'un composant doit finir par `.svelte.ts`. On l'importe sans `.ts` : `from "./lib/appli.svelte"`.

## 4. Magasins

Un magasin est une classe avec des champs `$state`, dont une seule instance est exportée. Il garde ses données quand on change d'écran ; un composant, non.

| Fichier dans `front/src/lib/` | Export | Rôle |
|---|---|---|
| `appli.svelte.ts` | `appli` | Écran courant, état général (`etat`), tâche en cours (`tache`, `occupee`), `version`, navigation |
| `reglages.svelte.ts` | `reglages` | `vue` : les réglages et l'état des clés, jamais leur valeur. `enregistrer(changements)` |
| `liste.svelte.ts` | `liste` | Commerces filtrés, lus par tranches de 200, et fiche ouverte. `DEPART` : filtres de départ |
| `recherche.svelte.ts` | `recherche` | Réponses de l'écran Recherche, aperçu, lancement |
| `emails.svelte.ts` | `emails` | Étapes choisir, relire, envoyer, historique ; brouillon ouvert |
| `bilan.svelte.ts` | `bilanNotion` | Dernier bilan Notion, dans `localStorage` |
| `messages.svelte.ts` | `confirmer`, `dire`, `reussir`, `echouer`, `essayer` | Messages et questions (§ 9) |
| `preferences.svelte.ts` | `preferences` | Thème et transparence, dans `localStorage` |

Autres fichiers utiles de `front/src/lib/` :

- `format.ts` : `nombre`, `pluriel`, `pourcent`, `moment`, `dateCourte`, `distance`, `typo`, et les libellés `ETATS`, `RESULTATS`. À regarder avant d'écrire une fonction de mise en forme.
- `annonces.ts` : message affiché à la fin de chaque tâche.
- `taches.ts` : titre, progression et temps restant d'une tâche.
- `icones.ts` : les icônes. `actions.ts` : focus et liens. `leaflet.ts` : cartes.
- `notes.ts` et `fermeture.ts` : enregistrement de la saisie, y compris quand la fenêtre se ferme.

### Relire les données au bon moment

`appli.version` grandit quand les données ont changé : fin d'une tâche, réglages enregistrés, appel à `appli.actualiser()`. Un écran qui affiche des données la lit dans un effet :

```ts
$effect(() => { void appli.version; void lire(); });
```

Si ton action change un compteur de `appli.etat` (nombre de commerces, brouillons, relances), appelle `appli.actualiser()` après elle.

`appli.etat` et `reglages.vue` valent `null` avant le démarrage. `App.svelte` n'affiche les écrans qu'une fois les deux chargés : dans un écran, `appli.etat!` et `reglages.vue!` sont donc sûrs.

### Réponses en retard

Deux demandes peuvent se croiser. Les écrans numérotent leurs demandes et ignorent une réponse dépassée. Modèle dans `charger()` de `front/src/ecrans/Tableau.svelte`. À reprendre dès qu'un filtre ou une saisie relance une lecture.

## 5. Parler à Rust

```
composant -> api.exclure(...) -> demander("exclure", { email })
          -> crates/app/src/coquille.rs : recevoir()
          -> crates/core/src/commandes/mod.rs : executer()
          -> crates/core/src/commandes/suivi.rs : exclure()
```

Ce projet n'utilise pas les `#[tauri::command]` habituels. Conséquences :

- **Les noms de paramètres ne sont pas convertis.** Écrire `osm_id` des deux côtés, pas `osmId`.
- Un paramètre obligatoire absent ou mal typé donne « Demande illisible ». Un paramètre facultatif mal nommé est en général ignoré sans rien dire. Vérifier l'orthographe.
- Une erreur Rust arrive sous la forme `{ code, error }`. `api.ts` en fait une `ErreurApp` : `message` est une phrase affichable telle quelle, `code` vaut `saisie`, `introuvable`, `occupe`, `annule`, `service`, `interne`, ou un code d'accord comme `region`.
- Rust envoie deux événements : `tache` (progression) et `fermeture`. `suivre()`, dans `api.ts`, est la seule façon de les écouter.

### Ajouter une commande

La marche à suivre est dans [RECETTES.md](RECETTES.md), recette 2. Pour voir une commande complète, suis `exclure` dans les cinq fichiers. Ce qu'il faut savoir côté interface :

- **`types.ts` se recopie à la main** depuis la structure Rust, avec les mêmes noms de champs. Un `Option` devient `| null`. Rien n'est généré : une faute ici ne se voit que dans la vraie app.

```ts
export interface Exclusion { email: string; raison: string; ajoutee_le: string }
```

- **`api.ts`** : une ligne dans `api`, au bon paragraphe.

```ts
exclure: (email: string) => demander<T.Exclusion[]>("exclure", { email }),
```

- **`simule.ts`** : une entrée dans `COMMANDES`, avec les mêmes refus que Rust. `refus(phrase, code)` imite une erreur. Sans cette entrée, le navigateur répond « Commande inconnue ». Si la commande peut tomber en panne à cause du réseau, l'ajouter aussi à `PANNES`.

Une commande qui a besoin de la fenêtre (dialogue de fichier, lien, fermeture) se place dans le `match` de `recevoir`, dans `crates/app/src/coquille.rs`, et non dans la table.

Pour finir : `npm run check` dans `front/`, puis `cargo test --workspace` à la racine.

### Ajouter un réglage

La marche à suivre est dans [RECETTES.md](RECETTES.md), recette 1.

`reglages.enregistrer({ analyse: { concurrence: 8 } })` ne change que les champs donnés. Rust refuse un réglage inconnu ; le simulateur l'accepte.

## 6. Navigation

L'adresse porte l'écran : `#resultats`, ou `#reglages/emails` pour une section. Un lien est un vrai `<a href="#emails">`. Dans le code : `appli.aller("reglages", "emails")`.

Écrans : `recherche` (départ), `resultats`, `tournee`, `emails`, `tableau`, `notion`, `reglages`. `tournee` n'est pas dans la barre latérale : on y va depuis Résultats. L'assistant n'a pas d'adresse ; il s'affiche tant qu'il n'est pas terminé, ou quand `appli.assistant` vaut `true`.

### Ajouter un écran

La marche à suivre est dans [RECETTES.md](RECETTES.md), recette 6. **Si l'écran est oublié dans `front/src/App.svelte`, c'est Réglages qui s'affiche, sans erreur** : c'est la branche `{:else}`.

Squelette d'un écran, avec son état vide :

```svelte
<script lang="ts">
  import EnTete from "../composants/EnTete.svelte";
  import Icone from "../composants/Icone.svelte";
  import Vide from "../composants/Vide.svelte";
  import { api } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { pluriel } from "../lib/format";
  import { essayer } from "../lib/messages.svelte";
  import type { Exclusion } from "../lib/types";

  let exclus = $state.raw<Exclusion[]>([]);
  async function lire() {
    exclus = (await essayer(api.exclusions)) ?? exclus;
  }
  // Relu à l'arrivée, puis à chaque fois que les données changent.
  $effect(() => { void appli.version; void lire(); });
</script>

<main class="page">
  <EnTete titre="Rapports" sousTitre={pluriel(exclus.length, "adresse exclue", "adresses exclues")} />
  <div class="page-body">
    {#if !exclus.length}
      <Vide icone="inbox" titre="Rien à montrer" texte="Les adresses exclues apparaîtront ici.">
        <a class="btn btn-primary btn-lg" href="#emails"><Icone nom="mail" />Ouvrir Emails</a>
      </Vide>
    {/if}
  </div>
</main>
```

### Ajouter une section à Réglages

Créer un fichier dans `front/src/composants/reglages/`, avec `Section` comme racine, puis l'ajouter à `SECTIONS` dans `front/src/ecrans/Reglages.svelte`. L'`id` doit être le même aux deux endroits.

## 7. Composants réutilisables

À chercher ici avant d'en écrire un. Les propriétés suivies de `?` sont facultatives.

| Composant | Propriétés | Usage |
|---|---|---|
| `EnTete` | `titre`, `sousTitre?`, `avant?`, contenu | En-tête d'écran. Le contenu se place à droite |
| `Vide` | `icone`, `titre`, `texte`, contenu | État vide, avec un seul bouton |
| `Icone` | `nom`, `taille?` (`sm`, `md`, `lg`, `xl`), `couleur?` | Icône de `icones.ts` |
| `Segments` | `options`, `valeur`, `etiquette`, `capsule?`, `largeur?`, `changer?` | Choix parmi quelques options |
| `Feuille` | `ouverte`, `titre`, `texte?`, `largeur?`, `fermer`, `corps?`, `actions` | Fenêtre modale |
| `Popover` | `ouvert`, `ancre`, `etiquette`, `largeur?`, `debut?`, `fermer`, contenu | Petit panneau sous un bouton |
| `Progression` | `part` (0 à 1, ou `null`), `etiquette`, `grande?` | Barre de progression |
| `EtatSite` | `etat`, `texte?` | Badge de l'état du site |
| `Anneau` | `score`, `etat` | Score de 0 à 100 |
| `CarteLieu` | `lieu`, `rayon` | Petite carte d'une zone |

Dans `front/src/composants/reglages/` :

| Composant | Propriétés | Usage |
|---|---|---|
| `Section` | `id`, `titre`, `intro?`, contenu | Une section |
| `Champ` | `libelle`, `valeur`, `enregistrer`, `aide?`, `type?`, `indication?`, `lignes?`, `min?`, `max?`, `unite?`, `large?`, contenu | Texte ou nombre, enregistré quand on quitte le champ |
| `Interrupteur` | `libelle`, `actif`, `changer`, `aide?`, `inactif?` | Oui ou non |
| `Cle` | `cle`, `libelle`, `aide?`, `indication?`, `masculin?`, `suite?` | Clé ou mot de passe |
| `Essai` | `libelle`, `bouton`, `essayer`, `aide?`, `inactif?` | Bouton « Tester » et sa réponse |

`Champ` et `Interrupteur` attendent une fonction qui **lève** une erreur en cas de refus : ils l'affichent sous le champ. Ne pas l'entourer d'`essayer`, qui avalerait l'erreur. Même règle pour `Essai`.

### Exemples

Choix segmenté. Avec `changer`, l'écran décide et peut refuser ; sans lui, utiliser `bind:valeur`.

```svelte
<Segments options={[{ valeur: 7, libelle: "7 jours" }, { valeur: 30, libelle: "30 jours" }]}
  bind:valeur={jours} etiquette="Période" largeur="260px" />
```

Réglages :

```svelte
<div class="group lens">
  <Champ libelle="Votre ville" valeur={reglages.vue!.reglages.ville} enregistrer={(v) => reglages.enregistrer({ ville: v })} />
  <Interrupteur libelle="Je travaille à plusieurs" actif={reglages.vue!.reglages.a_plusieurs}
    changer={(v) => reglages.enregistrer({ a_plusieurs: v })} />
</div>
```

`Champ` rend toujours du texte : pour un nombre, écrire `Number(v)`.

Feuille avec un champ. `Feuille` place le focus, garde Tab à l'intérieur, ferme avec Échap et rend le focus :

```svelte
<Feuille {ouverte} titre="Enregistrer ce filtre" fermer={() => (ouverte = false)}>
  {#snippet corps()}
    <div class="field"><label class="label" for="{id}-nom">Nom</label><input class="input" id="{id}-nom" bind:value={nom}></div>
  {/snippet}
  {#snippet actions()}
    <button class="btn" type="button" onclick={() => (ouverte = false)}>Annuler</button>
    <button class="btn btn-primary" type="button" disabled={!nom.trim()} onclick={enregistrer}>Enregistrer</button>
  {/snippet}
</Feuille>
```

`id` vient de `const id = $props.id();`, unique pour chaque composant.

Popover :

```svelte
<button class="btn btn-lens" type="button" bind:this={bouton} aria-haspopup="dialog" aria-expanded={ouvert}
  onclick={() => (ouvert = !ouvert)}>Options</button>
<Popover {ouvert} ancre={bouton} etiquette="Options" fermer={() => (ouvert = false)}>...</Popover>
```

`Feuille` et `Popover` se déplacent sous `<body>` (attachement `versCorps`). Deux raisons : une surface de verre dans une autre ne floute que son parent, et un parent en `overflow: hidden` la couperait. Un style de l'écran qui compte sur la position de la feuille dans la page ne l'atteindra donc pas.

## 8. Styles et design

Quatre feuilles, chargées dans l'ordre par `main.ts` :

- `tokens.css` : toutes les variables, clair puis sombre. Copie exacte de `design/tokens.css` ; changer les deux ensemble.
- `commun.css` : les classes des composants, reprises de `design/commun.css` avec quelques différences.
- `app.css` : ce que l'app ajoute, dont l'impression.
- `polices.css` : Inter, embarquée.

Ce qui ne sert qu'à un composant va dans son bloc `<style>`, limité à ce composant. Pour atteindre un enfant d'un autre composant : `:global(...)`.

Classes les plus utiles : `page`, `page-body`, `section`, `section-title`, `group lens` avec des `row`, `field`, `label`, `input`, `hint`, `error-text`, `check`, `switch`, `banner lens`, `capsule glass`, `chip`, `skeleton`, `spinner`, `muted`, `num` (chiffres alignés), `sr` (texte pour lecteur d'écran seul). Boutons : `btn` plus `btn-primary`, `btn-lens`, `btn-danger`, `btn-sm`, `btn-lg`, `btn-round`.

Règles à tenir (le détail est dans `design/DESIGN.md`) :

- **Aucune couleur en dur.** Utiliser `var(--text)`, `var(--text-2)`, `var(--sep)`, `var(--ink)`. Une couleur écrite à la main casse un des deux thèmes.
- **La couleur dit l'état du site, rien d'autre.** Le mot l'accompagne toujours. Le potentiel se lit à la graisse. `--danger` sert aux erreurs et aux suppressions.
- **Une seule action principale** (`btn-primary`) par zone.
- **Le verre est pour ce qui flotte** : barre latérale, capsules, fiche, feuilles, popovers. Jamais dans une ligne de tableau, un champ ou un texte. Pas de verre dans du verre : sur du verre, utiliser `lens`, sans flou.
- Espacements, rayons et durées viennent des jetons. Rayon intérieur = rayon extérieur moins la marge.
- Fenêtre minimale : 1100 x 700 px. Les formulaires font 880 px au plus.
- Lignes de tableau : 36 px. Résultats n'affiche que les lignes visibles et calcule leur place avec cette hauteur (`RANG`, dans `front/src/ecrans/Resultats.svelte`, et `36` dans `charger` de `liste.svelte.ts`). Changer la hauteur dans le CSS seul casse le défilement.
- Une fonction sans clé ou sans réglage est désactivée, avec une phrase qui dit pourquoi. Elle n'est pas cachée.
- Prévoir l'état vide, le chargement et l'erreur de chaque écran.

`docs/design/ECARTS.md` liste ce que l'app fait autrement que les maquettes, et pourquoi. Le lire avant de « corriger » une différence.

### Thème

`preferences.svelte.ts` pose sur `<html>` les attributs `data-theme`, `data-motion`, `data-transparency` et `data-contrast`. Le CSS réagit à ces attributs. Pour réagir aux animations réduites dans le code : `preferences.calme`.

Le thème de départ est écrit à trois endroits, à changer ensemble :

1. `lire()`, dans `front/src/lib/preferences.svelte.ts` ;
2. `data-theme="dark"`, dans `front/index.html` ;
3. `backgroundColor`, dans `crates/app/tauri.conf.json`.

Les deux derniers évitent un éclair blanc à l'ouverture. `DESIGN.md` et l'en-tête de `tokens.css` disent encore que le thème suit le système au départ : c'est faux, il est sombre.

## 9. Messages et questions

`confirm` et `alert` sont interdits : dans une fenêtre Tauri, ils rendent une promesse. `if (confirm(...))` serait donc toujours vrai, et l'action partirait sans accord.

```ts
const oui = await confirmer({
  titre: "Retirer cette adresse ?", texte: "Elle pourra de nouveau recevoir un email.", oui: "Retirer", danger: true,
});
if (!oui) return;
const liste = await essayer(() => api.retirerExclusion(email));
if (liste) reussir("Adresse retirée.");
```

| Fonction | Rôle |
|---|---|
| `confirmer({ titre, texte, oui, non?, danger?, mot? })` | Pose une question, rend `true` ou `false`. `mot` : mot à taper, pour ce qui ne se rattrape pas |
| `essayer(action)` | Lance l'action. En cas d'échec, affiche l'erreur et rend `undefined` |
| `dire(texte, { genre })` | Message en bas : `info`, `succes` ou `erreur` |
| `reussir(texte, action?, faire?)` | Message de réussite, avec un bouton facultatif (« Annuler ») |
| `echouer(e)` | Affiche une erreur attrapée |

- `essayer` rend aussi `undefined` si l'action réussit sans rien rendre. Pour distinguer les deux, rendre `true` : `essayer(async () => { await api.emailsRetirer(id); return true; })`.
- Une nouvelle question répond « non » à celle qui était ouverte.
- Trois messages au plus à la fois. Une erreur ou un message avec bouton reste 10 secondes, les autres 5.
- Une erreur de saisie s'affiche sous le champ, pas dans un message.

**Garde-fou à ne pas affaiblir** : aucun email ne part sans confirmation, et couper le mode test demande de taper ENVOYER. Rust vérifie aussi ces règles.

## 10. Tâches longues

Recherche, analyse, synchronisation, rédaction, envoi : une seule tâche à la fois. La commande rend tout de suite un numéro, puis la progression arrive par l'événement `tache`, dix fois par seconde au plus.

```svelte
<script lang="ts">
  const t = $derived(appli.tache?.kind === "sync" && appli.tache.status === "running" ? appli.tache : null);
  appli.quandFinie(["sync"], () => void lire());
</script>

{#if t}<Progression part={partTache(t)} etiquette={titreTache(t)} /><span class="num">{texteTache(t)}</span>{/if}
```

- Désactiver le bouton de départ avec `disabled={appli.occupee}`, et dire pourquoi à côté.
- `await api.synchroniser()` revient au départ, pas à la fin. Ne pas afficher « Terminé » après.
- Le message de fin vient de `annonces.ts`, quel que soit l'écran ouvert. L'écran relit seulement ses données : un second message ferait doublon.
- `quandFinie` s'appelle pendant la création du composant, pas dans une fonction ni après un `await` : elle contient un `$effect`.
- La barre latérale montre déjà la tâche et son bouton d'arrêt (`appli.annulerTache()`).
- `total` à 0 veut dire « durée inconnue » : `partTache` rend `null` et la barre devient indéterminée.
- Une annulation n'est pas une erreur. Ce qui est déjà fait est gardé, et le message le dit.

Nouveau genre de tâche : [RECETTES.md](RECETTES.md), recette 13. Commencer par `GenreTache` dans `types.ts` : `npm run check` signale ensuite les oublis dans `taches.ts`, `annonces.ts` et `simule.ts`.

Le genre `import` existe encore dans ces fichiers, mais plus rien ne le lance. C'est un reste.

### Saisie en cours et fermeture

À la fermeture de la fenêtre, `fermeture.ts` envoie `change` puis `blur` au dernier champ modifié, et attend les demandes en cours, deux secondes au plus. Un champ qui s'enregistre seul doit donc le faire sur `change` ou `blur`. S'il attend une minuterie, sa saisie peut se perdre : voir comment `notes.ts` s'en protège.

## 11. Accessibilité

- Un `<button type="button">` pour une action, un `<a href>` pour aller ailleurs. Pas de `<div onclick>` : `npm run check` le refuse.
- Un bouton sans texte a un `aria-label`. Dans une liste, il nomme l'élément : `aria-label="Retirer {x.email}"`.
- Chaque champ a un `<label>` visible. Une erreur est reliée par `aria-invalid` et `aria-describedby`.
- Un message qui change a `role="status"`, une erreur de champ `role="alert"`.
- Tout marche au clavier : flèches dans le tableau et les segments, Échap pour fermer.
- `inert` sur ce qui est fermé mais reste dans la page.
- Ne pas retirer l'anneau de focus.
- Texte secondaire : `--text-2` au minimum. Plus clair, il devient illisible.

## 12. Textes

- Français, vouvoiement, phrases courtes, des faits.
- Bouton : un verbe et son objet (« Envoyer 13 emails », pas « OK »).
- Erreur : la cause, puis quoi faire. Jamais de reproche.
- Apostrophe typographique `’` dans les textes affichés. Pas de tiret cadratin, pas d'emoji.
- « Email », pas « e-mail » ni « mail ».
- Nombres : `nombre(n)`. Accords : `pluriel(3, "commerce")`. Par défaut, chaque mot prend un « s » ; sinon donner le pluriel : `pluriel(n, "commerce gardé", "commerces gardés")`.
- Une phrase venue de Rust passe par `typo()`, qui pose les apostrophes et les espaces insécables. `dire`, `reussir` et `echouer` le font déjà ; `confirmer` et le reste de la page, non.
- Un nombre absent reste vide. Ne pas afficher 0 à la place d'une valeur inconnue.

**Les noms de commerces et leurs adresses viennent d'OpenStreetMap, que tout le monde peut modifier.** Ne jamais les mettre dans `{@html}` ni `innerHTML`. Le seul `{@html}` du projet est dans `Icone.svelte`, avec des tracés fixes. Hors de Svelte (bulles de carte, impression), écrire avec `textContent`.

## 13. Réseau et sécurité

La CSP de `crates/app/tauri.conf.json` n'autorise que les fichiers de l'app, le dialogue avec Rust et les images de carte servies par Rust. Sont bloqués : `fetch` vers Internet, polices, scripts et images distants, scripts écrits dans le HTML, iframes, envoi classique d'un formulaire. Tout `onsubmit` commence donc par `e.preventDefault()`.

Ne pas élargir la CSP. Un nouveau service s'appelle depuis Rust : [RECETTES.md](RECETTES.md), recette 11.

Le test d'`adresses.rs` lit `front/src`, `crates/core/src` et `crates/app/src`, et refuse toute adresse absente de ses listes. `APPELES` : services appelés. `CITES` : adresses seulement écrites ou ouvertes dans le navigateur. À savoir :

- Une adresse dans un texte indicatif (`placeholder`) compte.
- Seules les lignes qui commencent par `//` sont ignorées. Un commentaire `/** */` ou `<!-- -->` compte.
- `simule.ts`, les fichiers `.test.` et les noms en `.test` sont exemptés.
- `npm run check` ne lance pas ce test. C'est `cargo test -p prospection-core --test adresses`.

Les liens `http`, `mailto:` et `tel:` sont interceptés par `intercepterLiens()` et ouverts par Rust dans le navigateur de l'ordinateur. Un `<a href="https://...">` normal suffit. `window.open` contournerait ce contrôle.

Une clé ou un mot de passe s'envoie à Rust et ne revient jamais : l'interface sait seulement s'il est enregistré. Ne rien en garder dans `localStorage` ni dans la console.

## 14. Vérifier

| Commande | Où | Ce qu'elle vérifie |
|---|---|---|
| `npm run check` | `front/` | Types, Svelte, accessibilité, CSS inutile |
| `npm run build` | `front/` | Construction de l'interface |
| `cargo test --workspace` | racine | Rust, commandes et adresses permises |
| `node tests/app/captures.mjs` | racine | Photo de chaque écran, et erreurs de console |

`npm test` existe, mais il n'y a aucun test d'interface : il réussit sans rien vérifier.

### Captures

```
node tests/app/captures.mjs                     tous les écrans
node tests/app/captures.mjs resultats emails    ceux dont le nom commence ainsi
```

Le script lance son propre Vite et un Edge sans fenêtre, puis photographie chaque écran en clair et en sombre, à 1280 x 800 et 1920 x 1080. Les images vont dans `docs/design/captures/`, non suivi par git. Il finit avec le code 1 si une page a eu une erreur : c'est aussi un test. Regarder ensuite les images.

- Arrêter `npm run dev` avant (§ 2).
- Pour photographier et essayer un clic, ajouter une ligne à `ECRANS`, avec des `gestes` faits dans l'ordre : `{ clic: "sélecteur CSS" }`, `{ bouton: "texte exact" }`, `{ voir: "sélecteur" }` (attend que l'élément soit là). Un geste impossible compte comme une erreur. Exemple : `resultats-fiche`.
- Si Edge est ailleurs, donner son chemin dans la variable `EDGE`.
- Le script clique sur les boutons d'après leur texte exact (« Carte », « 2. Relire »). Renommer un bouton oblige à corriger `ECRANS` dans ce fichier.

`tests/app/parcours.mjs`, lancé par `sh tests/app/essai.sh`, parcourt la vraie app avec des services simulés. Il retrouve lui aussi les éléments par leur texte, et il ouvre une fenêtre à l'écran : prévenir l'utilisateur avant.

## 15. Pièges de Svelte 5 et TypeScript 7

Vérifiés avec Svelte 5.63, svelte-check 4.8 et TypeScript 7.1. Beaucoup d'exemples connus sont plus anciens : ils donnent ici un avertissement ou une erreur, donc un échec.

| Ne pas écrire | Écrire |
|---|---|
| `class:actif={x}` | `class={["btn", x && "actif"]}` |
| `on:click={f}` | `onclick={f}` |
| `<slot />` | `{@render children?.()}`, avec `children` dans `$props()` |
| `use:action` | `{@attach attachement}` |
| `export let a` | `let { a }: { a: number } = $props();` |
| `$: b = a * 2` | `const b = $derived(a * 2);` |
| `let n = 0`, puis `n++` affiché | `let n = $state(0);` |
| `const copie = a`, où `a` est une propriété | `$derived(a)`, ou `untrack(() => a)` pour garder la valeur de départ |

- **`$state.raw` pour ce qui vient de Rust.** L'objet n'est pas suivi en profondeur : le remplacer, ne pas le modifier. `liste.lignes[0] = x` n'affiche rien ; `liste.lignes = copie` marche. Même règle pour un `Set` : en créer un nouveau, comme `cocher` dans `emails.svelte.ts`.
- **`$state` profond est un proxy.** Avant de le transmettre : `$state.snapshot(f)`, comme dans `Filtres.svelte`.
- **Un effet suit tout ce qu'il lit avant le premier `await`.** `void appli.version;` sert à suivre une valeur sans l'utiliser. `untrack` fait l'inverse. Un effet qui écrit ce qu'il lit tourne en boucle.
- **`contentMappers` dans `front/tsconfig.json` est obligatoire.** TypeScript 7 ne lit les fichiers `.svelte` que grâce à `@sveltejs/ts-content-mapper`. Sans lui, `npm run check` échoue avec « No Svelte file is part of the TypeScript program ».
- **`npx tsc` ne marche pas ici** : il demande `--runExternalCode`. Utiliser `npm run check`.
- `noUncheckedIndexedAccess` : `tableau[0]` peut être `undefined`. Le tester, ou écrire `!` si c'est certain.
- `verbatimModuleSyntax` : un type s'importe avec `import type`.
- `noUnusedLocals` : une variable ou un import inutile est une erreur.
- Une classe CSS inutilisée dans un `<style>` est un avertissement, donc un échec.
- `svelte-ignore` ne sert que trois fois dans le projet. Corriger la cause d'abord.

## 16. Avant de dire que c'est fini

1. `npm run check` à 0 erreur et 0 avertissement.
2. L'écran regardé avec `normal`, `vide`, `erreur` et `long`, en clair et en sombre, à 1100 x 700.
3. Le parcours fait au clavier seul.
4. `node tests/app/captures.mjs <écran>` sans erreur.
5. Si une commande ou une adresse a changé : `cargo test --workspace`.
6. Dire à l'utilisateur ce qui n'a été vu qu'avec le simulateur. Il ne prouve rien sur Rust ni sur les vrais services.
