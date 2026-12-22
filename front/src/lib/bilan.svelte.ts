/** Dernier bilan de synchronisation Notion, gardé entre deux ouvertures. */
import type { NotionBilan, Tache } from "./types";

const CLE = "prospection.notion.bilan";
interface BilanGarde { tache: number; le: string; status: Tache["status"]; bilan: NotionBilan; laissees: boolean }

function lire(): BilanGarde | null {
  try {
    const garde = JSON.parse(localStorage.getItem(CLE) ?? "null");
    if (!garde?.bilan || !Array.isArray(garde.bilan.errors)) return null;
    // Sans leurs identifiants, les fiches supprimées ne se recréent pas une à une : la prochaine synchronisation les redira.
    if (!garde.bilan.supprimees_ids) Object.assign(garde.bilan, { supprimees: [], supprimees_ids: [] });
    return garde;
  } catch {
    return null;
  }
}

class Bilan {
  garde = $state.raw<BilanGarde | null>(lire());

  #ecrire(garde: BilanGarde) {
    this.garde = garde;
    localStorage.setItem(CLE, JSON.stringify(garde));
  }
  garder(fin: Tache) {
    const recu = fin.result as unknown as Partial<NotionBilan>;
    if (recu.created === undefined || !recu.errors) return;
    const bilan = recu as NotionBilan;
    // Une synchronisation refusée avant d'écrire ne remplace pas le dernier bilan.
    if (fin.status === "error" && !bilan.created && !bilan.updated && !bilan.errors.length) return;
    if (this.garde?.tache === fin.id && JSON.stringify(this.garde.bilan) === JSON.stringify(bilan)) return;
    this.#ecrire({ tache: fin.id, le: fin.finie_le ?? new Date().toISOString(), status: fin.status, bilan, laissees: false });
  }
  laisser() {
    if (this.garde) this.#ecrire({ ...this.garde, laissees: true });
  }
}

export const bilanNotion = new Bilan();
