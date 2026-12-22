<script lang="ts">
  import { messages, type Question } from "../lib/messages.svelte";
  import Feuille from "./Feuille.svelte";
  let mot = $state("");
  // La dernière question reste lisible pendant que la feuille se ferme.
  let montree = $state.raw<Question>({ titre: "", texte: "", oui: "Continuer" });
  $effect(() => {
    if (messages.question) { montree = messages.question; mot = ""; }
  });
  const juste = $derived(!montree.mot || mot.trim().toUpperCase() === montree.mot);
  const repondre = (oui: boolean) => messages.question?.repondre(oui);
  const id = $props.id();
</script>

{#snippet corps()}
  <form class="field" onsubmit={(e) => { e.preventDefault(); if (juste) repondre(true); }}>
    <label class="label" for="{id}-mot">Mot de confirmation : <strong>{montree.mot}</strong></label>
    <input class="input" id="{id}-mot" autocomplete="off" spellcheck="false" bind:value={mot}>
  </form>
{/snippet}

<Feuille ouverte={messages.question !== null} titre={montree.titre} texte={montree.texte} fermer={() => repondre(false)} corps={montree.mot ? corps : undefined}>
  {#snippet actions()}
    <button class="btn" type="button" onclick={() => repondre(false)}>{montree.non ?? "Annuler"}</button>
    <button class={["btn btn-primary", montree.danger && "btn-danger"]} type="button" disabled={!juste} onclick={() => repondre(true)}>{montree.oui}</button>
  {/snippet}
</Feuille>
