// Temps entre le lancement de l'app et une fenêtre utilisable : l'état est chargé et la page répond.
//   node tests/perf/demarrage.mjs nouvelle <exe> <dossier de données>
//   node tests/perf/demarrage.mjs ancienne <exe d'une copie sans .env>
// L'app s'ouvre sur un bureau Windows à part (bureau-invisible.ps1) : rien n'apparaît à l'écran.
// Cinq lancements. Le premier compte à part : le profil de WebView2 n'existe pas encore.
import { spawn } from "node:child_process";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { attendre, jusqua } from "../app/piloter.mjs";

const [genre, exe, donnees] = process.argv.slice(2);
const profil = mkdtempSync(join(tmpdir(), "prospection-profil-"));
const PRET = {
  nouvelle: `performance.getEntriesByName("pret")[0]?.startTime`,
  // L'ancienne app a fini de s'ouvrir quand sa première demande d'état a reçu sa réponse.
  ancienne: `performance.getEntriesByType("resource").find((r) => r.name.includes("/api/state") && r.responseEnd)?.responseEnd`,
}[genre];
const resultats = [];
for (let essai = 0; essai < 5; essai += 1) {
  const port = 9900 + essai;
  const p = spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(import.meta.dirname, "bureau-invisible.ps1"), resolve(exe)], {
    windowsHide: true,
    env: { ...process.env, PROSPECTION_DONNEES: donnees, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`, WEBVIEW2_USER_DATA_FOLDER: profil },
    stdio: ["ignore", "pipe", "inherit"],
  });
  const [depart, pid] = await new Promise((r) => createInterface({ input: p.stdout }).once("line", (l) => r(l.split(" ").map(Number))));
  let fini = false;
  p.on("exit", () => { fini = true; });
  const page = await jusqua(async () => (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((x) => x.type === "page" && x.url.startsWith("http")), "fenêtre", 30000);
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => { ws.onopen = r; });
  let numero = 0;
  const evaluer = (expression) => new Promise((resolve) => {
    const id = ++numero;
    const suite = ({ data }) => { const m = JSON.parse(data); if (m.id === id) { ws.removeEventListener("message", suite); resolve(m.result?.result?.value); } };
    ws.addEventListener("message", suite);
    ws.send(JSON.stringify({ id, method: "Runtime.evaluate", params: { expression, returnByValue: true } }));
  });
  const instant = await jusqua(() => evaluer(`(() => { const t = ${PRET}; return t && performance.timeOrigin + t; })()`), "état chargé", 30000);
  resultats.push(Math.round(instant - depart));
  ws.close();
  process.kill(pid);
  await jusqua(() => fini, "arrêt");
  await attendre(700);
}
const [premier, ...suivants] = resultats;
suivants.sort((a, b) => a - b);
console.log(JSON.stringify({ premier_lancement_ms: premier, suivants_ms: suivants, mediane_ms: Math.round((suivants[1] + suivants[2]) / 2) }));
