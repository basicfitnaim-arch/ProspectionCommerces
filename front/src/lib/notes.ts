/** Notes des commerces, enregistrées pendant la frappe. Un texte refusé est gardé jusqu'au prochain essai. */
import { api } from "./api";
import { liste } from "./liste.svelte";
import { dire } from "./messages.svelte";

const DELAI = 400;
interface Attente { nom: string; texte: string; minuterie?: ReturnType<typeof setTimeout>; envoi?: Promise<boolean> | undefined }
const attentes = new Map<string, Attente>();

/** Texte tapé pour ce commerce et pas encore enregistré. */
export const noteEnAttente = (osm_id: string) => attentes.get(osm_id)?.texte;

export function noter(osm_id: string, nom: string, texte: string) {
  const attente = attentes.get(osm_id) ?? { nom, texte };
  attente.texte = texte;
  attentes.set(osm_id, attente);
  clearTimeout(attente.minuterie);
  attente.minuterie = setTimeout(() => void enregistrerNote(osm_id), DELAI);
}

/** Rend faux si l'app a refusé la note. Un seul envoi à la fois : l'ordre des frappes est gardé. */
export function enregistrerNote(osm_id: string): Promise<boolean> {
  const attente = attentes.get(osm_id);
  if (!attente) return Promise.resolve(true);
  clearTimeout(attente.minuterie);
  return (attente.envoi ??= envoyer(osm_id, attente));
}
async function envoyer(osm_id: string, attente: Attente) {
  try {
    let parti: string;
    do {
      parti = attente.texte;
      liste.recevoir(await api.modifierSuivi(osm_id, { note: parti }));
    } while (attente.texte !== parti);
    clearTimeout(attente.minuterie);
    attentes.delete(osm_id);
    return true;
  } catch (e) {
    dire(`Note de ${attente.nom} pas enregistrée : ${e instanceof Error ? e.message : String(e)}`, {
      genre: "erreur", action: "Réessayer", faire: () => void enregistrerNote(osm_id),
    });
    return false;
  } finally { attente.envoi = undefined; }
}
export const enregistrerNotes = async () => (await Promise.all([...attentes.keys()].map(enregistrerNote))).every(Boolean);
