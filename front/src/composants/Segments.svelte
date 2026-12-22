<script lang="ts" generics="V extends string | number">
  import type { NomIcone } from "../lib/icones";
  import Icone from "./Icone.svelte";
  interface Props {
    options: { valeur: V; libelle: string; icone?: NomIcone }[]; valeur: V; etiquette: string; capsule?: boolean; largeur?: string;
    changer?: (valeur: V) => void;
  }
  let { options, valeur = $bindable(), etiquette, capsule = false, largeur, changer }: Props = $props();
  const rang = $derived(options.findIndex((o) => o.valeur === valeur));

  function choisir(v: V) {
    if (v === valeur) return;
    // Avec `changer`, c'est l'écran qui décide : il peut refuser.
    if (changer) changer(v); else valeur = v;
  }
  function clavier(e: KeyboardEvent) {
    const pas = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!pas) return;
    e.preventDefault();
    e.stopPropagation();
    const suivant = (Math.max(rang, 0) + pas + options.length) % options.length;
    choisir(options[suivant]!.valeur);
    (e.currentTarget as HTMLElement).querySelectorAll("button")[suivant]?.focus();
  }
</script>

<div class={["segmented", capsule && "in-capsule"]} role="toolbar" tabindex="-1" aria-label={etiquette} style:width={largeur}
  style:--count={options.length} style:--index={Math.max(rang, 0)} onkeydown={clavier}>
  {#if rang >= 0}<span class="segmented-thumb lens" aria-hidden="true"></span>{/if}
  {#each options as o, i (o.valeur)}
    <button type="button" aria-pressed={i === rang} tabindex={i === Math.max(rang, 0) ? 0 : -1} onclick={() => choisir(o.valeur)}>
      {#if o.icone}<Icone nom={o.icone} taille="md" />{/if}{o.libelle}
    </button>
  {/each}
</div>
