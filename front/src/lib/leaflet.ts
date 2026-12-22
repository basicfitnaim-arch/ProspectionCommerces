/** Leaflet et ses regroupements, chargés seulement quand une carte s'affiche. */
import L from "leaflet";

// Le greffon des regroupements cherche Leaflet dans la page.
(window as unknown as { L: typeof L }).L = L;
await import("leaflet.markercluster");

export default L;

export const ATTRIBUTION = '© contributeurs <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>';
export const CENTRE_FRANCE: [number, number] = [46.6, 2.4];

/** Fond de carte, attribution et zoom, communs à toutes les cartes. */
export function poserFond(carte: L.Map, tuiles: string, zoom: L.ControlPosition, enPanne?: (panne: boolean) => void) {
  const fond = L.tileLayer(tuiles, { maxZoom: 19 }).addTo(carte);
  let ratees = 0;
  fond.on("tileerror", () => { if (++ratees > 3) enPanne?.(true); });
  fond.on("tileload", () => { ratees = 0; enPanne?.(false); });
  L.control.zoom({ position: zoom, zoomInTitle: "Zoomer", zoomOutTitle: "Dézoomer" }).addTo(carte);
  L.control.attribution({ position: "bottomleft", prefix: false }).addAttribution(ATTRIBUTION).addTo(carte);
  return fond;
}
