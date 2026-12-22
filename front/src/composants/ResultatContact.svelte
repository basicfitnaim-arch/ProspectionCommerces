<script lang="ts">
  import { api } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { dansJours, isoJour, RESULTATS } from "../lib/format";
  import { liste } from "../lib/liste.svelte";
  import { echouer, essayer, reussir } from "../lib/messages.svelte";
  import type { Canal, Detail, ResultatContact } from "../lib/types";
  import Icone from "./Icone.svelte";
  import Popover from "./Popover.svelte";
  import Segments from "./Segments.svelte";

  interface Props { fiche: Detail; canalDeDepart?: Canal; notee?: (fiche: Detail) => void }
  let { fiche, canalDeDepart = "appel", notee }: Props = $props();
  let choisi = $state<Canal | null>(null);
  const canal = $derived(choisi ?? canalDeDepart);
  let boutons = $state<Record<string, HTMLButtonElement>>({});
  let demande = $state<"a_rappeler" | "rendez_vous" | null>(null);
  let jour = $state(""), heure = $state("10:00");
  let occupe = $state(false);
  /** Le second clic d'un double clic ne note pas un second contact. */
  const DOUBLE_CLIC = 500;
  const id = $props.id();

  function choisir(resultat: ResultatContact) {
    if (occupe) return;
    if (resultat === "a_rappeler" || resultat === "rendez_vous") {
      jour = dansJours(resultat === "a_rappeler" ? 7 : 1);
      demande = resultat;
    } else void noter(resultat);
  }
  async function noter(resultat: ResultatContact) {
    if (occupe) return;
    occupe = true;
    try {
      const dates = resultat === "a_rappeler" ? { relance: jour } : resultat === "rendez_vous" ? { rdv_at: `${jour}T${heure}` } : {};
      const note = await api.noterResultat({ osm_id: fiche.osm_id, canal, resultat, ...dates });
      demande = null;
      liste.recevoir(note.commerce);
      const nom = RESULTATS.find(([cle]) => cle === resultat)![1];
      reussir(`${nom} : noté pour ${fiche.name}.`, "Annuler", async () => {
        const avant = await essayer(() => api.annulerResultat(note.id));
        if (avant) { liste.recevoir(avant); void appli.actualiser(); }
      });
      void appli.actualiser();
      notee?.(note.commerce);
    } catch (e) { echouer(e); } finally { setTimeout(() => (occupe = false), DOUBLE_CLIC); }
  }
</script>

<div class="group lens boite">
  <Segments options={[{ valeur: "appel", libelle: "Appel", icone: "phone" }, { valeur: "visite", libelle: "Visite", icone: "storefront" }]}
    valeur={canal} etiquette="Type de contact" changer={(v) => (choisi = v)} />
  <div class="grille">
    {#each RESULTATS as [cle, libelle] (cle)}
      <button class={["btn", cle === "rendez_vous" ? "btn-primary" : "btn-lens"]} type="button" aria-disabled={occupe} bind:this={boutons[cle]}
        aria-haspopup={cle === "rendez_vous" || cle === "a_rappeler" ? "dialog" : undefined} onclick={() => choisir(cle)}>
        {#if cle === "rendez_vous"}<Icone nom="calendar" taille="md" />{/if}{libelle}
      </button>
    {/each}
  </div>
</div>

<Popover ouvert={demande !== null} ancre={demande ? boutons[demande] : undefined} etiquette="Choisir la date" largeur={300} debut fermer={() => (demande = null)}>
  <form class="date" onsubmit={(e) => { e.preventDefault(); if (demande) void noter(demande); }}>
    <div class="field"><label class="label" for="{id}-jour">{demande === "rendez_vous" ? "Jour du rendez-vous" : "Rappeler le"}</label>
      <input class="input" type="date" id="{id}-jour" min={isoJour()} required bind:value={jour}></div>
    {#if demande === "rendez_vous"}
      <div class="field"><label class="label" for="{id}-heure">Heure</label><input class="input" type="time" id="{id}-heure" required bind:value={heure}></div>
    {/if}
    <button class="btn btn-primary" type="submit" aria-disabled={occupe}>{demande === "rendez_vous" ? "Noter le rendez-vous" : "Noter le rappel"}</button>
  </form>
</Popover>

<style>
  .boite { padding: 12px; display: flex; flex-direction: column; gap: 10px; }
  .grille { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  .date { display: flex; flex-direction: column; gap: 12px; }
</style>
