/** Nombres, dates et accords, à la française. */
import type { EtatSite, Potentiel, ResultatContact } from "./types";

const FINE = "\u202f";
export const nombre = (n: number) => n.toLocaleString("fr-FR").replace(/[\s\u00a0]/g, FINE);
export const pourcent = (part: number, total: number) => (total ? `${Math.round((part / total) * 100)}${FINE}%` : `0${FINE}%`);

/** « 1 commerce », « 12 commerces ». Au pluriel, chaque mot prend un « s », sauf avis contraire. */
export function pluriel(n: number, singulier: string, plusieurs = singulier.replace(/(\S+)/g, "$1s")) {
  return `${nombre(n)} ${Math.abs(n) < 2 ? singulier : plusieurs}`;
}

const lire = (date: string) => new Date(date.length === 10 ? `${date}T12:00` : date.replace(" ", "T"));
const JOUR = 86_400_000;
const minuit = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
/** Date du jour dans le fuseau de l'ordinateur, au format AAAA-MM-JJ. */
export const isoJour = (d = new Date()) => new Date(d.getTime() - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 10);
export const dansJours = (n: number) => isoJour(new Date(Date.now() + n * JOUR));

export function dateCourte(date: string | null | undefined): string {
  if (!date) return "";
  const d = lire(date);
  if (Number.isNaN(d.getTime())) return "";
  const annee = d.getFullYear() !== new Date().getFullYear() ? { year: "numeric" as const } : {};
  return d.toLocaleDateString("fr-FR", { day: "numeric", month: "short", ...annee });
}
export function dateLongue(date: string | null | undefined): string {
  if (!date) return "";
  const d = lire(date);
  return Number.isNaN(d.getTime()) ? "" : d.toLocaleDateString("fr-FR", { day: "numeric", month: "long", year: "numeric" });
}
export const heure = (date: string) => lire(date).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });

/** « Aujourd’hui, 09:12 », « Hier, 16:05 », « 18 déc., 10:04 ». */
export function moment(date: string | null | undefined): string {
  if (!date) return "";
  const d = lire(date);
  if (Number.isNaN(d.getTime())) return "";
  const ecart = Math.round((minuit(new Date()) - minuit(d)) / JOUR);
  const jour = ecart === 0 ? "Aujourd’hui" : ecart === 1 ? "Hier" : ecart === -1 ? "Demain" : dateCourte(date);
  return date.length === 10 ? jour : `${jour}, ${heure(date)}`;
}
export function duree(secondes: number): string {
  if (secondes < 60) return "moins d’une minute";
  const minutes = Math.round(secondes / 60);
  return minutes < 60 ? `environ ${minutes} min` : `environ ${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, "0")}`;
}
export function distance(metres: number): string {
  return metres < 1000 ? `${metres} m` : `${(metres / 1000).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} km`;
}

export const majuscule = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
/** Phrases venues de l'app : apostrophe typographique et espaces insécables avant la ponctuation double. */
export const typo = (s: string) => s.replace(/(\p{L})'/gu, "$1’").replace(/ ([;!?%€])/g, `${FINE}$1`).replace(/ :/g, "\u00a0:").replace(/« /g, "«\u00a0").replace(/ »/g, "\u00a0»");

/** États du site : classe du badge, couleur, libellé court. La couleur ne sert qu'à eux. */
export const ETATS: Record<EtatSite, { classe: string; couleur: string; court: string }> = {
  "Site non trouvé (à vérifier)": { classe: "state-none", couleur: "var(--state-none)", court: "Site non trouvé" },
  "Cassé": { classe: "state-broken", couleur: "var(--state-broken)", court: "Cassé" },
  "Faible": { classe: "state-weak", couleur: "var(--state-weak)", court: "Faible" },
  "Correct": { classe: "state-ok", couleur: "var(--state-ok)", court: "Correct" },
  "Non vérifiable (à regarder)": { classe: "state-none", couleur: "var(--state-none)", court: "Non vérifiable" },
};
export const NON_ANALYSE = "Non analysé";
export const etatDe = (etat: string | null | undefined) => (etat && ETATS[etat as EtatSite]) || { classe: "state-none", couleur: "var(--state-none)", court: NON_ANALYSE };

export const classePotentiel = (p: Potentiel | "" | null) => (p === "Fort" ? "pot-3" : p === "Moyen" ? "pot-2" : "pot-1");

export const RESULTATS: [ResultatContact, string][] = [
  ["rendez_vous", "Rendez-vous pris"], ["a_rappeler", "À rappeler"], ["pas_de_reponse", "Pas de réponse"],
  ["interesse", "Intéressé"], ["pas_interesse", "Pas intéressé"], ["ne_plus_contacter", "Ne plus contacter"],
];
export const NOMS_RESULTATS: Record<string, string> = {
  ...Object.fromEntries(RESULTATS), email_envoye: "Email envoyé", relance_envoyee: "Relance envoyée",
};
export const NOMS_CANAUX: Record<string, string> = { appel: "Appel", visite: "Visite", email: "Email" };
