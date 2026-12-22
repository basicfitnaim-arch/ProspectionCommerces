<script lang="ts">
  import type * as Leaflet from "leaflet";
  import { flushSync, onMount } from "svelte";
  import EnTete from "../composants/EnTete.svelte";
  import EtatSite from "../composants/EtatSite.svelte";
  import Feuille from "../composants/Feuille.svelte";
  import Icone from "../composants/Icone.svelte";
  import ResultatContact from "../composants/ResultatContact.svelte";
  import Segments from "../composants/Segments.svelte";
  import Vide from "../composants/Vide.svelte";
  import { api, TUILES } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { dateLongue, distance, isoJour, majuscule, pluriel, typo } from "../lib/format";
  import { liste } from "../lib/liste.svelte";
  import { essayer } from "../lib/messages.svelte";
  import { longueur, ordonner } from "../lib/trajet";
  import type { Detail, Ligne, Tournee } from "../lib/types";

  let tournee = $state.raw<Tournee | null>(null);
  let ordre = $state<"rue" | "trajet">("rue"), tous = $state(false);
  /** Ce que montre la liste reçue, et non le bouton déjà changé. */
  let tousRecus = $state(false);
  let demande = 0;
  let panne = $state("");
  let boite = $state<HTMLElement>(), prete = $state(false);
  let visite = $state.raw<Detail | null>(null), ouverte = $state(false);
  let vus = $state<Record<string, boolean>>({});
  let L: typeof Leaflet, carte: Leaflet.Map | undefined, fond: Leaflet.TileLayer | undefined, couche: Leaflet.LayerGroup | undefined;

  const groupes = $derived.by<{ titre: string; commerces: Ligne[] }[]>(() => {
    if (!tournee) return [];
    if (ordre === "rue") return tournee.rues.map((r) => ({ titre: r.rue ? majuscule(r.rue) : "Sans adresse", commerces: r.commerces }));
    return [{ titre: "Dans l’ordre du trajet", commerces: ordonner(tournee.rues.flatMap((r) => r.commerces)) }];
  });
  const arrets = $derived(groupes.flatMap((g) => g.commerces));
  const numeros = $derived(new Map(arrets.map((a, i) => [a.osm_id, i + 1])));
  const compte = $derived(tournee ? pluriel(tournee.total, tousRecus ? "commerce" : "commerce sans téléphone", tousRecus ? "commerces" : "commerces sans téléphone") : "");
  const sousTitre = $derived(!tournee ? "Préparation de la tournée…" : !tournee.total ? tournee.titre
    : [compte, ordre === "rue" ? pluriel(tournee.rues.length, "rue") : `${distance(Math.round(longueur(arrets) / 100) * 100)} à vol d’oiseau`].filter(Boolean).join(", "));

  async function charger() {
    const numero = ++demande, voulus = tous;
    try {
      const recue = await api.tournee(liste.filtres, voulus);
      if (numero !== demande) return;
      tournee = recue;
      tousRecus = voulus;
      panne = "";
    } catch (e) { if (numero === demande) panne = e instanceof Error ? e.message : String(e); }
  }
  onMount(() => {
    let parti = false;
    void charger();
    void import("../lib/leaflet").then((m) => {
      if (parti || !boite) return;
      L = m.default;
      carte = L.map(boite, { zoomControl: false, attributionControl: false, fadeAnimation: false }).setView(m.CENTRE_FRANCE, 6);
      fond = m.poserFond(carte, TUILES, "bottomright");
      prete = true;
    });
    const apres = () => { papier = false; cadrer(30); };
    addEventListener("beforeprint", surPapier);
    addEventListener("afterprint", apres);
    return () => { parti = true; carte?.remove(); removeEventListener("beforeprint", surPapier); removeEventListener("afterprint", apres); };
  });
  let version = appli.version;
  $effect(() => { if (appli.version !== version) { version = appli.version; void charger(); } });

  const points = $derived(arrets.filter((a) => a.lat !== null && a.lon !== null).map((a): [number, number] => [a.lat!, a.lon!]));
  function cadrer(marge: number) {
    carte?.invalidateSize({ animate: false });
    if (points.length) carte?.fitBounds(points, { padding: [marge, marge], maxZoom: 17, animate: false });
  }
  /** La carte prend sa taille d'impression avant d'être cadrée, sinon la moitié des points sort du papier. */
  let papier = $state(false);
  function surPapier() {
    flushSync(() => (papier = true));
    cadrer(20);
  }
  async function imprimer() {
    surPapier();
    // Les images de la carte ont trois secondes pour arriver.
    if (fond?.isLoading()) await Promise.race([new Promise((fini) => fond!.once("load", fini)), new Promise((fini) => setTimeout(fini, 3000))]);
    window.print();
  }
  let cadre = "";
  $effect(() => {
    if (!prete || !carte) return;
    couche?.remove();
    couche = L.layerGroup().addTo(carte);
    for (const a of arrets) {
      if (a.lat === null || a.lon === null) continue;
      const n = numeros.get(a.osm_id);
      L.marker([a.lat, a.lon], { title: a.name, alt: `${n}. ${a.name}`, icon: L.divIcon({ className: "", iconSize: [24, 24], html: `<span class="pin-num">${n}</span>` }) })
        .on("click", () => document.getElementById(`arret-${a.osm_id}`)?.scrollIntoView({ block: "center" })).addTo(couche);
    }
    // Le cadrage ne bouge pas quand seul l'ordre change.
    const nouveau = points.map(String).sort().join();
    if (nouveau !== cadre) { cadre = nouveau; cadrer(30); }
  });

  async function ouvrir(a: Ligne) {
    const detail = await essayer(() => api.commerce(a.osm_id));
    if (detail) { visite = detail; ouverte = true; }
  }
  function notee(fiche: Detail) {
    vus = { ...vus, [fiche.osm_id]: true };
    ouverte = false;
  }
</script>

<main class="page">
  <EnTete titre="Tournée terrain" {sousTitre}>
    {#snippet avant()}<a class="btn btn-round lens" href="#resultats" aria-label="Retour aux résultats" style="margin-right: 4px"><Icone nom="arrowLeft" taille="md" /></a>{/snippet}
    <div class="capsule glass"><Segments options={[{ valeur: "sans", libelle: "Sans téléphone" }, { valeur: "tous", libelle: "Tous" }]} valeur={tous ? "tous" : "sans"} etiquette="Commerces" capsule largeur="220px" changer={(v) => { tous = v === "tous"; void charger(); }} /></div>
    <div class="capsule glass"><Segments options={[{ valeur: "rue", libelle: "Par rue" }, { valeur: "trajet", libelle: "Par trajet" }]} bind:valeur={ordre} etiquette="Ordre" capsule largeur="200px" /></div>
    <button class="btn btn-primary btn-lg" type="button" disabled={!arrets.length} onclick={imprimer}><Icone nom="printer" />Imprimer</button>
  </EnTete>

  <div class="page-body">
    <div class="print-head"><h1>{tournee?.titre || "Tournée terrain"}</h1><p>{compte}. Imprimé le {dateLongue(isoJour())}. Source : © les contributeurs d’OpenStreetMap.</p></div>
    {#if panne}
      <Vide icone="alert" titre="La tournée ne se charge pas" texte={panne}><button class="btn btn-primary btn-lg" type="button" onclick={charger}>Réessayer</button></Vide>
    {:else if tournee && !tournee.total}
      <Vide icone="route" titre={tousRecus ? "Aucun commerce avec ces filtres" : "Aucun commerce sans téléphone"} texte={tousRecus ? "Retirez un filtre dans Résultats pour en retrouver." : "Avec ces filtres, tous les commerces ont un numéro : ils se démarchent par appel depuis Résultats."}>
        <a class="btn btn-lens btn-lg" href="#resultats">Retour aux résultats</a></Vide>
    {/if}
    <div class="tour" hidden={Boolean(panne) || tournee?.total === 0}>
      <div class="arrets">
        {#if tournee?.restants}<div class="banner lens" style="margin-bottom: 16px"><Icone nom="info" /><div class="banner-text">Voici les {arrets.length} meilleurs potentiels. {pluriel(tournee.restants, "autre commerce reste", "autres commerces restent")} : filtrez une zone plus petite dans Résultats pour les voir.</div></div>{/if}
        {#each groupes as g (g.titre)}
          <section class="street">
            <div class="street-head"><h2 class="group-title" style="margin: 0">{g.titre}</h2><span class="hint num">{g.commerces.length}</span></div>
            <div class="group lens">
              {#each g.commerces as a (a.osm_id)}
                <div class="row arret" id="arret-{a.osm_id}">
                  <span class="stop-num">{numeros.get(a.osm_id)}</span>
                  <div class="stop-main"><strong>{a.name}</strong><div class="hint">{[a.category, a.address].filter(Boolean).join(", ")}</div>
                    <div class="hint etat"><EtatSite etat={a.site_state} texte={a.verifie ? "Pas de site" : a.site_possible ? "Site à confirmer" : ""} />{#if a.phone}<span class="num">{a.phone}</span>{/if}</div>
                    <div class="lines" aria-hidden="true"></div></div>
                  <span class="papier" aria-hidden="true"><i></i>Vu</span>
                  <button class="btn btn-sm btn-lens ecran" type="button" aria-label="Noter la visite : {a.name}" onclick={() => ouvrir(a)}>{#if vus[a.osm_id]}<Icone nom="check" taille="md" />Notée{:else}Noter la visite{/if}</button>
                </div>
              {/each}
            </div>
          </section>
        {/each}
        {#if !tournee}{#each [1, 2, 3] as i (i)}<div class="street" aria-hidden="true"><div class="group lens" style="padding: 16px"><span class="skeleton" style="width: 45%"></span><span class="skeleton" style="width: 70%; margin-top: 10px"></span></div></div>{/each}{/if}
      </div>
      <div class={["map-box lens", papier && "papier-carte"]}><div class="map" bind:this={boite}></div></div>
    </div>
  </div>
</main>

<Feuille {ouverte} titre={visite?.name ?? ""} texte={visite ? [visite.category, visite.address].filter(Boolean).join(", ") : ""} largeur="460px" fermer={() => (ouverte = false)}>
  {#snippet corps()}
    {#if visite}
      <p class="hint">{typo([visite.fiche.accroche, visite.fiche.constat].filter(Boolean).join(" "))}</p>
      {#key visite.osm_id}<ResultatContact fiche={visite} canalDeDepart="visite" {notee} />{/key}
    {/if}
  {/snippet}
  {#snippet actions()}<button class="btn" type="button" onclick={() => (ouverte = false)}>Fermer</button>{/snippet}
</Feuille>

<style>
  .tour { display: grid; grid-template-columns: minmax(0, 1fr) 440px; gap: 24px; align-items: start; }
  .tour[hidden] { display: none; }
  .street { margin-bottom: 20px; }
  .street-head { display: flex; justify-content: space-between; align-items: baseline; margin: 0 6px 7px; }
  .arret { align-items: flex-start; }
  .stop-num { width: 24px; height: 24px; flex: none; display: grid; place-items: center; border-radius: 50%; background: var(--ink); color: var(--on-ink); font-size: 11px; font-weight: 700; margin-top: 1px; }
  .stop-main { flex: 1; min-width: 0; }
  .stop-main strong { font-weight: 500; }
  .etat { display: flex; gap: 12px; margin-top: 4px; }
  .lines, .papier, .print-head { display: none; }
  .map-box { position: sticky; top: 96px; height: calc(100vh - 130px); min-height: 480px; border-radius: var(--radius-fiche); overflow: hidden; }
  /* Largeur utile d'une page A4 en portrait, marges de 14 mm. */
  .map-box.papier-carte { position: relative; top: 0; width: 182mm; height: 90mm; min-height: 0; }
  @media print {
    /* Les lignes à écrire, les numéros et les couleurs d'état s'impriment sans « Graphiques d'arrière-plan ». */
    .page { print-color-adjust: exact; -webkit-print-color-adjust: exact; }
    :global(:root) { --text: #000 !important; --text-2: #444 !important; --ink: #000 !important; --on-ink: #fff !important; --sep: #ccc !important; --sep-2: #999 !important; }
    :global(html), :global(body) { background: #fff !important; font-size: 10pt; overflow: visible !important; height: auto !important; }
    :global(.sidebar), :global(.glow), :global(.toast-zone), :global(.sheet), :global(.scrim), :global(.page-header), .ecran { display: none !important; }
    .page { position: static; overflow: visible; }
    .page-body { padding: 0; }
    .print-head { display: block; margin-bottom: 8mm; }
    .print-head h1 { font-size: 18pt; line-height: 1.2; }
    .print-head p { font-size: 10pt; color: #444; }
    .tour { display: flex; flex-direction: column; }
    .arrets { columns: 2; column-gap: 10mm; }
    .map-box { order: -1; position: relative; top: 0; width: 182mm; max-width: 100%; height: 90mm; min-height: 0; margin-bottom: 6mm; border: 1px solid #999; box-shadow: none !important; }
    .map-box :global(.leaflet-control-zoom) { display: none; }
    .group { background: #fff !important; box-shadow: none !important; border: 1px solid #bbb; }
    .row { break-inside: avoid; }
    .street-head { break-after: avoid; }
    .lines { display: block; margin-top: 8px; height: 22px; background: repeating-linear-gradient(transparent 0 21px, var(--sep-2) 21px 22px); }
    .papier { display: flex; align-items: center; gap: 6px; font-size: 9pt; }
    .papier i { width: 12px; height: 12px; border: 1px solid #666; border-radius: 3px; }
  }
</style>
