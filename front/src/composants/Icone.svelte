<script lang="ts">
  import { ICONES, type NomIcone } from "../lib/icones";
  let { nom, taille = "", couleur = "" }: { nom: NomIcone; taille?: "" | "sm" | "md" | "lg" | "xl"; couleur?: string } = $props();
</script>

<!-- Tracés fixes du fichier icones.ts, aucune donnée extérieure. -->
<svg class="ic {taille && `ic-${taille}`}" viewBox="0 0 24 24" aria-hidden="true" style:color={couleur || null}>{@html ICONES[nom]}</svg>
