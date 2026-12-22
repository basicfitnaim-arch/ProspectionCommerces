/** Fin des tâches, dite quel que soit l'écran ouvert. Les écrans ne font que relire leurs données. */
import { appli } from "./appli.svelte";
import { bilanNotion } from "./bilan.svelte";
import { emails } from "./emails.svelte";
import { pluriel } from "./format";
import { dire, reussir } from "./messages.svelte";
import { recherche } from "./recherche.svelte";
import type { Ecarte, Tache } from "./types";

const erreur = (texte: string) => dire(texte, { genre: "erreur" });
const point = (texte: string) => (/[.!?]$/.test(texte) ? texte : `${texte}.`);

function finEnvoi(t: Tache) {
  const { sent = [], failed = [], excluded = [], uncertain = [], test_mode = false } =
    t.result as { sent?: unknown[]; failed?: unknown[]; excluded?: Ecarte[]; uncertain?: unknown[]; test_mode?: boolean };
  const phrases = [
    t.status === "error" ? point(t.message) : t.status === "cancelled" ? "Envoi arrêté." : "",
    t.status === "error" && !sent.length ? "" : `${pluriel(sent.length, "email envoyé")}${test_mode ? " vers votre adresse de test" : ""}.`,
    failed.length ? `${pluriel(failed.length, "échec")} : la raison est dans l’historique.` : "",
    uncertain.length ? `${pluriel(uncertain.length, "envoi")} au résultat inconnu : dites dans l’historique s’ils sont partis.` : "",
    excluded.length ? `${pluriel(excluded.length, "email écarté")}. ${excluded[0]!.name} : ${point(excluded[0]!.reason)}` : "",
  ].filter(Boolean).join(" ");
  if (t.status === "error" || failed.length || uncertain.length || excluded.length) erreur(phrases);
  else if (t.status === "cancelled") dire(phrases);
  else reussir(phrases);
  // Les écartés se lisent à l'étape Envoyer, le reste dans l'historique.
  if (appli.ecran !== "emails") return;
  void emails.lireBrouillons().then(() => emails.aller(excluded.length ? "envoyer" : "historique"));
  void emails.lireChoix();
}

function finRedaction(t: Tache) {
  const { drafts = 0, errors = [] } = t.result as { drafts?: number; errors?: { name: string; error: string }[] };
  if (t.status === "error") erreur(t.message);
  else if (errors.length) erreur(`${pluriel(drafts, "brouillon prêt")}, ${pluriel(errors.length, "échec")}. ${errors[0]!.name} : ${errors[0]!.error}`);
  else reussir(`${pluriel(drafts, "brouillon prêt")} à relire.`);
  if (appli.ecran !== "emails") return;
  void emails.lireBrouillons();
  void emails.lireChoix();
}

function finRecherche(t: Tache) {
  recherche.finir();
  // L'écran Recherche montre lui-même le bilan complet.
  if (appli.ecran === "recherche") return;
  const { found = 0, analyse_error = "", notion_error = "" } = t.result as { found?: number; analyse_error?: string; notion_error?: string };
  const avis = [analyse_error, notion_error].filter(Boolean).map(point).join(" ");
  if (t.status === "error") erreur(`La recherche s’est arrêtée. ${t.message}`);
  else if (t.status === "cancelled") dire("Recherche annulée. Ce qui était déjà trouvé est gardé.");
  else if (avis) erreur(`Recherche terminée : ${pluriel(found, "commerce gardé", "commerces gardés")}. ${avis}`);
  else reussir(`Recherche terminée : ${pluriel(found, "commerce gardé", "commerces gardés")}.`);
}

function finSynchronisation(t: Tache) {
  bilanNotion.garder(t);
  const erreurs = (t.result as { errors?: string[] }).errors?.length ?? 0;
  if (t.status === "error") erreur(`La synchronisation s’est arrêtée. ${t.message}`);
  else if (t.status === "cancelled") dire("Synchronisation arrêtée. Ce qui est déjà envoyé reste dans Notion.");
  else if (erreurs) erreur(`Synchronisation terminée avec ${pluriel(erreurs, "erreur")}. Le détail est dans le bilan, écran Notion.`);
  else reussir("Synchronisation terminée.");
}

const SIMPLES = { pending: ["Analyse des sites terminée.", "Analyse arrêtée. Ce qui est déjà analysé est gardé."], weekly: ["Mise à jour terminée.", "Mise à jour arrêtée."],
  region: ["Région à jour.", "Téléchargement arrêté."], import: ["Import terminé.", "Import arrêté."] } as const;

export function annoncer(t: Tache) {
  switch (t.kind) {
    case "send": return finEnvoi(t);
    case "emails": return finRedaction(t);
    case "search": return finRecherche(t);
    case "sync": return finSynchronisation(t);
    case "preview": return void recherche.recevoirApercu(t);
    default: {
      const [fini, arrete] = SIMPLES[t.kind];
      if (t.status === "error") erreur(t.message);
      else if (t.status === "cancelled") dire(arrete);
      else reussir(t.kind === "weekly" && t.message ? `Mise à jour terminée : ${point(t.message)}` : fini);
    }
  }
}
