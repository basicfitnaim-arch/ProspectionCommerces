<script lang="ts">
  import { api } from "../../lib/api";
  import { appli } from "../../lib/appli.svelte";
  import { majuscule, moment, typo } from "../../lib/format";
  import { dire, essayer } from "../../lib/messages.svelte";
  import { reglages } from "../../lib/reglages.svelte";
  import type { EtatHebdo, Hebdo } from "../../lib/types";
  import Icone from "../Icone.svelte";
  import Champ from "./Champ.svelte";
  import Interrupteur from "./Interrupteur.svelte";
  import Section from "./Section.svelte";

  const JOURS = ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche"];
  const id = $props.id();
  const h = $derived(reglages.vue!.reglages.hebdo);
  const garder = (hebdo: Partial<Hebdo>) => reglages.enregistrer({ hebdo });
  const deux = (n: number) => String(n).padStart(2, "0");

  let etat = $state.raw<EtatHebdo | null>(null);
  $effect(() => {
    void appli.version;
    void essayer(api.hebdo).then((e) => { if (e) etat = e; });
  });
  const ajoutables = $derived((etat?.zones_connues ?? []).filter((z) => !h.zones.includes(z)));

  appli.quandFinie(["weekly"], () => void essayer(() => reglages.charger()));
  function heure(texte: string) {
    const [heures = 0, minutes = 0] = texte.split(":").map(Number);
    return garder({ heure: heures, minute: minutes });
  }
  async function ajouter(e: Event & { currentTarget: HTMLSelectElement }) {
    const zone = e.currentTarget.value;
    e.currentTarget.value = "";
    if (zone) await essayer(() => garder({ zones: [...h.zones, zone] }));
  }
  const lancer = () => essayer(async () => { await api.lancerHebdo(); dire("Mise à jour lancée."); });
</script>

<Section id="hebdo" titre="Mise à jour chaque semaine" intro="L’app refait vos recherches, ajoute les nouveaux commerces et analyse leurs sites. Votre suivi ne change pas.">
  <div>
    <div class="group lens">
      <Interrupteur libelle="Mettre à jour chaque semaine" aide={etat ? `${majuscule(typo(etat.etat))}.` : ""} actif={h.actif} changer={(v) => garder({ actif: v })} />
      <div class="row">
        <label class="row-label" for="{id}-jour">Jour</label>
        <select class="input jour" id="{id}-jour" value={String(h.jour)} disabled={!h.actif}
          onchange={(e) => { const jour = Number(e.currentTarget.value); void essayer(() => garder({ jour })); }}>
          {#each JOURS as jour, i (jour)}<option value={String(i)}>{jour}</option>{/each}
        </select>
      </div>
      {#if h.actif}<Champ libelle="Heure" type="time" valeur="{deux(h.heure)}:{deux(h.minute)}" enregistrer={heure} />{/if}
      <div class="row haut">
        <div class="row-label"><span id="{id}-zones">Zones suivies</span><small>Parmi les zones que vous avez déjà cherchées.</small></div>
        <div class="zones" role="group" aria-labelledby="{id}-zones">
          {#each h.zones as zone (zone)}
            <span class="chip"><span class="nom">{zone}</span>
              <button class="chip-x" type="button" aria-label="Retirer {zone}" onclick={() => essayer(() => garder({ zones: h.zones.filter((z) => z !== zone) }))}><Icone nom="x" taille="sm" /></button></span>
          {/each}
          {#if ajoutables.length}
            <select class="input ajout" aria-label="Ajouter une zone suivie" onchange={ajouter}>
              <option value="">Ajouter une zone…</option>
              {#each ajoutables as zone (zone)}<option value={zone}>{zone}</option>{/each}
            </select>
          {:else if !h.zones.length}<span class="muted">Lancez d’abord une recherche.</span>{/if}
        </div>
      </div>
      <div class="row">
        <span class="row-label">Lancer sans attendre<small>{h.dernier_passage ? `Dernier passage ou activation : ${moment(h.dernier_passage)}.` : "Même si la mise à jour chaque semaine est coupée."}</small></span>
        <button class="btn btn-sm btn-lens" type="button" disabled={!h.zones.length || appli.occupee} onclick={lancer}>Lancer maintenant</button>
      </div>
    </div>
    <p class="group-note">L’app doit être ouverte. Si elle était fermée à l’heure prévue, la mise à jour part à l’ouverture suivante.</p>
  </div>
</Section>

<style>
  .jour { width: 160px; }
  .haut { align-items: flex-start; }
  .zones { display: flex; flex-wrap: wrap; gap: 6px; justify-content: flex-end; max-width: 380px; }
  .chip { max-width: 360px; }
  .nom { overflow: hidden; text-overflow: ellipsis; }
  .ajout { width: 190px; height: 28px; border-radius: var(--radius-chip); font-size: 12.5px; }
</style>
