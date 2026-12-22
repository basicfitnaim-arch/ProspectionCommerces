"""Front (templates/ et static/) : les vrais fichiers servis par l'app sont exécutés dans node.

Un mini navigateur (DOM réduit, horloge simulée) charge la page de l'app de test par HTTP, exécute ses scripts
et rejoue des clics. L'app Flask répond pour de vrai, sauf quand un scénario simule ou retarde une réponse.
Hors ligne, les scripts externes (Leaflet sur unpkg) ne chargent pas ; `leaflet=True` fournit une carte factice.

Outils des scénarios (JavaScript) : clic(sel), saisir(sel, valeur), aller(vue), avancer(ms), texte(sel), texteVu(sel),
visible(sel), simuler(chemin, reponse), retenir(chemin) puis .lacher(), tacheFinie(), dansLaPage(code), carte, reponseDialogue.
"""

from __future__ import annotations

import json
import logging
import re
import shutil
import subprocess
import threading
from pathlib import Path
from types import SimpleNamespace

import pytest

# conftest remplace subprocess.Popen pendant les tests : on garde le vrai pour lancer node.
_Popen = subprocess.Popen
_NODE = shutil.which("node") or next(
    (str(p) for p in [Path("C:/Program Files/nodejs/node.exe")] if p.exists()), None
)

MOTEUR = r'''
// Mini navigateur pour les tests : charge une page de l'app par HTTP, exécute ses vrais scripts dans node avec
// un DOM réduit (analyse HTML, sélecteurs, événements, formulaires) et une horloge simulée.
const fs = require("fs"), vm = require("vm");
const entree = JSON.parse(fs.readFileSync(0, "utf8"));
const vraiFetch = globalThis.fetch, reel = setTimeout;
const attendreReel = (ms) => new Promise((r) => reel(r, ms));

/* ---------- DOM ---------- */
const VIDES = new Set(["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"]);
const BRUTS = new Set(["script", "style", "textarea", "title"]);
const ENTITES = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: "\u00a0", copy: "©" };
const decoder = (s) => s.replace(/&(#x?[0-9a-f]+|[a-z]+);/gi, (t, e) => e[0] === "#"
  ? String.fromCodePoint(/^#x/i.test(e) ? parseInt(e.slice(2), 16) : parseInt(e.slice(1), 10)) : (ENTITES[e] ?? t));
const coder = (s) => s.replace(/[&<>]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" }[c]));

class Noeud {
  constructor() { this.parentNode = null; this.childNodes = []; }
  appendChild(n) { if (n.parentNode) n.remove(); n.parentNode = this; this.childNodes.push(n); return n; }
  remove() { const p = this.parentNode; if (p) { p.childNodes.splice(p.childNodes.indexOf(this), 1); this.parentNode = null; } }
  contains(n) { for (; n; n = n.parentNode) if (n === this) return true; return false; }
  get children() { return this.childNodes.filter((n) => n instanceof Element); }
  get textContent() { return this.childNodes.map((n) => n.textContent).join(""); }
  set textContent(v) { this.vider(); if (String(v ?? "") !== "") this.appendChild(new Texte(String(v))); }
  vider() { this.childNodes.forEach((n) => (n.parentNode = null)); this.childNodes = []; }
  *descendants() { for (const n of this.childNodes) if (n instanceof Element) { yield n; yield* n.descendants(); } }
  querySelectorAll(s) { const l = analyserSelecteur(s); return [...this.descendants()].filter((e) => l.some((c) => correspond(e, c))); }
  querySelector(s) { return this.querySelectorAll(s)[0] || null; }
  getElementById(id) { return [...this.descendants()].find((e) => e.id === id) || null; }
  addEventListener(t, f) { ((this._ecoutes ??= {})[t] ??= []).push(f); }
  removeEventListener(t, f) { const l = this._ecoutes?.[t]; if (l) this._ecoutes[t] = l.filter((x) => x !== f); }
  dispatchEvent(e) {
    e.target = this;
    for (let n = this; n; n = n.parentNode || (n === document ? fenetre : null)) {
      for (const f of [...(n._ecoutes?.[e.type] || [])]) f.call(n, e);
      if (typeof n["on" + e.type] === "function") n["on" + e.type](e);
      if (!e.bubbles) break;
    }
    return !e.defaultPrevented;
  }
}
class Texte extends Noeud {
  constructor(d) { super(); this.data = d; }
  get textContent() { return this.data; }
  set textContent(v) { this.data = v; }
}
const evenement = (type, plus = {}) => ({ type, bubbles: true, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; }, stopPropagation() { this.bubbles = false; }, ...plus });

class Element extends Noeud {
  constructor(tag, attrs = {}) {
    super(); this.localName = tag; this.attributs = { ...attrs }; this.style = { setProperty(k, v) { this[k] = v; } };
    this.scrollTop = this.clientHeight = this.scrollHeight = 0;
    this.dataset = new Proxy({}, {
      get: (_, k) => this.getAttribute("data-" + String(k).replace(/[A-Z]/g, (c) => "-" + c.toLowerCase())) ?? undefined,
      set: (_, k, v) => { this.setAttribute("data-" + String(k).replace(/[A-Z]/g, (c) => "-" + c.toLowerCase()), v); return true; },
    });
    const el = this;
    this.classList = {
      liste: () => (el.attributs.class || "").split(/\s+/).filter(Boolean),
      contains(c) { return this.liste().includes(c); },
      add(...cs) { el.attributs.class = [...new Set([...this.liste(), ...cs])].join(" "); },
      remove(...cs) { el.attributs.class = this.liste().filter((c) => !cs.includes(c)).join(" "); },
      toggle(c, f) { const on = f === undefined ? !this.contains(c) : !!f; on ? this.add(c) : this.remove(c); return on; },
    };
  }
  get tagName() { return this.localName.toUpperCase(); }
  getAttribute(k) { return Object.hasOwn(this.attributs, k) ? this.attributs[k] : null; }
  setAttribute(k, v) { this.attributs[k] = String(v); }
  hasAttribute(k) { return Object.hasOwn(this.attributs, k); }
  removeAttribute(k) { delete this.attributs[k]; }
  get id() { return this.attributs.id || ""; }
  get className() { return this.attributs.class || ""; }
  set className(v) { this.attributs.class = String(v); }
  get type() { return (this.attributs.type || (this.localName === "button" ? "submit" : this.localName === "input" ? "text" : "")).toLowerCase(); }
  get title() { return this.attributs.title || ""; }
  get href() { return this.attributs.href || ""; }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(v) { v ? this.setAttribute("disabled", "") : this.removeAttribute("disabled"); }
  get open() { return this.hasAttribute("open"); }
  set open(v) { v ? this.setAttribute("open", "") : this.removeAttribute("open"); }
  get innerHTML() { return this.childNodes.map(serialiser).join(""); }
  set innerHTML(h) { this.vider(); analyserHTML(String(h), this); }
  matches(s) { return analyserSelecteur(s).some((c) => correspond(this, c)); }
  closest(s) { for (let e = this; e instanceof Element; e = e.parentNode) if (e.matches(s)) return e; return null; }
  focus() {} scrollIntoView() {}
  get options() { return this.querySelectorAll("option"); }
  get checked() { return this._coche ?? this.hasAttribute("checked"); }
  set checked(v) {
    this._coche = !!v;
    if (v && this.type === "radio") for (const r of racine(this).querySelectorAll("input"))
      if (r !== this && r.type === "radio" && r.attributs.name === this.attributs.name) r._coche = false;
  }
  _choisie() { const o = this.options; return this._choix !== undefined ? this._choix : (o.findLast((x) => x.hasAttribute("selected")) || o[0] || null); }
  get value() {
    if (this.localName === "option") return this.getAttribute("value") ?? this.textContent.replace(/[ \t\n\f\r]+/g, " ").trim();
    if (this.localName === "select") { const c = this._choisie(); return c && this.contains(c) ? c.value : ""; }
    if (this.localName === "textarea") return this._valeur ?? this.textContent;
    if (this.type === "checkbox" || this.type === "radio") return this.getAttribute("value") ?? "on";
    const v = this._valeur ?? this.getAttribute("value") ?? "";
    if (this.type === "number") return /^-?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?$/i.test(v) ? v : "";
    return v.replace(/[\r\n]/g, "");                                  // champ d'une ligne : la norme retire les retours
  }
  set value(v) {
    v = String(v ?? "");
    if (this.localName === "select") this._choix = this.options.find((o) => o.value === v) || null;
    else this._valeur = v;
  }
  click() {
    if (this.disabled) return;
    const coche = this.localName === "input" && (this.type === "checkbox" || this.type === "radio");
    if (coche) this.checked = this.type === "radio" ? true : !this.checked;
    const suite = this.dispatchEvent(evenement("click"));
    if (coche) { this.dispatchEvent(evenement("input")); this.dispatchEvent(evenement("change")); }
    else if (suite && this.localName === "button" && this.type === "submit") this.closest("form")?.dispatchEvent(evenement("submit"));
    else if (suite && this.localName === "a" && this.href.startsWith("#")) emplacement.hash = this.href;
  }
}
const racine = (n) => { while (n.parentNode) n = n.parentNode; return n; };
const serialiser = (n) => n instanceof Texte ? coder(n.data)
  : `<${n.localName}${Object.entries(n.attributs).map(([k, v]) => ` ${k}="${coder(v).replace(/"/g, "&quot;")}"`).join("")}>` + (VIDES.has(n.localName) ? "" : n.innerHTML + `</${n.localName}>`);

function analyserHTML(html, parent) {
  let courant = parent, i = 0;
  const texte = (t) => t && courant.appendChild(new Texte(decoder(t)));
  while (i < html.length) {
    const d = html.indexOf("<", i);
    if (d < 0) { texte(html.slice(i)); break; }
    texte(html.slice(i, d));
    if (html.startsWith("<!--", d)) { i = html.indexOf("-->", d) + 3; continue; }
    if (html[d + 1] === "!") { i = html.indexOf(">", d) + 1; continue; }
    let m = /^<\/([a-z0-9]+)\s*>/i.exec(html.slice(d, d + 40));
    if (m) {
      const nom = m[1].toLowerCase();
      for (let e = courant; e !== parent; e = e.parentNode) if (e.localName === nom) { courant = e.parentNode; break; }
      i = d + m[0].length; continue;
    }
    m = /^<([a-z][a-z0-9]*)((?:\s+[^\s=>\/]+(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+))?|\s+|\/)*)>/i.exec(html.slice(d));
    if (!m) { texte("<"); i = d + 1; continue; }
    const nom = m[1].toLowerCase(), attrs = {};
    for (const a of m[2].matchAll(/([^\s=>\/]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g)) attrs[a[1].toLowerCase()] ??= decoder(a[2] ?? a[3] ?? a[4] ?? "");
    if (["option", "li", "tr", "td", "th"].includes(nom) && courant !== parent && courant.localName === nom) courant = courant.parentNode;
    const el = courant.appendChild(new Element(nom, attrs));
    i = d + m[0].length;
    if (BRUTS.has(nom)) {
      const f = html.toLowerCase().indexOf(`</${nom}`, i), brut = html.slice(i, f < 0 ? html.length : f);
      if (brut) el.appendChild(new Texte(nom === "textarea" || nom === "title" ? decoder(brut).replace(/^\n/, "") : brut));
      i = f < 0 ? html.length : html.indexOf(">", f) + 1;
    } else if (!VIDES.has(nom)) courant = el;
  }
}

const cacheSel = new Map();
function analyserSelecteur(s) {
  if (cacheSel.has(s)) return cacheSel.get(s);
  const res = [];
  let chaine = [], i = 0, lien = " ";
  while (i < s.length) {
    let m;
    if ((m = /^\s*([,>])\s*|^\s+/.exec(s.slice(i)))) { i += m[0].length; if (m[1] === ",") { res.push(chaine); chaine = []; lien = " "; } else lien = m[1] || " "; continue; }
    const tests = [];
    while ((m = /^(?:([a-z][a-z0-9]*|\*)|#([\w-]+)|\.([\w-]+)|\[([\w-]+)(?:([\^*$]?)=(?:"([^"]*)"|'([^']*)'|([^\]"']+)))?\]|:(checked|disabled))/i.exec(s.slice(i)))) {
      const [tout, tag, id, cl, at, op, v1, v2, v3, pseudo] = m, v = v1 ?? v2 ?? v3;
      if (tag) tests.push((e) => tag === "*" || e.localName === tag.toLowerCase());
      else if (id) tests.push((e) => e.id === id);
      else if (cl) tests.push((e) => e.classList.contains(cl));
      else if (at) tests.push((e) => { const x = e.getAttribute(at); return x !== null && (v === undefined || (op === "^" ? x.startsWith(v) : op === "$" ? x.endsWith(v) : op === "*" ? x.includes(v) : x === v)); });
      else tests.push((e) => (pseudo === "checked" ? e.checked : e.disabled));
      i += tout.length;
    }
    if (!tests.length) throw new SyntaxError(`sélecteur non géré par le mini DOM : ${s}`);
    chaine.push({ lien, tests }); lien = " ";
  }
  res.push(chaine); cacheSel.set(s, res);
  return res;
}
function correspond(e, chaine, k = chaine.length - 1) {
  if (!(e instanceof Element) || !chaine[k].tests.every((t) => t(e))) return false;
  if (k === 0) return true;
  if (chaine[k].lien === ">") return correspond(e.parentNode, chaine, k - 1);
  for (let p = e.parentNode; p; p = p.parentNode) if (correspond(p, chaine, k - 1)) return true;
  return false;
}

/* ---------- Fenêtre ---------- */
const document = new Noeud(), fenetre = new Noeud();
Object.defineProperties(document, {
  documentElement: { get: () => document.querySelector("html") }, body: { get: () => document.querySelector("body") },
  createElement: { value: (t) => new Element(t.toLowerCase()) }, createTextNode: { value: (t) => new Texte(String(t)) },
});
const appels = [], erreurs = [], dialogues = [], ouvertures = [], presse = [];
let hash = entree.hash || "";
const emplacement = {
  get hash() { return hash; },
  set hash(v) { v = v && !v.startsWith("#") ? "#" + v : v; if (v !== hash) { hash = v; minuteur(() => fenetre.dispatchEvent(evenement("hashchange")), 0); } },
  get href() { return entree.base + entree.chemin + hash; }, set href(v) { ouvertures.push(String(v)); },
  get origin() { return entree.base; }, reload() {},
};

/* Horloge simulée : rien n'avance tant que le scénario n'appelle pas avancer(ms). */
let maintenant = 0, numero = 0;
const minuteurs = new Map();
const minuteur = (f, ms = 0, pas = 0) => { minuteurs.set(++numero, { f, du: maintenant + Math.max(0, +ms || 0), pas }); return numero; };
const stop = (id) => minuteurs.delete(id);

/* Réseau : la vraie app répond, sauf si le scénario simule ou retient une réponse. */
let enCours = 0;
const simulations = [], retenues = [];
const vise = (motif) => (a) => (motif instanceof RegExp ? motif.test(a.chemin) : a.chemin.split("?")[0] === motif);
const simuler = (motif, f) => simulations.unshift({ vise: vise(motif), f: typeof f === "function" ? f : () => ({ json: f }) });
function retenir(motif) {
  const r = { vise: vise(motif), prise: false };
  r.attente = new Promise((ok) => (r.lacher = async () => { ok(); await calme(); }));
  retenues.push(r); return r;
}
async function fetchPage(chemin, opts = {}) {
  const appel = { methode: opts.method || "GET", chemin: String(chemin), corps: opts.body ? JSON.parse(opts.body) : undefined };
  appels.push(appel);
  enCours++;
  try {
    const retenue = retenues.find((r) => !r.prise && r.vise(appel));
    if (retenue) retenue.prise = true;
    const s = simulations.find((x) => x.vise(appel));
    let statut = 200, texte;
    const v = s && (await s.f(appel));
    if (v?.panne) throw new TypeError("Failed to fetch");
    if (v) { statut = v.statut || 200; texte = JSON.stringify(v.json); }
    else { const r = await vraiFetch(entree.base + chemin, opts); statut = r.status; texte = await r.text(); }
    if (retenue) { enCours--; await retenue.attente; enCours++; }
    return { ok: statut >= 200 && statut < 300, status: statut, json: async () => JSON.parse(texte), text: async () => texte };
  } finally { enCours--; }
}
async function calme() {
  for (let vide = 0; vide < 4; ) { await new Promise((r) => setImmediate(r)); if (enCours) { vide = 0; await attendreReel(1); } else vide++; }
}
async function avancer(ms) {
  const fin = maintenant + ms;
  await calme();
  for (;;) {
    const [id, t] = [...minuteurs].filter(([, x]) => x.du <= fin).sort((a, b) => a[1].du - b[1].du || a[0] - b[0])[0] || [];
    if (!t) break;
    maintenant = Math.max(maintenant, t.du);
    if (t.pas) t.du = maintenant + t.pas; else minuteurs.delete(id);
    try { t.f(); } catch (e) { erreurs.push(String(e)); }
    await calme();
  }
  maintenant = fin;
}

/* Leaflet factice : garde les marqueurs affichés et le contenu de leurs infobulles. */
const carte = { points: [], infobulles: [] };
const chaine = (o) => new Proxy(o, { get: (c, k) => (k in c ? c[k] : k === "then" ? undefined : () => chaine(o)) });
const groupe = () => { const g = { liste: [] }; return Object.assign(g, {
  addLayers: (l) => g.liste.push(...l), addLayer: (m) => g.liste.push(m), addTo: () => { carte.points = g.liste; return g; },
  zoomToShowLayer: (m, f) => f && f() }); };
const Leaflet = {
  map: () => chaine({}), tileLayer: () => chaine({}), markerClusterGroup: groupe, layerGroup: groupe,
  circleMarker: (pos) => { const m = { pos, on: () => m, addTo: () => m, bindTooltip: (c) => { m.infobulle = c; carte.infobulles.push(c); return m; }, bindPopup: (c) => m.bindTooltip(c) }; return m; },
};
/* Comme Leaflet : une chaîne devient du HTML, un élément est inséré tel quel. */
const rendreInfobulle = (c) => { if (typeof c === "function") c = c(); const d = new Element("div"); if (typeof c === "string") d.innerHTML = c; else if (c) d.appendChild(c); return d; };

/* ---------- Outils du scénario ---------- */
const $ = (s) => { const e = document.querySelector(s); if (!e) throw new Error(`scénario : ${s} absent de la page`); return e; };
const visible = (s) => { let e = typeof s === "string" ? document.querySelector(s) : s; if (!e) return false;
  for (; e instanceof Element; e = e.parentNode) if (e.classList.contains("hidden") || (e.classList.contains("view") && !e.classList.contains("active"))) return false; return true; };
const texte = (s) => (typeof s === "string" ? $(s) : s).textContent.replace(/\s+/g, " ").trim();
/* Texte réellement affiché : sans les éléments cachés. */
const texteVu = (s) => { const lire = (n) => n instanceof Texte ? n.data : n.classList.contains("hidden") ? "" : n.childNodes.map(lire).join("");
  return visible(s) ? lire($(s)).replace(/\s+/g, " ").trim() : ""; };
const clic = async (s) => { (typeof s === "string" ? $(s) : s).click(); await calme(); };
const saisir = async (s, v) => { const e = typeof s === "string" ? $(s) : s; e.value = v; e.dispatchEvent(evenement("input")); e.dispatchEvent(evenement("change")); await calme(); };
const aller = async (vue) => { emplacement.hash = "#" + vue; await avancer(400); };
const tacheFinie = async () => { for (let i = 0; i < 500; i++) { const j = await (await vraiFetch(entree.base + "/api/job")).json(); if (!j || j.status !== "running") return j; await attendreReel(10); } throw new Error("scénario : tâche sans fin"); };
/* Une tâche tourne quand la page s'ouvre (ou dès l'appel), puis se termine avec `fin` après quelques relevés. */
function tache(kind, fin, releves = 3) {
  const base = { kind, status: "running", phase: "", message: "En cours", done: 1, total: 2, log: [], result: {}, elapsed: 1 };
  const t = { n: 0, courante: () => (t.n < releves ? base : { ...base, status: "done", ...fin }) };
  simuler("/api/job", () => { t.n++; return { json: t.courante() }; });
  simuler("/api/state", async () => ({ json: { ...(await (await vraiFetch(entree.base + "/api/state")).json()), job: t.courante() } }));
  return t;
}
let reponseDialogue = { confirm: () => true, prompt: () => null };

const bac = Object.assign(fenetre, {
  document, fetch: fetchPage, location: emplacement, URLSearchParams, URL, setImmediate, structuredClone,
  console: { log() {}, info() {}, debug() {}, warn(...a) { erreurs.push("console.warn " + JSON.stringify(a)); }, error(...a) { erreurs.push("console.error " + JSON.stringify(a)); } },
  setTimeout: (f, ms) => minuteur(f, ms), setInterval: (f, ms) => minuteur(f, ms, ms), clearTimeout: stop, clearInterval: stop,
  confirm: (m) => { dialogues.push(m); return reponseDialogue.confirm(m); }, prompt: (m, d) => { dialogues.push(m); return reponseDialogue.prompt(m, d); }, alert: (m) => dialogues.push(m),
  open: (u) => { ouvertures.push(String(u)); return null; }, navigator: { clipboard: { writeText: async (t) => presse.push(t) } },
  getComputedStyle: () => ({ getPropertyValue: () => "" }),
});
bac.window = bac.self = bac;
if (entree.leaflet) bac.L = Leaflet;
vm.createContext(bac);
process.on("unhandledRejection", (e) => erreurs.push(String(e)));

(async () => {
  const page = await (await vraiFetch(entree.base + entree.chemin)).text();
  analyserHTML(page, document);
  for (const f of entree.avant || []) await eval(`(async () => { ${f} })()`);
  for (const s of document.querySelectorAll("script")) {
    const src = s.getAttribute("src");
    if (src && /^(https?:)?\/\//.test(src)) continue;                   // hors ligne : les bibliothèques externes ne chargent pas
    const code = src ? await (await vraiFetch(entree.base + src)).text() : s.textContent;
    try { vm.runInContext(code, bac, { filename: src || "page" }); } catch (e) { erreurs.push("chargement " + e); }
  }
  await calme();
  const dansLaPage = (code) => vm.runInContext(code, bac);
  const resultat = await eval(`(async () => { ${entree.scenario} })()`);
  process.stdout.write("\n@@" + JSON.stringify({ resultat, erreurs, appels, dialogues, ouvertures }));
  process.exit(0);
})().catch((e) => { process.stderr.write(String(e && e.stack || e)); process.exit(1); });
'''


@pytest.fixture
def page(app):
    """`page(scenario, chemin="/", hash="", leaflet=False, avant=())` : joue un scénario dans la page de l'app."""
    if not _NODE:
        pytest.skip("node absent : les scripts du front ne peuvent pas être exécutés")
    from werkzeug.serving import make_server

    logging.getLogger("werkzeug").setLevel(logging.ERROR)
    http = make_server("127.0.0.1", 0, app, threaded=True)
    threading.Thread(target=http.serve_forever, args=(0.02,), daemon=True).start()

    def jouer(scenario, chemin="/", hash="", leaflet=False, avant=()):
        entree = {
            "base": f"http://127.0.0.1:{http.server_port}",
            "chemin": chemin,
            "hash": hash,
            "leaflet": leaflet,
            "avant": list(avant),
            "scenario": scenario,
        }
        node = _Popen([_NODE, "-e", MOTEUR], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        sortie, err = node.communicate(json.dumps(entree).encode(), timeout=30)
        assert node.returncode == 0, "scénario interrompu : " + err.decode("utf-8", "replace")[:1500]
        return SimpleNamespace(**json.loads(sortie.decode("utf-8").rsplit("@@", 1)[1]))

    yield jouer
    http.shutdown()
    http.server_close()


@pytest.fixture
def magasin(commerce):
    """Commerce tel que l'import OSM le crée (`is_chain` toujours renseigné)."""
    return lambda **champs: commerce(**({"is_chain": 0} | champs))


@pytest.fixture
def analyse(db):
    def enregistrer(ligne, etat, score, problemes):
        db.save_analysis(ligne["osm_id"], etat, score, problemes, ligne["website"], ligne["website"])

    return enregistrer


@pytest.fixture
def brouillon(db, magasin):
    """Fabrique : un commerce avec un email et son brouillon ; renvoie l'identifiant du brouillon."""
    lot = db.new_email_batch()

    def creer(nom, corps="Texte rédigé par Claude."):
        b = magasin(name=nom, email=f"contact{db.count()}@exemple.test")
        return db.save_email_draft(lot, b["osm_id"], b["email"], f"Votre site, {nom}", corps, [])

    return creer


@pytest.fixture
def osm_simule(monkeypatch):
    """Géocodage et Overpass simulés : `.elements` à renvoyer, `.requetes` reçues, `.attendre` (Event) pour bloquer."""
    from prospection import assistant, osm

    monkeypatch.setattr(assistant, "_cache", {})  # l'app garde 15 min les zones téléchargées, même d'un test à l'autre
    etat = SimpleNamespace(elements=[], requetes=[], attendre=None)

    def geocode(zone, db, country="fr"):
        return {"kind": "around", "label": zone, "lat": 45.44, "lon": 4.39, "rank": 30, "type": "square"}

    def run_overpass(requete, *a, **k):
        etat.requetes.append(requete)
        if etat.attendre:
            etat.attendre.wait(15)
        return etat.elements

    monkeypatch.setattr(osm, "geocode", geocode)
    monkeypatch.setattr(osm, "run_overpass", run_overpass)
    return etat


def boulangerie(numero, **tags):
    tags = {"name": f"Boulangerie {numero}", "shop": "bakery"} | tags
    return {"type": "node", "id": numero, "lat": 45.44, "lon": 4.39 + numero / 10000, "tags": tags}


CHOISIR_BOULANGERIES = """
  await avancer(100);
  await saisir("#zone", "Place Jacquard, Saint-Étienne");
  await clic("#w-locate");
  await clic('#w-popular [data-type="shop=bakery"]');
"""
OUVRIR_FICHE = """
  await avancer(100);
  await aller("resultats");
  await clic("#rows tr");
"""
SANS_NOTION = """
  simuler("/api/settings", { ok: true, message: "" });
  simuler("/api/weekly", { zones: [], status: "", known_zones: [] });
"""


# ---------------------------------------------------------------- Sécurité


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B02 nom OSM inséré en HTML dans la carte de la tournée")
def test_b02_nom_hostile_dans_la_tournee(page, magasin):
    magasin(name='Pizza <img src=x onerror="fetch(1)">')
    r = page(
        """
        return carte.infobulles.map(rendreInfobulle).map((d) => ({ texte: d.textContent, images: d.querySelectorAll("img").length }));
        """,
        chemin="/tournee",
        leaflet=True,
    )
    assert len(r.resultat) == 1, f"une infobulle attendue : {r}"
    assert r.resultat[0]["images"] == 0, f"B02 : le nom du commerce devient une balise active, {r.resultat}"


def test_donnees_hostiles_echappees_dans_l_app(page, db, magasin, analyse):
    """Partout ailleurs, les textes venus d'OSM, de Notion et de Claude restent du texte."""
    x = "<img src=x onerror=alert(1)>\"'>"
    b = magasin(name=x, address=x, category=x, email=x, phone=x, website="http://x.test/" + x, social=x, opening_hours=x, zone=x)
    analyse(b, "Faible", 40, [x])
    db.save_notion_manual({b["osm_id"]: {"Statut": x, "Assigné à": x, "Relancer le": x, "Potentiel": x, "Note potentiel": x}})
    db.save_notion(b["osm_id"], "page-1", "h")
    envoye = db.save_email_draft(db.new_email_batch(), b["osm_id"], x, x, x, [x])
    db.mark_email_sent(envoye, x, x, "2026-01-05T10:00:00+00:00", True)
    db.save_email_draft(1, b["osm_id"], x, x, x, [x])
    db.save_filter(x, {"q": x})
    r = page(
        """
        const h = "<img src=x>";
        simuler("/api/emails/check", { to_send: [{ id: 2, name: h, to: h, actual_to: h }], excluded: [{ name: h, reason: h }],
          test_mode: true, test_address: h, delay_s: 20, daily_max: 40 });
        await avancer(100);
        await aller("resultats"); await clic("#rows tr");
        const bulles = carte.infobulles.map(rendreInfobulle);
        await aller("tableau"); await aller("emails"); await clic("#em-send");
        return { bulles: bulles.length, imagesBulles: bulles.reduce((n, d) => n + d.querySelectorAll("img").length, 0),
          lignes: document.querySelectorAll("#rows tr").length, fiche: $("#drawer-body h2").textContent, modale: visible(".modal"),
          images: document.querySelectorAll("img").filter((e) => !e.classList.contains("logo")).length };
        """,
        leaflet=True,
    ).resultat
    assert r["lignes"] == 1 and r["bulles"] >= 1 and r["modale"], r
    assert r["fiche"] == x
    assert (r["images"], r["imagesBulles"]) == (0, 0)


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B60 bibliothèques chargées depuis unpkg sans empreinte")
@pytest.mark.parametrize("chemin", ["/", "/tournee"])
def test_b60_bibliotheques_externes(client, chemin):
    from bs4 import BeautifulSoup

    soupe = BeautifulSoup(client.get(chemin).get_data(as_text=True), "html.parser")
    adresses = [(e.get("src") or e.get("href"), e) for e in soupe.select("script[src], link[rel=stylesheet]")]
    externes = [a for a, e in adresses if a.startswith(("http:", "https:", "//")) and not e.get("integrity")]
    assert externes == [], f"B60 : code externe chargé sans contrôle d'intégrité, {externes}"


def test_sans_leaflet_le_reste_fonctionne(page, magasin):
    """Hors ligne, seule la carte manque : aucun script ne s'arrête et le tableau se remplit."""
    magasin(name="Chez Léa")
    r = page(OUVRIR_FICHE + 'return { carte: texte("#map"), lignes: texte("#rows"), fiche: texte("#drawer-body h2") };')
    assert r.erreurs == []
    assert r.resultat["carte"] == "Carte indisponible (pas de connexion Internet ?)"
    assert "Chez Léa" in r.resultat["lignes"] and r.resultat["fiche"] == "Chez Léa"


# ---------------------------------------------------------------- Tâches de fond


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B61 fin d'une tâche rapide jamais signalée")
def test_b61_synchro_sans_token(page, cfg, magasin):
    cfg.env(NOTION_TOKEN="")
    magasin()
    r = page(
        """
        await avancer(100); await aller("notion");
        simuler("/api/job", async () => { await tacheFinie(); });        // la tâche échoue avant le premier relevé
        await clic("#btn-sync"); await avancer(3000);
        return { tache: await tacheFinie(), message: texteVu("#toast"), page: texteVu("#view-notion") };
        """
    ).resultat
    erreur = "Aucun token Notion"
    assert r["tache"]["status"] == "error" and erreur in r["tache"]["message"], r
    assert erreur in r["message"] + r["page"], f"B61 : la synchro a échoué, seul message affiché : {r['message']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B61 fin d'une tâche rapide jamais signalée")
def test_b61_recherche_rapide(page, osm_simule):
    osm_simule.elements = [boulangerie(1)]
    r = page(
        CHOISIR_BOULANGERIES
        + """
        await clic("#w-preview"); await tacheFinie(); await avancer(1000);
        simuler("/api/job", async () => { await tacheFinie(); });
        await clic("#w-launch"); await avancer(3000);
        return { tache: await tacheFinie(), bilan: visible("#progress-done"), historique: texte("#history") };
        """
    ).resultat
    assert r["tache"]["kind"] == "search" and r["tache"]["status"] == "done", r
    assert r["bilan"], f"B61 : recherche terminée, aucun bilan affiché, historique : {r['historique']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B63 filtres de l'utilisateur effacés après une tâche")
def test_b63_filtres_conserves_apres_une_tache(page, db, magasin):
    magasin(name="Boulangerie Michelet", zone="Jacquard")
    db.finish_search(db.start_search("Jacquard", ["boutiques"]), "terminée", 1, 1, 0)
    r = page(
        """
        await avancer(100); await aller("resultats");
        await clic("#f-reset"); await saisir("#f-text", "michelet"); await avancer(400);
        const avant = $("#f-text").value;
        await aller("notion");
        const t = tache("sync", { result: { created: 0, updated: 0, unchanged: 1, excluded: 0, errors: [], duplicates_existing: 0, total_notion: 1 } });
        simuler("/api/sync", { ok: true });
        await clic("#btn-sync"); await avancer(5000);
        const bilan = visible("#sync-result");
        await aller("resultats");
        const derniere = appels.filter((a) => a.chemin.startsWith("/api/businesses")).at(-1).chemin;
        return { avant, bilan, fin: t.courante().status, apres: $("#f-text").value, requete: decodeURIComponent(derniere) };
        """
    ).resultat
    assert r["avant"] == "michelet" and r["fin"] == "done" and r["bilan"], r
    assert r["apres"] == "michelet", f"B63 : filtres remplacés par la dernière zone, {r['requete']}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B64 envoi impossible à annuler depuis l'interface")
def test_b64_annuler_un_envoi(page):
    r = page(
        """
        await avancer(2000);
        const boutons = document.querySelectorAll("button").filter((b) => visible(b) && /annuler|arrêter|stop/i.test(b.textContent));
        const envoi = visible("#em-send-progress");
        for (const b of boutons) await clic(b);
        return { envoi, boutons: boutons.map(texte), annule: appels.some((a) => a.chemin === "/api/cancel") };
        """,
        hash="#emails",
        avant=['tache("send", {}, 1000); simuler("/api/cancel", { ok: true });'],
    ).resultat
    assert r["envoi"], f"l'envoi en cours doit être affiché : {r}"
    assert r["annule"], "B64 : aucun bouton visible n'annule l'envoi en cours"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B162 fiches refusées par Notion passées sous silence")
def test_b162_erreurs_notion_apres_recherche(page):
    resultat = {"found": 3, "new": 3, "gone": 0, "analysed": 0, "notion": {"created": 0, "updated": 0, "errors": 3}}
    r = page(
        'await avancer(5000); return { visible: visible("#progress-done"), bilan: texte("#progress-done") };',
        avant=[f'tache("search", {{ result: {json.dumps(resultat)} }});'],
    ).resultat
    assert r["visible"] and "Notion" in r["bilan"], r
    dit = any(mot in r["bilan"].lower() for mot in ("erreur", "échec", "refus"))
    assert dit, f"B162 : 3 fiches refusées par Notion, bilan affiché : {r['bilan']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B167 message qui cite un bouton inexistant")
def test_b167_bouton_reprendre(page, magasin):
    magasin(website="http://boulangerie.exemple.test")
    r = page(
        """
        await avancer(5000);
        return { message: texte("#progress-done"), boutons: document.querySelectorAll("button").map(texte), reprise: visible("#pending-banner") };
        """,
        avant=['tache("search", { status: "cancelled", message: "Annulé." });'],
    ).resultat
    assert r["reprise"] and "Annulé." in r["message"], r
    for cite in re.findall("« (.+?) »", r["message"]):
        assert any(cite in b for b in r["boutons"]), f"B167 : le message renvoie au bouton « {cite} », absent de la page"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B168 liste affichée non rechargée en fin de tâche")
def test_b168_resultats_ouverts_pendant_la_tache(page):
    r = page(
        'await avancer(9000); return { fin: globalThis.t.courante().status, compte: texte("#results-count") };',
        hash="#resultats",
        avant=[
            """globalThis.t = tache("search", { result: { found: 1, new: 1 } }, 6);
            simuler("/api/businesses", () => ({ json: { total: globalThis.t.courante().status === "done" ? 2 : 1, rows: [], states: {} } }));"""
        ],
    ).resultat
    assert r["fin"] == "done", r
    assert r["compte"] == "2 commerces", f"B168 : la tâche est finie, la liste ouverte en reste à {r['compte']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B172 tâche d'emails annoncée comme une recherche")
@pytest.mark.parametrize("genre", ["emails", "send", "preview"])
def test_b172_libelle_de_la_tache(page, genre):
    r = page(
        'await avancer(500); return { visible: visible("#mini-job"), titre: texte("#mini-job .mini-title") };',
        avant=[f'tache("{genre}", {{}}, 1000);'],
    ).resultat
    assert r["visible"], r
    assert not r["titre"].startswith("Recherche"), f"B172 : tâche {genre} annoncée « {r['titre']} »"


# ---------------------------------------------------------------- Assistant de recherche


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B62 critère changé pendant l'aperçu")
def test_b62_critere_change_pendant_l_apercu(page, osm_simule):
    osm_simule.elements = [boulangerie(1, phone="04 77 00 00 01"), boulangerie(2)]
    r = page(
        CHOISIR_BOULANGERIES
        + """
        simuler("/api/assist/search", { ok: true });
        await clic("#w-preview");
        await clic("#w-phone");                                            // nouveau critère pendant l'aperçu
        await tacheFinie(); await avancer(3000);
        await clic("#w-launch");
        return { coche: $("#w-phone").checked, envoyes: appels.filter((a) => a.chemin === "/api/assist/search").map((a) => a.corps) };
        """
    ).resultat
    assert r["coche"], r
    sans_telephone = [e for e in r["envoyes"] if not e["require_phone"]]
    assert sans_telephone == [], "B62 : la recherche part sans « Seulement ceux qui ont un téléphone », pourtant coché"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B62 critère changé pendant l'aperçu")
def test_b62_apercu_redemande_pendant_l_apercu(page, app, osm_simule):
    osm_simule.elements = [boulangerie(1, phone="04 77 00 00 01"), boulangerie(2)]
    osm_simule.attendre = threading.Event()
    app.add_url_rule("/test/liberer", "liberer", lambda: osm_simule.attendre.set() or "")
    r = page(
        CHOISIR_BOULANGERIES
        + """
        await clic("#w-preview"); await avancer(900);
        await clic("#w-phone"); await clic("#w-preview"); await avancer(900);
        await vraiFetch(entree.base + "/test/liberer"); await tacheFinie(); await avancer(3000);
        const gardes = document.querySelectorAll("#w-summary .kpi").find((k) => texte(k).includes("gardés"));
        return { coche: $("#w-phone").checked, gardes: gardes ? texte(gardes) : null, lancable: !$("#w-launch").disabled };
        """
    ).resultat
    assert r["coche"], r
    trompeur = r["lancable"] and r["gardes"] == "2gardés"
    assert not trompeur, "B62 : l'aperçu annonce 2 commerces gardés pour les critères affichés, un seul a un téléphone"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B42 catégorie entière ignorée si un type est coché")
def test_b42_types_et_categorie(page, osm_simule):
    r = page(
        CHOISIR_BOULANGERIES
        + """
        await clic('[data-group="artisans"]');
        const annonce = texte("#w-selcount");
        await clic("#w-preview"); await tacheFinie();
        return { annonce };
        """
    ).resultat
    assert r["annonce"] == "1 type + 1 catégorie entière choisi(s)" and len(osm_simule.requetes) == 1, r
    assert '["craft"]' in osm_simule.requetes[0], "B42 : la requête ne cherche que les boulangeries, pas les artisans"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B75 types au-delà du 60e ignorés sans le dire")
def test_b75_plus_de_60_types(page, osm_simule):
    r = page(
        """
        await avancer(100); await saisir("#zone", "Place Jacquard"); await clic("#w-locate");
        for (const c of document.querySelectorAll("#w-groups [data-type]").slice(0, 65)) c.click();
        const annonce = texte("#w-selcount");
        await clic("#w-preview"); await tacheFinie(); await avancer(1000);
        return { annonce, bilan: texte("#w-summary") };
        """
    ).resultat
    assert r["annonce"] == "65 types choisi(s)" and len(osm_simule.requetes) == 1, r
    cherches = osm_simule.requetes[0].count("nwr[")
    assert cherches == 65, f"B75 : 65 types choisis, {cherches} cherchés, bilan : {r['bilan']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B174 lieu vérifié différent du lieu saisi")
def test_b174_zone_changee_pendant_la_verification(page, osm_simule):
    r = page(
        """
        await avancer(100);
        const lente = retenir("/api/assist/locate");
        await saisir("#zone", "Lyon"); await clic("#w-locate");
        await saisir("#zone", "Marseille");
        await lente.lacher();
        return { saisi: $("#zone").value, affiche: texte("#w-where") };
        """
    ).resultat
    assert r["saisi"] == "Marseille", r
    assert "Lyon" not in r["affiche"], f"B174 : « Marseille » saisi, lieu validé : {r['affiche']!r}"


# ---------------------------------------------------------------- Résultats, carte, fiche et tournée


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B161 carte remplacée par la réponse d'un ancien filtre")
def test_b161_carte_et_reponse_tardive(page, magasin):
    magasin(name="Alpha", lat=45.1)
    magasin(name="Beta", lat=45.2)
    r = page(
        """
        await avancer(100); await aller("resultats");
        const lente = retenir("/api/points");
        await saisir("#f-text", "Alpha"); await avancer(400);
        await saisir("#f-text", "Beta"); await avancer(400);
        const avant = carte.points.map((m) => m.pos[0]);
        await lente.lacher();
        return { avant, apres: carte.points.map((m) => m.pos[0]), tableau: texte("#rows .name") };
        """,
        leaflet=True,
    ).resultat
    assert r["avant"] == [45.2] and r["tableau"] == "Beta", r
    assert r["apres"] == [45.2], f"B161 : le tableau montre Beta, la carte montre Alpha (latitudes {r['apres']})"


CERTIFICAT = "Le certificat de sécurité du site est invalide ou expiré : les navigateurs affichent un avertissement."
LIEN_MORT = "Le lien du site indiqué dans les annuaires (OpenStreetMap) mène à une page qui n'existe plus."


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B66 problème reformulé à tort en « domaine expiré »")
@pytest.mark.parametrize("probleme", [CERTIFICAT, LIEN_MORT], ids=["certificat", "lien_mort"])
def test_b66_fiche_appel_probleme_deforme(page, magasin, analyse, probleme):
    analyse(magasin(website="https://lea.exemple.test"), "Faible", 55, [probleme])
    appel = page(OUVRIR_FICHE + 'return texte("#call-sheet");').resultat
    assert "Bonjour" in appel
    assert "ne répond plus" not in appel, f"B66 : le site répond, mais la fiche fait dire : {appel!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B67 fiche d'appel fausse si le site n'a pas été analysé")
@pytest.mark.parametrize("site", ["https://lea.exemple.test", ""], ids=["site_non_analyse", "sans_site"])
def test_b67_fiche_appel_site_non_analyse(page, magasin, site):
    magasin(website=site)
    r = page(OUVRIR_FICHE + 'return { appel: texte("#call-sheet"), fiche: texte("#drawer-body") };').resultat
    assert "Non analysé" in r["fiche"] and "Bonjour" in r["appel"], r
    assert "plutôt réussi" not in r["appel"], f"B67 : site jamais analysé, la fiche fait dire : {r['appel']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B67 fiche d'appel fausse si le site n'a pas été analysé")
def test_b67_fiche_appel_site_non_verifiable(page, magasin, analyse):
    note = (
        "Le site existe mais bloque les visites automatiques (code 403, protection anti-robots) : "
        "à regarder à la main avant d'appeler."
    )
    analyse(magasin(website="https://lea.exemple.test"), "Non vérifiable (à regarder)", None, [note])
    appel = page(OUVRIR_FICHE + 'return texte("#call-sheet");').resultat
    assert "Bonjour" in appel
    assert "visites automatiques" not in appel, f"B67 : note interne lue au commerçant : {appel!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B163 nom de l'expéditeur périmé dans la fiche d'appel")
def test_b163_nom_enregistre_puis_fiche(page, cfg, magasin):
    cfg.env(EXPEDITEUR_NOM="")
    magasin()
    r = page(
        SANS_NOTION
        + """
        await avancer(100); await aller("reglages");
        await saisir("#es-sender", "Camille"); await clic('#email-settings-form button[type="submit"]');
        const enregistre = $("#es-sender").value;
        await aller("resultats"); await clic("#rows tr");
        return { enregistre, appel: texte("#call-sheet") };
        """
    ).resultat
    assert r["enregistre"] == "Camille", r
    assert "Camille" in r["appel"], f"B163 : nom enregistré, la fiche dit encore {r['appel'][:60]!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B164 rayon de recherche lu dans la fiche d'appel")
def test_b164_rayon_dans_la_fiche(page, db, magasin, osm_simule):
    from prospection import assistant

    zone = assistant.resolve_area({"zone": "Place Jacquard, Saint-Étienne", "scope": "radius", "radius_m": 500}, db)[1]
    magasin(zone=zone)
    appel = page(OUVRIR_FICHE + 'return texte("#call-sheet");').resultat
    assert "Place Jacquard" in appel
    assert "500" not in appel, f"B164 : {appel[:150]!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B165 « Réanalyser » remplace la fiche ouverte entre-temps")
def test_b165_reanalyse_lente(page, magasin):
    magasin(name="Alpha", website="https://alpha.exemple.test")
    magasin(name="Beta")
    r = page(
        """
        await avancer(100); await aller("resultats");
        simuler("/api/reanalyze", {}); const lente = retenir("/api/reanalyze");
        const ligne = (n) => document.querySelectorAll("#rows tr").find((l) => texte(l).includes(n));
        await clic(ligne("Alpha")); await clic("#btn-reanalyze"); await clic("#drawer-close");
        await clic(ligne("Beta")); await saisir("#pot-note", "gérante intéressée");
        const avant = texte("#drawer-body h2");
        await lente.lacher(); await avancer(400);
        return { avant, apres: texte("#drawer-body h2"), note: $("#pot-note").value };
        """
    ).resultat
    assert r["avant"] == "Beta", r
    fiche = (r["apres"], r["note"])
    assert fiche == ("Beta", "gérante intéressée"), f"B165 : fiche Beta remplacée par {r['apres']}, note tapée perdue"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B170 fiche d'un commerce inaccessible au clavier")
def test_b170_fiche_au_clavier(page, magasin):
    magasin()
    r = page(
        """
        await avancer(100); await aller("resultats");
        return { lignes: document.querySelectorAll("#rows tr").length,
          focus: document.querySelectorAll("#rows [tabindex], #rows a[href], #rows button").length };
        """
    ).resultat
    assert r["lignes"] == 1, r
    assert r["focus"] >= 1, "B170 : rien dans une ligne du tableau ne prend le focus, la fiche ne s'ouvre qu'à la souris"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B171 jeu de filtres inutilisable si son nom a deux espaces")
def test_b171_nom_de_filtre(page, magasin):
    magasin()
    r = page(
        """
        await avancer(100); await aller("resultats");
        await saisir("#f-text", "pizza");
        reponseDialogue.prompt = () => "Restos  sans site"; await clic("#f-save");
        await clic("#f-reset");
        const option = document.querySelectorAll("#f-saved option").at(-1);
        await saisir("#f-saved", option.value); await avancer(400);
        return { option: option.textContent, texte: $("#f-text").value };
        """
    ).resultat
    assert r["option"].startswith("Restos"), r
    assert r["texte"] == "pizza", "B171 : le jeu de filtres choisi dans la liste ne se charge pas"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B173 potentiel et note venus de Notion abîmés")
@pytest.mark.parametrize(
    ("potentiel", "note"),
    [("Fort", "Gérant intéressé\nRappeler mardi"), ("Très fort", "Rappeler mardi")],
    ids=["note_sur_deux_lignes", "option_ajoutee_dans_notion"],
)
def test_b173_enregistrer_sans_rien_changer(page, db, magasin, potentiel, note):
    db.save_potential(magasin()["osm_id"], potentiel, note, dirty=False)
    envoyes = page(
        OUVRIR_FICHE
        + """
        await clic("#pot-save");
        return appels.filter((a) => a.chemin === "/api/potential").map((a) => a.corps);
        """
    ).resultat
    assert len(envoyes) == 1, envoyes
    recu = (envoyes[0]["potential"], envoyes[0]["note"])
    assert recu == (potentiel, note), f"B173 : enregistré sans rien changer, {(potentiel, note)} devient {recu}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B76 noms de rue abîmés dans la tournée")
@pytest.mark.parametrize(
    ("adresses", "rues"),
    [
        (["12 Rue du 11 Novembre 1918, 42000 Saint-Étienne"], ["Rue du 11 Novembre 1918"]),
        (["14 bis Rue Michelet, 42000 Saint-Étienne", "16 Rue Michelet, 42000 Saint-Étienne"], ["Rue Michelet"]),
    ],
    ids=["date_dans_le_nom", "numero_bis"],
)
def test_b76_rues_de_la_tournee(client, magasin, adresses, rues):
    from bs4 import BeautifulSoup

    for a in adresses:
        magasin(address=a)
    soupe = BeautifulSoup(client.get("/tournee").get_data(as_text=True), "html.parser")
    assert soupe.h1.get_text().startswith(f"Tournée terrain — {len(adresses)} commerce")
    titres = [h.contents[0].strip() for h in soupe.select("h2")]
    assert titres == rues, f"B76 : titres de rue imprimés {titres}"


# ---------------------------------------------------------------- Emails et réglages


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B65 corrections des autres brouillons perdues")
@pytest.mark.parametrize("action", ["save", "remove", "regen"])
def test_b65_corrections_non_enregistrees(page, brouillon, action):
    a, b = brouillon("Alpha"), brouillon("Beta")
    r = page(
        f"""
        simuler("/api/emails/regenerate", {{ ok: true }});
        await avancer(500);
        await saisir('.draft[data-id="{b}"] textarea', "Texte corrigé à la main.");
        await clic('.draft[data-id="{a}"] [data-act="{action}"]'); await avancer(500);
        return {{ actions: appels.filter((x) => /emails\\/(draft|remove|regenerate)$/.test(x.chemin)).length,
          texte: $('.draft[data-id="{b}"] textarea').value }};
        """,
        hash="#emails",
    ).resultat
    assert r["actions"] >= 1, r
    assert r["texte"] == "Texte corrigé à la main.", f"B65 : le brouillon Beta est revenu à {r['texte']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B68 rédaction lancée sans avoir choisi de filtres")
def test_b68_resultats_filtres_jamais_ouverts(page, db, magasin):
    for i in range(3):
        db.save_potential(magasin(email=f"c{i}@exemple.test")["osm_id"], "Fort", None, dirty=False)
    r = page(
        """
        simuler("/api/emails/prepare", { ok: true, count: 3 });
        await avancer(500);
        await clic('input[name="em-use"][value="filters"]');
        const consigne = texte("#em-estimate");
        await clic("#em-prepare");
        return { consigne, demandes: appels.filter((a) => a.chemin === "/api/emails/prepare").map((a) => a.corps) };
        """,
        hash="#emails",
    )
    demandes = r.resultat["demandes"]
    assert "Ouvrez d'abord l'onglet Résultats" in r.resultat["consigne"], r
    assert demandes == [], f"B68 : rédaction demandée après « {r.dialogues[-1]} », sélection envoyée {demandes[0]}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B69 raison des échecs de rédaction jamais affichée")
def test_b69_raison_des_echecs(page, db, magasin, monkeypatch):
    from prospection import emails

    raison = "Clé API Anthropic refusée"

    def refuser(*a, **k):
        raise emails.EmailError(raison + " : vérifiez-la dans Réglages.")

    monkeypatch.setattr(emails, "draft_with_claude", refuser)
    db.save_potential(magasin(email="c@exemple.test")["osm_id"], "Fort", None, dirty=False)
    r = page(
        """
        await avancer(500); await clic("#em-prepare"); await tacheFinie(); await avancer(3000);
        return { tache: await tacheFinie(), message: texteVu("#toast"), page: texteVu("#view-emails") };
        """,
        hash="#emails",
    ).resultat
    assert raison in str(r["tache"]["result"].get("errors")), r
    assert raison in r["message"] + r["page"], f"B69 : seul message affiché : {r['message']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B104 estimation qui ignore le filtre de priorité")
def test_b104_estimation_et_preparation(page, db, magasin, monkeypatch):
    from prospection import emails

    monkeypatch.setattr(emails, "draft_with_claude", lambda *a, **k: ("Votre site", "Bonjour."))
    for priorite in (95, 60, 20):
        db.save_priority(magasin(email=f"p{priorite}@exemple.test")["osm_id"], priorite, "")
    r = page(
        """
        await avancer(100); await aller("resultats"); await saisir("#f-pmin", "50"); await avancer(400);
        await aller("emails"); await clic('input[name="em-use"][value="filters"]');
        const estime = +texte("#em-estimate b");
        await clic("#em-prepare"); const t = await tacheFinie();
        return { estime, rediges: t.result.drafts, tableau: texte("#results-count") };
        """
    )
    assert r.resultat["rediges"] == 2 and r.resultat["tableau"] == "2 commerces", r
    assert r.resultat["estime"] == 2, f"B104 : 2 brouillons rédigés, l'app annonçait « {r.dialogues[-1]} »"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B166 bouton resté sur « Rédaction… » après une erreur")
def test_b166_regenerer_en_erreur(page, brouillon):
    brouillon("Alpha")
    r = page(
        """
        simuler("/api/emails/regenerate", () => ({ statut: 400, json: { error: "Limite de l'API Claude atteinte" } }));
        await avancer(500);
        const b = $('.draft [data-act="regen"]'), avant = texte(b);
        await clic(b);
        return { avant, apres: texte(b), actif: !b.disabled, message: texte("#toast") };
        """,
        hash="#emails",
    ).resultat
    assert r["avant"] == "Régénérer" and r["actif"] and "Limite" in r["message"], r
    assert r["apres"] == "Régénérer", f"B166 : l'erreur est passée, le bouton affiche toujours {r['apres']!r}"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B33 « Marquer Contacté » proposé pour un statut plus avancé")
@pytest.mark.parametrize("statut", ["Client", "Intéressé", "Relancé", "Ne pas contacter"])
def test_b33_marquer_contacte(page, db, magasin, statut):
    b = magasin(email="c@exemple.test")
    d = db.save_email_draft(db.new_email_batch(), b["osm_id"], b["email"], "Objet", "Corps", [])
    db.mark_email_sent(d, b["email"], "Corps", "2026-01-05T10:00:00+00:00", False)
    db.save_notion(b["osm_id"], "page-1", "h")
    db.save_notion_manual({b["osm_id"]: {"Statut": statut}})
    r = page('await avancer(500); return texte("#em-history");', hash="#emails").resultat
    assert statut in r, r
    assert "Marquer Contacté" not in r, f"B33 : un clic remplacerait « {statut} » par « Contacté » dans Notion"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B101 champ vidé annoncé enregistré mais ignoré")
def test_b101_vider_un_reglage(page):
    r = page(
        SANS_NOTION
        + """
        await avancer(100); await aller("reglages");
        const avant = $("#es-test").value;
        await saisir("#es-test", ""); await clic('#email-settings-form button[type="submit"]');
        return { avant, apres: $("#es-test").value, message: texte("#toast") };
        """
    ).resultat
    assert r["avant"] == "boite-test@exemple.test", r
    trompeur = r["apres"] == r["avant"] and "enregistrés" in r["message"]
    assert not trompeur, f"B101 : « {r['message']} », mais l'adresse effacée {r['apres']} est toujours là"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B169 vérification avant envoi sans attente visible")
def test_b169_double_clic_sur_envoyer(page, brouillon):
    brouillon("Alpha")
    fenetres = page(
        """
        await avancer(500);
        const lente = retenir("/api/emails/check");
        await clic("#em-send"); await clic("#em-send");
        await lente.lacher();
        return document.querySelectorAll(".modal").length;
        """,
        hash="#emails",
    ).resultat
    assert fenetres >= 1, "la confirmation doit s'ouvrir"
    assert fenetres == 1, f"B169 : {fenetres} fenêtres de confirmation superposées"


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B169 vérification avant envoi sans attente visible")
def test_b169_correction_pendant_la_verification(page, db, brouillon):
    d = brouillon("Alpha")
    r = page(
        """
        simuler("/api/emails/send", { ok: true });
        await avancer(500);
        const lente = retenir("/api/emails/check");
        await clic("#em-send");
        const champ = $(".draft textarea"), modifiable = !champ.disabled;
        if (modifiable) await saisir(champ, "Correction de dernière minute.");
        await lente.lacher(); await clic("#m-ok");
        return { modifiable, envoye: appels.some((a) => a.chemin === "/api/emails/send") };
        """,
        hash="#emails",
    ).resultat
    corps = db.get_email_draft(d)["body"]
    assert r["envoye"], r
    perdue = r["modifiable"] and corps != "Correction de dernière minute."
    assert not perdue, f"B169 : correction tapée avant la confirmation, l'email part avec {corps!r}"


def test_rien_ne_part_sans_confirmation(page, brouillon):
    """« Envoyer… » ouvre une confirmation ; Annuler n'envoie rien ; Envoyer transmet les identifiants et `confirmed`."""
    d = brouillon("Alpha")
    r = page(
        """
        simuler("/api/emails/send", { ok: true });
        const envois = () => appels.filter((a) => a.chemin === "/api/emails/send").map((a) => a.corps);
        await avancer(500);
        await clic("#em-send"); const modale = texte(".modal"); await clic("#m-cancel"); const annule = envois();
        await clic("#em-send"); await clic("#m-ok");
        return { modale, annule, envoye: envois(), ouverte: !!document.querySelector(".modal") };
        """,
        hash="#emails",
    ).resultat
    assert "Mode test : les 1 emails partiront vers boite-test@exemple.test, pas vers les commerces." in r["modale"]
    assert r["annule"] == [] and r["envoye"] == [{"ids": [d], "confirmed": True}] and not r["ouverte"]


@pytest.mark.parametrize(("tape", "envoye"), [("desactiver", False), (None, False), ("DESACTIVER", True)])
def test_desactiver_le_mode_test_demande_le_mot_exact(page, tape, envoye):
    r = page(
        SANS_NOTION
        + f"""
        await avancer(100); await aller("reglages");
        reponseDialogue.prompt = () => ({json.dumps(tape)});
        await clic("#es-toggle");
        return {{ corps: appels.filter((a) => a.methode === "POST" && a.chemin === "/api/email-settings").map((a) => a.corps),
          mode: texte("#es-mode") }};
        """
    ).resultat
    assert r["corps"] == ([{"test_mode": False, "confirm": "DESACTIVER"}] if envoye else [])
    assert r["mode"].startswith("désactivé" if envoye else "activé")


def test_routes_appelees_par_le_front(app, client):
    """Chaque adresse écrite dans les scripts existe dans l'app, avec la bonne méthode."""
    scripts = "".join(
        client.get(f"/static/{n}.js").get_data(as_text=True)
        for n in ("app", "extras", "assistant", "emails", "maintenance")
    )
    appels = re.findall(r"""\bapi\(\s*["'`](/[a-z./-]+)[^"'`]*["'`]\s*([,)])""", scripts)
    connues: dict[str, set] = {}
    for regle in app.url_map.iter_rules():
        connues.setdefault(regle.rule, set()).update(regle.methods)
    assert len({chemin for chemin, _ in appels}) > 30
    for chemin, suite in appels:
        assert ("POST" if suite == "," else "GET") in connues.get(chemin, ()), (chemin, suite)


# ---------------------------------------------------------------- Mise à jour de l'app


@pytest.mark.xfail(strict=True, raises=AssertionError, reason="B88 erreur de vérification des mises à jour jamais affichée")
def test_b88_erreur_de_mise_a_jour_affichee(page, monkeypatch):
    from prospection import updater

    erreur = "GitHub a répondu 401"
    retour = {"current": "1.0.0", "available": False, "configured": True, "frozen": True, "error": erreur}
    monkeypatch.setattr(updater, "check", lambda: dict(retour))
    r = page(
        SANS_NOTION
        + """
        await avancer(1000); const accueil = texteVu("#toast") + " " + texteVu("#update-box");
        await aller("reglages"); await avancer(1000);
        return { recu: await (await vraiFetch(entree.base + "/api/update")).json(), demande: appels.some((a) => a.chemin === "/api/update"),
          version: texteVu("#up-version"), vu: [accueil, texteVu("#toast"), texteVu("#view-reglages")].join(" ") };
        """
    ).resultat
    assert r["demande"] and r["recu"]["error"] == erreur, r
    assert r["version"], "la carte « Mises à jour (GitHub) » doit être remplie"
    assert erreur in r["vu"], f"B88 : la vérification a échoué ({erreur}), rien ne le dit à l'accueil ni dans Réglages"
