<script lang="ts">
  import { type Snippet, untrack } from "svelte";
  import { focalisables, pieger, versCorps } from "../lib/actions";
  interface Props {
    ouvert: boolean; ancre: HTMLElement | undefined; etiquette: string; largeur?: number; debut?: boolean; fermer: () => void; children: Snippet;
  }
  let { ouvert, ancre, etiquette, largeur = 300, debut = false, fermer, children }: Props = $props();
  let boite = $state<HTMLElement>();
  let place = $state({ haut: 0, gauche: 0, enBas: true });

  function placer() {
    if (!ancre || !boite) return;
    const a = ancre.getBoundingClientRect(), h = boite.offsetHeight;
    const enBas = a.bottom + 8 + h <= innerHeight - 10 || a.top < h;
    const gauche = debut ? a.left : a.right - largeur;
    place = { haut: enBas ? Math.min(a.bottom + 8, Math.max(10, innerHeight - h - 10)) : a.top - 8 - h, gauche: Math.max(10, Math.min(gauche, innerWidth - largeur - 10)), enBas };
  }
  $effect(() => {
    if (!ouvert) return;
    // Le bouton d'origine : `ancre` peut avoir disparu à la fermeture.
    const origine = untrack(() => ancre), suivi = new ResizeObserver(placer);
    untrack(placer);
    suivi.observe(boite!);
    focalisables(boite!)[0]?.focus({ preventScroll: true });
    const dehors = (e: PointerEvent) => {
      if (!boite?.contains(e.target as Node) && !ancre?.contains(e.target as Node)) fermer();
    };
    addEventListener("pointerdown", dehors, true);
    addEventListener("resize", placer);
    return () => {
      suivi.disconnect();
      removeEventListener("pointerdown", dehors, true);
      removeEventListener("resize", placer);
      origine?.focus({ preventScroll: true });
    };
  });
  function clavier(e: KeyboardEvent) {
    // Une feuille ouverte dessous ne doit reprendre ni Échap ni Tab.
    if (e.key === "Escape" || e.key === "Tab") e.stopPropagation();
    if (e.key === "Escape") fermer();
    else pieger(e, boite!);
  }
</script>

<div class={["popover", ouvert && "is-open"]} role="dialog" aria-label={etiquette} inert={!ouvert} tabindex="-1" {@attach versCorps} bind:this={boite}
  onkeydown={clavier} style:position="fixed" style:width="{largeur}px" style:top="{place.haut}px" style:left="{place.gauche}px"
  style:transform-origin="{debut ? 'left' : 'right'} {place.enBas ? 'top' : 'bottom'}">
  {@render children()}
</div>

<style>
  .popover { z-index: 110; min-width: 0; max-height: calc(100vh - 20px); overflow: auto; }
</style>
