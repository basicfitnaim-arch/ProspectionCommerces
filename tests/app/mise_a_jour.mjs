// Mise à jour signée, contre une page de versions simulée. La clé d'essai est créée ici et jetée à la fin.
//   PROSPECTION_TAURI : chemin de l'outil `tauri` (par défaut, celui de front/node_modules).
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { app, attendre, dossier, jusqua, monde } from "./piloter.mjs";

const TAURI = process.env.PROSPECTION_TAURI || "front/node_modules/@tauri-apps/cli/tauri.js";
const travail = mkdtempSync(join(tmpdir(), "prospection-maj-"));
const tauri = (...a) => execFileSync(process.execPath, [TAURI, "signer", ...a], { stdio: "pipe", env: { ...process.env, CI: "true" } });
const cle = (nom) => {
  const chemin = join(travail, nom);
  tauri("generate", "--ci", "-w", chemin, "-p", "essai");
  return { chemin, publique: readFileSync(`${chemin}.pub`, "utf8").trim() };
};
const signer = (fichier, k) => {
  tauri("sign", "-f", k.chemin, "-p", "essai", fichier);
  return readFileSync(`${fichier}.sig`, "utf8");
};
const verifier = (vrai, quoi) => { if (!vrai) throw new Error(quoi); console.log("ok", quoi); };

const [bonne, autre] = [cle("bonne"), cle("autre")];
const paquet = join(travail, "ProspectionCommerces_setup.exe");
copyFileSync("target/debug/examples/faux_installateur.exe", paquet);
const signature = signer(paquet, bonne);
const fausse = signer(paquet, autre);
const corps = readFileSync(paquet);
const modifie = Buffer.from(corps);
modifie[modifie.length - 1] ^= 1;

const page = { version: null, signature, corps };
let demandes = 0;
const serveur = createServer((q, r) => {
  demandes += 1;
  if (q.url === "/latest.json" && page.version) {
    r.setHeader("Content-Type", "application/json");
    r.end(JSON.stringify({ version: page.version, notes: "Essai", pub_date: "2026-12-21T00:00:00Z",
      platforms: { "windows-x86_64": { signature: page.signature, url: `http://127.0.0.1:${serveur.address().port}/paquet_setup.exe` } } }));
  } else if (q.url === "/paquet_setup.exe") r.end(page.corps);
  else { r.statusCode = 404; r.end(); }
});
await new Promise((r) => serveur.listen(0, "127.0.0.1", r));
const marque = join(travail, "lance.txt");
Object.assign(process.env, { PROSPECTION_VERSIONS: `http://127.0.0.1:${serveur.address().port}`, PROSPECTION_CLE_PUBLIQUE: bonne.publique, PROSPECTION_MARQUE: marque });

const m = await monde(), d = dossier(m, { maj_auto: false });
let f;
try {
  f = await app(m, d.chemin);
  await jusqua(() => f.js("!!window.__TAURI__"), "page prête");
  await attendre(1500);
  verifier(demandes === 0, "ANO-3 : recherche au démarrage coupée, aucune demande sans clic");
  const message = async (nom) => f.js(`window.__TAURI__.core.invoke(${JSON.stringify(nom)}).then((v) => JSON.stringify(v), (e) => e.error)`);
  verifier((await message("chercher_mise_a_jour")).includes("Aucune version n'est encore publiée"), "B88 : une page absente donne une phrase");
  const actuelle = JSON.parse((page.version = "0.0.1", await message("chercher_mise_a_jour"))).installee;
  for (const [version, proposee] of [[actuelle, false], ["1.10.0", false], ["2.0.0-beta.1", false], ["2.1.0", true], ["2.10.0", true]]) {
    page.version = version;
    verifier(!!JSON.parse(await message("chercher_mise_a_jour")).disponible === proposee, `B84 : ${version} ${proposee ? "est" : "n'est pas"} proposée à ${actuelle}`);
  }
  page.corps = modifie;
  verifier((await message("installer_mise_a_jour")).includes("signature de cette version est fausse"), "B15 : un paquet modifié est refusé");
  Object.assign(page, { corps, signature: fausse });
  verifier((await message("installer_mise_a_jour")).includes("signature de cette version est fausse"), "B15 : une autre clé est refusée");
  verifier(!existsSync(marque), "B15 : rien n'a été lancé");
  page.signature = signature;
  // Une tâche en cours : la mise à jour attend.
  const occupe = await f.js(`(async () => {
    const i = window.__TAURI__.core.invoke;
    i("telecharger_region", { region: "rhone-alpes" }).catch(() => {});
    return i("installer_mise_a_jour").then(() => "installée", (e) => e.error);
  })()`);
  verifier(occupe.includes("tâche"), `B18 : refusée pendant une tâche (${occupe})`);
  await f.finDeTache();
  f.commande("installer_mise_a_jour").catch(() => {});
  await jusqua(() => existsSync(marque), "installateur lancé", 20000);
  verifier(true, "une version bien signée lance son installateur");
} catch (e) {
  console.error("ÉCHEC", e.message, f?.erreurs);
  process.exitCode = 1;
} finally {
  await f?.fermer().catch(() => {});
  m.fermer(); serveur.close();
  await attendre(300);
  try { d.effacer(); rmSync(travail, { recursive: true, force: true }); } catch { /* fichier encore ouvert */ }
}
