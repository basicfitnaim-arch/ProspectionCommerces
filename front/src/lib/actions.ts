/** Petites aides partagées entre composants. */
import type { Attachment } from "svelte/attachments";
import { api } from "./api";
import { echouer } from "./messages.svelte";

/** Pose l'élément au niveau de `<body>` : pas de verre dans du verre (DESIGN.md § 5.3). */
export const versCorps: Attachment<HTMLElement> = (element) => {
  document.body.appendChild(element);
  return () => element.remove();
};

const FOCALISABLES = "a[href],button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex='0']";
export const focalisables = (racine: HTMLElement) =>
  [...racine.querySelectorAll<HTMLElement>(FOCALISABLES)].filter((e) => e.offsetParent !== null && !e.closest("[inert]"));

/** Garde Tab dans l'élément. */
export function pieger(e: KeyboardEvent, racine: HTMLElement) {
  if (e.key !== "Tab") return;
  const tous = focalisables(racine), premier = tous[0], dernier = tous.at(-1);
  if (!premier || !dernier) return;
  const actif = document.activeElement;
  // Un clic sur du texte met le focus sur la racine, un bouton désactivé le rend à la page.
  const dehors = !actif || actif === racine || !racine.contains(actif);
  if (e.shiftKey && (dehors || actif === premier)) { e.preventDefault(); dernier.focus(); }
  else if (!e.shiftKey && (dehors || actif === dernier)) { e.preventDefault(); premier.focus(); }
}

/** Les liens du web, les emails et les téléphones s'ouvrent dans les programmes de l'ordinateur, après contrôle par l'app. */
export function intercepterLiens() {
  document.addEventListener("click", (e) => {
    const lien = (e.target as Element).closest<HTMLAnchorElement>('a[href^="http"],a[href^="mailto:"],a[href^="tel:"]');
    if (!lien) return;
    e.preventDefault();
    api.ouvrirLien(lien.href).catch(echouer);
  });
}
