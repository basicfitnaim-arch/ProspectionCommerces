<script lang="ts">
  /** Une clé ou un mot de passe. Sa valeur n'est jamais relue : l'app dit seulement si elle est enregistrée (SEC-4). */
  import { tick } from "svelte";
  import { api } from "../../lib/api";
  import { appli } from "../../lib/appli.svelte";
  import { typo } from "../../lib/format";
  import { confirmer, essayer, reussir } from "../../lib/messages.svelte";
  import { reglages } from "../../lib/reglages.svelte";
  import type { NomCle } from "../../lib/types";
  import Icone from "../Icone.svelte";
  interface Props { cle: NomCle; libelle: string; aide?: string; indication?: string; masculin?: boolean; suite?: string }
  /** `suite` : ce que l'app ne pourra plus faire une fois la clé effacée. */
  let { cle, libelle, aide = "", indication = "", masculin = false, suite = "" }: Props = $props();
  const id = $props.id();
  const etat = $derived(reglages.vue!.cles[cle]);
  const enregistre = $derived(masculin ? "Enregistré" : "Enregistrée");
  let saisie = $state(""), erreur = $state(""), remplace = $state(false), occupe = $state(false);
  let champ = $state<HTMLInputElement>(), bouton = $state<HTMLButtonElement>();

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault();
    if (occupe) return;
    if (!saisie.trim()) { erreur = "Collez d’abord la valeur dans le champ."; champ?.focus(); return; }
    occupe = true;
    erreur = "";
    try {
      reglages.vue = await api.enregistrerCle(cle, saisie.trim());
      saisie = "";
      remplace = false;
      void appli.actualiser();
      await tick();
      bouton?.focus();
    } catch (x) {
      erreur = typo(x instanceof Error ? x.message : String(x));
    }
    occupe = false;
  }
  async function remplacer() {
    remplace = true;
    await tick();
    champ?.focus();
  }
  async function renoncer() {
    remplace = false;
    saisie = erreur = "";
    await tick();
    bouton?.focus();
  }
  async function effacer() {
    const oui = await confirmer({ titre: `Effacer : ${libelle} ?`, texte: suite || "Vous pourrez l’enregistrer de nouveau plus tard.", oui: "Effacer", danger: true });
    if (!oui) return;
    const vue = await essayer(() => api.effacerCle(cle));
    if (!vue) return;
    reglages.vue = vue;
    void appli.actualiser();
    reussir(`${libelle} : effacé${masculin ? "" : "e"}.`);
  }
</script>

<div class={["row", erreur !== "" && "haut"]}>
  <div class="row-label">
    {#if etat === "absent" || remplace}<label for={id}>{libelle}</label>{:else}<span>{libelle}</span>{/if}
    {#if aide}<small id="{id}-aide">{aide}</small>{/if}
    {#if etat === "en_memoire"}<small>Le trousseau du système n’est pas disponible : à saisir de nouveau après la fermeture de l’app.</small>{/if}
    {#if erreur}<small class="error-text" id="{id}-erreur" role="alert"><Icone nom="alert" taille="sm" />{erreur}</small>{/if}
  </div>
  {#if etat === "absent" || remplace}
    <form class="zone" onsubmit={enregistrer}>
      <input class="input" type="password" {id} placeholder={indication} autocomplete="off" spellcheck="false" bind:value={saisie} bind:this={champ}
        aria-invalid={erreur ? "true" : undefined} aria-describedby={[aide && `${id}-aide`, erreur && `${id}-erreur`].filter(Boolean).join(" ") || undefined}>
      <button class="btn btn-sm btn-lens" type="submit" disabled={occupe} aria-label="Enregistrer : {libelle}">Enregistrer</button>
      {#if remplace}<button class="btn btn-sm" type="button" onclick={renoncer}>Annuler</button>{/if}
    </form>
  {:else}
    <span class="etat"><Icone nom="lock" taille="sm" />{enregistre}</span>
    <button class="btn btn-sm btn-lens" type="button" bind:this={bouton} aria-label="Remplacer : {libelle}" onclick={remplacer}>Remplacer</button>
    <button class="btn btn-sm btn-danger" type="button" aria-label="Effacer : {libelle}" onclick={effacer}>Effacer</button>
  {/if}
</div>

<style>
  .haut { align-items: flex-start; }
  .row-label .error-text { display: flex; margin-top: 4px; color: var(--danger); }
  .zone { display: flex; align-items: center; gap: 8px; flex: none; }
  .zone .input { width: 210px; }
  .etat { display: inline-flex; align-items: center; gap: 6px; color: var(--text-2); }
</style>
