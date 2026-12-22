/** Une tâche en cours, dite en quelques mots. */
import { duree, nombre } from "./format";
import type { GenreTache, Tache } from "./types";

const TITRES: Record<GenreTache, string> = {
  search: "Recherche", pending: "Analyse des sites", preview: "Aperçu", sync: "Synchronisation", emails: "Rédaction des emails",
  send: "Envoi des emails", region: "Région", weekly: "Mise à jour", import: "Import",
};
const PHASES: Record<string, string> = {
  region: "Téléchargement de la région", regions: "Téléchargement de la région", telechargement: "Téléchargement de la région",
  lecture: "Lecture de la région", overpass: "Lecture d’OpenStreetMap", sites: "Recherche des sites", analyse: "Analyse des sites",
};
export const titreTache = (t: Tache) => (t.kind === "search" && PHASES[t.phase]) || TITRES[t.kind];
export const partTache = (t: Tache) => (t.total > 0 ? t.done / t.total : null);

let depart = { phase: "", elapsed: 0, done: 0 };
/** Temps restant, estimé sur le rythme de la phase en cours. Rien avant d'avoir de quoi estimer. */
export function resteTache(t: Tache): string {
  const phase = `${t.id} ${t.phase} ${t.total}`;
  if (depart.phase !== phase) depart = { phase, elapsed: t.elapsed, done: t.done };
  const faits = t.done - depart.done, temps = t.elapsed - depart.elapsed;
  return faits < 5 || temps < 4 || t.done >= t.total ? "" : duree((temps / faits) * (t.total - t.done));
}
export function texteTache(t: Tache): string {
  if (t.cancelling) return "Arrêt en cours…";
  if (t.total <= 0) return t.message || "En cours…";
  // Les téléchargements comptent des octets, le reste des commerces, des sites ou des emails.
  const compte = t.total > 1_000_000 ? `${nombre(Math.round(t.done / 1e6))} sur ${nombre(Math.round(t.total / 1e6))} Mo` : `${nombre(t.done)} sur ${nombre(t.total)}`;
  const reste = resteTache(t);
  return reste ? `${compte}, ${reste}` : compte;
}
