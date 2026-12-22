<script lang="ts">
  import type { Snippet } from "svelte";
  let { id, titre, intro = "", children }: { id: string; titre: string; intro?: string; children: Snippet } = $props();
</script>

<!-- Le préfixe évite « app », déjà pris par la racine de la page. -->
<section class="set" id="reglages-{id}" aria-labelledby="reglages-{id}-titre">
  <h2 class="section-title" id="reglages-{id}-titre" tabindex="-1">{titre}</h2>
  {#if intro}<p class="section-lead">{intro}</p>{/if}
  {@render children()}
</section>

<style>
  .set { display: flex; flex-direction: column; gap: 18px; margin-bottom: 40px; scroll-margin-top: 104px; }
  .set > :global(.section-title) { margin: 0 6px -6px; outline: none; }
  .set > :global(.section-lead) { margin: 0 6px -4px; }
</style>
