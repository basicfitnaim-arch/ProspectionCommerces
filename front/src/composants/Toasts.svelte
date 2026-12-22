<script lang="ts">
  import { messages, type Toast } from "../lib/messages.svelte";
  import Icone from "./Icone.svelte";
  let partants = $state<number[]>([]);

  function partir(id: number) {
    if (partants.includes(id)) return;
    partants = [...partants, id];
    setTimeout(() => { messages.fermer(id); partants = partants.filter((p) => p !== id); }, 200);
  }
  /** 5 secondes à l'écran, sauf survol. Une erreur reste deux fois plus longtemps : elle est plus longue à lire. */
  function minuteur(element: HTMLElement, t: Toast) {
    const duree = t.genre === "erreur" || t.action ? 10_000 : 5000;
    let attente = setTimeout(() => partir(t.id), duree);
    const pause = () => clearTimeout(attente);
    const reprise = () => { pause(); attente = setTimeout(() => partir(t.id), duree); };
    element.addEventListener("pointerenter", pause);
    element.addEventListener("pointerleave", reprise);
    return pause;
  }
</script>

<div class="toast-zone" role="status" aria-live="polite">
  {#each messages.toasts as t (t.id)}
    <div class={["toast", t.genre === "erreur" && "toast-error", partants.includes(t.id) && "is-leaving"]} {@attach (e) => minuteur(e, t)}>
      <Icone nom={t.genre === "erreur" ? "alert" : t.genre === "succes" ? "check" : "info"} />
      <span class="texte">{t.texte}</span>
      {#if t.action}<button class="btn btn-sm btn-lens" type="button" onclick={() => { t.faire?.(); partir(t.id); }}>{t.action}</button>{/if}
      <button class="btn btn-round" type="button" aria-label="Fermer le message" onclick={() => partir(t.id)}><Icone nom="x" taille="md" /></button>
    </div>
  {/each}
</div>

<style>
  .texte { flex: 1; padding: 11px 0; overflow-wrap: anywhere; }
</style>
