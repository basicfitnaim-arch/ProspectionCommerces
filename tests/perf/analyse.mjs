// Analyse des mêmes sites simulés par l'ancienne et la nouvelle app.
//   node tests/perf/analyse.mjs ancienne|nouvelle <nombre> [dossier des exemples compilés]
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
const [genre, nombre, exemples = "target/release/examples"] = process.argv.slice(2);
const serveur = spawn(`${exemples}/mesures.exe`, ["serveur"], { stdio: ["pipe", "pipe", "inherit"] });
const adresse = await new Promise((r) => createInterface({ input: serveur.stdout }).once("line", r));
const [exe, ...a] = genre === "ancienne"
  ? ["legacy/venv/Scripts/python.exe", "tests/perf/ancienne.py", "analyse", adresse, nombre]
  : [`${exemples}/mesures.exe`, "analyse", adresse, nombre];
const p = spawn(exe, a, { stdio: ["ignore", "inherit", "inherit"] });
p.on("exit", (code) => { serveur.stdin.end(); process.exitCode = code; });
