/** Brouillon de recherche : gardé quand on change d'écran, repris par « Relancer ». */
import { api } from "./api";
import { appli } from "./appli.svelte";
import { reglages } from "./reglages.svelte";
import { ErreurApp } from "./api";
import { distance, nombre } from "./format";
import { confirmer, dire, echouer, essayer } from "./messages.svelte";
import type { Apercu, Criteres, GroupeTypes, Lieu, Tache } from "./types";

export type Genre = "ville" | "quartier" | "rayon";
const RAYON_DEPART = 2000;

class Brouillon {
  genre = $state<Genre>("ville");
  ville = $state("");
  quartier = $state("");
  adresse = $state("");
  rayon = $state(RAYON_DEPART);
  /** Étiquettes OpenStreetMap cochées. */
  tags = $state.raw<ReadonlySet<string>>(new Set());
  /** Catégories prises en entier, y compris les types trop rares pour avoir une case. */
  groupes = $state.raw<ReadonlySet<string>>(new Set());
  telephone = $state(false);
  sansEnseignes = $state(true);
  sansSite = $state(false);
  maximum = $state(200);
  notion = $state(false);
  reanalyser = $state(false);

  choix = $state.raw<GroupeTypes[]>([]);
  lieux = $state.raw<Lieu[]>([]);
  rang = $state(0);
  verification = $state(false);
  erreurLieu = $state("");
  apercu = $state.raw<Apercu | null>(null);
  /** Critères de l'aperçu affiché : ceux qui partiront si on lance. */
  #vus = "";
  compte = $state(false);
  /** Grandit à chaque aperçu reçu, pour rejouer son entrée. */
  entree = $state(0);
  /** Le lieu a changé pendant le comptage : le compte qui arrive n'est plus le bon. */
  #perime = false;
  /** Une région est à télécharger, mais un autre écran est ouvert : la question attend le retour. */
  #regionAttendue = false;
  /** Réponses au moment où la recherche a fini. Vide : le bilan a été remplacé par un nouvel aperçu. */
  #fin = $state.raw<string | null>(null);

  zone = $derived((this.genre === "ville" ? this.ville : this.genre === "quartier" ? [this.quartier, this.ville].filter((t) => t.trim()).join(", ") : this.adresse).trim());
  nomZone = $derived(!this.zone ? "Aucune zone" : this.genre === "rayon" ? `${distance(this.rayon)} autour de ${this.zone}` : this.zone);
  lieu = $derived(this.lieux[this.rang]);
  typesCoches = $derived(this.choix.reduce((n, g) => n + this.coches(g), 0));
  nomsTypes = $derived(this.choix.flatMap((g) => (this.groupes.has(g.key) ? [g.label] : g.types.filter((t) => t.tags.some((e) => this.tags.has(e))).map((t) => t.label))));
  criteres = $derived<Criteres>({
    zone: this.zone, scope: this.genre === "rayon" ? "radius" : "zone", radius_m: this.genre === "rayon" ? this.rayon : null,
    groups: [...this.groupes], types: [...this.tags], require_phone: this.telephone, exclude_chains: this.sansEnseignes,
    only_no_site: this.sansSite, max_results: this.maximum, auto_notion: this.notion, local_only: false,
  });
  /** L'aperçu correspond encore aux réponses affichées. */
  aJour = $derived(this.apercu !== null && this.#vus === this.#cle(this.criteres));
  /** Le bilan de la recherche reste affiché jusqu'à ce qu'une réponse change. */
  bilanVisible = $derived(this.apercu === null && !this.compte && (this.#fin === null || this.#fin === this.#cle(this.criteres)));

  /** Seul ce qui change le compte périme l'aperçu. */
  #cle({ auto_notion: _, ...reste }: Criteres) {
    return JSON.stringify([reste, this.reanalyser]);
  }

  coches(g: GroupeTypes) {
    return this.groupes.has(g.key) ? g.types.length : g.types.filter((t) => t.tags.some((e) => this.tags.has(e))).length;
  }
  cocherGroupe(g: GroupeTypes, oui: boolean) {
    const tags = new Set(this.tags), groupes = new Set(this.groupes);
    for (const t of g.types) for (const e of t.tags) tags.delete(e);
    if (oui) groupes.add(g.key); else groupes.delete(g.key);
    this.tags = tags;
    this.groupes = groupes;
  }
  cocherType(g: GroupeTypes, rang: number, oui: boolean) {
    const tags = new Set(this.tags), groupes = new Set(this.groupes);
    if (groupes.delete(g.key)) for (const t of g.types) for (const e of t.tags) tags.add(e);
    for (const e of g.types[rang]!.tags) if (oui) tags.add(e); else tags.delete(e);
    if (g.types.every((t) => t.tags.every((e) => tags.has(e)))) {
      groupes.add(g.key);
      for (const t of g.types) for (const e of t.tags) tags.delete(e);
    }
    this.tags = tags;
    this.groupes = groupes;
  }
  toutDecocher() {
    this.tags = new Set();
    this.groupes = new Set();
  }

  #pret = false;
  async preparer() {
    // Le réglage « Synchroniser automatiquement » coche d'avance l'envoi vers Notion, une fois par ouverture de l'app.
    if (!this.#pret && appli.etat) {
      this.#pret = true;
      this.notion = appli.etat.notion_pret && reglages.vue?.reglages.notion.synchro_auto === true;
    }
    if (!this.ville) this.ville = appli.etat?.ville ?? "";
    if (!this.choix.length) this.choix = (await essayer(api.types)) ?? [];
  }

  async verifier(refaire = false) {
    const { zone, genre } = this;
    // La zone a pu être retapée pendant la demande (B174).
    const change = () => this.zone !== zone || this.genre !== genre;
    this.verification = true;
    this.erreurLieu = "";
    try {
      const lieux = await api.situer(zone, refaire);
      if (change()) return;
      this.lieux = lieux;
      this.rang = 0;
    } catch (e) {
      if (change()) return;
      this.lieux = [];
      this.erreurLieu = e instanceof Error ? e.message : String(e);
    } finally { this.verification = false; }
  }
  async choisirLieu(rang: number) {
    const { zone, lieux } = this;
    const lieu = await essayer(() => api.choisirLieu(zone, rang));
    if (!lieu || this.lieux !== lieux) return;
    this.lieux = this.lieux.map((l, i) => (i === rang ? lieu : l));
    this.rang = rang;
    this.apercu = null;
    this.#fin = "";
    if (this.compte) { this.#perime = true; await appli.annulerTache(); }
  }

  async demanderApercu(telecharger = false) {
    const criteres = this.criteres;
    this.compte = true;
    this.#perime = false;
    this.#regionAttendue = false;
    this.#fin = "";
    this.#vus = this.#cle(criteres);
    this.apercu = null;
    try { await api.apercu({ criteres, telecharger, reanalyser: this.reanalyser }); } catch (e) { this.compte = false; echouer(e); }
  }
  /** Fin de l'aperçu, quel que soit l'écran ouvert. Propose de télécharger une région s'il le faut. */
  async recevoirApercu(t: Tache) {
    this.compte = false;
    if (t.status === "cancelled" || this.#perime) return;
    if (t.status === "done") { this.apercu = t.result as unknown as Apercu; this.entree++; return; }
    if (t.code !== "region") { dire(t.message, { genre: "erreur" }); return; }
    this.#regionAttendue = true;
    if (appli.ecran === "recherche") await this.demanderRegion();
    else dire("L’aperçu a besoin d’une région à télécharger. Ouvrez Recherche pour répondre.");
  }
  /** Pose la question restée en attente. */
  async demanderRegion() {
    if (!this.#regionAttendue) return;
    this.#regionAttendue = false;
    if (await this.accepterRegions(this.criteres)) await this.demanderApercu(true);
  }

  /** Demande l'accord avant de télécharger une région (OSM-10). */
  async accepterRegions(criteres: Criteres): Promise<boolean> {
    const regions = await essayer(() => api.regionsNecessaires(criteres));
    if (!regions?.length) return Boolean(regions);
    const octets = regions.reduce((n, r) => n + (r.octets ?? 0) - r.deja, 0);
    const taille = octets > 0 ? ` : ${nombre(Math.max(1, Math.round(octets / 1e6)))} Mo` : "";
    return confirmer({
      titre: regions.length > 1 ? "Télécharger les régions ?" : "Télécharger la région ?",
      texte: `Les commerces se lisent dans le fichier OpenStreetMap de ${regions.map((r) => r.nom).join(" et ")}, à télécharger chez Geofabrik${taille}. Il reste sur cet ordinateur et sert aux recherches suivantes.`,
      oui: "Télécharger",
    });
  }

  /** Lance une recherche. Lève une erreur si l'app la refuse. */
  async lancer(criteres: Criteres, reanalyser = false) {
    try {
      const manquantes = await api.regionsNecessaires(criteres);
      if (manquantes.length && !(await this.accepterRegions(criteres))) return;
    } catch (e) {
      // Sans internet, la recherche se fait dans les commerces déjà connus.
      if (!(e instanceof ErreurApp)) throw e;
    }
    await api.chercher({ criteres, telecharger: true, reanalyser });
    this.apercu = null;
  }

  /** La recherche est finie : son bilan s'affiche. */
  finir() {
    this.#fin = this.#cle(this.criteres);
  }

  /** Remet les réponses d'une recherche passée. */
  reprendre(c: Criteres) {
    if (c.scope === "radius") { this.genre = "rayon"; this.adresse = c.zone; this.rayon = c.radius_m ?? RAYON_DEPART; }
    else { this.genre = "ville"; this.ville = c.zone; }
    this.tags = new Set(c.types);
    this.groupes = new Set(c.groups);
    this.telephone = c.require_phone;
    this.sansEnseignes = c.exclude_chains;
    this.sansSite = c.only_no_site;
    this.maximum = c.max_results;
    this.lieux = [];
    this.erreurLieu = "";
  }
}

export const recherche = new Brouillon();
