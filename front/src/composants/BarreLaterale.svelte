<script lang="ts">
  import { appli, type Ecran } from "../lib/appli.svelte";
  import { nombre } from "../lib/format";
  import type { NomIcone } from "../lib/icones";
  import { titreTache, texteTache, partTache } from "../lib/taches";
  import Icone from "./Icone.svelte";
  import Progression from "./Progression.svelte";
  let { modeTest }: { modeTest: boolean } = $props();
  const LIENS: { ecran: Ecran; libelle: string; icone: NomIcone }[] = [
    { ecran: "recherche", libelle: "Recherche", icone: "search" },
    { ecran: "resultats", libelle: "Résultats", icone: "table" },
    { ecran: "emails", libelle: "Emails", icone: "mail" },
    { ecran: "tableau", libelle: "Tableau de bord", icone: "chart" },
    { ecran: "notion", libelle: "Notion", icone: "database" },
    { ecran: "reglages", libelle: "Réglages", icone: "settings" },
  ];
  const courant = $derived(appli.ecran === "tournee" ? "resultats" : appli.ecran);
  const t = $derived(appli.tache?.status === "running" ? appli.tache : null);
</script>

<nav class="sidebar glass" aria-label="Navigation">
  <div class="sidebar-title">Prospection</div>
  <div class="nav">
    {#each LIENS as l (l.ecran)}
      <a class="nav-item" href="#{l.ecran}" aria-current={courant === l.ecran ? "page" : undefined}>
        <Icone nom={l.icone} />{l.libelle}
        {#if l.ecran === "resultats" && appli.etat?.count}<span class="nav-count num">{nombre(appli.etat.count)}</span>{/if}
        {#if l.ecran === "emails" && modeTest}<span class="tag">Test</span>{/if}
      </a>
    {/each}
  </div>
  {#if t}
    <div class="task lens">
      <div class="task-head">
        <span class="task-title">{titreTache(t)}</span>
        <button class="btn btn-xs" type="button" aria-label="Annuler : {titreTache(t)}" disabled={t.cancelling} onclick={() => appli.annulerTache()}><Icone nom="x" taille="sm" /></button>
      </div>
      <Progression part={partTache(t)} etiquette={titreTache(t)} />
      <span class="task-meta num">{texteTache(t)}</span>
    </div>
  {/if}
  {#if appli.miseAJour?.disponible}
    <button class="update-link" type="button" style:margin-top={t ? null : "auto"} onclick={() => appli.aller("reglages", "app")}>
      Version {appli.miseAJour.disponible} disponible, <strong>installer</strong>
    </button>
  {/if}
</nav>
