<script lang="ts">
  import { onMount } from "svelte";
  import BarreLaterale from "./composants/BarreLaterale.svelte";
  import Confirmation from "./composants/Confirmation.svelte";
  import Toasts from "./composants/Toasts.svelte";
  import Assistant from "./ecrans/Assistant.svelte";
  import Emails from "./ecrans/Emails.svelte";
  import Notion from "./ecrans/Notion.svelte";
  import Recherche from "./ecrans/Recherche.svelte";
  import Reglages from "./ecrans/Reglages.svelte";
  import Resultats from "./ecrans/Resultats.svelte";
  import Tableau from "./ecrans/Tableau.svelte";
  import Tournee from "./ecrans/Tournee.svelte";
  import { intercepterLiens } from "./lib/actions";
  import { annoncer } from "./lib/annonces";
  import { api } from "./lib/api";
  import { appli } from "./lib/appli.svelte";
  import { suivreFermeture } from "./lib/fermeture";
  import { confirmer, dire, echouer, essayer } from "./lib/messages.svelte";
  import { reglages } from "./lib/reglages.svelte";
  import { recherche } from "./lib/recherche.svelte";

  let panne = $state("");
  intercepterLiens();
  suivreFermeture();
  appli.ecouterFins(annoncer);

  onMount(async () => {
    try {
      await Promise.all([appli.charger(), reglages.charger()]);
    } catch (e) {
      panne = e instanceof Error ? e.message : String(e);
      return;
    }
    performance.mark("pret");
    for (const message of (await essayer(api.avertissements)) ?? []) dire(message, { genre: "erreur" });
    // Une recherche coupée par la fermeture est proposée une fois (B13, D44).
    for (const { nom, criteres } of (await essayer(api.interrompues)) ?? []) {
      const oui = await confirmer({
        titre: "Reprendre la recherche ?", texte: `« ${nom} » a été interrompue à la fermeture de l’app. Ce qui était fait est gardé.`,
        oui: "Reprendre la recherche", non: "Plus tard",
      });
      if (!oui) continue;
      try { await recherche.lancer(criteres); appli.aller("recherche"); } catch (e) { echouer(e); }
      break;
    }
    if (reglages.vue?.reglages.maj_auto && appli.etat?.assistant.termine) await appli.proposerMiseAJour();
  });
</script>

{#if panne}
  <div class="stage-panne"><div class="empty"><p class="empty-title">L’app ne démarre pas</p><p class="empty-text">{panne}</p>
    <button class="btn btn-primary btn-lg" type="button" onclick={() => location.reload()}>Réessayer</button></div></div>
{:else if appli.etat && reglages.vue}
  <div class="glow glow-cool" aria-hidden="true"></div>
  {#if !appli.etat.assistant.termine || appli.assistant}
    <Assistant />
  {:else}
    <BarreLaterale modeTest={reglages.vue.reglages.emails.mode_test} />
    {#if appli.ecran === "recherche"}<Recherche />
    {:else if appli.ecran === "resultats"}<Resultats />
    {:else if appli.ecran === "tournee"}<Tournee />
    {:else if appli.ecran === "emails"}<Emails />
    {:else if appli.ecran === "tableau"}<Tableau />
    {:else if appli.ecran === "notion"}<Notion />
    {:else}<Reglages />{/if}
  {/if}
{/if}
<Confirmation />
<Toasts />

<style>
  .stage-panne { position: fixed; inset: 0; display: grid; place-items: center; }
</style>
