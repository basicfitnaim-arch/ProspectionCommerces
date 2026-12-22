<script lang="ts">
  import { tick } from "svelte";
  import EnTete from "../composants/EnTete.svelte";
  import Application from "../composants/reglages/Application.svelte";
  import Claude from "../composants/reglages/Claude.svelte";
  import ConnexionNotion from "../composants/reglages/ConnexionNotion.svelte";
  import Courrier from "../composants/reglages/Courrier.svelte";
  import Donnees from "../composants/reglages/Donnees.svelte";
  import MiseAJourHebdo from "../composants/reglages/MiseAJourHebdo.svelte";
  import RechercheAnalyse from "../composants/reglages/RechercheAnalyse.svelte";
  import Services from "../composants/reglages/Services.svelte";
  import Vous from "../composants/reglages/Vous.svelte";
  import { appli } from "../lib/appli.svelte";
  import { preferences } from "../lib/preferences.svelte";

  const SECTIONS = [
    { id: "vous", libelle: "Vous et votre offre", Contenu: Vous }, { id: "recherche", libelle: "Recherche et analyse", Contenu: RechercheAnalyse },
    { id: "emails", libelle: "Emails", Contenu: Courrier }, { id: "claude", libelle: "Rédaction par Claude", Contenu: Claude },
    { id: "notion", libelle: "Notion", Contenu: ConnexionNotion }, { id: "services", libelle: "Services et cartes", Contenu: Services },
    { id: "hebdo", libelle: "Mise à jour chaque semaine", Contenu: MiseAJourHebdo }, { id: "donnees", libelle: "Données", Contenu: Donnees },
    { id: "app", libelle: "L’app", Contenu: Application },
  ];
  let page = $state<HTMLElement>(), courante = $state("vous");
  /** Section demandée : elle reste marquée, même trop basse pour monter en haut, jusqu'au prochain geste. */
  let visee = "", premiere = true;

  function montrer(id: string) {
    const section = document.getElementById(`reglages-${id}`);
    if (!section) return;
    visee = courante = id;
    section.scrollIntoView({ block: "start", behavior: premiere || preferences.calme ? "auto" : "smooth" });
    document.getElementById(`reglages-${id}-titre`)?.focus({ preventScroll: true });
  }
  $effect(() => {
    const id = appli.section;
    void tick().then(() => { if (id) montrer(id); premiere = false; });
  });
  function defiler() {
    if (visee || !page) return;
    if (page.scrollTop + page.clientHeight >= page.scrollHeight - 2) { courante = SECTIONS.at(-1)!.id; return; }
    courante = SECTIONS.findLast(({ id }) => (document.getElementById(`reglages-${id}`)?.getBoundingClientRect().top ?? Infinity) < 140)?.id ?? SECTIONS[0]!.id;
  }
  const lacher = () => { visee = ""; };
</script>

<svelte:window onwheel={lacher} onpointerdown={lacher} onkeydown={lacher} />

<main class="page" bind:this={page} onscroll={defiler}>
  <EnTete titre="Réglages" sousTitre="Les mots de passe et les clés sont gardés dans le trousseau sécurisé du système, jamais dans un fichier de l’app." />
  <div class="page-body">
    <div class="settings">
      <nav class="toc" aria-label="Sections des réglages">
        {#each SECTIONS as { id, libelle } (id)}
          <a href="#reglages/{id}" aria-current={courante === id ? "true" : undefined} onclick={() => { if (appli.section === id) montrer(id); }}>{libelle}</a>
        {/each}
      </nav>
      <div class="contenu">
        {#each SECTIONS as { id, Contenu } (id)}<Contenu />{/each}
      </div>
    </div>
  </div>
</main>

<style>
  .settings { display: grid; grid-template-columns: 200px minmax(0, 720px); gap: 32px; align-items: start; }
  .contenu { min-width: 0; }
  .toc { position: sticky; top: 96px; display: flex; flex-direction: column; gap: 2px; }
  .toc a {
    padding: 6px 10px; border-radius: var(--radius-nav); color: var(--text-2); text-decoration: none;
    transition: background-color var(--dur-hover) var(--ease-out), color var(--dur-hover) var(--ease-out);
  }
  .toc a:hover { background: var(--hover); color: var(--text); }
  .toc a[aria-current="true"] {
    color: var(--text); font-weight: var(--weight-medium); background: var(--glass-bg-inner);
    box-shadow: inset 0 1px 0 var(--glass-rim), inset 0 0 0 1px var(--glass-edge), var(--shadow-lens);
  }
</style>
