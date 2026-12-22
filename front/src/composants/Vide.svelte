<script lang="ts">
  import type { Snippet } from "svelte";
  import type { NomIcone } from "../lib/icones";
  import Icone from "./Icone.svelte";
  let { icone, titre, texte, children }: { icone: NomIcone; titre: string; texte: string; children?: Snippet } = $props();
</script>

<div class="empty">
  <div class="empty-icon lens"><Icone nom={icone} taille="xl" /></div>
  <p class="empty-title">{titre}</p>
  <p class="empty-text">{texte}</p>
  {@render children?.()}
</div>
