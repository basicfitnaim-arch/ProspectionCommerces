// Lance l'app d'essai avec le petit monde simulé, et pilote sa fenêtre par le protocole de débogage de WebView2.
// Aucun appel vers l'extérieur : l'app est compilée avec l'option `essais`.
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";

export const attendre = (ms) => new Promise((r) => setTimeout(r, ms));

export async function jusqua(fonction, quoi, delai = 15000) {
  const fin = Date.now() + delai;
  let erreur;
  while (Date.now() < fin) {
    try { const v = await fonction(); if (v) return v; } catch (e) { erreur = e; }
    await attendre(60);
  }
  throw new Error(`Délai dépassé : ${quoi}${erreur ? ` (${erreur.message})` : ""}`);
}

export async function monde(exe = "target/debug/examples/monde.exe") {
  const p = spawn(exe, { stdio: ["pipe", "pipe", "inherit"] });
  const lignes = createInterface({ input: p.stdout });
  const adresses = JSON.parse(await new Promise((r) => lignes.once("line", r)));
  return { ...adresses, fermer: () => p.stdin.end() };
}

/** Prépare un dossier de données. `reglages` complète ceux qui mènent aux services simulés. */
export function dossier(m, reglages = {}) {
  const d = mkdtempSync(join(tmpdir(), "prospection-essai-"));
  mkdirSync(join(d, "donnees"));
  if (reglages) {
    const base = { version: 1, ...reglages, services: { nominatim: m.url, geofabrik: m.url, tuiles: `${m.url}/tuiles/{z}/{x}/{y}.png` } };
    writeFileSync(join(d, "donnees", "reglages.json"), JSON.stringify(base));
  }
  return { chemin: join(d, "donnees"), effacer: () => rmSync(d, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }) };
}

/** Posé dans la page : retrouve un élément par ce que l'utilisateur lit. Les id de Svelte changent, pas les textes. */
const OUTILS = String.raw`(() => {
  if (window.__p) return;
  const net = (t) => (t ?? "").replace(/\u2019/g, "'").replace(/\s+/g, " ").trim();
  const montre = (e) => !e.closest("[inert]") && e.getClientRects().length > 0 && getComputedStyle(e).visibility !== "hidden";
  const nom = (e) => net(e.getAttribute("aria-label") || e.innerText || e.value);
  /** Le nom exact d'abord, puis le début, puis n'importe où. */
  const meilleur = (liste, quoi) => [(t) => t === quoi, (t) => t.startsWith(quoi), (t) => t.includes(quoi)].map((f) => liste.find((e) => f(nom(e)))).find(Boolean);
  const dans = (sel) => [...document.querySelectorAll(sel)].filter(montre);
  const parmi = (zone, sel) => dans(zone).flatMap((z) => [...z.querySelectorAll(sel)]).filter(montre);
  const bouton = (quoi, zone) => meilleur(parmi(zone, "button,a,summary,[role=button]"), net(quoi));
  const champ = (quoi, zone) => {
    const directs = parmi(zone, "input[aria-label],select[aria-label],textarea[aria-label]");
    const e = meilleur([...parmi(zone, "label"), ...directs].filter((x) => x.tagName !== "LABEL" || x.control), net(quoi));
    return e?.tagName === "LABEL" ? e.control : e;
  };
  window.__p = { net, dans, montre, bouton, champ };
})()`;

/** Coin du deuxième écran, s'il y en a un : les essais ne gênent pas l'écran principal. */
export const DEUXIEME_ECRAN = (() => {
  if (process.platform !== "win32") return "";
  const script = "Add-Type -AssemblyName System.Windows.Forms; $e = [System.Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1; if ($e) { '{0},{1}' -f ($e.Bounds.X + 20), ($e.Bounds.Y + 20) }";
  return execFileSync("powershell", ["-NoProfile", "-Command", script], { encoding: "utf8", windowsHide: true }).trim();
})();

let port = 9400 + (process.pid % 400);

export async function app(m, donnees, { exe = "target/debug/ProspectionCommerces.exe", largeur, hauteur } = {}) {
  port += 1;
  const depart = performance.now();
  const p = spawn(exe, {
    env: {
      ...process.env, PROSPECTION_DONNEES: donnees, PROSPECTION_ESSAI: m.url, PROSPECTION_NOTION: m.notion, PROSPECTION_NOMS: m.noms, PROSPECTION_SMTP: m.smtp ?? "", PROSPECTION_FENETRE: DEUXIEME_ECRAN,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`, WEBVIEW2_USER_DATA_FOLDER: join(donnees, "..", "webview"),
    },
    stdio: ["ignore", "inherit", "inherit"],
  });
  let sortie = null;
  p.on("exit", (code) => { sortie = code ?? -1; });
  const cible = await jusqua(async () => {
    if (sortie !== null) throw new Error(`l'app s'est arrêtée (code ${sortie})`);
    const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
    return pages.find((x) => x.type === "page" && x.url.startsWith("http"));
  }, "ouverture de la fenêtre", 30000);
  const ws = new WebSocket(cible.webSocketDebuggerUrl);
  await new Promise((r, x) => { ws.onopen = r; ws.onerror = () => x(new Error("connexion à la fenêtre refusée")); });
  let numero = 0;
  const attentes = new Map(), erreurs = [], dialogues = [];
  let reponse = { accept: true };
  // Une fenêtre fermée ne répondra plus : le parcours s'arrête au lieu d'attendre sans fin.
  ws.onclose = () => { for (const a of attentes.values()) a.reject(new Error("la fenêtre s'est fermée")); attentes.clear(); };
  const envoyer = (method, params = {}) => new Promise((resolve, reject) => {
    const id = ++numero;
    if (ws.readyState !== WebSocket.OPEN) return reject(new Error("la fenêtre est fermée"));
    attentes.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
  });
  ws.onmessage = ({ data }) => {
    const r = JSON.parse(data);
    if (r.id) {
      const a = attentes.get(r.id);
      attentes.delete(r.id);
      if (r.error) a.reject(new Error(r.error.message)); else a.resolve(r.result);
    } else if (r.method === "Runtime.exceptionThrown") {
      const { exception: x, text } = r.params.exceptionDetails;
      erreurs.push(`${text} ${x?.preview?.properties?.map((p) => `${p.name}: ${p.value}`).join(", ") || x?.description || ""}`);
    } else if (r.method === "Log.entryAdded" && r.params.entry.level === "error") {
      erreurs.push(`${r.params.entry.text} ${r.params.entry.url || ""}`);
    } else if (r.method === "Page.javascriptDialogOpening") {
      dialogues.push(r.params.message);
      envoyer("Page.handleJavaScriptDialog", reponse);
    }
  };
  await Promise.all(["Page.enable", "Log.enable", "Runtime.enable"].map((c) => envoyer(c)));
  if (largeur) await envoyer("Emulation.setDeviceMetricsOverride", { width: largeur, height: hauteur, deviceScaleFactor: 1, mobile: false });
  const js = async (expression) => {
    const r = await envoyer("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  await envoyer("Emulation.setFocusEmulationEnabled", { enabled: true });
  await envoyer("Page.addScriptToEvaluateOnNewDocument", { source: OUTILS });
  await js(OUTILS);
  const txt = JSON.stringify, masques = [];
  /** Un vrai clic de souris. Un élément caché par un autre est noté dans `masques`, puis cliqué quand même. */
  async function cliquerSur(trouver, quoi) {
    const place = () => js(`(() => {
      const e = ${trouver};
      if (!e || e.disabled || !__p.montre(e)) return null;
      e.scrollIntoView({ block: "center", behavior: "instant" });
      const r = e.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2, dessus = document.elementFromPoint(x, y);
      const libre = !!dessus && (e.contains(dessus) || dessus.contains(e) && dessus.tagName === "LABEL");
      return { x, y, libre, dessus: libre ? "" : (dessus?.className || dessus?.tagName || "hors de l'écran") };
    })()`);
    let avant = await jusqua(place, `bouton « ${quoi} »`);
    const fin = Date.now() + 2500;
    for (;;) {
      await attendre(60);
      const p = await jusqua(place, `bouton « ${quoi} »`);
      const calme = Math.abs(p.x - avant.x) < 0.5 && Math.abs(p.y - avant.y) < 0.5;
      avant = p;
      if (calme && p.libre) break;
      if (Date.now() < fin) continue;
      masques.push(`${quoi}, sous ${p.dessus}`);
      return js(`${trouver}.click()`);
    }
    const souris = (type, plus) => envoyer("Input.dispatchMouseEvent", { type, x: avant.x, y: avant.y, ...plus });
    await souris("mouseMoved");
    await souris("mousePressed", { button: "left", clickCount: 1 });
    await souris("mouseReleased", { button: "left", clickCount: 1 });
  }
  const f = {
    js, envoyer, erreurs, dialogues, depart, masques, pid: p.pid,
    /** Clique le bouton ou le lien qui porte ce texte. */
    clic: (quoi, zone = "body") => cliquerSur(`__p.bouton(${txt(quoi)}, ${txt(zone)})`, quoi),
    clicSur: (sel, rang = 0) => cliquerSur(`__p.dans(${txt(sel)})[${rang}]`, sel),
    /** Texte visible, avec des apostrophes et des espaces simples. */
    lire: (sel = "body") => js(`__p.net(__p.dans(${txt(sel)}).map((e) => e.innerText).join(" "))`),
    /** Sans tenir compte des majuscules, que la mise en page peut ajouter. */
    attends: (texte, sel = "body", delai) => jusqua(async () => (await f.lire(sel)).toLowerCase().includes(texte.toLowerCase()), `« ${texte} » dans ${sel}`, delai),
    peut: (quoi, zone = "body") => js(`(() => { const e = __p.bouton(${txt(quoi)}, ${txt(zone)}); return !!e && !e.disabled; })()`),
    valeur: (libelle, zone = "body") => js(`(() => { const e = __p.champ(${txt(libelle)}, ${txt(zone)}); return e ? (e.type === "checkbox" ? e.checked : e.value) : null; })()`),
    /** Écrit dans le champ qui porte ce libellé, comme au clavier, puis le quitte. */
    ecrire: async (libelle, valeur, zone = "body") => {
      const e = `__p.champ(${txt(libelle)}, ${txt(zone)})`;
      const genre = await jusqua(() => js(`(() => { const e = ${e}; if (!e || e.disabled) return ""; e.scrollIntoView({ block: "center", behavior: "instant" }); e.focus(); return e.tagName === "SELECT" ? "select" : e.type; })()`), `champ « ${libelle} »`);
      if (["select", "date", "time", "range"].includes(genre)) {
        await js(`(() => { const e = ${e}; e.value = ${txt(String(valeur))}; for (const n of ["input", "change"]) e.dispatchEvent(new Event(n, { bubbles: true })); })()`);
      } else {
        await js(`${e}.select()`);
        if (valeur === "") await js(`document.execCommand("delete")`); else await envoyer("Input.insertText", { text: String(valeur) });
      }
      await js(`document.activeElement?.blur()`);
    },
    cocher: async (libelle, oui, zone = "body") => {
      if ((await jusqua(async () => { const v = await f.valeur(libelle, zone); return v === null ? null : { v }; }, `case « ${libelle} »`)).v !== oui) await cliquerSur(`__p.champ(${txt(libelle)}, ${txt(zone)})`, libelle);
    },
    /** Demande la fermeture, comme la croix de la fenêtre. */
    croix: () => execFileSync("taskkill", ["/PID", String(p.pid)], { stdio: "pipe" }),
    arretee: (delai) => jusqua(() => sortie !== null, "arrêt de l'app", delai),
    /** Prochaine réponse aux fenêtres « confirmer » et « saisir ». */
    repondre: (accept, promptText) => { reponse = { accept, ...(promptText === undefined ? {} : { promptText }) }; },
    voir: (sel) => jusqua(() => js(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); return !!e && e.getClientRects().length > 0; })()`), sel),
    texte: (sel) => js(`document.querySelector(${JSON.stringify(sel)})?.innerText ?? ""`),
    attendreTexte: (sel, texte, delai) => jusqua(() => js(`(document.querySelector(${JSON.stringify(sel)})?.innerText ?? "").includes(${JSON.stringify(texte)})`), `${sel} : « ${texte} »`, delai),
    cliquer: async (sel) => { await f.voir(sel); await js(`document.querySelector(${JSON.stringify(sel)}).click()`); },
    remplir: async (sel, valeur) => {
      await f.voir(sel);
      await js(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); e.value = ${JSON.stringify(valeur)}; e.dispatchEvent(new Event("input", { bubbles: true })); e.dispatchEvent(new Event("change", { bubbles: true })); })()`);
    },
    commande: (nom, parametres = {}) => js(`window.__TAURI__.core.invoke(${JSON.stringify(nom)}, ${JSON.stringify(parametres)})`),
    finDeTache: () => jusqua(async () => { const t = await f.commande("tache"); return t && t.status !== "running" && t; }, "fin de la tâche", 90000),
    /** `limite` : taille du fichier en octets. L'image est réduite tant qu'elle la dépasse. */
    capturer: async (chemin, entiere = false, limite = Infinity) => {
      const [width, height] = await js("[innerWidth, innerHeight]");
      for (let scale = 1; ; scale -= 0.12) {
        const clip = scale < 1 ? { clip: { x: 0, y: 0, width, height, scale } } : {};
        const { data } = await envoyer("Page.captureScreenshot", { format: "png", captureBeyondViewport: entiere, ...clip });
        const image = Buffer.from(data, "base64");
        if (image.length > limite && scale > 0.4) continue;
        return writeFileSync(chemin, image);
      }
    },
    fermer: async () => {
      ws.close();
      if (sortie === null) p.kill();
      await jusqua(() => sortie !== null, "arrêt de l'app");
    },
  };
  return f;
}
