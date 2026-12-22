<script lang="ts">
  /** Une ligne avec un bouton qui essaie quelque chose et montre la réponse à côté. */
  import { typo } from "../../lib/format";
  import Icone from "../Icone.svelte";
  interface Props { libelle: string; bouton: string; essayer: () => Promise<string>; aide?: string; inactif?: boolean }
  let { libelle, bouton, essayer, aide = "", inactif = false }: Props = $props();
  let occupe = $state(false), reponse = $state(""), panne = $state(false);

  async function lancer() {
    if (occupe) return;
    occupe = true;
    reponse = "";
    try { reponse = typo(await essayer()); panne = false; } catch (e) { reponse = typo(e instanceof Error ? e.message : String(e)); panne = true; }
    occupe = false;
  }
</script>

<div class="row">
  <div class="row-label">
    {libelle}
    {#if aide}<small>{aide}</small>{/if}
    <div class="reponse" role="status">
      {#if reponse}<small class={[panne && "error-text", !panne && "bon"]}><Icone nom={panne ? "alert" : "check"} taille="sm" />{reponse}</small>{/if}
    </div>
  </div>
  <button class="btn btn-sm btn-lens" type="button" disabled={inactif} aria-busy={occupe} onclick={lancer}>
    {#if occupe}<span class="spinner" aria-hidden="true"></span>En cours…{:else}{bouton}{/if}
  </button>
</div>

<style>
  .reponse small { display: flex; align-items: flex-start; gap: 6px; margin-top: 4px; }
  .reponse small :global(.ic) { margin-top: 2px; }
  .reponse .error-text { color: var(--danger); }
  .reponse .bon { color: var(--text); }
</style>
