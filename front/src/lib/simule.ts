/**
 * Version simulée de l'app, pour dessiner et essayer les écrans dans un navigateur. Développement seulement.
 *
 * L'état de départ se choisit dans l'adresse : `?etat=normal|vide|long|premier|erreur|encours`, et `&theme=clair|sombre`.
 * `&maj` montre la mise à jour proposée au démarrage.
 * Tout est inventé (téléphones et adresses réservés à la fiction) et reste en mémoire : recharger la page efface tout.
 */
import type * as T from "./types";

type P = Record<string, any>;
type Commande = (p: P) => unknown;

const adresse = new URLSearchParams(location.search);
const ETATS_DEPART = ["normal", "vide", "long", "premier", "erreur", "encours"] as const;
const etat = ETATS_DEPART.find((e) => e === adresse.get("etat")) ?? "normal";
const neuf = etat === "vide" || etat === "premier";
// preferences.svelte.ts est lu avant ce fichier : le thème demandé se pose donc sur la page, sans toucher au choix gardé.
const theme = { clair: "light", sombre: "dark" }[adresse.get("theme") ?? ""];
if (theme) document.documentElement.dataset.theme = theme;

// ---------------------------------------------------------------- Outils

const refus = (error: string, code = "saisie") => ({ error, code });
const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));
const copie = <V>(v: V): V => (v === undefined ? (null as V) : JSON.parse(JSON.stringify(v)));
const plier = (t: string) => t.normalize("NFD").replace(/\p{M}/gu, "").replace(/[’]/g, "'").toLowerCase();
const deux = (n: number) => String(n).padStart(2, "0");
const isoJour = (d: Date) => `${d.getFullYear()}-${deux(d.getMonth() + 1)}-${deux(d.getDate())}`;
const isoHeure = (d: Date) => `${isoJour(d)}T${deux(d.getHours())}:${deux(d.getMinutes())}:${deux(d.getSeconds())}`;
const maintenant = () => isoHeure(new Date());
/** Jour décalé de `n` par rapport à aujourd'hui. */
const jour = (n: number) => { const d = new Date(); d.setDate(d.getDate() + n); return isoJour(d); };
const instant = (n: number, heure: string) => `${jour(n)}T${heure}:00`;
const joursOuvres = (n: number) => {
  const d = new Date();
  while (n > 0) { d.setDate(d.getDate() + 1); if (d.getDay() % 6) n--; }
  return isoJour(d);
};
const euros = (n: number) => Math.round(n * 1e5) / 1e5;
const accord = (n: number, mot: string) => `${n} ${mot}${n > 1 ? "s" : ""}`;

function compter(valeurs: Iterable<string>): T.Compte[] {
  const n = new Map<string, number>();
  for (const v of valeurs) n.set(v, (n.get(v) ?? 0) + 1);
  return [...n].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0], "fr"));
}

/** Hasard toujours identique : les captures se comparent d'une fois sur l'autre. */
function hasard(graine: number) {
  return () => {
    graine = (graine + 0x6d2b79f5) | 0;
    let t = Math.imul(graine ^ (graine >>> 15), 1 | graine);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// ---------------------------------------------------------------- Types de commerces

const CENTRE: [number, number] = [45.4397, 4.3872]; // Saint-Étienne, place Jean-Jaurès
const VILLE = "Saint-Étienne";
const CENTRE_VILLE = `${VILLE}, centre-ville`;

const GROUPES: [cle: string, nom: string, icone: string, types: string][] = [
  ["boutiques", "Boutiques", "🛍️", "Boulangerie=bakery,Pâtisserie=pastry,Boucherie=butcher,Fromagerie=cheese,Épicerie fine=deli,Caviste=wine,Chocolatier=chocolate,Fleuriste=florist,Librairie=books,Vêtements=clothes,Bijouterie=jewelry"],
  ["restaurants", "Restaurants", "🍽️", "Restaurant=restaurant,Pizzeria=pizzeria,Brasserie=brasserie,Café=cafe,Bar=bar,Restauration rapide=fast_food,Traiteur=caterer,Salon de thé=tea"],
  ["artisans", "Artisans", "🔨", "Plombier=plumber,Électricien=electrician,Menuisier=carpenter,Serrurier=locksmith,Peintre=painter,Couvreur=roofer,Chauffagiste=hvac,Maçon=mason,Cordonnier=shoemaker,Garagiste=car_repair"],
  ["beaute", "Beauté", "💇", "Coiffeur=hairdresser,Barbier=barber,Institut de beauté=beauty,Onglerie=nails,Esthéticienne=cosmetics,Tatoueur=tattoo,Spa=spa"],
  ["sante", "Santé", "⚕️", "Pharmacie=pharmacy,Opticien=optician,Kinésithérapeute=physiotherapist,Dentiste=dentist,Ostéopathe=osteopath,Podologue=podiatrist,Vétérinaire=veterinary"],
  ["services", "Services", "💼", "Auto-école=driving_school,Pressing=dry_cleaning,Agence immobilière=estate_agent,Photographe=photographer,Imprimerie=printer,Réparation de téléphones=mobile_phone,Toiletteur=pet_grooming"],
  ["hebergement", "Hébergement", "🛏️", "Hôtel=hotel,Chambre d’hôtes=guest_house,Gîte=chalet,Camping=camp_site"],
  ["loisirs", "Loisirs", "🎭", "Salle de sport=fitness_centre,Yoga=yoga,École de danse=dance,Escape game=escape_game,Bowling=bowling_alley,École de musique=music_school"],
];
const TYPES: T.GroupeTypes[] = GROUPES.map(([key, label, icon, types]) => ({
  key, label, icon, types: types.split(",").map((t) => { const [nom, tag] = t.split("="); return { label: nom!, tags: [`${key}=${tag}`] }; }),
}));
const groupeDe = new Map(TYPES.flatMap((g) => g.types.map((t) => [t.label, g.key] as const)));
const nomGroupe = (cle: string) => TYPES.find((g) => g.key === cle)?.label ?? cle;

// ---------------------------------------------------------------- Commerces

type Genre = "nt" | "casse" | "faible" | "ok";
const ETAT: Record<Genre, T.EtatSite> = { nt: "Site non trouvé (à vérifier)", casse: "Cassé", faible: "Faible", ok: "Correct" };
const RANGS: Record<string, number> = { Fort: 3, Moyen: 2, Faible: 1, Aucun: 0 };
const ORDRE_STATUTS: T.Statut[] = ["a_contacter", "contacte", "relance", "interesse", "client", "pas_interesse", "ne_pas_contacter"];
const FERMES: T.Statut[] = ["client", "pas_interesse", "ne_pas_contacter"];

interface Commerce {
  osm_id: string; name: string; category: string; category_group: string; numero: string; rue: string; postcode: string; city: string;
  phone: string; email: string; website: string; social: string; site_state: T.EtatSite | null; score: number | null; priority: number;
  /** Potentiel calculé tant que le commerce est ouvert au démarchage, puis celui choisi à la main. */
  base: T.Potentiel; choisi: T.Potentiel | null; problems: T.Probleme[]; is_chain: boolean; gone: boolean; lat: number; lon: number;
  status: T.Statut; relance: string | null; rdv_at: string | null; assigned: string; note: string; site_possible: string; preuve: string;
  verifie_le: string | null; notion_page_id: string | null; zones: string[]; first_seen: string; nouveau: boolean; analyzed_at: string | null;
  pagespeed: T.PageSpeed | null; contact_name: string; last_contact_at: string | null; email_sent_at: string | null; opening_hours: string;
  brand: string; cherche: string; pli: string;
}

const CODES: [RegExp, string, string][] = [
  [/mobile/, "mobile", "Pas adapté au mobile"], [/Certificat/, "certificat", "Certificat expiré"], [/Pas de HTTPS/, "https", "Pas de HTTPS"],
  [/Copyright/, "copyright", "Copyright ancien"], [/Site lent/, "lent", "Site lent"], [/erreur 500/, "erreur_http", "Page en erreur"],
  [/hébergeur/, "plus_de_site", "Page de l’hébergeur"], [/lourde/, "poids", "Images lourdes"], [/mentions/, "mentions", "Pas de mentions légales"],
  [/PDF/, "poids", "Menu en PDF"], [/domaine/, "domaine", "Domaine bientôt expiré"],
];
const probleme = (phrase: string): T.Probleme => {
  const [, code, court] = CODES.find(([motif]) => motif.test(phrase)) ?? [null, "autre", phrase];
  return { code, court, phrase };
};

/** Nom, métier, adresse, téléphone, état, score, potentiel, statut, site, email, problèmes. */
type Exemple = [string, string, string, string, Genre, number | null, 1 | 2 | 3, T.Statut, string?, string?, string[]?];
const EXEMPLES: Exemple[] = [
  ["Boulangerie Ferrand", "Boulangerie", "14 rue Michelet", "01 99 00 41 27", "casse", 34, 3, "a_contacter", "boulangerie-ferrand.fr", "contact@boulangerie-ferrand.fr", ["Pas adapté au mobile", "Pas de HTTPS", "Copyright de 2019", "Site lent : 6,4 s pour s’afficher"]],
  ["Salon Atelier Nova", "Coiffeur", "3 place Jean-Jaurès", "06 39 98 12 84", "nt", null, 3, "a_contacter"],
  ["Garage Delorme Auto", "Garagiste", "118 rue Bergson", "01 99 00 55 02", "casse", 21, 3, "relance", "garage-delorme42.fr", "garage.delorme@orange.example", ["La page affiche une erreur 500", "Nom de domaine expire dans 12 jours"]],
  ["Trattoria Gemma", "Restaurant", "8 place Fourneyron", "01 99 00 61 73", "casse", 18, 3, "a_contacter", "trattoria-gemma.fr", "ciao@trattoria-gemma.fr", ["Page par défaut de l’hébergeur", "Pas de HTTPS"]],
  ["Plomberie Arnaud Sabatier", "Plombier", "33 rue Pierre-Bérard", "06 39 98 44 03", "nt", null, 3, "a_contacter"],
  ["Hôtel du Cours", "Hôtel", "25 cours Victor-Hugo", "01 99 00 50 37", "casse", 29, 3, "relance", "hotelducours-stetienne.fr", "reception@hotelducours-stetienne.fr", ["Certificat HTTPS expiré", "Pas adapté au mobile", "Copyright de 2016"]],
  ["Épicerie Le Grenier Forézien", "Épicerie fine", "19 rue des Jardins", "01 99 00 35 94", "nt", null, 3, "a_contacter"],
  ["Caviste Le Gosier Sec", "Caviste", "6 rue Mi-Carême", "01 99 00 97 06", "casse", 26, 3, "contacte", "legosiersec.fr", "cave@legosiersec.fr", ["Boutique en ligne hors service", "Pas adapté au mobile"]],
  ["Le Petit Fauriel", "Restaurant", "52 cours Fauriel", "01 99 00 17 63", "faible", 48, 3, "contacte", "lepetitfauriel.fr", "bonjour@lepetitfauriel.fr", ["Pas adapté au mobile", "Menu en PDF de 12 Mo", "Copyright de 2020"]],
  ["Institut de beauté et d’esthétique Les Jardins de Marie-Clémence", "Institut de beauté", "7 rue de la Résistance", "06 39 98 70 15", "faible", 52, 2, "a_contacter", "jardins-marie-clemence-institut-beaute.fr", "rendez-vous.institut.jardins.marie-clemence@jardins-marie-clemence-institut-beaute.fr", ["Pas adapté au mobile", "Pas de prise de rendez-vous en ligne alors que la fiche Google en annonce une", "Images très lourdes : 14 Mo sur la page d’accueil"]],
  ["Cordonnerie Peyron", "Cordonnier", "9 rue des Martyrs-de-Vingré", "01 99 00 64 11", "nt", null, 2, "a_contacter"],
  ["Brasserie Carnot 1900", "Brasserie", "4 boulevard Jules-Janin", "01 99 00 88 21", "faible", 45, 2, "interesse", "brasserie-carnot1900.fr", "contact@brasserie-carnot1900.fr", ["Copyright de 2018", "Horaires différents de la fiche Google"]],
  ["Chocolaterie Ollier", "Chocolatier", "11 rue Saint-Jean", "01 99 00 72 56", "faible", 57, 2, "a_contacter", "chocolaterie-ollier.fr", "boutique@chocolaterie-ollier.fr", ["Pas adapté au mobile", "Images très lourdes : 9 Mo"]],
  ["Boucherie Gauthier et Fils", "Boucherie", "68 rue de la République", "06 39 98 21 69", "nt", null, 2, "a_contacter"],
  ["Ongles et Cils Sana", "Onglerie", "5 rue Brossard", "", "nt", null, 2, "a_contacter"],
  ["Auto-école Tarentaize", "Auto-école", "12 rue Tarentaize", "01 99 00 46 92", "faible", 44, 2, "contacte", "autoecole-tarentaize.fr", "accueil@autoecole-tarentaize.fr", ["Pas adapté au mobile", "Tarifs de 2021"]],
  ["Menuiserie Charrin", "Menuisier", "140 rue de Terrenoire", "06 39 98 93 28", "faible", 39, 2, "a_contacter", "menuiserie-charrin.fr", "atelier@menuiserie-charrin.fr", ["Site lent : 5,1 s pour s’afficher", "Pas de HTTPS"]],
  ["Studio Yoga Clairval", "Yoga", "15 rue Désiré-Claude", "06 39 98 31 22", "faible", 55, 2, "a_contacter", "yoga-clairval.fr", "namaste@yoga-clairval.fr", ["Planning des cours en image", "Copyright de 2021"]],
  ["Chambre d’hôtes Les Tilleuls", "Chambre d’hôtes", "48 rue de Valbenoîte", "06 39 98 74 96", "faible", 41, 2, "a_contacter", "lestilleuls-chambres.fr", "", ["Pas adapté au mobile", "Réservation par email seulement"]],
  ["Coiffure Studio 42", "Coiffeur", "42 rue Badouillère", "06 39 98 08 77", "faible", 50, 2, "contacte", "studio42-coiffure.fr", "studio42@studio42-coiffure.fr", ["Copyright de 2019"]],
  ["Pressing de la Comète", "Pressing", "23 rue Paul-Bert", "01 99 00 12 39", "nt", null, 2, "ne_pas_contacter"],
  ["Fleurs Mireille Royet", "Fleuriste", "21 rue Gambetta", "01 99 00 23 90", "ok", 81, 1, "pas_interesse", "fleurs-royet.fr", "fleurs@fleurs-royet.fr", ["Images un peu lourdes"]],
  ["Opticien Lumen", "Opticien", "40 avenue de la Libération", "01 99 00 19 84", "ok", 79, 1, "contacte", "opticien-lumen.fr"],
  ["Librairie La Pente Douce", "Librairie", "30 rue Gérentet", "01 99 00 27 15", "ok", 84, 1, "a_contacter", "lapentedouce.fr", "lire@lapentedouce.fr"],
  ["Pharmacie Vial-Berthon", "Pharmacie", "2 place du Peuple", "01 99 00 30 48", "ok", 88, 1, "ne_pas_contacter", "pharmacie-vial-berthon.fr"],
  ["Cabinet de kinésithérapie Bellevue", "Kinésithérapeute", "2 rue Bellevue", "01 99 00 84 60", "ok", 76, 1, "pas_interesse", "kine-bellevue42.fr", "", ["Copyright de 2022"]],
  ["Serrurerie Rapide Furan", "Serrurier", "77 boulevard Karl-Marx", "06 39 98 66 51", "ok", 72, 1, "client", "serrurerie-furan.fr", "", ["Pas de mentions légales"]],
];
const POTENTIELS: Record<1 | 2 | 3, T.Potentiel> = { 1: "Faible", 2: "Moyen", 3: "Fort" };
const PERSONNES = ["Inès M.", "Yanis B.", ""];

function creer(id: number, [name, category, adr, phone, e, score, p, status, site = "", email = "", pb = []]: Exemple, lat: number, lon: number, priority: number): Commerce {
  const [, numero = "", rue = adr] = /^(\d+(?: ?(?:bis|ter))?) (.*)$/.exec(adr) ?? [];
  return {
    osm_id: `node/${id}`, name, category, category_group: groupeDe.get(category) ?? "boutiques", numero, rue, postcode: "42000", city: VILLE,
    phone, email, website: site && `https://${site}`, social: "", site_state: ETAT[e], score, priority, base: POTENTIELS[p], choisi: null,
    problems: pb.map(probleme), is_chain: false, gone: false, lat: +lat.toFixed(5), lon: +lon.toFixed(5), status, relance: null, rdv_at: null,
    assigned: PERSONNES[id % 3]!, note: "", site_possible: "", preuve: "", verifie_le: e === "nt" && p === 3 ? jour(-6) : null, notion_page_id: null,
    zones: [CENTRE_VILLE], first_seen: instant(-3, "09:20"), nouveau: false, analyzed_at: e === "nt" ? null : instant(-3, "09:34"), pagespeed: null,
    contact_name: "", last_contact_at: null, email_sent_at: null, opening_hours: "", brand: "",
    cherche: plier([name, category, adr, "42000", VILLE, phone, phone.replace(/ /g, ""), email, site].join(" ")), pli: plier(name),
  };
}

function exemples(): Commerce[] {
  const r = hasard(42);
  return EXEMPLES.map((x, i) => creer(i + 1, x, CENTRE[0] + (r() - 0.5) * 0.026, CENTRE[1] + (r() - 0.5) * 0.036, 98 - 3 * i));
}

const PREFIXES: [string, string][] = [["Boulangerie", "Boulangerie"], ["Coiffure", "Coiffeur"], ["Garage", "Garagiste"], ["Restaurant", "Restaurant"], ["Pharmacie", "Pharmacie"], ["Fleurs", "Fleuriste"], ["Boucherie", "Boucherie"], ["Café", "Café"], ["Institut", "Institut de beauté"], ["Plomberie", "Plombier"], ["Librairie", "Librairie"], ["Opticien", "Opticien"], ["Pizzeria", "Pizzeria"], ["Auto-école", "Auto-école"], ["Pressing", "Pressing"], ["Caviste", "Caviste"], ["Menuiserie", "Menuisier"], ["Studio", "Photographe"], ["Hôtel", "Hôtel"], ["Épicerie", "Épicerie fine"]];
const NOMS = ["Bernard", "Moulin", "du Parc", "Fauriel", "Les Tilleuls", "Carnot", "Saint-Roch", "Valbenoîte", "Bellevue", "de la Gare", "Chavanelle", "Jacquard", "Badouillère", "Tarentaize", "du Marché", "Royet", "Peyron", "Vial", "Delorme", "Ollier", "Charrin", "Gemma", "Nova", "Lumen", "Clairval"];
const RUES = ["rue Michelet", "cours Fauriel", "rue de la République", "rue Gambetta", "boulevard Karl-Marx", "rue Saint-Jean", "rue Tarentaize", "cours Victor-Hugo", "rue Paul-Bert", "avenue de la Libération", "rue des Jardins", "rue Badouillère"];
let prochain = 1000;

/** Commerces tirés au hasard, pour les listes longues et les nouvelles recherches. */
function generer(n: number, graine = 7, zone = CENTRE_VILLE): Commerce[] {
  const r = hasard(graine), un = <V>(liste: readonly V[]) => liste[(r() * liste.length) | 0]!;
  const genres: Genre[] = ["nt", "nt", "casse", "faible", "faible", "ok"];
  return Array.from({ length: n }, () => {
    const id = prochain++, [prefixe, metier] = un(PREFIXES), e = un(genres);
    const score = e === "nt" ? null : e === "casse" ? 10 + ((r() * 25) | 0) : e === "faible" ? 36 + ((r() * 30) | 0) : 70 + ((r() * 28) | 0);
    const p = e === "ok" ? 1 : e === "faible" ? 2 : r() < 0.6 ? 3 : 2;
    const tel = r() < 0.12 ? "" : `${r() < 0.5 ? "01 99 00" : "06 39 98"} ${10 + ((r() * 89) | 0)} ${10 + ((r() * 89) | 0)}`;
    const site = e === "nt" ? "" : `exemple-${id}.example`;
    const c = creer(id, [`${prefixe} ${un(NOMS)}`, metier, `${1 + ((r() * 160) | 0)} ${un(RUES)}`, tel, e, score, p, ORDRE_STATUTS[(r() * 4) | 0]!, site,
      site && r() < 0.6 ? `contact@${site}` : "", e === "nt" || e === "ok" ? [] : ["Pas adapté au mobile", "Copyright de 2019"]],
      CENTRE[0] + (r() - 0.5) * 0.09, CENTRE[1] + (r() - 0.5) * 0.12, p * 20 + ((r() * 14) | 0));
    c.zones = [zone];
    return c;
  });
}

const commerces = new Map<string, Commerce>();
const ajouter = (liste: Commerce[]) => { for (const c of liste) commerces.set(c.osm_id, c); };
const exiger = (id: string) => commerces.get(id) ?? (() => { throw refus("Ce commerce n’existe plus.", "introuvable"); })();

const potentiel = (c: Commerce): T.Potentiel => c.choisi ?? calcule(c);
const calcule = (c: Commerce): T.Potentiel => (FERMES.includes(c.status) || c.gone ? "Aucun" : c.is_chain ? "Faible" : c.base);
const sansSite = (c: Commerce) => !c.website;
const situation = (c: Commerce): T.Situation => (c.website ? "trouve" : c.site_possible ? "possible" : c.verifie_le ? "verifie_sans_site" : "a_verifier");
const parti = (id: string) => brouillons.some((b) => b.osm_id === id && b.status === "envoyé" && !b.test_mode);

function raison(c: Commerce): string {
  if (c.choisi) return "Choisi par vous";
  if (c.gone) return "N’apparaît plus dans OpenStreetMap";
  if (c.status === "client") return "Déjà client";
  if (c.status === "pas_interesse") return "Pas intéressé";
  if (c.status === "ne_pas_contacter") return "Ne pas contacter";
  if (c.is_chain) return "Enseigne nationale : le site est géré par le siège";
  if (c.site_state === "Correct") return "Son site est correct";
  const moyen = c.phone ? "joignable par téléphone" : c.email ? "joignable par email" : "ni téléphone ni email";
  const constat = c.site_state === "Cassé" ? "Site cassé" : c.site_state === "Faible" ? "Site faible"
    : c.site_possible ? "Un site possible est à confirmer" : c.verifie_le ? "Pas de site, vérifié" : c.social ? "Seulement une page sur un réseau social" : "Site à chercher";
  return `${constat}, ${moyen}`;
}

const adresseDe = (c: Commerce) => `${[c.numero, c.rue].filter(Boolean).join(" ")}, ${c.postcode} ${c.city}`;
const ligne = (c: Commerce): T.Ligne => ({
  osm_id: c.osm_id, name: c.name, category: c.category, category_group: c.category_group, address: adresseDe(c), phone: c.phone, email: c.email,
  website: c.website, social: c.social, site_state: c.site_state, score: c.score, priority: c.priority, priority_reason: raison(c),
  potential: potentiel(c), potential_reason: raison(c), potential_manuel: c.choisi !== null, problems: c.problems, is_chain: c.is_chain, gone: c.gone,
  lat: c.lat, lon: c.lon, status: c.status, relance: c.relance, rdv_at: c.rdv_at, assigned: c.assigned, note: c.note,
  site_possible: c.site_possible, verifie: situation(c) === "verifie_sans_site", notion_page_id: c.notion_page_id,
});

/** Constats que l'on peut dire au commerçant : seulement ceux de l'analyse. */
const constats = (c: Commerce) => (c.site_state === "Cassé" || c.site_state === "Faible" ? c.problems.slice(0, 2).map((p) => p.phrase) : []);
function offre(c: Commerce): string {
  const o = reglages.offres;
  return sansSite(c) ? (c.site_possible ? "" : o.pas_de_site) : c.site_state === "Cassé" ? o.casse : c.site_state === "Faible" ? o.faible : o.correct;
}

function detail(id: string): T.Detail {
  const c = exiger(id), dits = constats(c);
  return {
    ...ligne(c), potential: potentiel(c), potential_auto: calcule(c), potential_manuel: c.choisi,
    sans_site_verifie_le: c.verifie_le, site_cherche_le: c.website ? null : instant(-3, "09:30"), sites_rejetes: [], analyzed_url: c.website,
    osm_tag: (TYPES.flatMap((g) => g.types).find((t) => t.label === c.category)?.tags[0] ?? "").replace(/^\w+/, "shop"), street: c.rue, housenumber: c.numero, postcode: c.postcode, city: c.city,
    website_source: c.website ? "OpenStreetMap" : "", opening_hours: c.opening_hours, brand: c.brand, first_seen: c.first_seen, last_seen: instant(-3, "09:20"),
    infos: c.website && c.site_state !== "Cassé" ? ["Le site donne un numéro de téléphone"] : [], final_url: c.website, analyzed_at: c.analyzed_at,
    load_seconds: c.website ? (c.problems.some((p) => p.code === "lent") ? 6.4 : 1.8) : null, pagespeed: c.pagespeed, site_possible_preuve: c.preuve,
    contact_name: c.contact_name, last_contact_at: c.last_contact_at, email_sent_at: c.email_sent_at, osm_url: `https://www.openstreetmap.org/${c.osm_id}`,
    zones: c.zones, situation: situation(c), verifie_le: c.verifie_le && c.verifie_le.split("-").reverse().join("/"), constat_possible: dits.length > 0 || situation(c) === "verifie_sans_site",
    fiche: {
      accroche: `Bonjour, ${reglages.nom || "je vous appelle"}${reglages.entreprise ? `, ${reglages.entreprise}` : ""}. Je parle bien à ${c.name} ?`,
      constat: dits.length ? `J’ai regardé votre site : ${dits.join(" ; ")}.` : situation(c) === "verifie_sans_site" ? "Nous n’avons pas trouvé de site à votre nom." : "",
      question: sansSite(c) ? "Comment vos nouveaux clients vous trouvent-ils aujourd’hui ?" : "Est-ce que ce site vous amène des clients ?",
      offre: offre(c),
      avant: [...(situation(c) === "a_verifier" ? ["Cherchez son nom sur internet : il a peut-être un site."] : []), ...(c.site_possible ? ["Confirmez le site proposé."] : [])],
    },
    historique: interactions.filter((i) => i.osm_id === id).sort((a, b) => b.at.localeCompare(a.at)), exclu: exclusions.some((x) => x.email === c.email.toLowerCase()),
  };
}

// ---------------------------------------------------------------- Filtres et tri

const VIDE = "(vide)", NON_ANALYSE = "Non analysé";

function filtrer(f: T.Filtres = {}): Commerce[] {
  const q = plier(f.q?.trim() ?? ""), aujourdhui = jour(0), ids = f.ids && new Set(f.ids);
  const parmi = (choix: string[] | undefined, v: string, vide = VIDE) => !choix?.length || choix.includes(v) || (!v && choix.includes(vide));
  return [...commerces.values()].filter((c) =>
    (!q || c.cherche.includes(q)) && parmi(f.states, c.site_state ?? "", NON_ANALYSE) && parmi(f.cats, c.category) && parmi(f.groups, c.category_group)
    && parmi(f.statuses, c.status) && parmi(f.potentials, potentiel(c)) && parmi(f.assigned, c.assigned)
    && (!f.zones?.length || c.zones.some((z) => f.zones!.includes(z)))
    && (f.smin === undefined || (c.score !== null && c.score >= f.smin)) && (f.smax === undefined || (c.score !== null && c.score <= f.smax))
    && (f.pmin === undefined || c.priority >= f.pmin) && (!f.phone || c.phone) && (!f.email || c.email) && (!f.nophone || !c.phone)
    && (!(f.hide_chains ?? true) || !c.is_chain) && (!(f.hide_dnc ?? true) || c.status !== "ne_pas_contacter") && (f.show_gone || !c.gone)
    && (!f.relance_due || (c.relance !== null && c.relance <= aujourdhui)) && (!f.nouveaux || c.nouveau) && (!f.in_notion || c.notion_page_id !== null)
    && (!ids || ids.has(c.osm_id)));
}

const CLES_TRI: Record<T.Tri, (c: Commerce) => string | number | null> = {
  potential: (c) => RANGS[potentiel(c)]!, priority: (c) => c.priority, name: (c) => c.pli, category: (c) => plier(c.category), site_state: (c) => c.site_state,
  score: (c) => c.score, status: (c) => ORDRE_STATUTS.indexOf(c.status), relance: (c) => c.relance, first_seen: (c) => c.first_seen,
};
function trier(liste: Commerce[], tri: T.Tri = "potential", sens: "asc" | "desc" = "desc"): Commerce[] {
  const signe = sens === "asc" ? 1 : -1;
  return liste.map((c) => ({ c, v: CLES_TRI[tri](c) })).sort((a, b) => {
    // Une case vide va toujours à la fin.
    if (a.v !== b.v) return a.v === null ? 1 : b.v === null ? -1 : a.v < b.v ? -signe : signe;
    return b.c.priority - a.c.priority || (a.c.pli < b.c.pli ? -1 : a.c.pli > b.c.pli ? 1 : 0);
  }).map((x) => x.c);
}

function page({ filtres = {}, debut = 0, limite = 0 }: P): T.Page {
  const liste = trier(filtrer(filtres), filtres.sort, filtres.dir);
  return {
    total: liste.length, states: Object.fromEntries(compter(liste.map((c) => c.site_state ?? NON_ANALYSE))),
    rows: liste.slice(debut, limite ? debut + limite : undefined).map(ligne),
  };
}

function facettes(): T.Facettes {
  const tous = [...commerces.values()].filter((c) => !c.gone);
  return {
    categories: compter(tous.map((c) => c.category)), zones: compter(tous.flatMap((c) => c.zones)), statuses: compter(tous.map((c) => c.status)),
    states: compter(tous.map((c) => c.site_state ?? NON_ANALYSE)), potentials: compter(tous.map(potentiel)),
    assigned: compter(tous.map((c) => c.assigned).filter(Boolean)),
  };
}

function tournee({ filtres, tous }: P): T.Tournee {
  const f: T.Filtres = { ...filtres, nophone: !tous || filtres.nophone };
  const liste = trier(filtrer(f)), rues = new Map<string, Commerce[]>();
  for (const c of liste.slice(0, 400)) rues.set(c.rue, [...(rues.get(c.rue) ?? []), c]);
  const affiches = Math.min(400, liste.length);
  return {
    titre: `Tournée : ${accord(affiches, "commerce")}${f.nophone ? ", sans téléphone" : ""}`, total: liste.length, restants: liste.length - affiches,
    rues: [...rues].sort((a, b) => a[0].localeCompare(b[0], "fr"))
      .map(([rue, c]) => ({ rue, commerces: c.sort((a, b) => (parseInt(a.numero) || 1e9) - (parseInt(b.numero) || 1e9)).map(ligne) })),
  };
}

function csv({ filtres = {} }: P): T.Fichier {
  const cellule = (v: unknown) => `"${String(v ?? "").replace(/"/g, '""')}"`;
  const lignes = trier(filtrer(filtres), filtres.sort, filtres.dir).map((c) =>
    [c.name, c.category, adresseDe(c), c.phone, c.email, c.website, c.site_state, c.score, potentiel(c), reglages.statuts[c.status], c.assigned, c.relance, c.note]);
  const titres = ["Nom", "Métier", "Adresse", "Téléphone", "Email", "Site", "État du site", "Score", "Potentiel", "Statut", "Assigné à", "Relance", "Note"];
  return { nom: `commerces-${jour(0)}.csv`, contenu: `\ufeff${[titres, ...lignes].map((l) => l.map(cellule).join(";")).join("\r\n")}` };
}

// ---------------------------------------------------------------- Réglages

const qui = !neuf;
const reglages: T.Reglages = {
  nom: qui ? "Camille Durand" : "", entreprise: qui ? "Atelier Verso" : "", activite: qui ? "Nous créons et réparons des sites pour les commerces de la Loire." : "",
  adresse: qui ? "12 rue des Creuses, 42000 Saint-Étienne" : "", telephone: qui ? "06 39 98 00 00" : "", site: qui ? "https://atelier-verso.example.com" : "",
  offres: {
    pas_de_site: qui ? "Un site d’une page avec vos horaires, votre adresse et vos photos." : "", casse: qui ? "La remise en marche de votre site." : "",
    faible: qui ? "Une version de votre site lisible sur téléphone." : "", correct: "",
  },
  ville: etat === "premier" ? "" : VILLE, pays: "fr", contact_osm: qui ? "camille@example.com" : "",
  analyse: { concurrence: 16, delai_hote_s: 1.5, timeout_site_s: 15, reanalyse_apres_jours: 7, chercher_sites: true, rayon_quartier_m: 700 },
  notion: { base_id: qui ? "00000000000000000000000000000000" : "", page_parente_id: "", synchro_auto: false, colonnes: {}, colonnes_refusees: [] },
  claude_modele: "claude-haiku-5-5",
  emails: {
    hote: qui ? "smtp.example.com" : "", port: 587, securite: "starttls", identifiant: qui ? "camille@example.com" : "", adresse: qui ? "camille@example.com" : "",
    adresse_reponse: "", mode_test: true, adresse_test: qui ? "camille@example.com" : "", delai_s: 20, max_par_jour: 40, rappel_jours: 7, desinscription_url: "",
    desinscription_un_clic: false, modele_objet: "{nom} : une question sur votre présence en ligne",
    modele_corps: "Bonjour,\n\nJe vous écris au sujet de {nom}, à {ville}. {constat}\n\n{activite}\n\nEst-ce que quelques minutes au téléphone vous conviendraient ?\n\nBonne journée,",
  },
  services: { nominatim: "", tuiles: "", geofabrik: "" },
  hebdo: { actif: qui, jour: 0, heure: 7, minute: 0, zones: qui ? [CENTRE_VILLE, "Lyon, 7ᵉ arrondissement"] : [], dernier_passage: qui ? instant(-7, "07:02") : "" },
  statuts: { a_contacter: "À contacter", contacte: "Contacté", relance: "À relancer", interesse: "Intéressé", client: "Client", pas_interesse: "Pas intéressé", ne_pas_contacter: "Ne pas contacter" },
  // Coupé, sauf avec `?maj` : la question du démarrage cacherait l'écran à regarder.
  maj_auto: adresse.has("maj"),
  a_plusieurs: qui, assistant: { termine: etat !== "premier", etape: 0 },
};
const cles: Record<T.NomCle, T.EtatCle> = {
  notion: qui ? "enregistre" : "absent", anthropic: qui ? "enregistre" : "absent", smtp: qui ? "enregistre" : "absent", overpass: "absent", pagespeed: "absent",
};

const vueReglages = (): T.VueReglages => {
  const manque = [!reglages.nom && "votre nom", !reglages.entreprise && "votre entreprise", !reglages.adresse && "votre adresse postale"].filter(Boolean);
  return {
    reglages, cles, identite_incomplete: manque.length ? `Il manque ${manque.join(", ")} : ces informations sont obligatoires en bas des emails.` : null,
    par_defaut: { nominatim: "https://nominatim.openstreetmap.org", tuiles: "https://tile.openstreetmap.org/{z}/{x}/{y}.png", geofabrik: "https://download.geofabrik.de" },
  };
};
function fusionner(cible: P, changements: P) {
  for (const [cle, v] of Object.entries(changements)) {
    if (v && typeof v === "object" && !Array.isArray(v) && cible[cle] && typeof cible[cle] === "object" && cle !== "colonnes") fusionner(cible[cle], v);
    else cible[cle] = v;
  }
}
const notionPret = () => cles.notion !== "absent" && Boolean(reglages.notion.base_id || reglages.notion.page_parente_id);
const claudePret = () => cles.anthropic !== "absent";

// ---------------------------------------------------------------- Suivi, emails, recherches : état de départ

let numero = 1;
const interactions: T.Interaction[] = [];
/** Fiche telle qu'elle était avant chaque résultat noté, pour l'annuler. */
const avant = new Map<number, Partial<Commerce>>();
const exclusions: T.Exclusion[] = [];
const brouillons: T.Brouillon[] = [];
const recherches: T.Recherche[] = [];
let jeux: T.JeuDeFiltres[] = [];
let regions: T.Region[] = [];
let synchro: { le: string; bilan: T.NotionBilan } | null = null;

const suiviDe = (c: Commerce): Partial<Commerce> => ({ status: c.status, relance: c.relance, rdv_at: c.rdv_at, last_contact_at: c.last_contact_at, email_sent_at: c.email_sent_at });
const evenement = (osm_id: string, at: string, canal: string, resultat: string, note = "") => {
  const i = { id: numero++, osm_id, at, canal, resultat, note, annulee: false };
  interactions.push(i);
  return i;
};

function texteEmail(c: Commerce): [string, string] {
  const dits = constats(c), signature = reglages.entreprise || "notre atelier";
  const objet = !dits.length ? `Une question pour ${c.name}` : c.site_state === "Cassé" ? "Votre site ne s’affiche plus correctement" : "Votre site sur téléphone";
  const vu = dits.length ? `Votre site ${c.website.replace("https://", "")} a retenu mon attention. Voici ce que j’ai relevé :\n${dits.map((d) => `- ${d}`).join("\n")}`
    : sansSite(c) ? "Nous n’avons pas trouvé de site à votre nom." : "J’ai regardé votre site.";
  return [objet, `Bonjour,\n\nEn préparant une liste de commerces de ${c.city}, ${signature} s’est arrêté sur ${c.name}. ${vu}\n\n${offre(c) || reglages.activite}\n\nEst-ce que quelques minutes au téléphone vous conviendraient ?\n\nBonne journée,`];
}
function avertir(objet: string, corps: string): T.Avertissement[] {
  const tout = `${objet}\n${corps}`, liste: T.Avertissement[] = [];
  if (/n[’']avez pas de site|n[’']a pas de site/i.test(tout)) liste.push({ code: "affirme_sans_site", bloquant: true, texte: "affirme que le commerce n’a pas de site. Écrivez « nous n’avons pas trouvé de site à votre nom »" });
  const variable = /\{\w+\}/.exec(tout);
  if (variable) liste.push({ code: "variable", bloquant: false, texte: `contient encore la variable « ${variable[0]} »` });
  if (corps.split(/\s+/).length > 220) liste.push({ code: "corps_long", bloquant: false, texte: "email long (plus de 220 mots)" });
  if (objet.length > 70) liste.push({ code: "objet_long", bloquant: false, texte: "objet long (plus de 70 caractères)" });
  return liste;
}
function rediger(c: Commerce, origine: T.Origine, lot: number): T.Brouillon {
  const [subject, body] = texteEmail(c);
  const b: T.Brouillon = {
    id: numero++, batch: lot, osm_id: c.osm_id, name: c.name, category: c.category, city: c.city, site_state: c.site_state, commerce_status: c.status,
    to_email: c.email, subject, body, warnings: avertir(subject, body), origine, status: "brouillon", created_at: maintenant(), sent_at: null, sent_from: null,
    sent_to: null, sent_text: null, test_mode: false, error: "",
  };
  brouillons.push(b);
  return b;
}
const pied = () => [
  "-- ", reglages.nom, reglages.entreprise, reglages.adresse, reglages.telephone, "", "Votre adresse est publiée sur OpenStreetMap.",
  `Pour ne plus recevoir d’email, répondez STOP, ou utilisez ce lien : ${reglages.emails.desinscription_url || `mailto:${reglages.emails.adresse}?subject=STOP`}`,
].filter((l, i) => l || i === 5).join("\n");

const criteres = (zone: string, autres: Partial<T.Criteres>): T.Criteres => ({
  zone, scope: "zone", radius_m: null, groups: [], types: [], require_phone: false, exclude_chains: true, only_no_site: false, max_results: 200, auto_notion: false,
  local_only: false, ...autres,
});

function remplir() {
  ajouter(exemples());
  const c = (n: number) => commerces.get(`node/${n}`)!;
  Object.assign(c(5), { social: "https://www.facebook.com/example-sabatier", verifie_le: null });
  Object.assign(c(14), { site_possible: "https://boucherie-gauthier.example", preuve: "Même nom et même téléphone sur la page d’accueil" });
  for (const n of [9, 10, 19, 23]) c(n).zones = [`${VILLE}, Fauriel`];
  for (const n of [1, 7, 13]) c(n).nouveau = true;
  Object.assign(c(1), { opening_hours: "Mo-Sa 07:00-19:30", note: "Demander Mme Ferrand, absente le lundi." });
  Object.assign(c(3), { relance: jour(-2), last_contact_at: instant(-9, "11:15") });
  Object.assign(c(6), { relance: jour(0), last_contact_at: instant(-6, "15:40") });
  Object.assign(c(8), { relance: jour(3) });
  Object.assign(c(12), { rdv_at: instant(1, "14:30"), relance: jour(1), contact_name: "M. Carnot", note: "Veut une page avec la carte du midi." });
  for (const [n, j, heure, canal, resultat] of [
    [3, -9, "11:15", "appel", "a_rappeler"], [6, -6, "15:40", "appel", "a_rappeler"], [12, -4, "10:20", "visite", "rendez_vous"], [27, -20, "09:45", "appel", "rendez_vous"],
    [27, -12, "14:00", "visite", "interesse"], [22, -5, "16:30", "appel", "pas_interesse"], [26, -8, "11:05", "appel", "pas_interesse"], [21, -11, "10:10", "visite", "ne_plus_contacter"],
    [23, -3, "09:50", "appel", "pas_de_reponse"], [8, -38, "10:30", "appel", "pas_de_reponse"], [20, -40, "15:10", "appel", "pas_de_reponse"], [16, -45, "11:30", "visite", "pas_de_reponse"],
  ] as [number, number, string, string, string][]) {
    evenement(`node/${n}`, instant(j, heure), canal, resultat);
    c(n).last_contact_at = instant(j, heure);
  }

  const envoye = (n: number, objet: string, quand: string, test: boolean, status: T.Brouillon["status"] = "envoyé", error = "") => {
    const b = rediger(c(n), "claude", 1);
    Object.assign(b, { subject: objet, status, error, test_mode: test, sent_at: quand, sent_from: "camille@example.com", sent_to: test ? "camille@example.com" : b.to_email, sent_text: `${b.body}\n\n${pied()}`, created_at: quand });
    if (test || status !== "envoyé") return;
    evenement(b.osm_id, quand, "email", "email_envoye");
    Object.assign(c(n), { email_sent_at: quand, last_contact_at: quand });
  };
  envoye(9, "Votre site sur téléphone", instant(0, "10:42"), true);
  envoye(8, "La boutique en ligne ne répond plus", instant(0, "10:41"), true);
  envoye(12, "Horaires de la brasserie", instant(-1, "16:05"), false);
  envoye(16, "Vos tarifs en ligne", instant(-1, "16:04"), false);
  envoye(20, "Votre site", instant(-6, "09:30"), false, "incertain", "La connexion a été coupée avant la réponse du serveur.");
  for (const n of [10, 13, 17]) rediger(c(n), "claude", 2);

  const passees: [number, string, Partial<T.Criteres>, number, number][] = [
    [-3, CENTRE_VILLE, { types: ["boutiques=bakery", "boutiques=pastry", "boutiques=wine"] }, 312, 24], [-10, `${VILLE}, Fauriel`, { groups: ["restaurants"] }, 208, 11],
    [-17, `12 rue Michelet, ${VILLE}`, { scope: "radius", radius_m: 2000, types: ["beaute=hairdresser", "beaute=barber", "beaute=beauty"] }, 96, 6],
    [-24, "Lyon, 7ᵉ arrondissement", { groups: ["artisans"], max_results: 0 }, 668, 668],
  ];
  for (const [j, zone, autres, found, nouveaux] of passees) recherches.push({
    id: numero++, zone, started_at: instant(j, "09:18"), finished_at: instant(j, "09:36"), status: "done", found, new: nouveaux, gone: 2, message: "", criteres: criteres(zone, autres),
  });
  exclusions.push({ email: "contact@pressing-comete.example", raison: "Ne plus contacter", ajoutee_le: instant(-11, "10:10") }, { email: "bonjour@salon-lila.example", raison: "Demande reçue", ajoutee_le: instant(-26, "08:12") });
  jeux = [{ name: "Restaurants à relancer", params: { groups: ["restaurants"], statuses: ["contacte", "relance"], hide_chains: true, hide_dnc: true }, saved_at: instant(-10, "18:00") }];
  regions = [{ id: "rhone-alpes", nom: "Rhône-Alpes", telechargee_le: instant(-3, "09:10"), donnees_du: jour(-4), commerces: 84_216, vieille: false }];
  for (const x of [...commerces.values()].slice(0, 21)) x.notion_page_id = `page-${x.osm_id.slice(5)}`;
  synchro = { le: instant(0, "09:12"), bilan: bilanNotion(3, 9) };
}

function bilanNotion(created: number, updated: number): T.NotionBilan {
  const total = [...commerces.values()].filter((c) => c.notion_page_id).length;
  return {
    created, updated, unchanged: Math.max(0, total - created - updated), excluded: [...commerces.values()].filter((c) => c.is_chain || c.gone).length, errors: [],
    duplicates_existing: 0, doublons: [], supprimees: [], supprimees_ids: [], avertissements: [], total_notion: total,
  };
}

if (!neuf) remplir();
if (etat === "long") ajouter(generer(15_000 - commerces.size));

// ---------------------------------------------------------------- Tâches

const oreilles: ((tache: T.Tache | null) => void)[] = [];
let tache: T.Tache | null = null;
let minuterie = 0;

interface Etape { phase: string; message?: string; total: number; duree: number; depart?: number; dire?: (rang: number) => string; faire?: (rang: number) => void }

const emettre = () => { const t = copie(tache); for (const o of oreilles) o(t); };
const noter = (t: T.Tache, texte: string, quand = new Date()) => {
  t.log.push(`${deux(quand.getHours())}:${deux(quand.getMinutes())}:${deux(quand.getSeconds())} ${texte}`);
  if (t.log.length > 60) { t.log.shift(); t.log_debut++; }
};

function demarrer(kind: T.GenreTache, label: string, etapes: Etape[], finir: (t: T.Tache) => void): number {
  if (tache?.status === "running") throw refus("Une tâche est déjà en cours. Attendez la fin ou annulez-la.", "occupe");
  const t: T.Tache = { id: numero++, kind, label, status: "running", phase: "", message: "Démarrage…", code: "", done: 0, total: 0, log: [], log_debut: 0, finie_le: null, result: {}, elapsed: 0, cancelling: false };
  tache = t;
  const debut = performance.now();
  let rang = -1, depuis = 0, fait = 0;
  const arreter = (status: T.Tache["status"], message: string, code = "") => {
    clearInterval(minuterie);
    Object.assign(t, { status, message, code, cancelling: false, finie_le: maintenant() });
    noter(t, message);
    emettre();
  };
  const entrer = () => {
    const e = etapes[++rang]!;
    depuis = performance.now();
    fait = e.depart ?? 0;
    Object.assign(t, { phase: e.phase, message: e.message ?? "", total: e.total, done: fait });
    if (e.message) noter(t, e.message);
  };
  entrer();
  const battre = () => {
    t.elapsed = Math.round((performance.now() - debut) / 100) / 10;
    if (t.cancelling) return arreter("cancelled", "Annulé.", "annule");
    const e = etapes[rang]!, part = Math.min(1, (performance.now() - depuis) / e.duree), depart = e.depart ?? 0;
    const but = depart + Math.floor((e.total - depart) * part);
    // Une panne simulée coupe la tâche au milieu de sa première étape.
    if (etat === "erreur" && part > 0.5) return arreter("error", panneDe(kind), "service");
    if (e.dire || e.faire) for (; fait < but; fait++) { e.faire?.(fait); if (e.dire) noter(t, e.dire(fait)); }
    fait = t.done = but;
    if (part >= 1) {
      if (rang + 1 < etapes.length) entrer();
      else {
        try { finir(t); } catch (x) { const { error, code } = x as { error: string; code: string }; return arreter("error", error ?? String(x), code); }
        return arreter("done", "Terminé.");
      }
    }
    emettre();
  };
  minuterie = window.setInterval(battre, 150);
  setTimeout(emettre);
  return t.id;
}
const panneDe = (kind: T.GenreTache) => ({
  search: "OpenStreetMap ne répond pas. Vérifiez votre connexion internet.", preview: "OpenStreetMap ne répond pas. Vérifiez votre connexion internet.",
  pending: "La connexion internet a été coupée.", weekly: "OpenStreetMap ne répond pas.", region: "Le téléchargement s’est arrêté : Geofabrik ne répond pas.",
  sync: "Notion ne répond pas. Les fiches restantes partiront à la prochaine synchronisation.", emails: "Claude ne répond pas. Les brouillons déjà prêts sont gardés.",
  send: "smtp.example.com refuse le mot de passe d’application.", import: "Ce dossier ne contient pas d’ancienne base.",
}[kind]);

// ---------------------------------------------------------------- Recherche

const REGION: T.AnnonceRegion = { id: "rhone-alpes", nom: "Rhône-Alpes", octets: 506_000_000, deja: 0, donnees_du: null };
const nomZone = (c: T.Criteres) => (c.scope === "radius" ? `${(c.radius_m ?? 0) / 1000} km autour de ${c.zone}`.replace(".", ",") : c.zone);
const nombreDeTypes = (c: T.Criteres) => c.types.length + TYPES.filter((g) => c.groups.includes(g.key)).reduce((n, g) => n + g.types.length, 0);
const etapesRegion = (telecharger?: boolean): Etape[] => {
  if (regions.length) return [];
  if (!telecharger) throw refus("Les commerces de cette zone sont dans une région à télécharger.", "region");
  return [{ phase: "region", message: "Téléchargement de Rhône-Alpes chez Geofabrik", total: REGION.octets!, duree: 2500 }, { phase: "lecture", message: "Lecture de la région", total: 0, duree: 700, faire: undefined }];
};
const garderRegion = () => { if (!regions.length) regions = [{ id: REGION.id, nom: REGION.nom, telechargee_le: maintenant(), donnees_du: jour(-1), commerces: 84_216, vieille: false }]; };

function calculerApercu(c: T.Criteres): T.Apercu {
  const found = 24 + nombreDeTypes(c) * 58, enseignes = c.exclude_chains ? Math.round(found * 0.08) : 0;
  const tel = c.require_phone ? Math.round((found - enseignes) * 0.14) : 0, site = c.only_no_site ? Math.round((found - enseignes - tel) * 0.6) : 0;
  const reste = found - enseignes - tel - site, kept = c.max_results ? Math.min(c.max_results, reste) : reste, sans = c.only_no_site ? kept : Math.round(kept * 0.38);
  const to_analyze = Math.round((kept - sans) * 0.9);
  return {
    zone: c.zone, zone_name: nomZone(c), found, kept, removed: { enseignes, sans_telephone: tel, ont_un_site: site, au_dela_du_maximum: reste - kept }, to_analyze,
    without_site: sans, social_only: Math.round(sans * 0.2), minutes: Math.round(to_analyze / 45), source: "region", source_error: "", source_date: regions[0]?.donnees_du ?? jour(-1), remarque: "", regions,
  };
}
function valider(c: T.Criteres) {
  if (!c.zone.trim()) throw refus("Indiquez une zone.");
  if (!nombreDeTypes(c)) throw refus("Cochez au moins un type de commerce.");
}

const ligneAnalyse = (i: number) => {
  const c = EXEMPLES[i % EXEMPLES.length]!;
  return `${c[0]} : ${{ nt: "site non trouvé", casse: "site cassé", faible: "site faible", ok: "site correct" }[c[4]]}`;
};
function chercher(c: T.Criteres, telecharger?: boolean, duree = 6000, depart = 0): number {
  valider(c);
  const debut = etapesRegion(telecharger), a = calculerApercu(c), zone = a.zone_name;
  return demarrer("search", `Recherche : ${zone}`, [
    ...debut, ...(depart ? [] : [{ phase: "overpass", message: `Lecture des commerces de ${zone}`, total: 0, duree: 900 }]),
    { phase: "analyse", message: `${a.kept} commerces gardés, ${a.to_analyze} sites à analyser`, total: a.to_analyze, duree, depart, dire: ligneAnalyse },
  ], (t) => {
    garderRegion();
    const vide = commerces.size === 0;
    if (vide) ajouter(exemples());
    const nouveaux = generer(Math.max(0, Math.min(a.kept, vide ? a.kept - commerces.size : 24)), prochain, zone);
    for (const x of nouveaux) Object.assign(x, { status: "a_contacter", first_seen: maintenant(), nouveau: !vide });
    ajouter(nouveaux);
    for (const x of [...commerces.values()].slice(0, a.kept - nouveaux.length)) if (!x.zones.includes(zone)) x.zones.push(zone);
    const ajoutes = nouveaux.length + (vide ? EXEMPLES.length : 0);
    recherches.unshift({ id: numero++, zone, started_at: maintenant(), finished_at: maintenant(), status: "done", found: a.kept, new: ajoutes, gone: 0, message: "", criteres: c });
    t.result = { found: a.kept, new: ajoutes, gone: 0, analysed: a.to_analyze, sites_trouves: 7, sites_possibles: 3, remarque: "", zone_name: zone };
  });
}

function situer({ texte }: P): T.Lieu[] {
  const t = plier(String(texte));
  if (!t.trim() || t.includes("introuvable")) throw refus(`Aucun lieu trouvé pour « ${texte} ». Vérifiez l’orthographe, ou ajoutez le code postal.`, "introuvable");
  const lyon = t.includes("lyon"), [lat, lon] = lyon ? [45.7485, 4.8467] : CENTRE, petit = texte.includes(",") || /\d/.test(texte), r = petit ? 0.009 : 0.035;
  const forme = [[0, 1], [0.5, 0.8], [0.95, 0.5], [1, -0.1], [0.7, -0.7], [0.1, -1], [-0.6, -0.8], [-1, -0.2], [-0.8, 0.5], [0, 1]];
  const contour = [[forme.map(([x, y]) => [lon + x! * r * 1.4, lat + y! * r] as [number, number])]];
  const suite = lyon ? "Métropole de Lyon, Auvergne-Rhône-Alpes, France" : "Loire, Auvergne-Rhône-Alpes, France";
  const lieu: T.Lieu = { kind: "area", level: petit ? "petit" : "ville", label: `${texte}, ${suite}`, lat, lon, bbox: [lat - r, lat + r, lon - r * 1.4, lon + r * 1.4], contour };
  return petit ? [lieu] : [lieu, { kind: "around", level: "petit", label: `${texte}, gare, ${suite}`, lat: lat + 0.004, lon: lon + 0.012 }];
}

const attente = () => [...commerces.values()].filter((c) => c.website && !c.site_state);

// ---------------------------------------------------------------- Emails

const LIBELLES_ECART: Record<string, string> = { statut: "déjà contactés ou à ne pas contacter", exclusion: "adresse à ne plus contacter", recent: "email envoyé il y a moins de 30 jours", brouillon: "brouillon déjà prêt", site: "site à vérifier avant d’écrire" };
const RAISONS: Record<string, string> = { statut: "Déjà contacté ou à ne pas contacter", exclusion: "Adresse à ne plus contacter", recent: "Email envoyé il y a moins de 30 jours", brouillon: "Un brouillon est déjà prêt", site: "Site à vérifier avant d’écrire" };

function choisirEmails(s: T.Selection): T.ChoixEmails & { liste: Commerce[] } {
  const f: T.Filtres = s.mode === "priority" ? { pmin: s.pmin ?? 90 } : s.filters && s.mode !== "default" ? s.filters
    : s.relance ? { statuses: ["contacte", "relance"] } : { potentials: ["Fort"] };
  const liste: Commerce[] = [], ecartes: T.Ecarte[] = [];
  for (const c of trier(filtrer({ ...f, email: true }), "priority")) {
    const recent = c.email_sent_at && c.email_sent_at > jour(-30);
    const code = exclusions.some((x) => x.email === c.email.toLowerCase()) ? "exclusion"
      : brouillons.some((b) => b.osm_id === c.osm_id && b.status === "brouillon") ? "brouillon" : recent ? "recent"
      : (s.relance ? !["contacte", "relance"].includes(c.status) : c.status !== "a_contacter") ? "statut" : situation(c) === "possible" ? "site" : "";
    if (code) ecartes.push({ osm_id: c.osm_id, name: c.name, code, reason: RAISONS[code]! }); else liste.push(c);
  }
  const max = s.limit || 200, pris = liste.slice(0, max), origine = s.origine ?? (claudePret() ? "claude" : "modele"), prix = origine === "claude" ? 0.0021 : null;
  return {
    liste: pris, ecartes, restants: Math.max(0, reglages.emails.max_par_jour - envoyesAujourdhui()),
    retenus: pris.map((c) => ({ osm_id: c.osm_id, name: c.name, site_state: c.site_state, potential: potentiel(c), email: c.email })),
    estimation: {
      emails: pris.length, max, excluded: compter(ecartes.map((e) => e.code)).map(([code, count]) => ({ code, count, label: LIBELLES_ECART[code]! })), origine,
      model: origine === "claude" ? reglages.claude_modele : "", usd: prix && euros(prix * pris.length), per_email_usd: prix,
    },
  };
}
const brouillon = (id: number) => brouillons.find((b) => b.id === id && b.status === "brouillon") ?? (() => { throw refus("Ce brouillon n’existe plus.", "introuvable"); })();
const envoyesAujourdhui = () => brouillons.filter((b) => b.status === "envoyé" && b.sent_at?.startsWith(jour(0))).length;

function controler(ids: number[], test = reglages.emails.mode_test): T.Controle {
  const e = reglages.emails, place = Math.max(0, e.max_par_jour - envoyesAujourdhui());
  const to_send: T.Controle["to_send"] = [], excluded: T.Controle["excluded"] = [];
  for (const id of ids) {
    const b = brouillon(id), c = exiger(b.osm_id), bloque = b.warnings.find((a) => a.bloquant);
    const rejet = bloque ? ["texte", `Le texte ${bloque.texte}`] : exclusions.some((x) => x.email === b.to_email.toLowerCase()) ? ["exclusion", RAISONS.exclusion!]
      : to_send.length >= place ? ["plafond", "Limite du jour atteinte : il partira un autre jour"] : null;
    if (rejet) excluded.push({ id, osm_id: b.osm_id, name: b.name, code: rejet[0]!, reason: rejet[1]! });
    else to_send.push({ id, osm_id: b.osm_id, name: b.name, to: c.email, previous_to: c.email === b.to_email ? null : b.to_email, actual_to: test ? e.adresse_test : c.email, warnings: b.warnings });
  }
  const missing = [!e.hote && "le serveur d’envoi", !e.adresse && "l’adresse d’envoi", cles.smtp === "absent" && "le mot de passe d’application", test && !e.adresse_test && "l’adresse de test", !reglages.nom && "votre nom", !reglages.adresse && "votre adresse postale"].filter((x) => x !== false);
  return { to_send, excluded, test_mode: test, test_address: e.adresse_test, sender: e.adresse, delay_s: e.delai_s, daily_max: e.max_par_jour, sent_today: envoyesAujourdhui(), missing, blocked: null };
}

function envoyer({ ids, test_mode }: P): number {
  const c = controler(ids, test_mode);
  if (test_mode !== reglages.emails.mode_test) throw refus("Le mode test a changé depuis l’affichage. Vérifiez la liste avant d’envoyer.", "mode_change");
  if (c.missing.length) throw refus(`Il manque ${c.missing.join(", ")}.`);
  if (!c.to_send.length) throw refus("Aucun email ne peut partir.");
  const sent: { id: number; name: string }[] = [];
  return demarrer("send", `Envoi de ${accord(c.to_send.length, "email")}`, [{
    phase: "envoi", message: test_mode ? `Envoi vers ${c.test_address}` : "Envoi vers les commerces", total: c.to_send.length, duree: c.to_send.length * 900, dire: (i) => `${c.to_send[i]!.name} : envoyé`,
    faire: (i) => {
      const b = brouillon(c.to_send[i]!.id), quand = maintenant();
      const trace = { sent_at: quand, sent_from: c.sender, sent_to: c.to_send[i]!.actual_to, sent_text: `${b.body}\n\n${pied()}`, test_mode, status: "envoyé" as const };
      sent.push({ id: b.id, name: b.name });
      // En mode test, le brouillon reste prêt pour le vrai envoi.
      if (test_mode) { brouillons.push({ ...b, ...trace, id: numero++ }); return; }
      Object.assign(b, trace);
      const x = exiger(b.osm_id);
      evenement(b.osm_id, quand, "email", x.status === "a_contacter" ? "email_envoye" : "relance_envoyee");
      Object.assign(x, { email_sent_at: quand, last_contact_at: quand, status: x.status === "a_contacter" ? "contacte" : x.status, relance: jour(reglages.emails.rappel_jours) });
    },
  }], (t) => { t.result = { sent, failed: [], excluded: c.excluded, uncertain: [], test_mode }; });
}

// ---------------------------------------------------------------- Suivi et tableau de bord

function noterResultat({ osm_id, canal, resultat, relance, rdv_at }: P) {
  const c = exiger(osm_id);
  if (resultat === "a_rappeler" && !relance) throw refus("Choisissez la date du rappel.");
  if (resultat === "rendez_vous" && !rdv_at) throw refus("Choisissez la date du rendez-vous.");
  const trace = suiviDe(c), quand = maintenant(), i = evenement(osm_id, quand, canal, resultat);
  avant.set(i.id, trace);
  c.last_contact_at = quand;
  if (c.status !== "ne_pas_contacter") {
    if (resultat === "ne_plus_contacter") c.status = "ne_pas_contacter";
    else if (c.status !== "client") {
      if (resultat === "pas_interesse") c.status = "pas_interesse";
      else if (resultat === "rendez_vous" || resultat === "interesse") c.status = "interesse";
      else if (c.status === "a_contacter") c.status = "contacte";
      else if (resultat === "a_rappeler" && (c.status === "contacte" || c.status === "pas_interesse")) c.status = "relance";
    }
  }
  if (resultat === "pas_de_reponse") c.relance = relance || joursOuvres(2);
  if (resultat === "interesse") c.relance = relance || joursOuvres(3);
  if (resultat === "a_rappeler") c.relance = relance;
  if (resultat === "rendez_vous") Object.assign(c, { rdv_at, relance: String(rdv_at).slice(0, 10) });
  if (c.status === "pas_interesse" || c.status === "ne_pas_contacter") c.relance = null;
  if (resultat === "ne_plus_contacter" && c.email) exclure(c.email, "Ne plus contacter");
  return { id: i.id, commerce: detail(osm_id) };
}
function exclure(email: string, raison = "Demande reçue") {
  const e = email.toLowerCase();
  if (!exclusions.some((x) => x.email === e)) exclusions.unshift({ email: e, raison, ajoutee_le: maintenant() });
}

function contacts(depuis: string, jusque: string): T.Contacts {
  const vus = interactions.filter((i) => !i.annulee && i.at >= depuis && i.at < jusque), n = (f: (i: T.Interaction) => boolean) => vus.filter(f).length;
  const rendez_vous = n((i) => i.resultat === "rendez_vous");
  return { rendez_vous, appels: n((i) => i.canal === "appel"), visites: n((i) => i.canal === "visite"), emails: n((i) => i.canal === "email"), contacts_par_rdv: rendez_vous ? Math.round((vus.length / rendez_vous) * 10) / 10 : null };
}
const relancesDues = () => [...commerces.values()].filter((c) => !c.gone && c.relance && c.relance <= jour(0) && !FERMES.includes(c.status));

function tableau({ jours = 30 }: P): T.Tableau {
  const actifs = [...commerces.values()].filter((c) => !c.gone && !c.is_chain), dues = relancesDues();
  const touche = (c: Commerce) => c.status !== "a_contacter" || c.last_contact_at !== null;
  const n = (liste: Commerce[], f: (c: Commerce) => boolean) => liste.filter(f).length;
  return {
    jours, periode: contacts(jours ? jour(1 - jours) : "", "9"), precedente: jours ? contacts(jour(1 - 2 * jours), jour(1 - jours)) : null,
    prochains: actifs.filter((c) => c.rdv_at && c.rdv_at >= maintenant()).sort((a, b) => a.rdv_at!.localeCompare(b.rdv_at!)).slice(0, 10).map((c) => ({ osm_id: c.osm_id, name: c.name, rdv_at: c.rdv_at! })),
    relances: dues.length, relances_en_retard: dues.filter((c) => c.relance! < jour(0)).length,
    statuses: Object.fromEntries(compter(actifs.map((c) => c.status))), states: Object.fromEntries(compter(actifs.map((c) => c.site_state ?? NON_ANALYSE))),
    potentials: Object.fromEntries(compter(actifs.map(potentiel))),
    categories: compter(actifs.map((c) => c.category_group)).map(([cle, commerces]) => {
      const x = actifs.filter((c) => c.category_group === cle);
      return { nom: nomGroupe(cle), commerces, sans_site: n(x, sansSite), fiches: n(x, touche), interesses: n(x, (c) => c.status === "interesse"), clients: n(x, (c) => c.status === "client") };
    }),
    assigned: compter(actifs.map((c) => c.assigned)).map(([nom, fiches]) => {
      const x = actifs.filter((c) => c.assigned === nom);
      return { nom, fiches, contactees: n(x, touche), interesses: n(x, (c) => c.status === "interesse"), clients: n(x, (c) => c.status === "client") };
    }),
    in_notion: n(actifs, (c) => c.notion_page_id !== null), last_sync: synchro?.le ?? null,
  };
}

// ---------------------------------------------------------------- Notion

const COLONNES: [string, string][] = [["Nom", "title"], ["ID OSM", "rich_text"], ["Catégorie", "select"], ["Adresse", "rich_text"], ["Téléphone", "phone_number"], ["Email", "email"], ["Site", "url"], ["État du site", "select"], ["Score", "number"], ["Priorité", "number"], ["Raison priorité", "rich_text"], ["Problèmes", "rich_text"], ["Lien OSM", "url"], ["Dernière analyse", "date"], ["Statut", "status"], ["Assigné à", "people"], ["Relance", "date"], ["Potentiel", "select"], ["Note", "rich_text"]];
let aAjouter = ["Rendez-vous"];

function notionEtat(): T.NotionEtat {
  if (!notionPret()) throw refus("Connectez Notion dans les Réglages.", "notion_a_configurer");
  return {
    bot: "Prospection", database_title: "Prospection Atelier Verso", database_url: "https://www.notion.so/00000000000000000000000000000000", message: "Connexion réussie.",
    colonnes: [...COLONNES, ...(aAjouter.length ? [] : [["Rendez-vous", "date"]])].map(([nom, type], i) => ({
      nom: nom!, id: `c${i}`, type: type!, options: nom === "Statut" ? Object.values(reglages.statuts) : nom === "État du site" ? Object.values(ETAT) : nom === "Potentiel" ? Object.keys(RANGS) : [],
    })),
    manquantes: aAjouter.filter((n) => !reglages.notion.colonnes_refusees.includes(n)), mauvais_types: [], roles_absents: [], libelles_inconnus: [], envoi_bloque: null,
  };
}
function synchroniser({ filtres }: P): number {
  if (!notionPret()) throw refus("Indiquez dans les Réglages votre base Notion, ou la page où en créer une.", "notion_a_configurer");
  const liste = filtrer(filtres ?? { hide_dnc: false });
  return demarrer("sync", "Synchronisation avec Notion", [
    { phase: "Lecture de Notion", message: "Lecture de Notion", total: 0, duree: 800 },
    { phase: "Envoi vers Notion", message: "Envoi vers Notion", total: liste.length, duree: 3500, dire: liste.length > 200 ? undefined : (i) => `${liste[i]!.name} : à jour` },
  ], (t) => {
    const nouvelles = liste.filter((c) => !c.notion_page_id);
    for (const c of nouvelles) c.notion_page_id = `page-${c.osm_id.slice(5)}`;
    aAjouter = [];
    synchro = { le: maintenant(), bilan: bilanNotion(nouvelles.length, Math.min(4, liste.length - nouvelles.length)) };
    t.result = { ...synchro.bilan };
  });
}

// ---------------------------------------------------------------- Commandes

function etatGeneral(): T.EtatGeneral {
  const enAttente = attente();
  return {
    version: "2.0.0", count: commerces.size, pending: enAttente.length, pending_by_zone: compter(enAttente.flatMap((c) => c.zones)), last_zone: recherches[0]?.zone ?? null,
    searches: recherches.slice(0, 10), job: tache, notion_pret: notionPret(), claude_pret: claudePret(), a_plusieurs: reglages.a_plusieurs, ville: reglages.ville,
    statuts: reglages.statuts, assistant: reglages.assistant, relances: relancesDues().length, brouillons: brouillons.filter((b) => b.status === "brouillon").length,
    envois_incertains: brouillons.filter((b) => b.status === "incertain").length,
  };
}
const JOURS = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const hebdo = (): T.EtatHebdo => {
  const h = reglages.hebdo;
  return {
    ...h, due: false, zones_connues: [...new Set(recherches.map((r) => r.zone))],
    etat: !h.actif ? "désactivée" : !h.zones.length ? "aucune zone suivie" : `chaque ${JOURS[h.jour] ?? "lundi"} à ${h.heure} h ${deux(h.minute)}, quand l’app est ouverte`,
  };
};
const SERVICES: Record<T.Service, () => string> = {
  notion: () => `Connexion réussie : base « ${notionEtat().database_title} ».`,
  anthropic: () => { if (!claudePret()) throw refus("Ajoutez d’abord votre clé."); return "Connexion réussie : la clé fonctionne."; },
  smtp: () => { if (cles.smtp === "absent") throw refus("Ajoutez d’abord le mot de passe d’application."); return "Connexion réussie : le serveur accepte votre compte."; },
  overpass: () => { if (cles.overpass === "absent") throw refus("Ajoutez d’abord l’adresse de votre serveur."); return "Le serveur répond."; },
  nominatim: () => "Le serveur répond.", tuiles: () => "Le serveur répond.", geofabrik: () => "Le serveur répond.",
};
/** Relit le site d'un commerce : une adresse nouvelle reçoit un score moyen, toujours le même. */
function analyser(c: Commerce) {
  if (!c.website) throw refus("Ce commerce n’a pas de site à analyser.");
  if (!c.site_state || c.site_state === ETAT.nt) Object.assign(c, { site_state: "Faible", score: 54, base: "Moyen", problems: [probleme("Pas adapté au mobile")] });
  c.analyzed_at = maintenant();
}

const COMMANDES: Record<string, Commande> = {
  // Vie de l'app
  etat: etatGeneral,
  tache: () => tache,
  annuler_tache: () => { if (tache?.status === "running") tache.cancelling = true; return tache; },
  avertissements: () => (etat === "erreur" ? ["La sauvegarde de cette nuit a échoué : le disque est plein."] : []),
  diagnostic: async () => {
    await pause(900);
    return [`Prospection Commerces 2.0.0, version simulée`, `Base locale : ${commerces.size} commerces, intègre`, `Régions : ${regions.map((r) => r.nom).join(", ") || "aucune"}`,
      `Notion : ${notionPret() ? "connecté" : "non connecté"}`, `Clé Anthropic : ${claudePret() ? "enregistrée" : "absente"}`, `Serveur d’envoi : ${reglages.emails.hote || "non réglé"}`].join("\n");
  },
  qui_recoit_quoi: (): T.Destinataire[] => [
    { qui: "Nominatim (OpenStreetMap)", quand: "Vous cherchez un nouveau lieu", quoi: "Le lieu et votre contact", actif: true },
    { qui: "Fond de carte (OpenStreetMap)", quand: "Vous affichez la carte", quoi: "La partie de la carte affichée", actif: true },
    { qui: "Geofabrik", quand: "Vous téléchargez une région", quoi: "La région", actif: true },
    { qui: "Sites des commerces", quand: "L’app analyse un site", quoi: "Le nom et la version de l’app", actif: true },
    { qui: "Sites essayés", quand: "L’app cherche le site d’un commerce qui n’en a pas", quoi: "Le nom et la version de l’app", actif: reglages.analyse.chercher_sites },
    { qui: "Notion", quand: "Vous synchronisez", quoi: "Vos commerces et leur suivi, dans votre compte", actif: notionPret() },
    { qui: "Anthropic (Claude)", quand: "Vous préparez des emails", quoi: "Le nom du commerce, sa catégorie, sa ville et les constats", actif: claudePret() },
    { qui: "Votre serveur d’emails", quand: "Vous envoyez", quoi: "Les emails", actif: cles.smtp !== "absent" },
    { qui: "Votre serveur Overpass", quand: "Vous cherchez des commerces", quoi: "La zone", actif: cles.overpass !== "absent" },
    { qui: "Google PageSpeed", quand: "Vous mesurez la vitesse d’un site", quoi: "L’adresse du site", actif: cles.pagespeed !== "absent" },
    { qui: "Page des versions (GitHub)", quand: "Vous cherchez une mise à jour", quoi: "Rien de plus que votre demande", actif: true },
  ],
  tout_effacer: ({ confirmation }) => {
    if (confirmation !== "EFFACER") throw refus("Tapez EFFACER pour tout supprimer.");
    commerces.clear();
    for (const l of [interactions, brouillons, recherches, exclusions]) l.length = 0;
    [jeux, regions, synchro] = [[], [], null];
    for (const cle of Object.keys(cles) as T.NomCle[]) cles[cle] = "absent";
    reglages.assistant = { termine: false, etape: 0 };
  },
  quitter: () => {}, rester: () => {},
  ouvrir_lien: ({ url }) => { console.info(`Lien ouvert dans l’app : ${url}`); },
  enregistrer_fichier: ({ nom }) => `C:\\Exemple\\Documents\\${nom}`,
  chercher_mise_a_jour: async (): Promise<T.MiseAJour> => { await pause(700); return { installee: "2.0.0", disponible: "2.1.0", nouveautes: "Carte plus rapide, export CSV avec les notes." }; },
  installer_mise_a_jour: async () => { await pause(900); throw refus("La version simulée ne s’installe pas.", "service"); },

  // Recherche
  types: () => TYPES,
  situer: async (p) => { await pause(250); return situer(p); },
  choisir_lieu: ({ texte, rang }) => situer({ texte })[rang] ?? (() => { throw refus("Ce lieu n’est plus proposé."); })(),
  regions_necessaires: ({ criteres: c }) => { valider(c); return regions.length ? [] : [REGION]; },
  apercu: ({ criteres: c, telecharger }) => {
    valider(c);
    let avantTout: Etape[] = [], manque: unknown;
    try { avantTout = etapesRegion(telecharger); } catch (e) { manque = e; }
    return demarrer("preview", `Aperçu : ${nomZone(c)}`, [...avantTout, { phase: "overpass", message: "Comptage des commerces", total: 0, duree: manque ? 200 : 900 }], (t) => {
      if (manque) throw manque;
      garderRegion();
      t.result = { ...calculerApercu(c) };
    });
  },
  chercher: ({ criteres: c, telecharger }) => chercher(c, telecharger),
  analyser_en_attente: ({ zone }) => {
    const liste = attente().filter((c) => !zone || c.zones.includes(zone));
    if (!liste.length) throw refus("Aucun site n’attend d’analyse.");
    return demarrer("pending", "Analyse des sites en attente", [{ phase: "analyse", total: liste.length, duree: 4000, faire: (i) => analyser(liste[i]!), dire: (i) => `${liste[i]!.name} : analysé` }], (t) => { t.result = { analysed: liste.length }; });
  },
  interrompues: () => [],
  regions: () => regions,
  telecharger_region: ({ region }) => demarrer("region", `Région : ${REGION.nom}`, [{ phase: "region", message: `Téléchargement de ${REGION.nom}`, total: REGION.octets!, duree: 3500 }, { phase: "lecture", message: "Lecture de la région", total: 0, duree: 900 }], (t) => {
    regions = [{ id: region, nom: regions.find((r) => r.id === region)?.nom ?? REGION.nom, telechargee_le: maintenant(), donnees_du: jour(-1), commerces: 84_216, vieille: false }, ...regions.filter((r) => r.id !== region)];
    t.result = { commerces: 84_216 };
  }),
  supprimer_region: ({ region }) => (regions = regions.filter((r) => r.id !== region)),
  hebdo,
  lancer_hebdo: () => {
    const { zones } = reglages.hebdo;
    if (!zones.length) throw refus("Ajoutez au moins une zone suivie.");
    return demarrer("weekly", `Mise à jour de ${accord(zones.length, "zone")}`, [{ phase: "analyse", message: "Lecture des zones suivies", total: zones.length, duree: 3000, dire: (i) => `${zones[i]} : à jour` }], (t) => {
      reglages.hebdo.dernier_passage = maintenant();
      t.result = { zones, errors: [] };
    });
  },

  // Résultats
  commerces: page,
  points: ({ filtres }): T.Point[] => filtrer(filtres).map((c) => [c.osm_id, c.lat, c.lon, c.site_state, potentiel(c), c.name]),
  facettes,
  commerce: ({ osm_id }) => detail(osm_id),
  export_csv: csv,
  tournee,
  constat: ({ osm_id }): T.Constat => {
    const c = exiger(osm_id), dits = constats(c), rien = situation(c) === "verifie_sans_site";
    if (!dits.length && !rien) throw refus("Rien de sûr à écrire sur ce commerce pour l’instant.");
    return {
      commerce: c.name, adresse: adresseDe(c), date: jour(0), site: c.website, constats: rien ? ["Nous n’avons pas trouvé de site à votre nom."] : dits, offre: offre(c), nom: reglages.nom,
      entreprise: reglages.entreprise, contacts: [reglages.telephone, reglages.emails.adresse, reglages.site].filter(Boolean), source: "Données © les contributeurs d’OpenStreetMap",
    };
  },
  filtres_enregistres: () => jeux,
  enregistrer_filtres: ({ nom, filtres }) => (jeux = [...jeux.filter((j) => j.name !== nom), { name: nom, params: filtres, saved_at: maintenant() }]),
  supprimer_filtres: ({ nom }) => (jeux = jeux.filter((j) => j.name !== nom)),

  // Site d'un commerce
  analyser: async ({ osm_id }) => { await pause(800); analyser(exiger(osm_id)); return detail(osm_id); },
  changer_site: async ({ osm_id, adresse: a }) => {
    if (!/^(https?:\/\/)?[^\s/]+\.[a-z]{2,}/i.test(a)) throw refus("Cette adresse de site n’est pas valide.");
    await pause(800);
    const c = exiger(osm_id);
    Object.assign(c, { website: /^https?:/.test(a) ? a : `https://${a}`, site_possible: "", verifie_le: null, site_state: null });
    analyser(c);
    return detail(osm_id);
  },
  verifier_sans_site: ({ osm_id }) => { const c = exiger(osm_id); Object.assign(c, { verifie_le: jour(0), site_possible: "", base: c.phone ? "Fort" : "Moyen" }); return detail(osm_id); },
  repondre_site_possible: async ({ osm_id, oui }) => {
    const c = exiger(osm_id), site = c.site_possible;
    c.site_possible = "";
    if (oui) { await pause(600); Object.assign(c, { website: site, site_state: null }); analyser(c); }
    return detail(osm_id);
  },
  mesurer_vitesse: async ({ osm_id }) => {
    const c = exiger(osm_id);
    if (cles.pagespeed === "absent") throw refus("Ajoutez une clé PageSpeed dans les Réglages pour mesurer la vitesse.");
    await pause(1500);
    c.pagespeed = { url: c.website, mesuree_le: maintenant(), note: c.score ?? 50, affichage_s: 4.2 };
    return detail(osm_id);
  },

  // Suivi
  modifier_suivi: ({ osm_id, changements: x }) => {
    const c = exiger(osm_id);
    for (const cle of ["note", "contact_name", "assigned"] as const) if (x[cle] !== undefined) c[cle] = String(x[cle] ?? "").trim();
    for (const cle of ["relance", "rdv_at"] as const) if (x[cle] !== undefined) c[cle] = x[cle] || null;
    if (x.potential !== undefined) c.choisi = x.potential || null;
    if (x.status) { c.status = x.status; if (["pas_interesse", "ne_pas_contacter"].includes(x.status)) c.relance = null; }
    return detail(osm_id);
  },
  noter_resultat: noterResultat,
  annuler_resultat: ({ id }) => {
    const i = interactions.find((x) => x.id === id);
    if (!i || i.annulee) throw refus("Ce résultat est déjà annulé.");
    i.annulee = true;
    Object.assign(exiger(i.osm_id), avant.get(id));
    return detail(i.osm_id);
  },
  tableau,
  exclusions: () => exclusions,
  exclure: ({ email }) => {
    const adresses = String(email).split(/[\s,;<>]+/).filter((t) => t.includes("@"));
    if (!adresses.length) throw refus("Collez au moins une adresse email.");
    const fausse = adresses.find((t) => !/^[^@]+@[^@]+\.[a-z]{2,}$/i.test(t));
    if (fausse) throw refus(`« ${fausse} » n’est pas une adresse email.`);
    for (const a of adresses) exclure(a);
    return exclusions;
  },
  retirer_exclusion: ({ email }) => {
    const i = exclusions.findIndex((x) => x.email === String(email).toLowerCase());
    if (i >= 0) exclusions.splice(i, 1);
    return exclusions;
  },

  // Emails
  emails_choix: (s) => { const { liste: _, ...choix } = choisirEmails(s); return choix; },
  emails_preparer: (s) => {
    const { liste, estimation } = choisirEmails(s), lot = numero++;
    if (!liste.length) throw refus("Aucun commerce ne peut recevoir d’email avec ce choix.");
    if (estimation.origine === "claude" && !claudePret()) throw refus("Ajoutez votre clé Anthropic, ou partez de votre modèle.");
    return demarrer("emails", `Rédaction de ${accord(liste.length, "email")}`, [{
      phase: "redaction", message: "Rédaction des brouillons", total: liste.length, duree: Math.min(8000, 700 * liste.length),
      faire: (i) => void rediger(liste[i]!, estimation.origine, lot), dire: (i) => `${liste[i]!.name} : brouillon prêt`,
    }], (t) => { t.result = { origine: estimation.origine, batch: lot, drafts: liste.length, errors: [], cost_usd: estimation.usd }; });
  },
  emails_brouillons: () => ({ drafts: brouillons.filter((b) => b.status === "brouillon"), footer: pied() }),
  emails_modifier: ({ id, objet, corps }) => {
    if (!objet.trim() || !corps.trim()) throw refus("L’objet et le texte ne peuvent pas être vides.");
    return Object.assign(brouillon(id), { subject: objet, body: corps, warnings: avertir(objet, corps) });
  },
  emails_regenerer: async ({ id, origine }) => {
    await pause(1100);
    const b = brouillon(id), [subject, body] = texteEmail(exiger(b.osm_id));
    return Object.assign(b, { subject, body, origine: origine ?? b.origine, warnings: avertir(subject, body) });
  },
  emails_retirer: ({ id }) => { brouillon(id).status = "retiré"; },
  emails_verifier: ({ ids }) => controler(ids),
  emails_envoyer: envoyer,
  emails_historique: () => brouillons.filter((b) => b.status === "envoyé" || b.status === "incertain").sort((a, b) => (b.sent_at ?? "").localeCompare(a.sent_at ?? "")),
  emails_trancher: ({ id, parti: oui }) => {
    const b = brouillons.find((x) => x.id === id && x.status === "incertain");
    if (!b) throw refus("Cet envoi est déjà réglé.", "introuvable");
    if (!oui) { Object.assign(b, { status: "brouillon", sent_at: null, sent_to: null, sent_from: null, sent_text: null, error: "" }); return; }
    Object.assign(b, { status: "envoyé", error: "" });
    if (parti(b.osm_id)) Object.assign(exiger(b.osm_id), { email_sent_at: b.sent_at, last_contact_at: b.sent_at });
  },
  emails_essai: async () => {
    await pause(1200);
    if (!reglages.emails.hote || cles.smtp === "absent") throw refus("Indiquez le serveur d’envoi et le mot de passe d’application.");
    return `Email de test envoyé à ${reglages.emails.adresse_test || reglages.emails.adresse}.`;
  },
  pied_email: pied,

  // Notion
  notion_resume: (): T.NotionResume => {
    const fiches = [...commerces.values()].filter((c) => c.notion_page_id).length;
    return { pret: notionPret(), fiches, en_attente: commerces.size - fiches, lu_le: synchro?.le ?? null };
  },
  notion_etat: async () => { await pause(300); return notionEtat(); },
  notion_colonnes: () => { const n = notionEtat().manquantes; aAjouter = []; return n; },
  notion_refuser_colonnes: ({ noms }) => { reglages.notion.colonnes_refusees = [...new Set([...reglages.notion.colonnes_refusees, ...noms])]; },
  synchroniser,

  // Réglages
  reglages: vueReglages,
  enregistrer_reglages: ({ changements, confirmation }) => {
    if (reglages.emails.mode_test && changements.emails?.mode_test === false && confirmation !== "ENVOYER") throw refus("Tapez ENVOYER pour désactiver le mode test.");
    fusionner(reglages, changements);
    return vueReglages();
  },
  enregistrer_cle: ({ cle, valeur }) => {
    if (!String(valeur).trim()) throw refus("Collez la clé avant d’enregistrer.");
    cles[cle as T.NomCle] = "enregistre";
    return vueReglages();
  },
  effacer_cle: ({ cle }) => { cles[cle as T.NomCle] = "absent"; return vueReglages(); },
  tester_service: async ({ service }) => { await pause(900); return SERVICES[service as T.Service](); },
  aide_smtp: ({ hote }) => (/gmail|google/i.test(hote) ? "Gmail demande un mot de passe d’application : il se crée dans la sécurité de votre compte Google, avec la validation en deux étapes activée." : null),
};

/** Ce qui tombe en panne avec `?etat=erreur` : le réseau et la lecture des listes. */
const PANNES: Record<string, string> = {
  situer: "Le service de cartes ne répond pas. Vérifiez votre connexion internet.", regions_necessaires: "Geofabrik ne répond pas. Vérifiez votre connexion internet.",
  commerces: "La base locale ne répond pas. Fermez l’app, puis rouvrez-la.", points: "La base locale ne répond pas. Fermez l’app, puis rouvrez-la.",
  tournee: "La base locale ne répond pas. Fermez l’app, puis rouvrez-la.", tableau: "La base locale ne répond pas. Fermez l’app, puis rouvrez-la.",
  emails_choix: "La base locale ne répond pas. Fermez l’app, puis rouvrez-la.", notion_etat: "Notion refuse le jeton. Créez-en un nouveau dans vos intégrations Notion.",
  tester_service: "Le serveur ne répond pas. Vérifiez votre connexion internet.", emails_essai: "smtp.example.com refuse le mot de passe d’application.",
  chercher_mise_a_jour: "La page des versions ne répond pas. Vérifiez votre connexion internet.",
};

export async function appel(nom: string, parametres: Record<string, unknown> = {}): Promise<unknown> {
  await pause(etat === "erreur" && PANNES[nom] ? 120 : 15);
  if (etat === "erreur" && PANNES[nom]) throw refus(PANNES[nom], "service");
  const commande = COMMANDES[nom];
  if (!commande) throw refus(`Commande inconnue : ${nom}.`, "interne");
  // Comme avec Tauri, rien n'est partagé : tout passe par du JSON.
  return copie(await commande(copie(parametres)));
}

export function ecoute(evenement: string, recevoir: (charge: unknown) => void): void {
  if (evenement === "tache") oreilles.push(recevoir);
}

// Tâches déjà là à l'ouverture.
const depart = criteres(CENTRE_VILLE, { groups: ["restaurants"], max_results: 312 });
if (etat === "encours") {
  chercher(depart, true, 260_000, 74);
  const t = tache as T.Tache | null;
  // Le journal montre ce qui a déjà été fait, une ligne toutes les deux secondes.
  if (t) t.log = [...Array.from({ length: 14 }, (_, i) => `${isoHeure(new Date(Date.now() - (14 - i) * 2000)).slice(11)} ${ligneAnalyse(60 + i)}`)];
} else if (etat === "erreur") {
  tache = { id: numero++, kind: "search", label: `Recherche : ${CENTRE_VILLE}`, status: "error", phase: "overpass", message: panneDe("search"), code: "service", done: 0, total: 0, log: [], log_debut: 0, finie_le: maintenant(), result: {}, elapsed: 31, cancelling: false };
}
