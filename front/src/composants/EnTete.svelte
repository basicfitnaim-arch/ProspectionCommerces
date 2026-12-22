<script lang="ts">
  import type { Snippet } from "svelte";
  let { titre, sousTitre = "", avant, children }: { titre: string; sousTitre?: string; avant?: Snippet; children?: Snippet } = $props();
</script>

<header class="page-header veil">
  {@render avant?.()}
  <div class="page-heading">
    <h1 class="page-title">{titre}</h1>
    {#if sousTitre}<p class="page-subtitle">{sousTitre}</p>{/if}
  </div>
  {@render children?.()}
</header>
