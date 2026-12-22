<script lang="ts">
  let { part, etiquette, grande = false }: { part: number | null; etiquette: string; grande?: boolean } = $props();
  const pour = $derived(part === null ? undefined : Math.round(Math.min(1, Math.max(0, part)) * 100));
</script>

<div class={["progress", grande && "progress-lg", part === null && "progress-indeterminate"]} role="progressbar" aria-label={etiquette}
  aria-valuenow={pour} aria-valuemin="0" aria-valuemax="100">
  <div class="progress-fill" style:width={pour === undefined ? null : `${pour}%`}></div>
</div>
