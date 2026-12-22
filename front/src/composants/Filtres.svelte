<script lang="ts">
  import { api } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { ETATS, nombre, NON_ANALYSE } from "../lib/format";
  import { DEPART, liste } from "../lib/liste.svelte";
  import { essayer } from "../lib/messages.svelte";
  import type { EtatSite, Facettes, Filtres, GroupeTypes } from "../lib/types";
  import Popover from "./Popover.svelte";

  let { ouvert, ancre, fermer }: { ouvert: boolean; ancre: HTMLElement | undefined; fermer: () => void } = $props();
  type Liste = "groups" | "states" | "potentials" | "statuses";
  let f = $state<Filtres>({});
  let facettes = $state.raw<Facettes | null>(null);
  let groupes = $state.raw<GroupeTypes[]>([]);
  const id = $props.id();

  $effect(() => {
    if (!ouvert) return;
    f = structuredClone(liste.filtres);
    void essayer(async () => {
      [facettes, groupes] = await Promise.all([api.facettes(), groupes.length ? groupes : api.types()]);
    });
  });
  const compte = (nom: "states" | "potentials" | "statuses", cle: string) => facettes?.[nom].find(([c]) => c === cle)?.[1] ?? 0;
  const colonnes = $derived<{ cle: Liste; titre: string; choix: [string, string, number | null][] }[]>([
    { cle: "groups", titre: "Catégorie", choix: groupes.map((g) => [g.key, g.label, null]) },
    { cle: "states", titre: "État du site", choix: [...(Object.keys(ETATS) as EtatSite[]).map((e): [string, string, number] => [e, ETATS[e].court, compte("states", e)]), [NON_ANALYSE, NON_ANALYSE, compte("states", NON_ANALYSE)]] },
    { cle: "potentials", titre: "Potentiel", choix: ["Fort", "Moyen", "Faible"].map((p) => [p, p, compte("potentials", p)]) },
    { cle: "statuses", titre: "Statut", choix: Object.entries(appli.etat!.statuts).map(([c, l]) => [c, l, compte("statuses", c)]) },
  ]);
  function basculer(cle: Liste, valeur: string, oui: boolean) {
    const avant = f[cle] ?? [];
    f[cle] = oui ? [...avant, valeur] : avant.filter((v) => v !== valeur);
  }
  function appliquer() {
    fermer();
    void liste.filtrer($state.snapshot(f));
  }
  function remettre() {
    fermer();
    void liste.filtrer({ ...DEPART }, "tous");
  }
</script>

<Popover {ouvert} {ancre} {fermer} etiquette="Filtres" largeur={600}>
  <form onsubmit={(e) => { e.preventDefault(); appliquer(); }}>
    <div class="haut">
      <div class="field"><label class="label" for="{id}-zone">Zone</label>
        <select class="input" id="{id}-zone" value={f.zones?.[0] ?? ""} onchange={(e) => (f.zones = e.currentTarget.value ? [e.currentTarget.value] : [])}>
          <option value="">Toutes</option>{#each facettes?.zones ?? [] as [nom, n] (nom)}<option value={nom}>{nom} ({nombre(n)})</option>{/each}</select></div>
      <div class="field"><label class="label" for="{id}-metier">Métier</label>
        <select class="input" id="{id}-metier" value={f.cats?.[0] ?? ""} onchange={(e) => (f.cats = e.currentTarget.value ? [e.currentTarget.value] : [])}>
          <option value="">Tous</option>{#each facettes?.categories ?? [] as [nom, n] (nom)}<option value={nom}>{nom} ({nombre(n)})</option>{/each}</select></div>
      {#if appli.etat!.a_plusieurs}
        <div class="field"><label class="label" for="{id}-qui">Assigné à</label>
          <select class="input" id="{id}-qui" value={f.assigned?.[0] ?? ""} onchange={(e) => (f.assigned = e.currentTarget.value ? [e.currentTarget.value] : [])}>
            <option value="">Tout le monde</option>{#each facettes?.assigned ?? [] as [nom, n] (nom)}<option value={nom}>{nom} ({nombre(n)})</option>{/each}</select></div>
      {/if}
    </div>
    <div class="filters-grid">
      {#each colonnes as c (c.cle)}
        <fieldset><legend>{c.titre}</legend>
          {#each c.choix as [cle, libelle, n] (cle)}
            <label class="check-row"><input class="check" type="checkbox" checked={f[c.cle]?.includes(cle) ?? false} onchange={(e) => basculer(c.cle, cle, e.currentTarget.checked)}>{libelle}{#if n !== null}<small class="num">{nombre(n)}</small>{/if}</label>
          {/each}
        </fieldset>
      {/each}
      <fieldset><legend>Garder seulement</legend>
        <label class="check-row"><input class="check" type="checkbox" checked={f.phone ?? false} onchange={(e) => { f.phone = e.currentTarget.checked; if (f.phone) f.nophone = false; }}>Avec un téléphone</label>
        <label class="check-row"><input class="check" type="checkbox" checked={f.nophone ?? false} onchange={(e) => { f.nophone = e.currentTarget.checked; if (f.nophone) f.phone = false; }}>Sans téléphone</label>
        <label class="check-row"><input class="check" type="checkbox" checked={f.email ?? false} onchange={(e) => (f.email = e.currentTarget.checked)}>Avec un email</label>
        <label class="check-row"><input class="check" type="checkbox" checked={f.nouveaux ?? false} onchange={(e) => (f.nouveaux = e.currentTarget.checked)}>Nouveaux dans leur zone</label>
      </fieldset>
      <fieldset><legend>Montrer aussi</legend>
        <label class="check-row"><input class="check" type="checkbox" checked={f.hide_chains === false} onchange={(e) => (f.hide_chains = !e.currentTarget.checked)}>Les enseignes nationales</label>
        <label class="check-row"><input class="check" type="checkbox" checked={f.hide_dnc === false} onchange={(e) => (f.hide_dnc = !e.currentTarget.checked)}>« {appli.etat!.statuts.ne_pas_contacter} »</label>
        <label class="check-row"><input class="check" type="checkbox" checked={f.show_gone ?? false} onchange={(e) => (f.show_gone = e.currentTarget.checked)}>Les commerces disparus</label>
      </fieldset>
    </div>
    <div class="filters-foot">
      <button class="btn btn-sm" type="button" onclick={remettre}>Tout réinitialiser</button>
      <button class="btn btn-sm btn-primary" type="submit">Appliquer</button>
    </div>
  </form>
</Popover>

<style>
  .haut { display: grid; grid-template-columns: repeat(auto-fit, minmax(0, 1fr)); grid-auto-flow: column; gap: 12px; margin-bottom: 16px; }
  .filters-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px 24px; }
  fieldset { min-width: 0; margin: 0; padding: 0; border: 0; }
  legend { margin-bottom: 6px; padding: 0; font-size: var(--text-caption); font-weight: var(--weight-semibold); color: var(--text-2); }
  .filters-foot { display: flex; justify-content: space-between; margin-top: 16px; padding-top: 12px; border-top: 1px solid var(--sep); }
</style>
