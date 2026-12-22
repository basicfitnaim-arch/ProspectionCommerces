/** Toasts et questions posées dans la page. Jamais `confirm` ni `alert` : dans une fenêtre Tauri, ils rendent une promesse. */
import { typo } from "./format";

export interface Toast { id: number; texte: string; genre: "info" | "succes" | "erreur"; action?: string; faire?: () => void }
export interface Question {
  titre: string; texte: string; oui: string; non?: string; danger?: boolean;
  /** Mot à taper pour pouvoir confirmer. */
  mot?: string;
}

class Messages {
  toasts = $state<Toast[]>([]);
  question = $state.raw<(Question & { repondre: (oui: boolean) => void }) | null>(null);
  #suivant = 1;

  dire(texte: string, options: Partial<Omit<Toast, "id" | "texte">> = {}) {
    this.toasts = [...this.toasts.slice(-2), { id: this.#suivant++, texte: typo(texte), genre: "info", ...options }];
  }
  fermer(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }
  confirmer(question: Question): Promise<boolean> {
    this.question?.repondre(false);
    return new Promise((repondre) => {
      this.question = { ...question, repondre: (oui) => { this.question = null; repondre(oui); } };
    });
  }
}

export const messages = new Messages();
export const dire = messages.dire.bind(messages);
export const reussir = (texte: string, action?: string, faire?: () => void) => dire(texte, { genre: "succes", ...(action && faire ? { action, faire } : {}) });
export const echouer = (e: unknown) => dire(e instanceof Error ? e.message : String(e), { genre: "erreur" });
export const confirmer = messages.confirmer.bind(messages);

/** Lance une action. Un échec s'affiche, et rend `undefined`. */
export async function essayer<R>(action: () => Promise<R>): Promise<R | undefined> {
  try {
    return await action();
  } catch (e) {
    echouer(e);
    return undefined;
  }
}
