// Dessine le décor de l'installateur Windows : plan de quartier, icône et bouton.
// Aucune dépendance : un navigateur sans fenêtre (Edge ou Chrome) photographie une page.
//
//   node outils/dessiner-installateur.mjs
//
// Écrit crates/app/nsis/{fond,bouton}-<échelle>.png : à relancer si l'icône change.
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const app = fileURLToPath(new URL("../crates/app/", import.meta.url));
const NAVIGATEUR = process.env.EDGE ?? "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe";
const icone = `data:image/png;base64,${readFileSync(join(app, "icons", "128x128@2x.png")).toString("base64")}`;
const FOND = "#0e0f11";
// Couleurs d'état du thème sombre (design/tokens.css) : cassé, faible, correct. Vide : site non trouvé.
const ETATS = ["#ff6b66", "#f2a33a", "#3ccb6a", ""];

/** Hasard qui donne toujours la même suite : le dessin ne change pas d'une fois à l'autre. */
function hasard(graine) {
  return () => ((graine = (graine * 16807) % 2147483647) - 1) / 2147483646;
}

/** Un quartier vu de dessus : des îlots séparés par des rues, des bâtiments, et des commerces au bord des rues. */
function plan(largeur, hauteur, cx, cy, creux) {
  const h = hasard(77);
  const coupes = (debut, fin, min, max) => {
    const c = [debut];
    while (c.at(-1) < fin) c.push(c.at(-1) + min + h() * (max - min));
    return c;
  };
  const r = Math.hypot(largeur, hauteur) / 2 + 60;
  const [xs, ys] = [coupes(-r, r, 62, 128), coupes(-r, r, 46, 84)];
  let ilots = "", points = "";
  const angle = -17, a = (angle * Math.PI) / 180;
  for (let i = 1; i < xs.length; i++) for (let j = 1; j < ys.length; j++) {
    const rue = j % 3 === 0 ? 13 : 7;
    const [x, y, l, k] = [xs[i - 1], ys[j - 1], xs[i] - xs[i - 1] - 7, ys[j] - ys[j - 1] - rue];
    ilots += `<rect x="${x}" y="${y}" width="${l}" height="${k}" rx="4" fill="#17191d"/>`;
    for (let bx = x + 4; bx < x + l - 14;) {
      const bl = Math.min(12 + h() * 20, x + l - 4 - bx);
      for (const haut of [true, false]) {
        const bh = k * (0.26 + h() * 0.14);
        ilots += `<rect x="${bx}" y="${haut ? y + 4 : y + k - 4 - bh}" width="${bl - 3}" height="${bh}" rx="1.5" fill="${h() > 0.5 ? "#202329" : "#1c1f24"}"/>`;
      }
      bx += bl;
    }
    if (h() < 0.62) {
      const [u, v] = [x + 10 + h() * (l - 20), y + k + rue / 2];
      const [px, py] = [u * Math.cos(a) - v * Math.sin(a) + cx, u * Math.sin(a) + v * Math.cos(a) + cy];
      const etat = ETATS[Math.floor(h() * ETATS.length)];
      if (Math.hypot(px - cx, (py - cy) * 1.1) > creux) {
        points += etat
          ? `<circle cx="${px}" cy="${py}" r="9" fill="${etat}" opacity=".16"/><circle cx="${px}" cy="${py}" r="4" fill="${etat}"/>`
          : `<circle cx="${px}" cy="${py}" r="3.5" fill="${FOND}" stroke="#a3a3a8" stroke-width="1.6"/>`;
      }
    }
  }
  return `<g transform="translate(${cx} ${cy}) rotate(${angle})">${ilots}</g>${points}`;
}

function page(largeur, hauteur, corps) {
  return `<!doctype html><style>*{margin:0}body{width:${largeur}px;height:${hauteur}px;background:${FOND};overflow:hidden}svg{display:block}</style>
<svg xmlns="http://www.w3.org/2000/svg" width="${largeur}" height="${hauteur}" viewBox="0 0 ${largeur} ${hauteur}">${corps}</svg>`;
}

/** Le plan s'efface vers le bas et autour de l'icône : les textes restent sur un fond uni. */
function decor(largeur, hauteur, plein, cx, cy, cote) {
  return page(largeur, hauteur, `<defs>
    <linearGradient id="bas" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${FOND}" stop-opacity=".1"/><stop offset=".45" stop-color="${FOND}" stop-opacity=".25"/><stop offset=".97" stop-color="${FOND}"/></linearGradient>
    <radialGradient id="creux"><stop offset="0" stop-color="${FOND}" stop-opacity=".9"/><stop offset=".45" stop-color="${FOND}" stop-opacity=".6"/><stop offset="1" stop-color="${FOND}" stop-opacity="0"/></radialGradient>
    <filter id="ombre" x="-50%" y="-50%" width="200%" height="200%"><feDropShadow dy="8" stdDeviation="12" flood-color="#000" flood-opacity=".55"/></filter></defs>
  ${plan(largeur, plein, cx, cy, cote)}
  <circle cx="${cx}" cy="${cy}" r="${cote * 1.7}" fill="url(#creux)"/>
  <rect width="${largeur}" height="${plein}" fill="url(#bas)"/><rect y="${plein - 1}" width="${largeur}" height="${hauteur - plein + 1}" fill="${FOND}"/>
  ${cote ? `<image href="${icone}" x="${cx - cote / 2}" y="${cy - cote / 2}" width="${cote}" height="${cote}" filter="url(#ombre)"/>` : ""}`);
}

const travail = mkdtempSync(join(process.env.TRAVAIL ?? tmpdir(), "dessin-"));
function photographier(html, largeur, hauteur, echelle, sortie) {
  const source = join(travail, "page.html"), image = join(travail, "image.png");
  writeFileSync(source, html);
  const r = spawnSync(NAVIGATEUR, ["--headless", "--no-first-run", "--hide-scrollbars", `--user-data-dir=${join(travail, "profil")}`,
    `--force-device-scale-factor=${echelle}`, `--window-size=${largeur},${hauteur}`, `--screenshot=${image}`, pathToFileURL(source).href], { stdio: "ignore", timeout: 60_000 });
  if (r.error) throw r.error;
  const octets = readFileSync(image);
  const [l, k] = [octets.readUInt32BE(16), octets.readUInt32BE(20)];
  if (l !== Math.round(largeur * echelle) || k !== Math.round(hauteur * echelle)) throw new Error(`${sortie} : ${l} x ${k}`);
  writeFileSync(sortie, octets);
  rmSync(image);
}

try {
  const bouton = page(220, 40, `<rect width="220" height="40" rx="20" fill="#f5f5f7"/>`);
  for (const pour100 of [100, 125, 150, 200]) {
    // Hauteurs multiples de 8 : la taille reste entière à 125 %.
    photographier(decor(600, 216, 216, 300, 112, 88), 600, 216, pour100 / 100, join(app, "nsis", `fond-${pour100}.png`));
    photographier(bouton, 220, 40, pour100 / 100, join(app, "nsis", `bouton-${pour100}.png`));
  }
  console.log("Décors dessinés.");
} finally {
  rmSync(travail, { recursive: true, force: true });
}
