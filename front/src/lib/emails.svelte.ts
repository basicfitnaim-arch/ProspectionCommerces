/** Parcours des emails : choisir, relire, envoyer. Gardé quand on change d'écran. */
import { api } from "./api";
import { appli } from "./appli.svelte";
import { liste } from "./liste.svelte";
import { echouer, essayer, reussir } from "./messages.svelte";
import type { Brouillon, ChoixEmails, Controle, Origine, Selection } from "./types";

export type Etape = "choisir" | "relire" | "envoyer" | "historique";
export type Source = "potentiel" | "resultats" | "relance" | "fiche";

class Emails {
  etape = $state<Etape>("choisir");
  source = $state<Source>("potentiel");
  /** Commerces demandés depuis une fiche. */
  fiches = $state.raw<string[]>([]);
  origine = $state<Origine>("claude");
  choix = $state.raw<ChoixEmails | null>(null);
  decoches = $state.raw<ReadonlySet<string>>(new Set());
  choixEnCours = $state(false);
  panneChoix = $state("");

  brouillons = $state.raw<Brouillon[]>([]);
  pied = $state("");
  courant = $state(0);
  objet = $state("");
  corps = $state("");

  controle = $state.raw<Controle | null>(null);
  controleEnCours = $state(false);
  historique = $state.raw<Brouillon[] | null>(null);
  #demande = 0;

  brouillon = $derived(this.brouillons[this.courant]);
  /** Des brouillons vont à des commerces déjà contactés : l'app contrôle alors le délai de relance. */
  relance = $derived(this.brouillons.some((b) => b.commerce_status === "contacte" || b.commerce_status === "relance"));
  retenus = $derived(this.choix?.retenus.filter((r) => !this.decoches.has(r.osm_id)) ?? []);

  /** Une fiche demande un email pour ce commerce. */
  pour(osm_id: string) {
    this.fiches = [osm_id];
    this.source = "fiche";
    this.etape = "choisir";
    this.choix = null;
    appli.aller("emails");
  }

  async ouvrir() {
    this.origine = appli.etat!.claude_pret ? this.origine : "modele";
    const premier = this.choix === null && this.source !== "fiche";
    if (premier && (liste.jeu !== "tous" || liste.filtres.q)) this.source = "resultats";
    await Promise.all([this.lireBrouillons(), this.lireChoix(!premier && this.choix !== null)]);
    if (premier && (this.brouillons.length || (appli.occupee && appli.tache?.kind === "emails"))) this.etape = "relire";
    if (this.etape === "envoyer") await this.controler();
    if (this.etape === "historique") await this.lireHistorique();
  }

  /** Ce que l'utilisateur a choisi : le même objet sert au compte et à la rédaction. */
  selection(sansDecoches = true): Selection {
    const relance = this.source === "relance", { origine } = this;
    if (sansDecoches && this.decoches.size && this.choix) return { mode: "filters", filters: { ids: this.retenus.map((r) => r.osm_id) }, relance, origine };
    if (this.source === "potentiel") return { mode: "default", origine };
    if (relance) return { relance, origine };
    if (this.source === "fiche") return { mode: "filters", filters: { ids: this.fiches }, origine };
    const { sort: _sort, dir: _dir, ...filters } = liste.filtres;
    return { mode: "filters", filters, origine };
  }
  async lireChoix(garder = false) {
    const demande = ++this.#demande;
    this.choixEnCours = true;
    try {
      const choix = await api.emailsChoix(this.selection(false));
      if (demande !== this.#demande) return;
      this.choix = choix;
      this.panneChoix = "";
      if (!garder) this.decoches = new Set();
    } catch (e) {
      if (demande === this.#demande) this.panneChoix = e instanceof Error ? e.message : String(e);
    } finally {
      if (demande === this.#demande) this.choixEnCours = false;
    }
  }
  changerSource(source: Source) {
    this.source = source;
    void this.lireChoix();
  }
  /** Le prix dépend du rédacteur, pas les commerces cochés. */
  changerOrigine(origine: Origine) {
    this.origine = origine;
    void this.lireChoix(true);
  }
  /** Lance la rédaction de ce qui est coché. */
  async rediger() {
    if ((await essayer(() => api.emailsPreparer(this.selection()))) === undefined) return;
    this.etape = "relire";
  }
  /** Coche tout, ou seulement les premiers. */
  cocherPremiers(nombre: number) {
    this.decoches = new Set(this.choix?.retenus.slice(nombre).map((r) => r.osm_id));
  }
  cocher(osm_id: string, oui: boolean) {
    const decoches = new Set(this.decoches);
    if (oui) decoches.delete(osm_id); else decoches.add(osm_id);
    this.decoches = decoches;
  }

  async lireBrouillons() {
    const lus = await essayer(api.emailsBrouillons);
    if (!lus) return;
    const ouvert = this.brouillon?.id;
    this.pied = lus.footer;
    // Un envoi en cours ou incertain ne se relit plus : il se règle dans l'historique.
    this.brouillons = lus.drafts.filter((b) => b.status === "brouillon");
    const rang = this.brouillons.findIndex((b) => b.id === ouvert);
    // Le texte en cours de frappe n'est pas touché quand la liste se relit.
    if (rang >= 0) this.courant = rang;
    else this.montrer(Math.max(0, Math.min(this.courant, this.brouillons.length - 1)));
  }
  montrer(rang: number) {
    this.courant = rang;
    this.objet = this.brouillons[rang]?.subject ?? "";
    this.corps = this.brouillons[rang]?.body ?? "";
  }
  #remplacer(b: Brouillon) {
    this.brouillons = this.brouillons.map((x) => (x.id === b.id ? b : x));
  }
  /** Garde ce qui a été tapé. Rend faux si l'app refuse le texte. */
  async garder(): Promise<boolean> {
    const b = this.brouillon;
    if (!b || (this.objet === b.subject && this.corps === b.body)) return true;
    try {
      this.#remplacer(await api.emailsModifier(b.id, this.objet, this.corps));
      return true;
    } catch (e) { echouer(e); return false; }
  }
  async passerA(rang: number) {
    if (await this.garder()) this.montrer(rang);
  }
  async regenerer() {
    const b = this.brouillon;
    if (!b) return;
    const { objet, corps } = this;
    const recu = await essayer(() => api.emailsRegenerer(b.id, b.origine));
    if (!recu) return;
    this.#recevoir(recu);
    reussir("Nouveau texte prêt.", "Reprendre l’ancien", async () => {
      const ancien = await essayer(() => api.emailsModifier(b.id, objet, corps));
      if (ancien) this.#recevoir(ancien);
    });
  }
  /** Texte changé par l'app : l'éditeur le montre si ce brouillon est encore ouvert. */
  #recevoir(b: Brouillon) {
    this.#remplacer(b);
    if (this.brouillon?.id === b.id) this.montrer(this.courant);
  }
  async retirer() {
    const b = this.brouillon;
    if (!b || !(await essayer(async () => { await api.emailsRetirer(b.id); return true; }))) return;
    await this.lireBrouillons();
    reussir(`Brouillon retiré : ${b.name}.`);
    void this.lireChoix();
  }

  async aller(etape: Etape) {
    if (this.etape === "relire" && !(await this.garder())) return;
    this.etape = etape;
    if (etape === "envoyer") await this.controler();
    if (etape === "historique") await this.lireHistorique();
  }
  async controler() {
    this.controle = null;
    if (!this.brouillons.length) return;
    this.controleEnCours = true;
    this.controle = (await essayer(() => api.emailsVerifier(this.brouillons.map((b) => b.id), this.relance))) ?? null;
    this.controleEnCours = false;
  }
  async lireHistorique() {
    this.historique = (await essayer(api.emailsHistorique)) ?? this.historique ?? [];
  }
}

export const emails = new Emails();
