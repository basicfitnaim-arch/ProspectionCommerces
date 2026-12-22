<script lang="ts">
  import { etatDe } from "../lib/format";
  let { etat, texte = "" }: { etat: string | null | undefined; texte?: string } = $props();
  const e = $derived(etatDe(etat));
</script>

<span class="state {e.classe}"><span>{texte || e.court}</span></span>
