<script lang="ts">
  import type * as Leaflet from "leaflet";
  import { onMount } from "svelte";
  import { TUILES } from "../lib/api";
  import type { Lieu } from "../lib/types";
  let { lieu, rayon }: { lieu: Lieu; rayon: number | null } = $props();
  let boite = $state<HTMLElement>(), prete = $state(false);
  let L: typeof Leaflet, carte: Leaflet.Map | undefined, trace: Leaflet.Layer | undefined;

  onMount(() => {
    let parti = false;
    void import("../lib/leaflet").then((m) => {
      if (parti) return;
      L = m.default;
      carte = L.map(boite!, { zoomControl: false, attributionControl: false, scrollWheelZoom: false, keyboard: false }).setView([lieu.lat, lieu.lon], 13);
      m.poserFond(carte, TUILES, "topright");
      prete = true;
    });
    return () => { parti = true; carte?.remove(); };
  });
  $effect(() => {
    if (!prete || !carte) return;
    trace?.remove();
    const style = { color: getComputedStyle(document.documentElement).getPropertyValue("--ink").trim(), weight: 1.5, fillOpacity: 0.08 };
    // Le contour garde l'ordre du GeoJSON : longitude, latitude.
    const forme = rayon ? L.circle([lieu.lat, lieu.lon], { radius: rayon, ...style })
      : lieu.contour ? L.geoJSON({ type: "MultiPolygon", coordinates: lieu.contour } as GeoJSON.MultiPolygon, { style })
      : lieu.bbox ? L.rectangle([[lieu.bbox[0], lieu.bbox[2]], [lieu.bbox[1], lieu.bbox[3]]], style)
      : L.circle([lieu.lat, lieu.lon], { radius: 400, ...style });
    trace = forme.addTo(carte);
    carte.fitBounds(forme.getBounds(), { padding: [16, 16], animate: false });
  });
</script>

<div class="map" role="img" aria-label="Carte de la zone : {lieu.label}" bind:this={boite}></div>
