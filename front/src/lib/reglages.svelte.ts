/** Réglages lus au démarrage, puis tenus à jour à chaque enregistrement. */
import { api } from "./api";
import { appli } from "./appli.svelte";
import type { Changements, VueReglages } from "./types";

class ReglagesPartages {
  vue = $state.raw<VueReglages | null>(null);

  async charger() {
    this.vue = await api.reglages();
  }
  /** Lève une erreur si l'app refuse une valeur. */
  async enregistrer(changements: Changements, confirmation = "") {
    this.vue = await api.enregistrerReglages(changements, confirmation);
    await appli.actualiser();
  }
}

export const reglages = new ReglagesPartages();
