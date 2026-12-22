/** Liste filtrée des commerces, lue par tranches, et fiche ouverte. Gardée quand on change d'écran. */
import { api } from "./api";
import { appli } from "./appli.svelte";
import { essayer } from "./messages.svelte";
import type { Detail, Filtres, JeuDeFiltres, Ligne } from "./types";

const TRANCHE = 200;
/** Ce que l'app cache tant que l'utilisateur ne demande pas à le voir. */
export const DEPART: Filtres = { hide_chains: true, hide_dnc: true, sort: "potential", dir: "desc" };

const enLigne = (d: Detail): Partial<Ligne> => ({
  website: d.website, social: d.social, email: d.email, phone: d.phone, site_state: d.site_state, score: d.score, potential: d.potential,
  problems: d.problems, status: d.status, relance: d.relance, rdv_at: d.rdv_at, assigned: d.assigned, note: d.note,
  site_possible: d.site_possible, verifie: d.situation === "verifie_sans_site",
});

class Liste {
  filtres = $state.raw<Filtres>(DEPART);
  /** Nom du filtre enregistré choisi. « tous » au départ, vide quand les filtres ont bougé depuis. */
  jeu = $state("tous");
  jeux = $state.raw<JeuDeFiltres[]>([]);
  total = $state(0);
  lignes = $state.raw<(Ligne | undefined)[]>([]);
  chargement = $state(true);
  panne = $state("");
  /** Change quand les lignes doivent entrer en scène, jamais pendant un défilement. */
  entree = $state(0);
  vue = $state<"table" | "carte">("table");
  defilement = 0;

  choisi = $state("");
  fiche = $state.raw<Detail | null>(null);
  ouverte = $state(false);
  entreeFiche = $state(0);

  rang = $derived(this.lignes.findIndex((l) => l?.osm_id === this.choisi));
  #demande = 0;
  #enCours = new Set<number>();
  #version = -1;
  /** Place du commerce choisi et ses voisins : la liste peut changer sous lui quand un résultat est noté. */
  #repere: { rang: number; avant: string | undefined; apres: string | undefined } | null = null;

  /** Relit la liste depuis le début. `calme` : sans animation ni remise à zéro (les données ont changé derrière). */
  async charger(calme = false) {
    const demande = ++this.#demande;
    this.#enCours.clear();
    this.#version = appli.version;
    if (!this.lignes.length) this.chargement = true;
    const debut = calme ? Math.floor(Math.max(0, this.defilement / 36 - 10) / TRANCHE) * TRANCHE : 0;
    try {
      const page = await api.commerces(this.filtres, debut, TRANCHE);
      if (demande !== this.#demande) return;
      const lignes = new Array<Ligne | undefined>(page.total).fill(undefined);
      page.rows.forEach((l, i) => (lignes[debut + i] = l));
      this.total = page.total;
      this.lignes = lignes;
      this.panne = "";
      if (!calme || this.rang === this.#repere?.rang) this.#reperer();
      if (!calme) this.entree++;
      if (debut + page.rows.length < page.total) void this.voir(debut, debut + TRANCHE);
    } catch (e) {
      if (demande === this.#demande) this.panne = e instanceof Error ? e.message : String(e);
    } finally {
      if (demande === this.#demande) this.chargement = false;
    }
  }

  /** Lit les tranches visibles qui manquent. */
  async voir(debut: number, fin: number) {
    const demande = this.#demande;
    for (let t = Math.floor(debut / TRANCHE); t * TRANCHE < Math.min(fin, this.total); t++) {
      if (this.#enCours.has(t) || this.lignes[t * TRANCHE + Math.max(0, debut - t * TRANCHE)] !== undefined) continue;
      this.#enCours.add(t);
      const page = await essayer(() => api.commerces(this.filtres, t * TRANCHE, TRANCHE));
      if (demande !== this.#demande) return;
      this.#enCours.delete(t);
      if (!page) return;
      const lignes = this.lignes.slice();
      page.rows.forEach((l, i) => (lignes[t * TRANCHE + i] = l));
      this.lignes = lignes;
    }
  }

  filtrer(filtres: Filtres, jeu = "") {
    const { sort = this.filtres.sort, dir = this.filtres.dir } = filtres;
    // Un filtre vide disparaît : il ne compte pas, et ne s'enregistre pas. « Ne pas cacher » se dit, car l'app cache d'elle-même.
    const utiles = Object.entries({ ...filtres, sort, dir }).filter(([cle, v]) =>
      (v === false ? cle === "hide_chains" || cle === "hide_dnc" : v !== undefined && v !== null && v !== "") && !(Array.isArray(v) && !v.length));
    this.filtres = Object.fromEntries(utiles) as Filtres;
    this.jeu = jeu;
    this.defilement = 0;
    return this.charger();
  }

  /** À l'arrivée sur l'écran : relit si les commerces ont changé depuis. */
  async ouvrir() {
    if (this.#version !== appli.version || !this.lignes.length) await this.charger(this.lignes.length > 0);
    if (!this.jeux.length) this.jeux = (await essayer(api.filtresEnregistres)) ?? [];
    if (this.ouverte && this.choisi) await this.relireFiche();
  }

  async choisir(id: string) {
    const autre = id !== this.choisi || !this.ouverte;
    this.choisi = id;
    this.ouverte = true;
    if (autre) this.#reperer();
    if (!autre && this.fiche?.osm_id === id) return;
    const fiche = await essayer(() => api.commerce(id));
    if (!fiche || this.choisi !== id) return;
    this.fiche = fiche;
    this.entreeFiche++;
  }
  async relireFiche() {
    const fiche = await essayer(() => api.commerce(this.choisi));
    if (fiche && fiche.osm_id === this.choisi) this.recevoir(fiche);
  }
  /** Une fiche modifiée : sa ligne change sur place, sans bouger dans la liste. */
  recevoir(fiche: Detail) {
    if (fiche.osm_id === this.choisi) this.fiche = fiche;
    const i = this.lignes.findIndex((l) => l?.osm_id === fiche.osm_id);
    if (i < 0) return;
    const lignes = this.lignes.slice();
    lignes[i] = { ...lignes[i]!, ...enLigne(fiche) };
    this.lignes = lignes;
  }

  fermer() {
    this.ouverte = false;
  }

  #reperer() {
    const rang = this.rang;
    this.#repere = rang < 0 ? null : { rang, avant: this.lignes[rang - 1]?.osm_id, apres: this.lignes[rang + 1]?.osm_id };
  }
  #cible(pas: number): number {
    const repere = this.#repere;
    if (!repere || repere.rang === this.rang) return this.rang < 0 ? (pas > 0 ? 0 : -1) : this.rang + pas;
    // Le commerce est sorti de la liste, ou y a changé de place : on repart d'où il était.
    const id = pas > 0 ? repere.apres : repere.avant, voisin = this.lignes.findIndex((l) => l && l.osm_id === id);
    if (voisin >= 0) return voisin + pas - Math.sign(pas);
    return repere.rang + pas - (pas > 0 && (this.rang < 0 || this.rang > repere.rang) ? 1 : 0);
  }
  /** Passe au commerce d'à côté. Rend faux au bout de la liste. */
  async avancer(pas: number): Promise<boolean> {
    const rang = this.#cible(pas);
    if (rang < 0 || rang >= this.total) return false;
    if (!this.lignes[rang]) await this.voir(rang, rang + 1);
    const ligne = this.lignes[rang];
    if (ligne) await this.choisir(ligne.osm_id);
    return Boolean(ligne);
  }

  get nombreDeFiltres() {
    const f = this.filtres;
    return [f.zones, f.groups, f.cats, f.states, f.potentials, f.statuses, f.assigned, f.phone, f.nophone, f.email, f.smax !== undefined && f.smax !== null, f.nouveaux, f.relance_due, f.show_gone, f.hide_chains === false, f.hide_dnc === false]
      .filter((v) => (Array.isArray(v) ? v.length : v)).length;
  }
}

export const liste = new Liste();
