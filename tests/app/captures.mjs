// Photographie chaque écran du front avec les données simulées : clair et sombre, 1280x800 et 1920x1080.
// Aucune dépendance : Vite sert front/, Edge sans fenêtre est piloté par le protocole de débogage.
//
//   node tests/app/captures.mjs                     tous les écrans
//   node tests/app/captures.mjs resultats emails    ceux dont le nom commence ainsi
//
// Les images vont dans docs/design/captures/<écran>-<thème>-<largeur>.png. Le code de sortie est 1 si une page a eu une erreur.
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { attendre, jusqua } from "./piloter.mjs";

const racine = fileURLToPath(new URL("../../", import.meta.url));
const sortie = join(racine, "docs", "design", "captures");
const EDGE = process.env.EDGE ?? "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe";
const TAILLES = [[1280, 800], [1920, 1080]];
const THEMES = ["clair", "sombre"];

/** `etat` : état de départ du simulateur. `ecran` : ce qui suit # dans l'adresse. `gestes` : ce qu'on fait avant la photo. */
const ECRANS = [
  { nom: "premier-lancement", etat: "premier" },
  { nom: "recherche", ecran: "recherche" },
  { nom: "recherche-vide", ecran: "recherche", etat: "vide" },
  { nom: "recherche-encours", ecran: "recherche", etat: "encours" },
  { nom: "recherche-erreur", ecran: "recherche", etat: "erreur" },
  { nom: "resultats", ecran: "resultats" },
  { nom: "resultats-fiche", ecran: "resultats", gestes: [{ clic: "tbody tr[aria-rowindex]" }, { voir: ".fiche:not(.is-closed) .fiche-name" }] },
  { nom: "resultats-carte", ecran: "resultats", gestes: [{ bouton: "Carte" }, { voir: ".leaflet-container" }] },
  { nom: "resultats-long", ecran: "resultats", etat: "long" },
  { nom: "resultats-vide", ecran: "resultats", etat: "vide" },
  { nom: "resultats-erreur", ecran: "resultats", etat: "erreur" },
  { nom: "tournee", ecran: "tournee", etat: "long" },
  { nom: "emails-choisir", ecran: "emails", gestes: [{ bouton: "1. Choisir" }] },
  { nom: "emails-relire", ecran: "emails", gestes: [{ bouton: "2. Relire" }] },
  { nom: "emails-envoyer", ecran: "emails", gestes: [{ bouton: "3. Envoyer" }] },
  { nom: "emails-historique", ecran: "emails", gestes: [{ bouton: "Historique" }] },
  { nom: "tableau", ecran: "tableau" },
  { nom: "tableau-vide", ecran: "tableau", etat: "vide" },
  { nom: "notion", ecran: "notion" },
  { nom: "notion-erreur", ecran: "notion", etat: "erreur" },
  { nom: "reglages", ecran: "reglages" },
];

const demandes = process.argv.slice(2);
const inconnues = demandes.filter((d) => !ECRANS.some((e) => e.nom.startsWith(d)));
if (inconnues.length) {
  console.error(`Écran inconnu : ${inconnues.join(", ")}. Choix : ${ECRANS.map((e) => e.nom).join(", ")}`);
  process.exit(2);
}
const choisis = ECRANS.filter((e) => !demandes.length || demandes.some((d) => e.nom.startsWith(d)));

const base = 5200 + (process.pid % 300), adresse = `http://127.0.0.1:${base}`, debogage = base + 4000;
const profil = mkdtempSync(join(tmpdir(), "prospection-captures-"));
const lancer = (programme, arguments_, options = {}) => {
  const p = spawn(programme, arguments_, { stdio: ["ignore", "ignore", "pipe"], ...options });
  p.sortie = null;
  p.dit = "";
  p.stderr.on("data", (d) => { p.dit = (p.dit + d).slice(-2000); });
  p.on("error", (e) => { p.sortie = e.message; });
  p.on("exit", (code) => { p.sortie ??= `code ${code}`; });
  return p;
};
const repond = (p, url, quoi) => jusqua(async () => {
  if (p.sortie !== null) { p.mort = true; return true; }
  return (await fetch(url)).ok;
}, quoi, 30000).then(() => { if (p.mort) throw new Error(`${quoi} : arrêt (${p.sortie}). ${p.dit}`); });

/** Ouvre une page d'Edge et rend de quoi la piloter. */
async function ouvrirPage() {
  const cible = await jusqua(async () => (await (await fetch(`http://127.0.0.1:${debogage}/json`)).json()).find((x) => x.type === "page"), "page d'Edge");
  const ws = new WebSocket(cible.webSocketDebuggerUrl);
  await new Promise((r, x) => { ws.onopen = r; ws.onerror = () => x(new Error("connexion à Edge refusée")); });
  let numero = 0;
  const attentes = new Map(), erreurs = [];
  const envoyer = (method, params = {}) => new Promise((resolve, reject) => {
    attentes.set(++numero, { resolve, reject });
    ws.send(JSON.stringify({ id: numero, method, params }));
  });
  ws.onmessage = ({ data }) => {
    const r = JSON.parse(data);
    if (r.id) {
      const a = attentes.get(r.id);
      attentes.delete(r.id);
      if (r.error) a.reject(new Error(r.error.message)); else a.resolve(r.result);
    } else if (r.method === "Runtime.exceptionThrown") {
      const { exception, text } = r.params.exceptionDetails;
      erreurs.push(`${text} ${exception?.description ?? exception?.value ?? ""}`);
    } else if (r.method === "Runtime.consoleAPICalled" && r.params.type === "error") {
      erreurs.push(r.params.args.map((a) => a.value ?? a.description ?? "").join(" "));
    } else if (r.method === "Log.entryAdded" && r.params.entry.level === "error") {
      erreurs.push(`${r.params.entry.text} ${r.params.entry.url ?? ""}`);
    }
  };
  await Promise.all(["Page.enable", "Log.enable", "Runtime.enable"].map((c) => envoyer(c)));
  const js = async (expression) => {
    const r = await envoyer("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  };
  return { envoyer, js, erreurs, fermer: () => ws.close() };
}

/** Prêt : l'app a démarré, les polices et les images sont là, plus rien ne charge, les animations finies sont finies. */
const PRET = `(async () => {
  if (!performance.getEntriesByName("pret").length || document.fonts.status !== "loaded") return false;
  if (!document.querySelector("#app *") || document.querySelector(".skeleton, .squelette, .attente .spinner, [aria-busy=true]")) return false;
  if ([...document.images].some((i) => !i.complete)) return false;
  return document.getAnimations().every((a) => a.playState !== "running" || a.effect?.getComputedTiming().endTime === Infinity);
})()`;

async function geste(page, g) {
  const trouver = g.bouton ? `[...document.querySelectorAll("button")].find((b) => b.innerText.trim() === ${JSON.stringify(g.bouton)})` : `document.querySelector(${JSON.stringify(g.clic ?? g.voir)})`;
  await jusqua(() => page.js(`!!(${trouver})?.getClientRects().length`), `« ${g.bouton ?? g.clic ?? g.voir} »`, 8000);
  if (!g.voir) await page.js(`(${trouver}).click()`);
}

async function photographier(page, { nom, etat = "normal", ecran = "", gestes = [] }, themeDemande, [width, height]) {
  await page.envoyer("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
  await page.envoyer("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: themeDemande === "sombre" ? "dark" : "light" }] });
  // Une page blanche entre deux photos : changer seulement ce qui suit # ne rechargerait rien.
  await page.envoyer("Page.navigate", { url: "about:blank" });
  await jusqua(() => page.js(`location.href === "about:blank"`), "page blanche");
  page.erreurs.length = 0;
  await page.envoyer("Page.navigate", { url: `${adresse}/?etat=${etat}&theme=${themeDemande}${ecran ? `#${ecran}` : ""}` });
  let avis = "";
  try {
    await jusqua(() => page.js(PRET), "écran prêt", 20000);
    for (const g of gestes) await geste(page, g);
    await attendre(120);
    await jusqua(() => page.js(PRET), "écran prêt après les gestes", 10000);
  } catch (e) { avis = e.message; }
  const { data } = await page.envoyer("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(sortie, `${nom}-${themeDemande}-${width}.png`), Buffer.from(data, "base64"));
  return [...(avis ? [avis] : []), ...new Set(page.erreurs)];
}

const vite = lancer(process.execPath, [join(racine, "front/node_modules/vite/bin/vite.js"), "--port", String(base), "--strictPort"], { cwd: join(racine, "front") });
let edge, page, fautes = 0;
try {
  await repond(vite, adresse, "Vite");
  edge = lancer(EDGE, [
    "--headless=new", `--remote-debugging-port=${debogage}`, `--user-data-dir=${profil}`, "--no-first-run", "--no-default-browser-check", "--disable-extensions",
    "--disable-background-networking", "--hide-scrollbars", "--force-color-profile=srgb", "about:blank",
  ]);
  await repond(edge, `http://127.0.0.1:${debogage}/json/version`, "Edge");
  page = await ouvrirPage();
  mkdirSync(sortie, { recursive: true });
  // Première ouverture à blanc : Vite prépare ses modules et peut recharger la page une fois.
  await page.envoyer("Page.navigate", { url: adresse });
  await jusqua(() => page.js(`performance.getEntriesByName("pret").length > 0`), "premier démarrage", 60000).catch((e) => console.error(e.message, page.erreurs.join("\n")));
  await attendre(1500);
  for (const e of choisis) for (const taille of TAILLES) for (const t of THEMES) {
    const erreurs = await photographier(page, e, t, taille);
    fautes += erreurs.length;
    console.log(`${erreurs.length ? "ERREUR" : "ok    "} ${e.nom} ${t} ${taille.join("x")}`);
    for (const x of erreurs) console.log(`       ${x.split("\n").slice(0, 4).join("\n       ")}`);
  }
} finally {
  // Edge se ferme lui-même, avec ses processus enfants.
  await Promise.race([page?.envoyer("Browser.close").catch(() => {}), attendre(3000)]);
  page?.fermer();
  if (edge?.sortie === null) edge.kill();
  vite.kill();
  await attendre(500);
  try { rmSync(profil, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); } catch { /* Windows garde parfois un fichier ouvert : le dossier temporaire sera nettoyé plus tard. */ }
}
console.log(`${choisis.length * TAILLES.length * THEMES.length} images dans docs/design/captures/, ${fautes} erreur${fautes > 1 ? "s" : ""}.`);
process.exit(fautes ? 1 : 0);
