<script lang="ts">
  import { api } from "../../lib/api";
  import { appli } from "../../lib/appli.svelte";
  import { typo } from "../../lib/format";
  import { confirmer, dire, essayer, reussir } from "../../lib/messages.svelte";
  import type { Destinataire } from "../../lib/types";
  import Icone from "../Icone.svelte";
  import Section from "./Section.svelte";

  let destinataires = $state.raw<Destinataire[]>([]);
  // Une clé ajoutée ou retirée change la liste.
  $effect(() => {
    void appli.version;
    void essayer(api.quiRecoitQuoi).then((d) => { if (d) destinataires = d; });
  });

  let rapport = $state(""), occupe = $state(false);
  async function diagnostiquer() {
    if (occupe) return;
    occupe = true;
    rapport = (await essayer(api.diagnostic)) ?? rapport;
    occupe = false;
  }
  async function copier() {
    try { await navigator.clipboard.writeText(rapport); reussir("Diagnostic copié."); }
    catch { dire("Copie impossible. Sélectionnez le texte à la main.", { genre: "erreur" }); }
  }
  async function effacer() {
    const oui = await confirmer({
      titre: "Tout effacer ?", danger: true, mot: "EFFACER", oui: "Tout effacer", non: "Garder mes données",
      texte: "Vos commerces, votre suivi, vos réglages, les sauvegardes et les clés seront supprimés de cet ordinateur. C’est définitif, et l’app se fermera. Ce qui est dans Notion ne change pas.",
    });
    if (oui) await essayer(() => api.toutEffacer("EFFACER"));
  }
</script>

<Section id="donnees" titre="Données">
  <div>
    <h3 class="group-title">Qui reçoit quoi</h3>
    <div class="group lens tableau">
      <table>
        <thead><tr><th scope="col">Qui</th><th scope="col">Quand</th><th scope="col">Quoi</th></tr></thead>
        <tbody>
          {#each destinataires as d (d.qui + d.quand)}
            <tr class={[!d.actif && "inactif"]}><th scope="row">{typo(d.qui)}{#if !d.actif}<small>Non utilisé</small>{/if}</th><td>{typo(d.quand)}</td><td>{typo(d.quoi)}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
  <div>
    <h3 class="group-title">Diagnostic</h3>
    <div class="group lens">
      <div class="row">
        <span class="row-label">État de l’app<small>Utile pour demander de l’aide. Le texte reste ici tant que vous ne le copiez pas.</small></span>
        {#if rapport}<button class="btn btn-sm btn-lens" type="button" onclick={copier}><Icone nom="copy" taille="md" />Copier le diagnostic</button>{/if}
        <button class="btn btn-sm btn-lens" type="button" aria-busy={occupe} onclick={diagnostiquer}>{rapport ? "Relancer" : "Lancer le diagnostic"}</button>
      </div>
      {#if rapport}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <pre class="row rapport" tabindex="0" aria-label="Diagnostic">{rapport}</pre>
      {/if}
    </div>
  </div>
  <div>
    <h3 class="group-title">Effacement</h3>
    <div class="group lens">
      <div class="row">
        <span class="row-label">Tout effacer<small>Commerces, suivi, réglages, sauvegardes et clés de cet ordinateur. Ce qui est dans Notion ne change pas.</small></span>
        <button class="btn btn-sm btn-danger" type="button" onclick={effacer}>Tout effacer…</button>
      </div>
    </div>
  </div>
</Section>

<style>
  .tableau { padding: 4px 16px; }
  table { width: 100%; border-collapse: collapse; }
  th, td { padding: 9px 12px 9px 0; vertical-align: top; text-align: left; font-weight: var(--weight-regular); overflow-wrap: anywhere; }
  thead th { font-size: var(--text-caption); font-weight: var(--weight-medium); color: var(--text-2); }
  tbody tr { border-top: 1px solid var(--sep); }
  tbody th { width: 26%; font-weight: var(--weight-medium); }
  tbody td { font-size: var(--text-caption); color: var(--text-2); }
  tbody td:nth-child(2) { width: 32%; }
  small { display: block; font-size: var(--text-caption); font-weight: var(--weight-regular); color: var(--text-2); }
  .inactif th { color: var(--text-2); }
  .rapport { display: block; max-height: 320px; margin-top: 0; margin-bottom: 0; overflow: auto; white-space: pre-wrap; font-family: ui-monospace, Consolas, monospace; font-size: var(--text-caption); user-select: text; }
</style>
