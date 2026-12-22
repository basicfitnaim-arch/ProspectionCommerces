<script lang="ts">
  /** Un réglage oui ou non. L'interrupteur ne bouge que quand l'app a enregistré. */
  import { typo } from "../../lib/format";
  import Icone from "../Icone.svelte";
  interface Props { libelle: string; actif: boolean; changer: (actif: boolean) => unknown; aide?: string; inactif?: boolean }
  let { libelle, actif, changer, aide = "", inactif = false }: Props = $props();
  const id = $props.id();
  let erreur = $state(""), occupe = false;

  async function basculer(e: Event & { currentTarget: HTMLInputElement }) {
    const voulu = e.currentTarget.checked;
    e.currentTarget.checked = actif;
    if (occupe) return;
    occupe = true;
    erreur = "";
    try { await changer(voulu); } catch (x) { erreur = typo(x instanceof Error ? x.message : String(x)); }
    occupe = false;
  }
</script>

<div class="row">
  <div class="row-label">
    <label for={id}>{libelle}</label>
    {#if aide}<small id="{id}-aide">{aide}</small>{/if}
    {#if erreur}<small class="error-text" role="alert"><Icone nom="alert" taille="sm" />{erreur}</small>{/if}
  </div>
  <input class="switch" type="checkbox" role="switch" {id} checked={actif} disabled={inactif} aria-describedby={aide ? `${id}-aide` : undefined} onchange={basculer}>
</div>

<style>
  .row-label .error-text { display: flex; margin-top: 4px; color: var(--danger); }
</style>
