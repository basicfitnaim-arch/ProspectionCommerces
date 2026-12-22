// Parcourt la vraie fenêtre de l'app avec le petit monde simulé, du premier lancement à « Tout effacer ».
// Chaque geste est un clic ou une frappe ; chaque effet est relu dans l'app, dans le Notion simulé ou dans les emails
// reçus par le serveur d'envoi simulé. À la fin, une image par écran remplace celles de docs/rust/captures/.
//
//   sh tests/app/essai.sh
//
// Un écart n'arrête pas le parcours : tout est listé à la fin, et le code de sortie est alors 1.
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { app, attendre, dossier, jusqua, monde } from "./piloter.mjs";

const SORTIE = "docs/rust/captures", LIMITE = 300_000, FENETRE = { largeur: 1380, hauteur: 880 };
const MOI = "camille@atelier.test";
const travail = mkdtempSync(join(tmpdir(), "prospection-parcours-"));
const ecarts = [], fenetres = [];
let etapeEnCours = "", numero = 0, complet = false, f;

const verifier = (vrai, quoi) => {
  console.log(vrai ? "  ok   " : "  ÉCART", quoi);
  if (!vrai) ecarts.push(`${etapeEnCours} : ${quoi}`);
};
async function etape(nom, faire) {
  etapeEnCours = nom;
  console.log(nom);
  try { await faire(); } catch (e) {
    verifier(false, `arrêt : ${e.message}`);
    // Sans l'assistant ou la recherche, rien d'autre ne peut marcher.
    if (["Assistant", "Recherche"].includes(nom)) { await f?.capturer(join(tmpdir(), "prospection-echec-1.png")).catch(() => {}); throw e; }
    const image = join(tmpdir(), `prospection-echec-${ecarts.length}.png`);
    await f?.capturer(image).then(() => console.log("        image :", image), () => {});
    // Une feuille restée ouverte bloquerait la suite.
    await f?.js(`document.querySelectorAll(".sheet.is-open, .popover.is-open").forEach((e) => e.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })))`).catch(() => {});
  }
}
async function capture(nom) {
  // Les entrées en scène sont finies.
  await attendre(700);
  await f.capturer(join(travail, `${String(++numero).padStart(2, "0")}-${nom}.png`), false, LIMITE);
}

const m = await monde(), d = dossier(m);
const demander = async (chemin, corps) => (await fetch(m.url + chemin, corps ? { method: "POST", body: JSON.stringify(corps) } : {})).json();
const recus = () => demander("/essai/emails");
const notion = async (chemin, methode = "GET", corps) => (await fetch(m.notion + chemin, {
  method: methode, body: corps && JSON.stringify(corps),
  headers: { Authorization: `Bearer ${m.notion_cle}`, "Content-Type": "application/json", "Notion-Version": "2026-03-11" },
})).json();

const ouvrir = async () => {
  f = await app(m, d.chemin, FENETRE);
  fenetres.push(f);
  await jusqua(() => f.js("!!window.__TAURI__ && !!document.querySelector('.scene, .sidebar')"), "page prête");
  // Le thème du poste ne change pas les images.
  await f.envoyer("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: "light" }] });
  // Aucune vraie impression.
  await f.js("window.print = () => { window.imprime = document.body.innerText; }");
};
const aller = async (libelle) => { await f.clic(libelle, ".sidebar"); await f.attends(libelle, ".page-title"); };
const surEtape = (n) => f.attends(`Étape ${n} sur 6`, ".etape");
const feuille = (texte) => f.attends(texte, ".sheet.is-open");
const lignes = (filtres = {}) => f.commande("commerces", { filtres, debut: 0, limite: 200 });
const tous = async () => (await lignes({ show_gone: true, hide_dnc: false, hide_chains: false })).rows;
const nomme = async (nom) => (await tous()).find((x) => x.name === nom);
const detail = async (nom) => f.commande("commerce", { osm_id: (await nomme(nom)).osm_id });
const reglages = async () => (await f.commande("reglages")).reglages;
const interdits = async () => (await f.commande("exclusions")).map((x) => x.email);
const BASE = { hide_chains: true, hide_dnc: true };
const FICHE = ".fiche:not(.is-closed)", FEUILLE = ".sheet.is-open", BULLE = ".popover.is-open";
/** Cherche un commerce par son nom et ouvre sa fiche. */
async function fiche(nom) {
  if (!(await f.lire(".page-title")).includes("Résultats")) await aller("Résultats");
  await f.ecrire("Rechercher un commerce", nom, ".results-header");
  await jusqua(async () => (await f.lire("tbody tr[aria-rowindex] .cell-name")).startsWith(nom), `${nom} dans la liste`);
  await f.clic(nom, "tbody");
  await f.attends(nom, `${FICHE} .fiche-name`);
}

try {
  await ouvrir();

  await etape("Assistant", async () => {
    await surEtape(1);
    await f.ecrire("Votre nom", "Camille Essai");
    await f.ecrire("Entreprise", "Atelier Essai");
    await f.ecrire("Votre activité en une phrase", "Je crée des sites pour les commerces du quartier.");
    await f.ecrire("Téléphone", "04 00 00 00 01");
    await f.ecrire("Adresse postale", "1 rue de l'Essai, 69000 Lyon");
    verifier((await f.lire(".signature")).includes("Camille Essai Atelier Essai 04 00 00 00 01"), "la signature se compose pendant la saisie");
    await capture("assistant-identite");
    await f.clic("Continuer");
    await surEtape(2);
    await f.clic("Continuer");
    await f.attends("Indiquez votre ville.", ".etape");
    await f.ecrire("Ville", "Lyon");
    await f.ecrire("Contact pour OpenStreetMap", MOI);
    await capture("assistant-ville");
    await f.clic("Continuer");
    await surEtape(3);
    f.croix();
    await f.arretee();
    await ouvrir();
    await surEtape(3);
    const r = await reglages();
    verifier(r.nom === "Camille Essai" && r.ville === "Lyon", "fermée à l'étape 3, elle rouvre à l'étape 3 avec les réponses");
    await f.ecrire("Commerce sans site", "Je crée votre premier site.");
    await f.ecrire("Site cassé", "Je remets votre site en état.");
    await f.ecrire("Site faible", "Je refais votre site pour les téléphones.");
    await f.ecrire("Site correct", "J'entretiens votre site.");
    await capture("assistant-offres");
    await f.clic("Continuer");
    await surEtape(4);
    await capture("assistant-claude");
    await f.clic("Plus tard");
    await surEtape(5);
    await f.ecrire("Adresse d'envoi", MOI);
    await f.ecrire("Serveur SMTP", m.smtp_hote);
    await f.ecrire("Mot de passe", "mauvais");
    await f.clic("Tester et continuer");
    const refus = await jusqua(() => f.lire(".etape .error-text"), "refus du serveur");
    verifier(await f.peut("Continuer quand même"), `un mot de passe refusé se lit et n'empêche pas de continuer (${refus})`);
    await f.clic("Remplacer");
    await f.ecrire("Mot de passe", m.smtp_mot_de_passe);
    await capture("assistant-emails");
    await f.clic("Tester et continuer");
    await surEtape(6);
    await capture("assistant-notion");
    verifier((await recus()).length === 0, "le test de connexion n'envoie aucun email");
    await f.clic("Plus tard");
    await f.attends("Recherche", ".page-title");
    const fin = await reglages();
    verifier(fin.assistant.termine && fin.offres.casse.includes("remets") && fin.emails.hote === m.smtp_hote && fin.emails.mode_test, "réglages gardés, mode test actif");
  });

  await etape("Écrans vides", async () => {
    await aller("Résultats");
    await f.attends("Aucun commerce pour l'instant");
    await capture("resultats-vides");
    await aller("Tableau de bord");
    await f.attends("Rien à mesurer");
    await aller("Notion");
    await f.attends("Notion n'est pas connecté");
    await aller("Emails");
    await f.attends("Aucun commerce à contacter");
  });

  await etape("Recherche", async () => {
    await aller("Recherche");
    verifier((await f.valeur("Ville", ".page")) === "Lyon", "la ville de l'assistant est proposée");
    await f.ecrire("Ville", "Nulle part", ".page");
    await f.clic("Vérifier sur la carte");
    await jusqua(() => f.lire(".q .error-text"), "lieu introuvable");
    await f.ecrire("Ville", "Saint-Martin", ".page");
    await f.clic("Vérifier sur la carte");
    await f.attends("Saint-Martin, Rhône");
    await f.clic("Ce n'est pas le bon endroit ?");
    await f.clic("Choisir ce lieu");
    await f.attends("Saint-Martin, Ain, France", ".q > .q-body > .hint");
    await f.ecrire("Ville", "Lyon", ".page");
    await f.clic("Vérifier sur la carte");
    await f.attends("La Colline, Lyon");
    await f.voir(".mini-map .leaflet-container");
    verifier(!(await f.peut("Voir l'aperçu")), "pas d'aperçu sans type coché");
    for (const g of await f.commande("types")) await f.cocher(`Tous les types : ${g.label}`, true);
    await capture("recherche");
    await f.clic("Voir l'aperçu");
    await feuille("Télécharger la région ?");
    await feuille("Rhône-Alpes");
    verifier((await f.commande("regions")).length === 0, "rien n'est téléchargé avant l'accord");
    await capture("recherche-region");
    await f.clic("Télécharger", FEUILLE);
    await f.attends("Données d'OpenStreetMap", ".aside", 60000);
    const apercu = (await f.commande("tache")).result;
    verifier((await f.lire(".aside .big")).startsWith(`${apercu.kept} commerces gardés`), `l'aperçu annonce ${apercu.kept} commerces`);
    verifier((await lignes()).total === 0, "l'aperçu n'ajoute aucun commerce");
    await capture("recherche-apercu");
    await f.clic("Lancer la recherche");
    await f.attends("Recherche en cours", ".aside");
    await capture("recherche-en-cours");
    const t = await f.finDeTache();
    verifier(t.status === "done" && t.result.found === apercu.kept && (await tous()).length === apercu.kept, `recherche finie : ${t.result.found} commerces gardés, comme annoncé`);
    await attendre(500);
    const voir = await f.peut("Voir les résultats", ".aside");
    verifier(voir && (await f.lire(".aside")).includes("Recherche terminée"), "la fin de la recherche s'affiche, avec « Voir les résultats »");
    await capture("recherche-terminee");
    if (voir) await f.clic("Voir les résultats", ".aside"); else await aller("Résultats");
    await f.attends("Résultats", ".page-title");
  });

  await etape("Résultats et filtres", async () => {
    await f.clic("Tous", ".scopes");
    await f.attends(`${(await lignes(BASE)).total} commerces sur`, ".results-header");
    await capture("resultats");
    await f.clic("Sans site", ".scopes");
    await f.attends(`${(await lignes({ ...BASE, states: ["Site non trouvé (à vérifier)"] })).total} commerces sur`, ".results-header");
    const forts = await lignes({ ...BASE, potentials: ["Fort"] });
    await f.clic("Fort potentiel", ".scopes");
    await f.attends(`${forts.total} commerces sur`, ".results-header");
    verifier(forts.rows.every((x) => ["Cassé", "Faible"].includes(x.site_state) || x.social), "fort potentiel : un site cassé, faible, ou seulement une page sociale");
    await f.clic("Filtres", ".results-header");
    await f.voir(BULLE);
    await f.cocher("Fort", false, BULLE);
    await f.cocher("Cassé", true, BULLE);
    await f.cocher("Avec un téléphone", true, BULLE);
    await capture("resultats-filtres");
    await f.clic("Appliquer", BULLE);
    const voulus = { ...BASE, states: ["Cassé"], phone: true }, casses = await lignes(voulus);
    await f.attends(`${casses.total} commerce`, ".results-header");
    verifier(casses.total > 0 && casses.rows.every((x) => x.phone && x.site_state === "Cassé"), `filtre « Cassé, avec un téléphone » : ${casses.total}`);
    await f.clic("Enregistrer ce filtre");
    await f.ecrire("Nom du filtre", "Cassés à appeler", FEUILLE);
    await f.clic("Enregistrer le filtre", FEUILLE);
    await f.attends("Cassés à appeler", ".scopes");
    verifier((await f.commande("filtres_enregistres")).some((x) => x.name === "Cassés à appeler" && x.params.phone), "le filtre est enregistré");
    verifier(JSON.stringify(await f.commande("export_csv", { filtres: voulus })).includes(casses.rows[0].name), "l'export CSV suit les filtres");
    await f.clic("Tous", ".scopes");
    await f.clic("Nom", "thead");
    await attendre(400);
    const noms = await f.js(`__p.dans("tbody tr[aria-rowindex] .cell-name").slice(0, 12).map((e) => e.innerText)`);
    verifier(noms.join() === [...noms].sort((a, b) => a.localeCompare(b, "fr", { sensitivity: "base" })).join(), "tri par nom");
    await f.clic("Tous", ".scopes");
  });

  await etape("Fiche : site", async () => {
    await fiche("Boulangerie Marchetti");
    verifier((await f.lire(FICHE)).includes("Cherchez sur le web avant d'en parler"), "un site inconnu est à vérifier avant d'en parler");
    const avant = await detail("Boulangerie Marchetti");
    verifier(!/pas de site/i.test(avant.fiche.constat), `la fiche d'appel n'affirme pas l'absence de site (« ${avant.fiche.constat} »)`);
    await capture("fiche-site-a-verifier");
    await f.clic("Confirmer : pas de site", FICHE);
    await f.attends("Vérifié le", FICHE);
    const b = await detail("Boulangerie Marchetti");
    verifier(b.situation === "verifie_sans_site" && b.potential === "Fort", "« Pas de site » confirmé : potentiel fort");
    const infobulle = await f.js(`document.querySelector("tr.is-selected td:nth-child(7)").title`);
    verifier(infobulle === b.potential_reason, `l'infobulle du potentiel suit la fiche (« ${infobulle} », attendu « ${b.potential_reason} »)`);
    await capture("fiche-sans-site");

    await fiche("Café du Pont");
    await f.clic("Ajouter son site", FICHE);
    await feuille("Ajouter le site");
    await f.ecrire("Adresse du site", "optique-lumiere.test", FEUILLE);
    await f.clic("Enregistrer le site", FEUILLE);
    await f.attends("Analysé le", FICHE);
    const c = await detail("Café du Pont");
    verifier(c.website.includes("optique-lumiere.test") && c.site_state !== null, `site ajouté et analysé : ${c.site_state}`);
    await capture("fiche-site-ajoute");

    await fiche("Le Bistrot d'Anna");
    await f.attends("Site possible", FICHE);
    await capture("fiche-site-possible");
    await f.clic("Ce n'est pas lui", FICHE);
    await f.attends("Site écarté", ".toast-zone");
    verifier(!(await detail("Le Bistrot d'Anna")).site_possible, "site possible écarté");
  });

  await etape("Fiche : suivi", async () => {
    const nom = "Pizzeria Fontana";
    await fiche(nom);
    const depart = await detail(nom);
    verifier(depart.site_state === "Cassé", `constat d'un site cassé : ${depart.fiche.constat}`);
    await f.ecrire("Statut", "interesse", FICHE);
    await jusqua(async () => (await detail(nom)).status === "interesse", "statut enregistré");
    await f.attends("Intéressé", "tr.is-selected");
    await f.ecrire("Note", "Rappeler après 14 h", FICHE);
    await jusqua(async () => (await detail(nom)).note === "Rappeler après 14 h", "note enregistrée");
    await f.clic("Rendez-vous pris", FICHE);
    await f.voir(BULLE);
    await f.ecrire("Jour du rendez-vous", "2027-01-08", BULLE);
    await f.ecrire("Heure", "10:30", BULLE);
    await capture("fiche-rendez-vous");
    await f.clic("Noter le rendez-vous", BULLE);
    await jusqua(async () => (await detail(nom)).rdv_at?.startsWith("2027-01-08T10:30"), "rendez-vous noté");
    await f.attends("Rendez-vous", `${FICHE} .avis`);
    await f.clic("Annuler : Rendez-vous pris", FICHE);
    await f.attends("Annulé", FICHE);
    const apres = await detail(nom);
    verifier(!apres.rdv_at && apres.status === "interesse" && apres.note === "Rappeler après 14 h", `rendez-vous annulé : statut d'avant rendu (${apres.status}), note gardée`);

    await fiche("Garage Delmas");
    await f.clic("Imprimer le constat", FICHE);
    await jusqua(() => f.js("window.imprime"), "impression demandée");
    verifier((await f.js("window.imprime")).includes("Garage Delmas"), "le constat s'imprime");
    await f.js(`dispatchEvent(new Event("afterprint"))`);
    await f.clic("Visite", FICHE);
    await f.clic("Rendez-vous pris", FICHE);
    await f.voir(BULLE);
    await f.ecrire("Jour du rendez-vous", "2027-01-12", BULLE);
    await f.clic("Noter le rendez-vous", BULLE);
    await jusqua(async () => (await detail("Garage Delmas")).rdv_at, "deuxième rendez-vous");

    const hotel = "Hôtel des Voyageurs", { email } = await detail(hotel);
    await fiche(hotel);
    await f.ecrire("Statut", "ne_pas_contacter", FICHE);
    await feuille("Ne plus contacter ce commerce ?");
    await f.clic("Ne plus contacter", FEUILLE);
    await jusqua(async () => (await detail(hotel)).status === "ne_pas_contacter", "statut « Ne pas contacter »");
    if (email) verifier((await interdits()).includes(email), "« Ne pas contacter » exclut aussi l'adresse email");
    await f.ecrire("Statut", "a_contacter", FICHE);
    await jusqua(async () => (await detail(hotel)).status === "a_contacter", "retour à « À contacter »");
    verifier(!(await detail(hotel)).exclu, "« Vous pourrez revenir en arrière » : l'adresse n'est plus exclue après le retour");
  });

  await etape("Fiche : d'un commerce à l'autre", async () => {
    const noter = (cle) => f.js(`(() => { const b = __p.bouton(${JSON.stringify(cle)}, ".fiche:not(.is-closed)"); b.click(); b.click(); })()`);
    const champNote = () => f.js(`__p.champ("Note", ".fiche:not(.is-closed)").value`);
    await aller("Résultats");
    await f.clic("Tous", ".scopes");
    await f.attends(`${(await lignes(BASE)).total} commerces sur`, ".results-header");
    const [a, b, c] = (await lignes(BASE)).rows.filter((x) => x.status === "a_contacter" && !x.note);
    await f.clic(a.name, "tbody");
    await f.attends(a.name, `${FICHE} .fiche-name`);
    await f.js(`__p.champ("Note", ".fiche:not(.is-closed)").focus()`);
    await f.envoyer("Input.insertText", { text: "Fermé le lundi" });
    await f.clic(b.name, "tbody");
    await f.attends(b.name, `${FICHE} .fiche-name`);
    verifier((await champNote()) === "", "la note tapée sur un commerce ne s'affiche pas sur le suivant");
    await jusqua(async () => (await detail(a.name)).note === "Fermé le lundi", "note du premier commerce");
    verifier(!(await detail(b.name)).note, "la note tapée va au bon commerce");
    await f.clic("Visite", FICHE);
    await f.clic(c.name, "tbody");
    await f.attends(c.name, `${FICHE} .fiche-name`);
    const canal = c.phone ? "Appel" : "Visite";
    verifier(await f.js(`__p.bouton(${JSON.stringify(canal)}, ".fiche:not(.is-closed) .segmented:not([aria-label=Potentiel])").getAttribute("aria-pressed") === "true"`), "le choix « Visite » ne reste pas pour les commerces suivants");
    const ordre = (await lignes(BASE)).rows, suivant = ordre[ordre.findIndex((x) => x.osm_id === c.osm_id) + 1].name;
    await noter("Pas intéressé");
    await jusqua(async () => (await detail(c.name)).status === "pas_interesse", "résultat noté");
    verifier((await detail(c.name)).historique.length === 1, "un double clic ne note qu'un contact");
    await attendre(900);
    await f.clic("Commerce suivant", FICHE);
    await f.attends(suivant, `${FICHE} .fiche-name`);
    verifier(true, `« Commerce suivant » continue après un commerce qui change de place (${suivant})`);
    await f.commande("annuler_resultat", { id: (await detail(c.name)).historique[0].id });
    verifier((await detail(c.name)).status === "a_contacter", "résultat annulé");
    await f.ecrire("Rechercher un commerce", "", ".results-header");
    await f.js(`document.querySelector(".results-header input[type=search]").focus()`);
    await f.envoyer("Input.insertText", { text: "le " });
    await attendre(700);
    verifier((await f.js(`document.querySelector(".results-header input[type=search]").value`)) === "le ", "le champ de recherche garde l'espace tapé");
    await f.ecrire("Rechercher un commerce", "", ".results-header");
    await f.clic("Tous", ".scopes");
    await f.clic("Filtres", ".results-header");
    await f.voir(BULLE);
    await attendre(400);
    verifier(await f.js(`document.querySelector(".popover.is-open").getBoundingClientRect().bottom <= innerHeight`), "« Appliquer » tient dans la fenêtre");
    await f.cocher("« Ne pas contacter »", true, BULLE);
    const statut = (status) => f.commande("modifier_suivi", { osm_id: c.osm_id, changements: { status } });
    await statut("ne_pas_contacter");
    const caches = (await lignes(BASE)).total;
    // Les messages passent devant tout, le temps d'être lus.
    await jusqua(async () => !(await f.lire(".toast-zone")), "messages partis");
    await f.clic("Appliquer", BULLE);
    await f.attends(`${caches + 1} commerces sur`, ".results-header");
    verifier(true, "« Montrer aussi » montre les commerces à ne pas contacter");
    await statut("a_contacter");
    verifier(await f.js(`document.activeElement?.innerText.includes("Filtres")`), "le focus revient au bouton Filtres");
    await f.clic("Tous", ".scopes");
  });

  await etape("Carte et tournée", async () => {
    await aller("Résultats");
    await f.clic("Tous", ".scopes");
    await f.clic("Carte", ".results-header");
    await jusqua(() => f.js(`document.querySelectorAll(".cluster, .pin").length > 3`), "commerces sur la carte");
    await attendre(500);
    const places = await f.js(`[...document.querySelectorAll(".cluster")].reduce((n, e) => n + Number(e.innerText), 0) + document.querySelectorAll(".pin").length`);
    const points = (await f.commande("points", { filtres: BASE })).length;
    verifier(places === points, `la carte montre ${places} commerces sur ${points}`);
    verifier(await f.js(`[...document.querySelectorAll(".leaflet-tile")].some((e) => e.naturalWidth > 0)`), "le fond de carte s'affiche");
    await capture("carte");
    await f.clic("Tableau", ".results-header");
    await f.clic("Tournée terrain", ".results-header");
    await f.voir(".stop-num");
    const compter = () => f.js(`document.querySelectorAll(".arret").length`);
    const rue = await f.commande("tournee", { filtres: BASE, tous: false });
    verifier((await compter()) === rue.total && rue.rues.every((r) => r.commerces.every((x) => !x.phone)), `tournée par rue : ${rue.total} commerces sans téléphone`);
    await capture("tournee-par-rue");
    await f.clic("Tous", ".page-header");
    const large = (await f.commande("tournee", { filtres: BASE, tous: true })).rues.reduce((n, r) => n + r.commerces.length, 0);
    await jusqua(async () => (await compter()) === large, "tous les commerces");
    await f.clic("Par trajet");
    await f.attends("Dans l'ordre du trajet");
    await f.attends("à vol d'oiseau", ".page-header");
    await capture("tournee-par-trajet");
    verifier((await f.js(`document.querySelectorAll(".pin-num").length`)) === large, "un numéro sur la carte par arrêt");
    const nom = "Chocolaterie Noyer";
    await f.clic(`Noter la visite : ${nom}`);
    await feuille(nom);
    await f.clic("Rendez-vous pris", FEUILLE);
    await f.voir(BULLE);
    await attendre(400);
    verifier(await f.js(`(() => { const r = document.querySelector(".popover.is-open").getBoundingClientRect(); return !!document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)?.closest(".popover"); })()`), "en tournée, le choix de la date passe devant la feuille");
    await f.envoyer("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    await attendre(400);
    verifier((await f.js(`!document.querySelector(".popover.is-open") && !!document.querySelector(".sheet.is-open")`)), "Échap ferme la date et laisse la feuille ouverte");
    await f.clic("Pas de réponse", FEUILLE);
    await jusqua(async () => (await detail(nom)).historique.length === 1, "visite notée");
    verifier((await detail(nom)).historique[0].canal === "visite", "la visite est notée comme visite");
    await f.js("window.imprime = ''");
    await f.clic("Imprimer", ".page-header");
    await jusqua(() => f.js("window.imprime"), "tournée imprimée");
  });

  let stop = "", nomStop = "", dejaContactes = [];
  await etape("Emails en mode test", async () => {
    dejaContactes = (await tous()).filter((x) => x.status === "contacte").map((x) => x.osm_id);
    await aller("Réglages");
    await f.ecrire("Délai entre deux emails", "0");
    await jusqua(async () => (await reglages()).emails.delai_s === 0, "délai enregistré");
    await aller("Emails");
    await f.attends("Mode test activé");
    await f.clic("Fort potentiel", ".sources");
    await f.attends("Commerces sélectionnés");
    await f.clic("Rédigé par Claude");
    await f.attends("Clé Claude manquante");
    const lien = await f.js(`__p.bouton("Ajouter une clé Claude", "body")?.getAttribute("href")`);
    verifier(lien === "#reglages/claude", `« Ajouter une clé Claude » mène à la section qui a ce champ (${lien})`);
    await f.clic("Votre modèle");
    await jusqua(() => f.peut("Rédiger", ".actions"), "rédaction possible");
    await capture("emails-choisir");
    const choix = await f.commande("emails_choix", { mode: "default", origine: "modele" });
    await f.clic("Rédiger", ".actions");
    await f.finDeTache();
    await f.voir(".draft");
    await attendre(500);
    const lus = async () => (await f.commande("emails_brouillons")).drafts;
    let drafts = await lus();
    verifier(drafts.length === choix.retenus.length && drafts.length > 5, `${drafts.length} brouillons, comme annoncé`);
    verifier(!drafts.some((x) => x.name !== "Boulangerie Marchetti" && /pas de site/i.test(x.body)), "aucun brouillon n'affirme l'absence de site sans vérification");
    verifier(!drafts.some((x) => /\{\w+\}/.test(x.subject + x.body)), "aucun champ {…} oublié dans un brouillon");
    console.log("        premier brouillon :", drafts[0].name, "|", drafts[0].body.replace(/\n+/g, " / "));
    await capture("emails-relire");
    await f.ecrire("Objet", "Une question pour vous", ".editor");
    await jusqua(async () => (await lus())[0].subject === "Une question pour vous", "objet gardé");
    const { name, body } = drafts[1];
    await f.clicSur(".draft", 1);
    await f.attends(name, ".draft[aria-current]");
    await f.ecrire("Message", "Bonjour, vous n'avez pas de site. Bonne journée,", ".editor");
    await f.attends("À corriger avant l'envoi", ".editor");
    await capture("emails-texte-bloque");
    await f.clic("3. Envoyer");
    await f.attends("Exclus de cet envoi");
    await f.clic(`Corriger le brouillon de ${name}`);
    await f.voir(".editor");
    await f.ecrire("Message", body, ".editor");
    await jusqua(async () => !(await f.lire(".editor")).includes("À corriger"), "texte corrigé");
    await f.clicSur(".draft", drafts.length - 1);
    await f.attends(drafts.at(-1).name, ".draft[aria-current]");
    await f.clic("Retirer de l'envoi");
    await jusqua(async () => (await lus()).length === drafts.length - 1, "brouillon retiré");
    drafts = await lus();
    ({ to_email: stop, name: nomStop } = drafts.at(-1));
    await f.clic("3. Envoyer");
    await f.ecrire("Adresse à exclure", stop.toUpperCase(), ".stop");
    await f.clic("Exclure l'adresse", ".stop");
    await f.attends("Exclus de cet envoi");
    await f.attends(nomStop, ".envoyer");
    verifier((await interdits()).includes(stop), "l'adresse « STOP » est exclue, même écrite en majuscules");
    await capture("emails-envoyer");
    await f.clic("Envoyer…");
    await feuille("Destinataires réels 0");
    await capture("emails-confirmation");
    await f.clic("Envoyer", `${FEUILLE} .sheet-actions`);
    await jusqua(async () => (await f.commande("tache")).kind === "send", "envoi lancé");
    const t = await f.finDeTache(), arrives = await recus();
    verifier(t.status === "done" && arrives.length === drafts.length - 1 && arrives.every((x) => x.a === MOI), `mode test : ${arrives.length} emails, tous vers l'adresse de test`);
    verifier(!arrives.some((x) => x.texte.includes(nomStop)), "rien n'est parti pour l'adresse « STOP »");
    verifier((await tous()).filter((x) => x.status === "contacte").length === dejaContactes.length, "un essai ne change le statut d'aucun commerce");
    await f.attends("Envoyé en test");
    await capture("emails-historique");
  });

  await etape("Envoi réel, vers le serveur simulé", async () => {
    const avant = (await recus()).length;
    await f.clic("Désactiver…");
    await feuille("Désactiver le mode test ?");
    await f.ecrire("Mot de confirmation", "ENVOYE", FEUILLE);
    verifier(!(await f.peut("Désactiver le mode test", FEUILLE)), "un mot faux ne coupe pas le mode test");
    await f.ecrire("Mot de confirmation", "ENVOYER", FEUILLE);
    await capture("emails-couper-mode-test");
    await f.clic("Désactiver le mode test", FEUILLE);
    await f.attends("Mode test désactivé");
    verifier(!(await reglages()).emails.mode_test, "mode test coupé");
    await f.clic("1. Choisir");
    await f.clic("Fort potentiel", ".sources");
    await attendre(600);
    const choisir = () => f.commande("emails_choix", { mode: "default", origine: "modele" });
    verifier(!(await choisir()).retenus.some((x) => x.email === stop), "le commerce « STOP » n'est plus proposé");
    await f.clic("Rédiger", ".actions");
    await attendre(400);
    if (await f.lire(FEUILLE)) await f.clic("Rédiger", FEUILLE);
    await attendre(400);
    await f.finDeTache();
    await attendre(400);
    const ids = (await f.commande("emails_brouillons")).drafts.map((x) => x.id);
    await f.clic("3. Envoyer");
    await f.voir(".recipients");
    const prevus = (await f.commande("emails_verifier", { ids, relance: false })).to_send.map((x) => x.to);
    await demander("/essai/refuser");
    await f.clic("Envoyer…");
    await feuille("Un email envoyé ne se rattrape pas");
    await capture("emails-confirmation-reelle");
    await f.clic("Envoyer", `${FEUILLE} .sheet-actions`);
    await jusqua(async () => (await f.commande("tache")).result?.test_mode === false, "envoi réel lancé");
    const t = await f.finDeTache(), partis = (await recus()).slice(avant), adresses = partis.map((x) => x.a);
    verifier(partis.length === prevus.length - 1 && adresses.every((a) => prevus.includes(a)) && new Set(adresses).size === adresses.length,
      `${partis.length} emails pour ${prevus.length} commerces listés, un refusé par le serveur`);
    verifier(!adresses.includes(stop), "rien vers l'adresse « STOP »");
    verifier(partis.every((x) => /List-Unsubscribe/i.test(x.texte)), "chaque email porte de quoi se désinscrire");
    const commerces = await tous(), ecrits = commerces.filter((x) => adresses.includes(x.email));
    verifier(ecrits.length === partis.length && ecrits.every((x) => x.relance), "un rappel est créé pour chaque commerce contacté");
    verifier(commerces.filter((x) => x.status === "contacte" && !dejaContactes.includes(x.osm_id)).every((x) => adresses.includes(x.email)), "seuls les commerces écrits passent « Contacté »");
    verifier(t.result.failed?.length === 1, "l'échec est compté");
    await f.attends("1 échec", ".toast-zone");
    await f.attends("Échecs à reprendre");
    await capture("emails-historique-reel");
    verifier(!(await choisir()).retenus.some((x) => adresses.includes(x.email)), "un commerce écrit n'est pas proposé une deuxième fois");
    await f.clic("Réactiver le mode test");
    await f.attends("Mode test activé");
    verifier((await demander("/essai/claude")) === 0, "sans clé, Claude n'est jamais appelé");
  });

  await etape("Notion", async () => {
    const pages = async () => (await notion("/data_sources/99990000-1111-2222-3333-444455556666/query", "POST", { page_size: 100 })).results;
    const texte = (x) => (x?.title ?? x?.rich_text ?? []).map((t) => t.plain_text ?? t.text?.content).join("") || (x?.select ?? x?.status)?.name || "";
    const ici = "#reglages-notion";
    await demander("/essai/notion/retirer", ["Note potentiel", "Score"]);
    await aller("Réglages");
    await f.clicSur(`.toc a[href="#reglages/notion"]`);
    await attendre(600);
    await f.ecrire("Jeton d'intégration", "ntn_factice_cle_refusee_00000000", ici);
    await f.clic("Enregistrer : Jeton d'intégration");
    await f.attends("Enregistré", ici);
    await f.ecrire("Lien de la base", m.notion_base, ici);
    await jusqua(async () => (await reglages()).notion.base_id, "base enregistrée");
    await f.clic("Vérifier la base");
    const refus = await jusqua(() => f.lire(`${ici} .reponse .error-text`), "jeton refusé");
    console.log("        jeton faux :", refus);
    await f.clic("Remplacer : Jeton d'intégration");
    await f.ecrire("Jeton d'intégration", m.notion_cle, ici);
    await f.clic("Enregistrer : Jeton d'intégration");
    await attendre(400);
    await f.clic("Vérifier la base");
    await f.attends("Colonnes manquantes", ici);
    await capture("reglages-notion-colonnes");
    verifier((await demander("/essai/notion/ecritures")) === 0, "rien n'est écrit dans Notion avant l'accord");
    await aller("Notion");
    await f.attends("Absentes :");
    await f.clic("Synchroniser les commerces");
    await f.attends("Il manque des colonnes");
    await capture("notion-colonnes-manquantes");
    verifier((await pages()).length === 0, "sans accord sur les colonnes, aucune fiche n'est créée");
    await f.clic("Ajouter les colonnes");
    await jusqua(async () => (await pages()).length > 0, "synchronisation relancée");
    const t = await f.finDeTache(), fiches = await pages(), miens = await tous(), { statuts } = await f.commande("etat");
    verifier(t.status === "done" && fiches.length === miens.length && !t.result.errors.length, `${fiches.length} fiches créées pour ${miens.length} commerces`);
    const juste = (p) => {
      const c = miens.find((x) => x.osm_id === texte(p.properties["ID OSM"]));
      return c && texte(p.properties.Nom) === c.name && texte(p.properties.Statut) === statuts[c.status];
    };
    verifier(fiches.every(juste), "nom et statut justes dans chaque fiche");
    await attendre(500);
    await capture("notion-bilan");
    // Un associé change un statut dans Notion, et l'utilisateur écrit une note dans l'app.
    const cible = fiches.find((p) => texte(p.properties.Nom) === "Pharmacie du Marché");
    await notion(`/pages/${cible.id}`, "PATCH", { properties: { Statut: { select: { name: "Intéressé" } } } });
    await fiche("Librairie Page Une");
    await f.ecrire("Note", "Note de l'app", FICHE);
    await jusqua(async () => (await detail("Librairie Page Une")).note === "Note de l'app", "note de l'app");
    await aller("Notion");
    await f.clic("Synchroniser les commerces");
    await jusqua(async () => (await f.commande("tache")).id !== t.id, "deuxième synchronisation");
    const t2 = await f.finDeTache(), relues = await pages();
    verifier(t2.status === "done" && relues.length === fiches.length, "une deuxième synchronisation ne crée aucun doublon");
    verifier((await detail("Pharmacie du Marché")).status === "interesse", "le statut changé dans Notion est repris");
    const noteLue = texte(relues.find((p) => texte(p.properties.Nom) === "Librairie Page Une").properties["Note potentiel"]);
    verifier(noteLue === "Note de l'app", "la note de l'app est dans Notion");
  });

  await etape("Tableau de bord", async () => {
    await aller("Tableau de bord");
    await attendre(500);
    const { periode } = await f.commande("tableau", { jours: 30 }), vus = await f.lire(".kpis");
    const reels = (await recus()).filter((x) => x.a !== MOI).length;
    verifier(periode.rendez_vous === 1 && vus.includes("Rendez-vous pris 1 "), "un rendez-vous compté : l'annulé ne compte pas");
    verifier(periode.emails === reels && vus.includes(`Emails ${reels}`), `${periode.emails} emails comptés, sans les essais`);
    verifier((await f.lire(".cols")).includes("Garage Delmas"), "le prochain rendez-vous est listé");
    await capture("tableau-de-bord");
  });

  await etape("Réglages", async () => {
    await aller("Réglages");
    for (const nom of ["vous", "recherche", "emails", "claude", "notion", "services", "hebdo", "donnees", "app"]) {
      await f.clicSur(`.toc a[href="#reglages/${nom}"]`);
      await attendre(700);
      const place = `(() => { const r = document.getElementById("reglages-${nom}").getBoundingClientRect(); return r.top < innerHeight && r.bottom > 100; })()`;
      verifier(await f.js(place), `la section « ${nom} » s'affiche`);
      await capture(`reglages-${nom}`);
    }
    await f.ecrire("Port", "99999", "#reglages-emails");
    await f.attends("Écrivez un nombre jusqu'à 65535", "#reglages-emails");
    verifier((await reglages()).emails.port === 587, "une valeur refusée n'est pas enregistrée");
    await f.ecrire("Port", "587", "#reglages-emails");
    await f.ecrire("Entreprise", "Atelier Essai 2", "#reglages-vous");
    await jusqua(async () => (await reglages()).entreprise === "Atelier Essai 2", "entreprise enregistrée");
    const avant = (await recus()).length;
    await f.clic("Envoyer un essai");
    await jusqua(async () => (await recus()).length === avant + 1, "email d'essai");
    verifier((await recus()).at(-1).a === MOI, "l'email d'essai arrive à l'adresse de test");
  });

  await etape("Réglages : services, semaine, diagnostic", async () => {
    const n = await f.js(`(() => { const b = __p.dans("#reglages-services button").filter((e) => __p.net(e.innerText) === "Tester"); b.forEach((e) => e.click()); return b.length; })()`);
    await jusqua(() => f.js(`document.querySelectorAll("#reglages-services .reponse .bon").length === ${n}`), `les ${n} services répondent`);
    const [zone] = (await f.commande("hebdo")).zones_connues;
    await f.ecrire("Ajouter une zone suivie", zone, "#reglages-hebdo");
    await f.attends(zone, "#reglages-hebdo .chip");
    await f.cocher("Mettre à jour chaque semaine", true, "#reglages-hebdo");
    await jusqua(async () => (await reglages()).hebdo.actif, "mise à jour chaque semaine");
    const total = (await tous()).length;
    await f.clic("Lancer maintenant");
    await jusqua(async () => (await f.commande("tache")).kind === "weekly", "mise à jour lancée");
    const h = await f.finDeTache();
    verifier(h.status === "done" && (await tous()).length === total, `mise à jour de la semaine : ${h.message}`);
    verifier((await detail("Pizzeria Fontana")).note === "Rappeler après 14 h" && (await detail("Boulangerie Marchetti")).situation === "verifie_sans_site", "le suivi survit à la mise à jour");
    await f.clic("Lancer le diagnostic");
    await f.voir(".rapport");
    const rapport = await f.lire(".rapport");
    verifier(!rapport.includes(m.notion_cle) && !rapport.includes(m.smtp_mot_de_passe), "le diagnostic ne montre aucune clé");
  });

  await etape("Thème sombre", async () => {
    await f.clic("Sombre", "#reglages-app");
    await jusqua(() => f.js(`document.documentElement.dataset.theme === "dark"`), "thème sombre");
    await capture("sombre-reglages");
    await fiche("Garage Delmas");
    await capture("sombre-resultats");
    for (const [libelle, nom] of [["Tableau de bord", "tableau-de-bord"], ["Emails", "emails"], ["Recherche", "recherche"]]) {
      await aller(libelle);
      await capture(`sombre-${nom}`);
    }
  });

  await etape("Quitter trop tôt", async () => {
    // L'utilisateur change d'écran dans la seconde où l'app compte.
    await aller("Recherche");
    await jusqua(async () => (await f.peut("Voir l'aperçu", ".aside")) || (await f.peut("Recompter", ".aside")), "l'aperçu est possible");
    await f.js(`(() => { (__p.bouton("Voir l'aperçu", ".aside") ?? __p.bouton("Recompter", ".aside")).click(); location.hash = "tableau"; })()`);
    await attendre(300);
    const t = await f.finDeTache();
    await aller("Recherche");
    await attendre(800);
    verifier(t.kind === "preview" && t.status === "done" && !(await f.lire(".aside")).includes("Annuler l'aperçu"), "un aperçu fini pendant qu'on est ailleurs s'affiche au retour");
    await capture("apercu-au-retour");
    await f.commande("lancer_hebdo");
    await aller("Tableau de bord");
    await f.finDeTache();
    await f.attends("Mise à jour terminée", ".toast-zone");
    verifier(true, "la fin d'une tâche est dite quel que soit l'écran ouvert");
    // Une note tapée, puis la croix de la fenêtre, sans cliquer ailleurs.
    await fiche("Fromagerie Vidal");
    await f.js(`__p.champ("Note", ".fiche:not(.is-closed)").focus()`);
    await f.envoyer("Input.insertText", { text: "Demander Paul" });
    await attendre(300);
    f.croix();
    await f.arretee(20000);
    await ouvrir();
    await attendre(800);
    verifier((await detail("Fromagerie Vidal")).note === "Demander Paul", "une note tapée est gardée quand on ferme la fenêtre");
  });

  let avant = [];
  await etape("Fermeture pendant une tâche", async () => {
    const [{ criteres }] = (await f.commande("etat")).searches;
    await f.commande("chercher", { criteres, telecharger: true, reanalyser: true });
    f.croix();
    await feuille("Fermer l'app ?");
    await capture("fermeture-pendant-une-tache");
    await f.clic("Garder l'app ouverte", FEUILLE);
    await attendre(300);
    verifier((await f.commande("tache")).status === "running", "« Garder l'app ouverte » laisse la tâche continuer");
    avant = await tous();
    f.croix();
    await feuille("Fermer l'app ?");
    const { done, total } = await f.commande("tache");
    verifier(done < total, `la recherche n'est pas finie (${done} sur ${total}) quand l'utilisateur répond « Arrêter et fermer »`);
    // La réponse n'arrive pas toujours : la fenêtre se ferme avant.
    f.clic("Arrêter et fermer", FEUILLE).catch(() => {});
    await f.arretee(20000);
  });

  await etape("Réouverture", async () => {
    await ouvrir();
    await attendre(1500);
    const [derniere] = (await f.commande("etat")).searches, proposee = (await f.lire(FEUILLE)).includes("Reprendre la recherche ?");
    verifier(proposee, `la recherche coupée par la fermeture est proposée à la reprise (état noté : ${derniere.status})`);
    await capture("reouverture");
    if (proposee) await f.clic("Plus tard", FEUILLE);
    // Coupée net, comme par une panne du poste, elle est aussi proposée.
    const { criteres } = derniere;
    await f.commande("chercher", { criteres, telecharger: true, reanalyser: true });
    await f.fermer();
    await ouvrir();
    await feuille("Reprendre la recherche ?");
    await capture("reprise-apres-une-panne");
    await f.clic("Plus tard", FEUILLE);
    const cle = (l) => JSON.stringify(l.map((x) => [x.osm_id, x.status, x.note, x.relance, x.rdv_at, x.verifie]).sort());
    verifier(avant.length > 0 && cle(await tous()) === cle(avant), "commerces, statuts, notes, relances et rendez-vous sont conservés");
    verifier(await f.js(`document.documentElement.dataset.theme === "dark"`), "le thème est conservé");
    verifier((await interdits()).includes(stop), "la liste d'exclusion est conservée");
    const e = await f.commande("etat"), r = await reglages();
    verifier(e.assistant.termine && r.entreprise === "Atelier Essai 2" && r.emails.mode_test, "les réglages sont conservés, l'assistant ne revient pas");
    verifier((await f.commande("filtres_enregistres")).length === 1 && (await f.commande("emails_historique")).length > 0, "filtre et historique d'envoi conservés");
  });

  await etape("Tout effacer", async () => {
    await aller("Réglages");
    await f.clic("Tout effacer…");
    await feuille("Tout effacer ?");
    await f.ecrire("Mot de confirmation", "EFFACE", FEUILLE);
    verifier(!(await f.peut("Tout effacer", `${FEUILLE} .sheet-actions`)), "un mot faux n'efface rien");
    await f.ecrire("Mot de confirmation", "EFFACER", FEUILLE);
    await capture("tout-effacer");
    f.clic("Tout effacer", `${FEUILLE} .sheet-actions`).catch(() => {});
    await f.arretee(20000);
    const restes = existsSync(d.chemin) ? readdirSync(d.chemin, { recursive: true }).filter((x) => statSync(join(d.chemin, x)).isFile()) : [];
    verifier(!restes.some((x) => readFileSync(join(d.chemin, x)).includes("Fontana")), `aucun commerce ne reste sur le disque (${restes.join(", ") || "dossier vide"})`);
    await ouvrir();
    await surEtape(1);
    verifier((await f.commande("etat")).count === 0 && !(await reglages()).nom, "l'app repart de zéro");
    const garde = await f.js("JSON.stringify(localStorage)");
    verifier(garde === "{}", `la page n'a rien gardé non plus ${garde.slice(0, 200)}`);
    complet = true;
  });
} catch (e) {
  ecarts.push(e.message);
  console.error(e);
} finally {
  for (const x of new Set(fenetres.flatMap((x) => x.erreurs))) ecarts.push(`erreur dans la page : ${x}`);
  for (const x of new Set(fenetres.flatMap((x) => x.masques))) ecarts.push(`bouton caché : ${x}`);
  await f?.fermer().catch(() => {});
  m.fermer();
  await attendre(400);
  try { d.effacer(); } catch { /* WebView2 garde parfois un fichier ouvert quelques secondes */ }
}

if (complet) {
  mkdirSync(SORTIE, { recursive: true });
  for (const x of readdirSync(SORTIE)) if (x.endsWith(".png")) rmSync(join(SORTIE, x));
  for (const x of readdirSync(travail)) copyFileSync(join(travail, x), join(SORTIE, x));
  rmSync(travail, { recursive: true, force: true });
} else console.log(`Parcours incomplet : images dans ${travail}, celles de ${SORTIE} ne changent pas.`);
console.log(ecarts.length ? `\n${ecarts.length} écart(s) :\n- ${ecarts.join("\n- ")}` : "\nParcours complet, aucun écart.");
process.exitCode = ecarts.length ? 1 : 0;
