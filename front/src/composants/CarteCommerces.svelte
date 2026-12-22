<script lang="ts">
  import type * as Leaflet from "leaflet";
  import { onMount } from "svelte";
  import { api, TUILES } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { etatDe, nombre } from "../lib/format";
  import { liste } from "../lib/liste.svelte";
  import { essayer } from "../lib/messages.svelte";
  import { preferences } from "../lib/preferences.svelte";
  import type { Point } from "../lib/types";
  import Vide from "./Vide.svelte";

  let boite = $state<HTMLElement>();
  let panne = $state(false);
  let carte: Leaflet.Map | undefined, groupe: Leaflet.MarkerClusterGroup | undefined, L: typeof Leaflet | undefined;
  let points = new Map<string, { marque: Leaflet.Marker; point: Point }>();
  let demande = 0;

  const icone = ([, , , etat]: Point, choisi: boolean) => {
    const e = etatDe(etat);
    return L!.divIcon({ className: "", iconSize: [12, 12], html: `<span class="pin ${e.classe === "state-none" ? "pin-none" : ""} ${choisi ? "is-selected" : ""}" style="--pin:${e.couleur}"></span>` });
  };
  /** Contenu écrit avec `textContent` : un nom d'OpenStreetMap n'est jamais du HTML. */
  function bulle([, , , etat, potentiel, nom]: Point) {
    const div = document.createElement("div"), titre = document.createElement("div"), meta = document.createElement("div");
    titre.style.fontWeight = "600";
    titre.textContent = nom;
    meta.className = "muted";
    meta.textContent = [etatDe(etat).court, potentiel ? `potentiel ${potentiel.toLowerCase()}` : ""].filter(Boolean).join(", ");
    div.append(titre, meta);
    return div;
  }
  async function poser(cadrer: boolean) {
    const numero = ++demande;
    const lus = await essayer(() => api.points(liste.filtres));
    if (!lus || !groupe || !carte || numero !== demande) return;
    groupe.clearLayers();
    points = new Map();
    const marques = lus.map((point) => {
      const [id, lat, lon, , , nom] = point;
      const marque = L!.marker([lat, lon], { title: nom, alt: nom, keyboard: true, icon: icone(point, id === liste.choisi) });
      marque.bindPopup(() => bulle(point), { offset: [0, -4], autoPan: false });
      marque.on("click", () => liste.choisir(id));
      marque.on("keypress", ({ originalEvent: e }) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); void liste.choisir(id); } });
      points.set(id, { marque, point });
      return marque;
    });
    groupe.addLayers(marques);
    if (cadrer && marques.length) carte.fitBounds(groupe.getBounds(), { paddingTopLeft: [270, 210], paddingBottomRight: [liste.ouverte ? 440 : 40, 40], maxZoom: 16, animate: false });
  }

  onMount(() => {
    let parti = false;
    void (async () => {
      const module = await import("../lib/leaflet");
      if (parti) return;
      L = module.default;
      carte = L.map(boite!, { zoomControl: false, attributionControl: false, zoomAnimation: !preferences.calme, fadeAnimation: !preferences.calme }).setView(module.CENTRE_FRANCE, 6);
      module.poserFond(carte, TUILES, "bottomleft", (p) => (panne = p));
      groupe = L.markerClusterGroup({
        showCoverageOnHover: false, maxClusterRadius: 44, chunkedLoading: true, spiderfyDistanceMultiplier: 1.4, animate: !preferences.calme,
        iconCreateFunction: (g) => {
          const n = g.getChildCount(), cote = n < 10 ? 34 : n < 100 ? 40 : 48;
          return L!.divIcon({ html: `<div class="cluster">${nombre(n)}</div>`, className: "marker-cluster", iconSize: [cote, cote] });
        },
      });
      carte.addLayer(groupe);
      await poser(true);
    })();
    return () => { parti = true; carte?.remove(); };
  });

  let premiers = true;
  $effect(() => {
    void liste.filtres;
    if (premiers) { premiers = false; return; }
    void poser(true);
  });
  let version = appli.version;
  $effect(() => {
    if (appli.version !== version) { version = appli.version; void poser(false); }
  });
  let ancien = "";
  $effect(() => {
    const id = liste.ouverte ? liste.choisi : "", etat = liste.fiche?.osm_id === id ? liste.fiche.site_state : undefined;
    for (const [cle, choisi] of [[ancien, false], [id, true]] as const) {
      const p = points.get(cle);
      if (!p) continue;
      if (choisi && etat !== undefined) p.point[3] = etat;
      p.marque.setIcon(icone(p.point, choisi));
    }
    ancien = id;
  });
</script>

<div class={["map-area", liste.ouverte && "ouverte"]}>
  <div class="map" bind:this={boite}></div>
  {#if panne}
    <div class="map-fallback"><Vide icone="wifiOff" titre="Fond de carte indisponible" texte="Les images de la carte ne se chargent pas. Les points et le tableau restent utilisables." /></div>
  {/if}
</div>

<style>
  .map-area { position: fixed; inset: 0; z-index: 0; }
  .map-area :global(.leaflet-bottom.leaflet-left) { left: 252px; bottom: 12px; }
  .map-area :global(.leaflet-control-zoom) { margin: 0 0 8px !important; }
  .map-fallback { pointer-events: none; }
</style>
