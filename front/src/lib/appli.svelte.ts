/** État partagé par les écrans : écran courant, état général, tâche en cours. */
import { api, suivre } from "./api";
import { confirmer, dire, echouer, essayer, messages } from "./messages.svelte";
import type { EtatGeneral, GenreTache, MiseAJour, Tache } from "./types";

export const ECRANS = ["recherche", "resultats", "tournee", "emails", "tableau", "notion", "reglages"] as const;
export type Ecran = (typeof ECRANS)[number];

const lireEcran = (): Ecran => {
  const nom = location.hash.slice(1).split("/")[0] as Ecran;
  return ECRANS.includes(nom) ? nom : "recherche";
};

class Appli {
  etat = $state.raw<EtatGeneral | null>(null);
  tache = $state.raw<Tache | null>(null);
  ecran = $state<Ecran>(lireEcran());
  /** Section de Réglages à montrer, après « # reglages/… ». */
  section = $state(location.hash.split("/")[1] ?? "");
  /** Grandit quand les commerces ont changé : les écrans relisent leurs données. */
  version = $state(0);
  miseAJour = $state.raw<MiseAJour | null>(null);
  /** Assistant rouvert depuis Réglages. */
  assistant = $state(false);
  #fins = new Set<(t: Tache) => void>();

  occupee = $derived(this.tache?.status === "running");

  constructor() {
    addEventListener("hashchange", () => {
      this.ecran = lireEcran();
      this.section = location.hash.split("/")[1] ?? "";
    });
    suivre("tache", (t) => this.recevoir(t));
  }

  aller(ecran: Ecran, section = "") {
    location.hash = section ? `${ecran}/${section}` : ecran;
  }

  async charger() {
    this.etat = await api.etat();
    this.tache = this.etat.job;
  }

  recevoir(t: Tache | null) {
    const finie = t && t.status !== "running" && (this.tache?.id !== t.id || this.tache.status === "running");
    this.tache = t;
    if (!finie) return;
    for (const fin of this.#fins) fin(t);
    void this.actualiser();
  }

  /** Relit l'état général et prévient les écrans. */
  async actualiser() {
    await essayer(async () => { this.etat = await api.etat(); });
    this.version++;
  }

  /** `fin` reçoit chaque tâche finie, tant que l'app est ouverte. */
  ecouterFins(fin: (t: Tache) => void) {
    this.#fins.add(fin);
  }
  /** À appeler dans un composant : `fin` reçoit chaque tâche finie de ces genres, tant que le composant est là. */
  quandFinie(genres: GenreTache[], fin: (t: Tache) => void) {
    const garde = (t: Tache) => { if (genres.includes(t.kind)) fin(t); };
    $effect(() => { this.#fins.add(garde); return () => void this.#fins.delete(garde); });
  }

  async annulerTache() {
    await essayer(async () => { this.recevoir(await api.annulerTache()); });
  }

  /** Demande de l'utilisateur, ou du démarrage si `maj_auto` est actif (ANO-3). */
  async chercherMiseAJour() {
    this.miseAJour = await api.chercherMiseAJour();
    return this.miseAJour;
  }
  /** Au démarrage. Une panne ne dit rien : l'utilisateur n'a rien demandé. */
  async proposerMiseAJour() {
    if (this.occupee) return;
    const m = await this.chercherMiseAJour().catch(() => null);
    // Une recherche a pu commencer entre-temps, ou une autre question attend déjà : Réglages montre la version trouvée.
    if (!m?.disponible || this.occupee || messages.question) return;
    const oui = await confirmer({
      titre: "Installer la mise à jour ?",
      texte: `La version ${m.disponible} est disponible. Vous avez la ${m.installee}. L’app se fermera, puis se relancera.`,
      oui: "Installer la mise à jour", non: "Plus tard",
    });
    if (!oui) return;
    dire("Téléchargement de la mise à jour. L’app se relancera.");
    await this.installerMiseAJour();
  }
  async installerMiseAJour() {
    try { await api.installerMiseAJour(); } catch (e) { echouer(e); }
  }
}

export const appli = new Appli();
