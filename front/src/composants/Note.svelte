<script lang="ts">
  import { untrack } from "svelte";
  import { enregistrerNote, noteEnAttente, noter } from "../lib/notes";
  import type { Detail } from "../lib/types";

  let { fiche, id }: { fiche: Detail; id: string } = $props();
  let champ = $state<HTMLTextAreaElement>();
  let texte = $state(untrack(() => noteEnAttente(fiche.osm_id) ?? fiche.note));
  // Une note changée ailleurs s'affiche, sauf pendant la frappe.
  $effect(() => {
    const lue = fiche.note;
    if (document.activeElement !== champ) texte = noteEnAttente(fiche.osm_id) ?? lue;
  });
</script>

<textarea class="note" {id} placeholder="Ajouter une note" bind:this={champ} bind:value={texte}
  oninput={() => noter(fiche.osm_id, fiche.name, texte)} onchange={() => void enregistrerNote(fiche.osm_id)}></textarea>

<style>
  .note { display: block; width: 100%; min-height: 72px; resize: vertical; padding: 12px 16px; border: 0; border-radius: var(--radius-group); background: none; line-height: 1.45; }
</style>
