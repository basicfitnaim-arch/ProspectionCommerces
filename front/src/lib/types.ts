/** Types échangés avec l'app. Ils suivent les structures de `crates/core`. */

export type EtatSite = "Site non trouvé (à vérifier)" | "Cassé" | "Faible" | "Correct" | "Non vérifiable (à regarder)";
export type Potentiel = "Fort" | "Moyen" | "Faible" | "Aucun";
export type Statut = "a_contacter" | "contacte" | "relance" | "interesse" | "client" | "pas_interesse" | "ne_pas_contacter";
export type Situation = "trouve" | "possible" | "verifie_sans_site" | "a_verifier";
export type Canal = "appel" | "visite";
export type ResultatContact = "pas_de_reponse" | "a_rappeler" | "rendez_vous" | "interesse" | "pas_interesse" | "ne_plus_contacter";
export type NomCle = "notion" | "anthropic" | "smtp" | "overpass" | "pagespeed";
export type EtatCle = "absent" | "enregistre" | "en_memoire";
export type Service = "notion" | "anthropic" | "smtp" | "overpass" | "nominatim" | "tuiles" | "geofabrik";

export interface Probleme { code: string; phrase: string; court: string }

export interface Ligne {
  osm_id: string; name: string; category: string; category_group: string; address: string; phone: string; email: string;
  website: string; social: string; site_state: EtatSite | null; score: number | null; priority: number; priority_reason: string;
  potential: Potentiel | ""; potential_reason: string; potential_manuel: boolean; problems: Probleme[]; is_chain: boolean; gone: boolean;
  lat: number | null; lon: number | null; status: Statut; relance: string | null; rdv_at: string | null; assigned: string; note: string;
  site_possible: string; verifie: boolean; notion_page_id: string | null;
}

export interface Page { total: number; states: Record<string, number>; rows: Ligne[] }

/** Identifiant, latitude, longitude, état du site, potentiel, nom. */
export type Point = [string, number, number, EtatSite | null, Potentiel | null, string];

export interface Interaction { id: number; osm_id: string; at: string; canal: string; resultat: string; note: string; annulee: boolean }
export interface FicheAppel { accroche: string; constat: string; question: string; offre: string; avant: string[] }

/** Mesure de Google sur mobile : note de 0 à 100, affichage du contenu principal en secondes. */
export interface PageSpeed { url: string; mesuree_le: string; note: number; affichage_s: number }

export interface Detail extends Omit<Ligne, "potential" | "potential_manuel" | "verifie"> {
  potential: Potentiel; potential_auto: Potentiel | null; potential_manuel: Potentiel | null;
  street: string; housenumber: string; postcode: string; city: string; website_source: string; opening_hours: string; brand: string;
  first_seen: string; last_seen: string; infos: string[]; final_url: string; analyzed_at: string | null; load_seconds: number | null;
  pagespeed: PageSpeed | null; site_possible_preuve: string; contact_name: string; last_contact_at: string | null; email_sent_at: string | null;
  osm_url: string; zones: string[]; situation: Situation; /** Déjà en français : 21/12/2026. */ verifie_le: string | null;
  sans_site_verifie_le: string | null; site_cherche_le: string | null; sites_rejetes: string[]; analyzed_url: string; osm_tag: string; fiche: FicheAppel; constat_possible: boolean;
  historique: Interaction[]; exclu: boolean; /** Ce qui n'a pas pu être fait avec la dernière action. */ avis?: string;
}

export interface Constat {
  commerce: string; adresse: string; date: string; site: string; constats: string[]; offre: string; nom: string; entreprise: string;
  contacts: string[]; source: string;
}

export type Tri = "potential" | "priority" | "name" | "category" | "site_state" | "score" | "status" | "relance" | "first_seen";

export interface Filtres {
  q?: string; states?: string[]; cats?: string[]; groups?: string[]; statuses?: string[]; potentials?: string[]; zones?: string[];
  assigned?: string[]; smin?: number; smax?: number; pmin?: number; phone?: boolean; email?: boolean; nophone?: boolean;
  hide_chains?: boolean; hide_dnc?: boolean; show_gone?: boolean; relance_due?: boolean; nouveaux?: boolean; in_notion?: boolean;
  ids?: string[]; sort?: Tri; dir?: "asc" | "desc";
}

export type Compte = [string, number];
export interface Facettes { categories: Compte[]; zones: Compte[]; statuses: Compte[]; states: Compte[]; potentials: Compte[]; assigned: Compte[] }
export interface JeuDeFiltres { name: string; params: Filtres; saved_at: string }

export interface Rue { rue: string; commerces: Ligne[] }
export interface Tournee { titre: string; total: number; restants: number; rues: Rue[] }

export type GenreTache = "search" | "pending" | "preview" | "sync" | "emails" | "send" | "region" | "weekly" | "import";
export interface Tache {
  id: number; kind: GenreTache; label: string; status: "running" | "done" | "cancelled" | "error"; phase: string; message: string;
  code: string; done: number; total: number; log: string[]; result: Record<string, unknown>; elapsed: number; cancelling: boolean;
  /** Numéro de la première ligne de `log` : les plus anciennes ne sont plus envoyées. */ log_debut: number; finie_le: string | null;
}

export interface Criteres {
  zone: string; scope: "zone" | "radius"; radius_m: number | null; groups: string[]; types: string[]; require_phone: boolean;
  exclude_chains: boolean; only_no_site: boolean; max_results: number; auto_notion: boolean; local_only: boolean;
}

export interface Recherche {
  id: number; zone: string; started_at: string; finished_at: string | null; status: string; found: number | null; new: number | null;
  gone: number | null; message: string; criteres: Criteres | null;
}

export type Libelles = Record<Statut, string>;
export interface Assistant { termine: boolean; etape: number }

export interface EtatGeneral {
  version: string; count: number; pending: number; pending_by_zone: Compte[]; last_zone: string | null; searches: Recherche[];
  job: Tache | null; notion_pret: boolean; claude_pret: boolean; a_plusieurs: boolean; ville: string; statuts: Libelles;
  assistant: Assistant; relances: number; brouillons: number; envois_incertains: number;
}

export interface Lieu {
  kind: "area" | "around"; level: "trop_grand" | "ville" | "petit"; label: string; lat: number; lon: number;
  bbox?: [number, number, number, number]; contour?: [number, number][][][];
}
export interface TypeCommerce { label: string; tags: string[] }
export interface GroupeTypes { key: string; label: string; icon: string; types: TypeCommerce[] }
export interface Region { id: string; nom: string; telechargee_le: string; donnees_du: string; commerces: number; vieille: boolean }
export interface AnnonceRegion { id: string; nom: string; octets: number | null; deja: number; donnees_du: string | null }
export interface Apercu {
  zone: string; zone_name: string; found: number; kept: number;
  removed: { enseignes: number; sans_telephone: number; ont_un_site: number; au_dela_du_maximum: number };
  to_analyze: number; without_site: number; social_only: number; minutes: number; source: "region" | "serveur" | "locale";
  source_error: string; source_date: string; remarque: string; regions: Region[];
}
export interface Interrompue { nom: string; criteres: Criteres }

export type Origine = "claude" | "modele";
export interface Selection { mode?: "default" | "priority" | "filters"; filters?: Filtres; pmin?: number; limit?: number; relance?: boolean; origine?: Origine }
export interface Estimation {
  emails: number; max: number; excluded: { code: string; label: string; count: number }[]; origine: Origine; model: string;
  usd: number | null; per_email_usd: number | null;
}
export interface Propose { osm_id: string; name: string; site_state: EtatSite | null; potential: Potentiel; email: string }
export interface Ecarte { osm_id: string; name: string; code: string; reason: string }
export interface ChoixEmails { retenus: Propose[]; ecartes: Ecarte[]; estimation: Estimation; restants: number }
export interface Avertissement { code: string; texte: string; bloquant: boolean }
export interface Brouillon {
  id: number; batch: number; osm_id: string; name: string; category: string; city: string; site_state: EtatSite | null;
  commerce_status: Statut | null; to_email: string; subject: string; body: string; warnings: Avertissement[]; origine: Origine;
  status: "brouillon" | "retiré" | "en cours" | "envoyé" | "incertain"; created_at: string; sent_at: string | null; sent_from: string | null;
  sent_to: string | null; sent_text: string | null; test_mode: boolean; error: string;
}
export interface Controle {
  to_send: { id: number; osm_id: string; name: string; to: string; previous_to: string | null; actual_to: string; warnings: Avertissement[] }[];
  excluded: (Ecarte & { id: number })[]; test_mode: boolean; test_address: string; sender: string; delay_s: number; daily_max: number;
  sent_today: number; missing: string[]; blocked: string | null;
}

export interface Contacts { rendez_vous: number; appels: number; visites: number; emails: number; contacts_par_rdv: number | null }
export interface Tableau {
  jours: number; periode: Contacts; precedente: Contacts | null; prochains: { osm_id: string; name: string; rdv_at: string }[];
  relances: number; relances_en_retard: number; statuses: Partial<Record<Statut, number>>; states: Record<string, number>; potentials: Record<string, number>;
  categories: { nom: string; commerces: number; sans_site: number; fiches: number; interesses: number; clients: number }[];
  assigned: { nom: string; fiches: number; contactees: number; interesses: number; clients: number }[]; in_notion: number; last_sync: string | null;
}

export interface NotionResume { pret: boolean; fiches: number; en_attente: number; lu_le: string | null }
export interface NotionEtat {
  bot: string; database_title: string; database_url: string; message: string; colonnes: { nom: string; id: string; type: string; options: string[] }[];
  manquantes: string[]; mauvais_types: string[]; roles_absents: Statut[]; libelles_inconnus: string[]; envoi_bloque: string | null;
}
export interface NotionBilan {
  created: number; updated: number; unchanged: number; excluded: number; errors: string[]; duplicates_existing: number;
  doublons: { osm_id: string; name: string; urls: string[] }[]; supprimees: string[]; supprimees_ids: string[]; avertissements: string[]; total_notion: number;
}

export interface Hebdo { actif: boolean; jour: number; heure: number; minute: number; zones: string[]; dernier_passage: string }
export interface ReglagesEmails {
  hote: string; port: number; securite: "tls" | "starttls"; identifiant: string; adresse: string; adresse_reponse: string; mode_test: boolean;
  adresse_test: string; delai_s: number; max_par_jour: number; rappel_jours: number; desinscription_url: string; desinscription_un_clic: boolean;
  modele_objet: string; modele_corps: string;
}
export interface Reglages {
  nom: string; entreprise: string; activite: string; adresse: string; telephone: string; site: string;
  offres: { pas_de_site: string; casse: string; faible: string; correct: string }; ville: string; pays: string; contact_osm: string;
  analyse: { concurrence: number; delai_hote_s: number; timeout_site_s: number; reanalyse_apres_jours: number; chercher_sites: boolean; rayon_quartier_m: number };
  notion: { base_id: string; page_parente_id: string; synchro_auto: boolean; colonnes: Record<string, string>; colonnes_refusees: string[] };
  claude_modele: string; emails: ReglagesEmails; services: { nominatim: string; tuiles: string; geofabrik: string }; hebdo: Hebdo;
  statuts: Libelles; a_plusieurs: boolean; maj_auto: boolean; assistant: Assistant;
}
export interface VueReglages {
  reglages: Reglages; cles: Record<NomCle, EtatCle>; par_defaut: { nominatim: string; tuiles: string; geofabrik: string };
  identite_incomplete: string | null;
}
/** Réglages à changer : seuls les champs donnés bougent. */
export type Changements = { [K in keyof Reglages]?: Reglages[K] extends object ? Partial<Reglages[K]> : Reglages[K] };

export interface EtatHebdo extends Hebdo { etat: string; due: boolean; zones_connues: string[] }
export interface Exclusion { email: string; raison: string; ajoutee_le: string }
export interface Destinataire { qui: string; quand: string; quoi: string; actif: boolean }
export interface Fichier { nom: string; contenu: string }
export interface MiseAJour { installee: string; disponible: string | null; nouveautes: string | null }
export interface ZoneCherchee { cle: string; nom: string; commerces: number; cherchee_le: string | null }
