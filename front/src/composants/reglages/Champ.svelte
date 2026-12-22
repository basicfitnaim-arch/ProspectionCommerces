<script lang="ts">
  /** Un réglage écrit au clavier : enregistré quand on quitte le champ ou avec Entrée. Un refus garde la saisie. */
  import type { Snippet } from "svelte";
  import { typo } from "../../lib/format";
  import Icone from "../Icone.svelte";
  interface Props {
    libelle: string; valeur: string | number; enregistrer: (valeur: string) => Promise<unknown>; aide?: string;
    type?: "text" | "number" | "email" | "tel" | "url" | "time"; indication?: string; lignes?: number; min?: number; max?: number;
    unite?: string; large?: boolean; children?: Snippet;
  }
  let { libelle, valeur, enregistrer, aide = "", type = "text", indication, lignes = 0, min, max, unite = "", large = false, children }: Props = $props();
  const id = $props.id();
  /** Texte tapé et pas encore accepté. */
  let saisie = $state<string | null>(null);
  let erreur = $state(""), garde = $state(false);
  let minuterie: ReturnType<typeof setTimeout> | undefined;
  const montre = $derived(saisie ?? String(valeur));
  const decrit = $derived([aide && `${id}-aide`, erreur && `${id}-erreur`].filter(Boolean).join(" ") || undefined);

  $effect(() => () => clearTimeout(minuterie));

  function refus(texte: string): string {
    if (type !== "number") return type === "time" && !texte ? "Indiquez une heure." : "";
    const n = Number(texte);
    if (texte.trim() === "" || !Number.isInteger(n)) return "Écrivez un nombre entier.";
    if (min !== undefined && n < min) return `Écrivez un nombre à partir de ${min}.`;
    if (max !== undefined && n > max) return `Écrivez un nombre jusqu’à ${max}.`;
    return "";
  }
  async function valider() {
    const texte = saisie;
    if (texte === null) return;
    const propre = lignes ? texte : texte.trim();
    if (propre === String(valeur)) { saisie = null; erreur = ""; return; }
    erreur = refus(propre);
    if (erreur) return;
    try {
      await enregistrer(propre);
      // Ce qui a été tapé pendant l'enregistrement reste dans le champ.
      if (saisie === texte) saisie = null;
      garde = true;
      clearTimeout(minuterie);
      minuterie = setTimeout(() => (garde = false), 2500);
    } catch (e) {
      erreur = typo(e instanceof Error ? e.message : String(e));
    }
  }
  function clavier(e: KeyboardEvent) {
    if (e.key === "Enter" && !lignes) { e.preventDefault(); void valider(); }
    else if (e.key === "Escape" && saisie !== null) { e.stopPropagation(); saisie = null; erreur = ""; }
  }
  const ecrire = (e: Event) => { saisie = (e.currentTarget as HTMLInputElement | HTMLTextAreaElement).value; garde = false; };
</script>

<div class={["row", (lignes > 0 || erreur !== "") && "haut", large && "colonne"]}>
  <div class="row-label">
    <label for={id}>{libelle}</label>
    <span class="garde" role="status">{#if garde}<Icone nom="check" taille="sm" />Enregistré{/if}</span>
    {#if aide}<small id="{id}-aide">{aide}</small>{/if}
    {#if erreur}<small class="error-text" id="{id}-erreur" role="alert"><Icone nom="alert" taille="sm" />{erreur}</small>{/if}
  </div>
  <div class="zone">
    {#if lignes}
      <textarea class="input" {id} rows={lignes} placeholder={indication} value={montre} aria-invalid={erreur ? "true" : undefined}
        aria-describedby={decrit} oninput={ecrire} onblur={valider} onkeydown={clavier}></textarea>
    {:else}
      <input class={["input", (type === "number" || type === "time") && "court"]} {id} {type} {min} {max} placeholder={indication} value={montre}
        autocomplete="off" spellcheck="false" aria-invalid={erreur ? "true" : undefined} aria-describedby={decrit}
        oninput={ecrire} onblur={valider} onkeydown={clavier}>
      {#if unite}<span class="unite">{unite}</span>{/if}
    {/if}
    {@render children?.()}
  </div>
</div>

<style>
  .haut { align-items: flex-start; }
  .haut .row-label { padding-top: 8px; }
  .row-label .error-text { display: flex; margin-top: 4px; color: var(--danger); }
  .garde { display: inline-flex; align-items: center; gap: 4px; margin-left: 6px; font-size: var(--text-caption); color: var(--text-2); }
  .zone { display: flex; align-items: center; justify-content: flex-end; flex-wrap: wrap; gap: 8px; width: 300px; flex: none; }
  .court { width: 110px; font-variant-numeric: tabular-nums; }
  .unite { color: var(--text-2); }
  .colonne { flex-direction: column; align-items: stretch; gap: 8px; }
  .colonne .row-label { flex: none; padding-top: 0; }
  .colonne .zone { width: 100%; }
</style>
