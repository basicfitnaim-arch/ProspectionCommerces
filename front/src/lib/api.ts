/** Seule porte de l'interface vers l'app. Aucun autre fichier n'appelle Tauri. */
import type * as T from "./types";

export class ErreurApp extends Error {
  constructor(message: string, readonly code = "") {
    super(message);
  }
}

type Parametres = Record<string, unknown>;
export type Appel = (nom: string, parametres: Parametres) => Promise<unknown>;
export type Ecoute = (evenement: string, recevoir: (charge: unknown) => void) => void;

interface Tauri {
  core: { invoke: Appel };
  event: { listen: (evenement: string, recevoir: (e: { payload: unknown }) => void) => Promise<unknown> };
}
const tauri = (window as { __TAURI__?: Tauri }).__TAURI__;

let appel: Appel;
let ecoute: Ecoute;
if (tauri) {
  appel = tauri.core.invoke;
  ecoute = (evenement, recevoir) => void tauri.event.listen(evenement, (e) => recevoir(e.payload));
} else if (import.meta.env.DEV) {
  // Version simulée, pour dessiner et essayer les écrans dans un navigateur. Elle n'est pas dans l'app livrée.
  ({ appel, ecoute } = await import("./simule.ts"));
} else {
  throw new Error("Cette page s'ouvre dans l'app.");
}

/** Fond de carte servi par l'app, qui garde les images déjà vues. */
export const TUILES = !tauri ? "/tuile.png"
  : navigator.userAgent.includes("Windows") ? "http://tuiles.localhost/{z}/{x}/{y}" : "tuiles://localhost/{z}/{x}/{y}";

const enCours = new Set<Promise<unknown>>();
async function demander<R>(nom: string, parametres: Parametres = {}): Promise<R> {
  const reponse = appel(nom, parametres);
  enCours.add(reponse);
  try {
    return (await reponse) as R;
  } catch (e) {
    const { error, code } = (e ?? {}) as { error?: string; code?: string };
    throw new ErreurApp(error ?? String(e), code);
  } finally { enCours.delete(reponse); }
}
/** Attend les demandes déjà parties, deux secondes au plus. Rend faux si l'une d'elles a été refusée. */
export const ecrituresFinies = () => Promise.race([
  Promise.allSettled([...enCours]).then((finies) => finies.every((f) => f.status === "fulfilled")),
  new Promise<boolean>((rendre) => setTimeout(() => rendre(true), 2000)),
]);

export const suivre = (evenement: "tache" | "fermeture", recevoir: (tache: T.Tache | null) => void) =>
  ecoute(evenement, (charge) => recevoir(charge as T.Tache | null));

export interface DemandeRecherche { criteres: T.Criteres; telecharger?: boolean; reanalyser?: boolean }

export const api = {
  // Vie de l'app
  etat: () => demander<T.EtatGeneral>("etat"),
  tache: () => demander<T.Tache | null>("tache"),
  annulerTache: () => demander<T.Tache | null>("annuler_tache"),
  avertissements: () => demander<string[]>("avertissements"),
  diagnostic: () => demander<string>("diagnostic"),
  quiRecoitQuoi: () => demander<T.Destinataire[]>("qui_recoit_quoi"),
  toutEffacer: (confirmation: string) => demander<void>("tout_effacer", { confirmation }),
  quitter: () => demander<void>("quitter"),
  rester: () => demander<void>("rester"),
  ouvrirLien: (url: string) => demander<void>("ouvrir_lien", { url }),
  enregistrerFichier: (fichier: T.Fichier) => demander<string | null>("enregistrer_fichier", { ...fichier }),
  chercherMiseAJour: () => demander<T.MiseAJour>("chercher_mise_a_jour"),
  installerMiseAJour: () => demander<void>("installer_mise_a_jour"),

  // Recherche
  types: () => demander<T.GroupeTypes[]>("types"),
  situer: (texte: string, refaire = false) => demander<T.Lieu[]>("situer", { texte, refaire }),
  choisirLieu: (texte: string, rang: number) => demander<T.Lieu>("choisir_lieu", { texte, rang }),
  regionsNecessaires: (criteres: T.Criteres) => demander<T.AnnonceRegion[]>("regions_necessaires", { criteres }),
  apercu: (d: DemandeRecherche) => demander<number>("apercu", { ...d }),
  chercher: (d: DemandeRecherche) => demander<number>("chercher", { ...d }),
  analyserEnAttente: (zone = "") => demander<number>("analyser_en_attente", { zone }),
  interrompues: () => demander<T.Interrompue[]>("interrompues"),
  regions: () => demander<T.Region[]>("regions"),
  telechargerRegion: (region: string) => demander<number>("telecharger_region", { region }),
  supprimerRegion: (region: string) => demander<T.Region[]>("supprimer_region", { region }),
  hebdo: () => demander<T.EtatHebdo>("hebdo"),
  lancerHebdo: () => demander<number>("lancer_hebdo"),

  // Résultats
  commerces: (filtres: T.Filtres, debut: number, limite: number) => demander<T.Page>("commerces", { filtres, debut, limite }),
  points: (filtres: T.Filtres) => demander<T.Point[]>("points", { filtres }),
  facettes: () => demander<T.Facettes>("facettes"),
  commerce: (osm_id: string) => demander<T.Detail>("commerce", { osm_id }),
  exporterCsv: (filtres: T.Filtres) => demander<T.Fichier>("export_csv", { filtres }),
  tournee: (filtres: T.Filtres, tous: boolean) => demander<T.Tournee>("tournee", { filtres, tous }),
  constat: (osm_id: string) => demander<T.Constat>("constat", { osm_id }),
  filtresEnregistres: () => demander<T.JeuDeFiltres[]>("filtres_enregistres"),
  enregistrerFiltres: (nom: string, filtres: T.Filtres) => demander<T.JeuDeFiltres[]>("enregistrer_filtres", { nom, filtres }),
  supprimerFiltres: (nom: string) => demander<T.JeuDeFiltres[]>("supprimer_filtres", { nom }),

  // Site d'un commerce
  analyser: (osm_id: string) => demander<T.Detail>("analyser", { osm_id }),
  changerSite: (osm_id: string, adresse: string) => demander<T.Detail>("changer_site", { osm_id, adresse }),
  verifierSansSite: (osm_id: string) => demander<T.Detail>("verifier_sans_site", { osm_id }),
  repondreSitePossible: (osm_id: string, oui: boolean) => demander<T.Detail>("repondre_site_possible", { osm_id, oui }),
  mesurerVitesse: (osm_id: string) => demander<T.Detail>("mesurer_vitesse", { osm_id }),

  // Suivi
  modifierSuivi: (osm_id: string, changements: Parametres) => demander<T.Detail>("modifier_suivi", { osm_id, changements }),
  noterResultat: (r: { osm_id: string; canal: T.Canal; resultat: T.ResultatContact; relance?: string; rdv_at?: string }) =>
    demander<{ id: number; commerce: T.Detail }>("noter_resultat", { ...r }),
  annulerResultat: (id: number) => demander<T.Detail>("annuler_resultat", { id }),
  tableau: (jours: number) => demander<T.Tableau>("tableau", { jours }),
  exclusions: () => demander<T.Exclusion[]>("exclusions"),
  exclure: (email: string) => demander<T.Exclusion[]>("exclure", { email }),
  retirerExclusion: (email: string) => demander<T.Exclusion[]>("retirer_exclusion", { email }),

  // Emails
  emailsChoix: (s: T.Selection) => demander<T.ChoixEmails>("emails_choix", { ...s }),
  emailsPreparer: (s: T.Selection) => demander<number>("emails_preparer", { ...s }),
  emailsBrouillons: () => demander<{ drafts: T.Brouillon[]; footer: string }>("emails_brouillons"),
  emailsModifier: (id: number, objet: string, corps: string) => demander<T.Brouillon>("emails_modifier", { id, objet, corps }),
  emailsRegenerer: (id: number, origine?: T.Origine) => demander<T.Brouillon>("emails_regenerer", { id, origine }),
  emailsRetirer: (id: number) => demander<void>("emails_retirer", { id }),
  emailsVerifier: (ids: number[], relance: boolean) => demander<T.Controle>("emails_verifier", { ids, relance }),
  emailsEnvoyer: (ids: number[], test_mode: boolean, relance: boolean) =>
    demander<number>("emails_envoyer", { ids, test_mode, relance, confirmed: true }),
  emailsHistorique: () => demander<T.Brouillon[]>("emails_historique"),
  emailsTrancher: (id: number, parti: boolean) => demander<void>("emails_trancher", { id, parti }),
  emailsEssai: () => demander<string>("emails_essai"),
  piedEmail: () => demander<string>("pied_email"),

  // Notion
  notionResume: () => demander<T.NotionResume>("notion_resume"),
  notionEtat: () => demander<T.NotionEtat>("notion_etat"),
  notionColonnes: () => demander<string[]>("notion_colonnes"),
  notionRefuserColonnes: (noms: string[]) => demander<void>("notion_refuser_colonnes", { noms }),
  synchroniser: (filtres?: T.Filtres, recreer = false) => demander<number>("synchroniser", { ...(filtres ? { filtres } : {}), recreer }),

  // Réglages
  reglages: () => demander<T.VueReglages>("reglages"),
  enregistrerReglages: (changements: T.Changements, confirmation = "") => demander<T.VueReglages>("enregistrer_reglages", { changements, confirmation }),
  enregistrerCle: (cle: T.NomCle, valeur: string) => demander<T.VueReglages>("enregistrer_cle", { cle, valeur }),
  effacerCle: (cle: T.NomCle) => demander<T.VueReglages>("effacer_cle", { cle }),
  testerService: (service: T.Service) => demander<string>("tester_service", { service }),
  aideSmtp: (hote: string) => demander<string | null>("aide_smtp", { hote }),
};
