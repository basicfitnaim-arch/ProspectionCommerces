<script lang="ts">
  import { onMount, tick } from "svelte";
  import CarteCommerces from "../composants/CarteCommerces.svelte";
  import EtatSite from "../composants/EtatSite.svelte";
  import Feuille from "../composants/Feuille.svelte";
  import Fiche from "../composants/Fiche.svelte";
  import Filtres from "../composants/Filtres.svelte";
  import Icone from "../composants/Icone.svelte";
  import Segments from "../composants/Segments.svelte";
  import Vide from "../composants/Vide.svelte";
  import { api } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { classePotentiel, etatDe, nombre, pluriel } from "../lib/format";
  import type { NomIcone } from "../lib/icones";
  import { DEPART, liste } from "../lib/liste.svelte";
  import { confirmer, essayer, reussir } from "../lib/messages.svelte";
  import type { Filtres as Criteres, GroupeTypes, Ligne, Tri } from "../lib/types";

  const TETE = 188, COLONNES = 32, RANG = 36, MARGE = 10;
  const VUES: { valeur: "table" | "carte"; libelle: string; icone: NomIcone }[] = [
    { valeur: "table", libelle: "Tableau", icone: "table" }, { valeur: "carte", libelle: "Carte", icone: "map" }];
  const ENTETES: { libelle: string; largeur: string; tri?: Tri; droite?: boolean }[] = [
    { libelle: "Nom", largeur: "21%", tri: "name" }, { libelle: "Catégorie", largeur: "11%", tri: "category" }, { libelle: "Adresse", largeur: "15%" },
    { libelle: "Téléphone", largeur: "14%" }, { libelle: "État du site", largeur: "15%", tri: "site_state" }, { libelle: "Score", largeur: "6%", tri: "score", droite: true },
    { libelle: "Potentiel", largeur: "8%", tri: "potential" }, { libelle: "Statut", largeur: "10%", tri: "status" }];
  const DE_BASE: { nom: string; libelle: string; filtres: Criteres }[] = [
    { nom: "tous", libelle: "Tous", filtres: DEPART },
    { nom: "sans", libelle: "Sans site", filtres: { ...DEPART, states: ["Site non trouvé (à vérifier)"] } },
    { nom: "fort", libelle: "Fort potentiel", filtres: { ...DEPART, potentials: ["Fort"] } },
    { nom: "relance", libelle: "À relancer", filtres: { ...DEPART, relance_due: true, sort: "relance", dir: "asc" } },
    { nom: "nouveaux", libelle: "Nouveaux", filtres: { ...DEPART, nouveaux: true } }];

  let defileur = $state<HTMLElement>(), hauteur = $state(0), haut = $state(liste.defilement);
  let boutonFiltres = $state<HTMLButtonElement>();
  let filtresOuverts = $state(false), enregistrer = $state(false), nomDuJeu = $state("");
  let groupes = $state.raw<GroupeTypes[]>([]);
  let saisie = $state(liste.filtres.q ?? "");
  /** Dernier texte parti de ce champ : la liste qui revient ne doit pas effacer ce qui a été tapé depuis. */
  let cherchee = liste.filtres.q ?? "";
  let classeEntree = $state("");
  let zone = $state("");
  let attente: ReturnType<typeof setTimeout> | undefined;
  const id = $props.id();

  const debut = $derived(Math.max(0, Math.min(Math.floor((haut - COLONNES) / RANG) - MARGE, liste.total - 1)));
  const fin = $derived(Math.min(liste.total, Math.ceil((haut + Math.max(0, hauteur - TETE - COLONNES)) / RANG) + MARGE));
  const visibles = $derived(liste.lignes.slice(debut, fin));
  const vide = $derived(!liste.chargement && !liste.panne && appli.etat!.count === 0);
  const compte = $derived(liste.chargement ? "Chargement des commerces…" : liste.panne ? "Liste non chargée" : vide ? "Aucun commerce dans la base"
    : `${liste.total ? pluriel(liste.total, "commerce") : "Aucun commerce"} sur ${nombre(appli.etat!.count)}${zone ? `, ${zone}` : ""}`);

  onMount(() => {
    void liste.ouvrir().then(async () => { await tick(); if (defileur) defileur.scrollTop = liste.defilement; });
    void essayer(async () => { groupes = await api.types(); });
    return () => clearTimeout(attente);
  });
  $effect(() => { void liste.voir(debut, fin); });
  // Les commerces ont changé derrière : la liste se relit sans bouger.
  let version = appli.version;
  $effect(() => { if (appli.version !== version) { version = appli.version; if (!appli.occupee) void liste.charger(true); } });
  // Entrée des lignes (M8) : la classe part ensuite, pour que le défilement n'anime rien.
  let entree = 0;
  $effect(() => {
    if (liste.entree === entree) return;
    entree = liste.entree;
    classeEntree = entree % 2 ? "rows-a" : "rows-b";
    if (defileur) defileur.scrollTop = 0;
    zone = liste.filtres.zones?.length === 1 ? liste.filtres.zones[0]! : "";
    const q = liste.filtres.q ?? "";
    if (q !== cherchee) { clearTimeout(attente); saisie = cherchee = q; }
    const fin = setTimeout(() => (classeEntree = ""), 900);
    return () => clearTimeout(fin);
  });

  function defiler() {
    haut = liste.defilement = defileur!.scrollTop;
  }
  function chercher() {
    clearTimeout(attente);
    attente = setTimeout(() => { cherchee = saisie.trim(); void liste.filtrer({ ...liste.filtres, q: cherchee }); }, 120);
  }
  function trier(tri: Tri) {
    const { sort, dir } = liste.filtres;
    const naturel = tri === "potential" || tri === "first_seen" ? "desc" : "asc";
    void liste.filtrer({ ...liste.filtres, sort: tri, dir: sort === tri ? (dir === "asc" ? "desc" : "asc") : naturel }, liste.jeu);
  }
  function montrer(rang: number) {
    if (!defileur || rang < 0) return;
    const y = COLONNES + rang * RANG, visible = defileur.clientHeight - TETE;
    if (y - COLONNES < defileur.scrollTop) defileur.scrollTop = y - COLONNES;
    else if (y + RANG > defileur.scrollTop + visible) defileur.scrollTop = y + RANG - visible;
  }
  async function avancer(pas: number) {
    if (!(await liste.avancer(pas))) return;
    montrer(liste.rang);
    await tick();
    defileur?.querySelector<HTMLElement>("tr.is-selected .cell-name")?.focus({ preventScroll: true });
  }
  function clavier(e: KeyboardEvent) {
    const pas = { ArrowDown: 1, ArrowUp: -1, PageDown: 12, PageUp: -12 }[e.key];
    if (pas) { e.preventDefault(); void avancer(pas); }
  }
  function clavierFenetre(e: KeyboardEvent) {
    if (e.key === "Escape" && liste.ouverte && !document.querySelector(".sheet.is-open, .popover.is-open")) {
      liste.fermer();
      defileur?.querySelector<HTMLElement>("tr.is-selected .cell-name")?.focus({ preventScroll: true });
    }
  }

  const jetons = $derived.by(() => {
    const f = liste.filtres, noms = (cles: string[], table: Record<string, string>) => cles.map((c) => table[c] ?? c).join(", ");
    const tous: [string, string, (keyof Criteres)[]][] = [];
    if (f.zones?.length) tous.push(["Zone", f.zones.join(", "), ["zones"]]);
    if (f.groups?.length) tous.push(["Catégorie", noms(f.groups, Object.fromEntries(groupes.map((g) => [g.key, g.label]))), ["groups"]]);
    if (f.cats?.length) tous.push(["Métier", f.cats.join(", "), ["cats"]]);
    if (f.states?.length) tous.push(["État", f.states.map((e) => etatDe(e).court).join(", "), ["states"]]);
    if (f.potentials?.length) tous.push(["Potentiel", f.potentials.join(", "), ["potentials"]]);
    if (f.statuses?.length) tous.push(["Statut", noms(f.statuses, appli.etat!.statuts), ["statuses"]]);
    if (f.assigned?.length) tous.push(["Assigné à", f.assigned.join(", "), ["assigned"]]);
    if (f.phone) tous.push(["", "Avec un téléphone", ["phone"]]);
    if (f.nophone) tous.push(["", "Sans téléphone", ["nophone"]]);
    if (f.email) tous.push(["", "Avec un email", ["email"]]);
    if (f.relance_due) tous.push(["", "À relancer", ["relance_due"]]);
    if (f.nouveaux) tous.push(["", "Nouveaux", ["nouveaux"]]);
    if (f.hide_chains === false) tous.push(["", "Avec les enseignes", ["hide_chains"]]);
    if (f.hide_dnc === false) tous.push(["", `Avec « ${appli.etat!.statuts.ne_pas_contacter} »`, ["hide_dnc"]]);
    if (f.show_gone) tous.push(["", "Avec les disparus", ["show_gone"]]);
    if (f.ids) tous.push(["", pluriel(f.ids.length, "commerce choisi"), ["ids"]]);
    return tous;
  });
  function retirer(cles: (keyof Criteres)[]) {
    const f = { ...liste.filtres };
    for (const c of cles) delete f[c];
    void liste.filtrer(f);
  }

  const texteEtat = (l: Ligne) => (l.verifie ? "Pas de site" : l.site_possible ? "Site à confirmer" : "");

  async function exporter() {
    await essayer(async () => {
      const chemin = await api.enregistrerFichier(await api.exporterCsv(liste.filtres));
      if (chemin) reussir(`Fichier enregistré : ${chemin}`);
    });
  }
  async function enregistrerJeu() {
    const nom = nomDuJeu.trim();
    if (!nom) return;
    const jeux = await essayer(() => api.enregistrerFiltres(nom, liste.filtres));
    if (!jeux) return;
    liste.jeux = jeux;
    liste.jeu = nom;
    enregistrer = false;
    reussir(`Filtre « ${nom} » enregistré.`);
  }
  async function supprimerJeu(nom: string) {
    if (!(await confirmer({ titre: "Supprimer ce filtre ?", texte: `« ${nom} » ne sera plus proposé. Les commerces ne changent pas.`, oui: "Supprimer le filtre", danger: true }))) return;
    const jeux = await essayer(() => api.supprimerFiltres(nom));
    if (jeux) { liste.jeux = jeux; if (liste.jeu === nom) void liste.filtrer({ ...DEPART }, "tous"); }
  }
</script>

<svelte:window onkeydown={clavierFenetre} />

{#if liste.vue === "carte" && !vide}<CarteCommerces />{/if}

<main class={["results", !liste.ouverte && "is-wide", liste.vue === "carte" && !vide && "view-carte"]}>
  <!-- Avant le tableau : Tab va de la ligne choisie à sa fiche. -->
  <header class="results-header veil">
    <div class="hdr-row">
      <div class="page-heading"><h1 class="page-title">Résultats</h1><p class="page-subtitle num" aria-live="polite">{compte}</p></div>
      <div class="capsule glass"><Segments options={VUES} bind:valeur={liste.vue} etiquette="Affichage" capsule largeur="210px" /></div>
      <div class="capsule glass">
        <a class="btn" href="#tournee" aria-label="Tournée terrain" title="Tournée terrain"><Icone nom="route" /><span class="long">Tournée terrain</span></a><span class="capsule-divider" aria-hidden="true"></span>
        <button class="btn" type="button" aria-label="Exporter en CSV" title="Exporter en CSV" disabled={!liste.total} onclick={exporter}><Icone nom="download" /><span class="long">Exporter en CSV</span></button>
      </div>
    </div>
    <div class="hdr-row" style="margin-top: 16px">
      <div class="search-field glass" style="flex: 1; min-width: 0">
        <Icone nom="search" couleur="var(--text-2)" />
        <span class="chips">
          {#each jetons as [genre, texte, cles] (cles[0])}
            <span class="chip" title={genre ? `${genre} : ${texte}` : texte}><span>{genre ? `${genre}\u00a0: ${texte}` : texte}</span>
              <button class="chip-x" type="button" aria-label="Retirer le filtre {genre} {texte}" onclick={() => retirer(cles)}><Icone nom="x" taille="sm" /></button></span>
          {/each}
        </span>
        <input type="search" aria-label="Rechercher un commerce" placeholder="Nom, rue, téléphone" bind:value={saisie} oninput={chercher}>
      </div>
      <button class="btn btn-lg glass" type="button" aria-haspopup="dialog" aria-expanded={filtresOuverts} bind:this={boutonFiltres} onclick={() => (filtresOuverts = !filtresOuverts)}>
        <Icone nom="filter" />Filtres{#if liste.nombreDeFiltres}<span class="filter-count num">{liste.nombreDeFiltres}</span>{/if}</button>
    </div>
    <div class="scopes" role="group" aria-label="Filtres enregistrés">
      {#each DE_BASE as j (j.nom)}<button class="scope" type="button" aria-pressed={liste.jeu === j.nom} onclick={() => liste.filtrer({ ...j.filtres }, j.nom)}>{j.libelle}</button>{/each}
      {#each liste.jeux as j (j.name)}
        <button class="scope" type="button" aria-pressed={liste.jeu === j.name} onclick={() => liste.filtrer(j.params, j.name)}>{j.name}</button>
        {#if liste.jeu === j.name}<button class="btn btn-xs" type="button" aria-label="Supprimer le filtre {j.name}" onclick={() => supprimerJeu(j.name)}><Icone nom="x" taille="sm" /></button>{/if}
      {/each}
      <button class="scope" type="button" style="color: var(--text)" onclick={() => { nomDuJeu = ""; enregistrer = true; }}><Icone nom="plus" taille="md" />Enregistrer ce filtre</button>
    </div>
  </header>

  <div class="scroller" bind:this={defileur} bind:clientHeight={hauteur} onscroll={defiler}>
    <div class="wrap">
      {#if vide}
        <Vide icone="storefront" titre="Aucun commerce pour l’instant" texte="Une recherche trouve les commerces d’une zone dans OpenStreetMap, puis analyse leur site. Les résultats arrivent ici.">
          <a class="btn btn-primary btn-lg" href="#recherche"><Icone nom="search" />Lancer une recherche</a>
        </Vide>
      {:else if liste.panne}
        <Vide icone="alert" titre="La liste ne se charge pas" texte={liste.panne}>
          <button class="btn btn-primary btn-lg" type="button" onclick={() => liste.charger()}>Réessayer</button>
        </Vide>
      {:else if !liste.chargement && !liste.total}
        <Vide icone="filter" titre="Aucun commerce avec ces filtres" texte="Retirez un filtre pour en retrouver.">
          <button class="btn btn-primary btn-lg" type="button" onclick={() => liste.filtrer({ ...DEPART }, "tous")}>Retirer les filtres</button>
        </Vide>
      {:else}
        <div class="lens-row lens" aria-hidden="true" style:transform="translateY({TETE + COLONNES + Math.max(liste.rang, 0) * RANG}px)" style:opacity={liste.rang < 0 ? 0 : 1}></div>
        <table class="table" style:--sticky-top="{TETE}px" aria-label="Commerces" aria-rowcount={liste.total + 1}>
          <thead><tr>
            {#each ENTETES as c (c.libelle)}
              {const active = $derived(c.tri && liste.filtres.sort === c.tri)}
              <th class={[active && "is-sorted"]} scope="col" style:width={c.largeur} aria-sort={active ? (liste.filtres.dir === "asc" ? "ascending" : "descending") : undefined}>
                {#if c.tri}<button class={["th-inner", c.droite && "droite"]} type="button" onclick={() => trier(c.tri!)}>{c.libelle}{#if active}<span class={["fleche", liste.filtres.dir === "asc" && "monte"]}><Icone nom="arrowDown" taille="sm" /></span>{/if}</button>
                {:else}{c.libelle}{/if}
              </th>
            {/each}
          </tr></thead>
          {#if liste.chargement}
            <tbody aria-hidden="true">{#each { length: 16 } as _, i (i)}<tr class="tr-skeleton">{#each [70, 60, 70, 80, 60, 40, 50, 70] as l, j (j)}<td><span class="skeleton" style:width="{l - ((i * 7 + j * 5) % 25)}%"></span></td>{/each}</tr>{/each}</tbody>
          {:else}
            <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
            <tbody class={classeEntree} onkeydown={clavier}>
              {#if debut > 0}<tr class="spacer" aria-hidden="true"><td colspan="8" style:height="{debut * RANG}px"></td></tr>{/if}
              {#each visibles as l, i (debut + i)}
                {const rang = $derived(debut + i)}
                {#if l}
                  <!-- svelte-ignore a11y_click_events_have_key_events -->
                  <tr class={[l.osm_id === liste.choisi && "is-selected"]} aria-rowindex={rang + 2} style:--i={i} onclick={() => liste.choisir(l.osm_id)}>
                    <td title={l.name}><button class="cell-name" type="button" tabindex={l.osm_id === liste.choisi || (liste.rang < 0 && i === 0) ? 0 : -1} aria-expanded={l.osm_id === liste.choisi && liste.ouverte}>{l.name}</button></td>
                    <td class="muted" title={l.category}>{l.category}</td>
                    <td class="muted" title={l.address}>{l.address}</td>
                    <td class="num" title={l.phone}>{l.phone}</td>
                    <td><EtatSite etat={l.site_state} texte={texteEtat(l)} /></td>
                    <td class="num-cell">{l.score ?? ""}</td>
                    <td title={l.potential_reason}><span class={classePotentiel(l.potential)}>{l.potential}</span></td>
                    <td class="muted">{appli.etat!.statuts[l.status]}</td>
                  </tr>
                {:else}<tr class="tr-skeleton" aria-hidden="true"><td colspan="8"><span class="skeleton" style="width: 92%"></span></td></tr>{/if}
              {/each}
              {#if fin < liste.total}<tr class="spacer" aria-hidden="true"><td colspan="8" style:height="{(liste.total - fin) * RANG}px"></td></tr>{/if}
            </tbody>
          {/if}
        </table>
      {/if}
    </div>
  </div>

  {#if appli.etat!.pending > 0 && !appli.occupee && !vide}
    <div class="float-banner banner glass" role="status">
      <Icone nom="activity" />
      <div class="banner-text"><strong>{pluriel(appli.etat!.pending, "site")} {appli.etat!.pending > 1 ? "restent" : "reste"} à analyser.</strong> Le tableau reste utilisable.</div>
      <button class="btn btn-sm btn-lens" type="button" onclick={() => essayer(() => api.analyserEnAttente())}>Analyser les sites</button>
    </div>
  {/if}

</main>

<Fiche />
<Filtres ouvert={filtresOuverts} ancre={boutonFiltres} fermer={() => (filtresOuverts = false)} />
<Feuille ouverte={enregistrer} titre="Enregistrer ce filtre" texte="Il apparaîtra à côté de « Tous » et gardera la zone, les filtres et la recherche en cours." fermer={() => (enregistrer = false)}>
  {#snippet corps()}<form class="field" onsubmit={(e) => { e.preventDefault(); void enregistrerJeu(); }}><label class="label" for="{id}-jeu">Nom du filtre</label><input class="input" id="{id}-jeu" maxlength="60" autocomplete="off" bind:value={nomDuJeu}></form>{/snippet}
  {#snippet actions()}
    <button class="btn" type="button" onclick={() => (enregistrer = false)}>Annuler</button>
    <button class="btn btn-primary" type="button" disabled={!nomDuJeu.trim()} onclick={enregistrerJeu}>Enregistrer le filtre</button>
  {/snippet}
</Feuille>

<style>
  .results { --lane: var(--fiche-lane); position: fixed; z-index: 1; top: 0; bottom: 0; left: var(--content-left); right: 0; }
  .results.is-wide { --lane: 24px; }
  .scroller { position: absolute; inset: 0; overflow-y: auto; overflow-x: hidden; }
  .wrap { position: relative; padding: 188px var(--lane) 24px 20px; transition: padding var(--dur-settle) var(--ease-settle); }
  .results-header { position: absolute; z-index: 3; top: 0; left: 0; right: 0; height: 188px; padding: 22px var(--lane) 0 var(--content-pad-x); transition: padding var(--dur-settle) var(--ease-settle); }
  .hdr-row { display: flex; align-items: center; gap: 10px; }
  .chips { display: flex; gap: 6px; min-width: 0; overflow: hidden; }
  .chips .chip { max-width: 300px; min-width: 64px; }
  .chips .chip > span { overflow: hidden; text-overflow: ellipsis; }
  .search-field input { min-width: 130px; }
  .search-field input::-webkit-search-cancel-button { appearance: none; }
  .scopes { display: flex; align-items: center; gap: 4px; margin: 12px 0 0 -2px; overflow: hidden; }
  .scopes .scope { flex: none; }
  .filter-count { min-width: 18px; height: 18px; padding: 0 5px; border-radius: 9px; background: var(--ink); color: var(--on-ink); font-size: 11px; line-height: 18px; font-weight: 600; }
  .float-banner { position: absolute; z-index: 4; left: 20px; right: var(--lane); bottom: 24px; max-width: 620px; margin: 0 auto; }
  .page-subtitle { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  /* La lentille passe sous la fiche ouverte : elle relie la ligne à sa fiche (DESIGN.md, M3). */
  .lens-row { right: 16px; }
  .table { max-width: 1760px; }
  .table thead .th-inner { all: unset; display: flex; align-items: center; gap: 4px; width: 100%; }
  .table thead .th-inner:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: 2px; border-radius: 4px; }
  .th-inner.droite { justify-content: flex-end; }
  .fleche { display: inline-flex; }
  .fleche.monte { transform: rotate(180deg); }
  .tr-skeleton td { border-bottom-color: transparent; }
  .spacer td { padding: 0; border: 0; }
  .view-carte { pointer-events: none; }
  .view-carte .scroller { visibility: hidden; }
  .view-carte .results-header, .view-carte .float-banner { pointer-events: auto; }
  /* Fenêtre étroite : la fiche passe en surimpression au lieu de réserver sa colonne. */
  @media (max-width: 1279px) { .results { --lane: 24px; } }
  @media (max-width: 1200px) {
    .results th:nth-child(3) { width: 14% !important; }
    .results th:nth-child(4) { width: 15% !important; }
  }
  /* Fiche ouverte sans grand écran : le tableau garde ce qui sert à choisir. Catégorie, adresse et score sont dans la fiche. */
  @media (min-width: 1280px) and (max-width: 1640px) {
    .results:not(.is-wide) .long { display: none; }
    .results:not(.is-wide) :is(th, tr:not(.spacer) > td):is(:nth-child(2), :nth-child(3), :nth-child(6)) { display: none; }
    .results:not(.is-wide) th:nth-child(1) { width: 29% !important; }
    .results:not(.is-wide) th:nth-child(4) { width: 20% !important; }
    .results:not(.is-wide) th:nth-child(5) { width: 22% !important; }
    .results:not(.is-wide) th:nth-child(7) { width: 14% !important; }
    .results:not(.is-wide) th:nth-child(8) { width: 15% !important; }
  }
</style>
