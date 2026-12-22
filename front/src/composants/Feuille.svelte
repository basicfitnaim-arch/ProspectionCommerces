<script lang="ts" module>
  /** Feuilles ouvertes, la dernière au-dessus : elle seule répond au clavier. */
  const pile: object[] = [];
</script>

<script lang="ts">
  import { type Snippet, untrack } from "svelte";
  import { focalisables, pieger, versCorps } from "../lib/actions";
  interface Props {
    ouverte: boolean; titre: string; texte?: string; largeur?: string; fermer: () => void; corps?: Snippet; actions: Snippet;
  }
  let { ouverte, titre, texte, largeur, fermer, corps, actions }: Props = $props();
  const id = $props.id();
  let feuille = $state<HTMLElement>();
  let origine: HTMLElement | null = null;

  $effect(() => {
    if (!ouverte) return;
    untrack(() => {
      origine = document.activeElement as HTMLElement | null;
      // Le premier champ, sinon le premier bouton (celui qui renonce).
      const champs = focalisables(feuille!);
      (champs.find((e) => e.matches("input,select,textarea")) ?? champs[0])?.focus({ preventScroll: true });
    });
    // Écouté sur la fenêtre : le focus a pu sortir de la feuille.
    const moi = {};
    pile.push(moi);
    const clavier = (e: KeyboardEvent) => {
      if (pile.at(-1) !== moi) return;
      if (e.key === "Escape") { e.stopImmediatePropagation(); fermer(); }
      else pieger(e, feuille!);
    };
    addEventListener("keydown", clavier);
    return () => {
      pile.splice(pile.indexOf(moi), 1);
      removeEventListener("keydown", clavier);
      origine?.focus({ preventScroll: true });
      origine = null;
    };
  });
</script>

<div {@attach versCorps}>
  <div class={["scrim", ouverte && "is-open"]} onclick={fermer} role="presentation"></div>
  <div class={["sheet", ouverte && "is-open"]} role="dialog" aria-modal="true" aria-labelledby="{id}-titre" inert={!ouverte} tabindex="-1"
    style:width={largeur} bind:this={feuille}>
    <h2 class="sheet-title" id="{id}-titre">{titre}</h2>
    {#if texte}<p class="sheet-text">{texte}</p>{/if}
    {#if corps}<div class="sheet-body">{@render corps()}</div>{/if}
    <div class="sheet-actions">{@render actions()}</div>
  </div>
</div>
