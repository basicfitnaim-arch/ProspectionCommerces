/** Impression d'une page à laisser au commerçant. Le texte est posé avec `textContent`. */
import type { Constat } from "./types";

export function imprimerConstat(c: Constat) {
  const page = document.createElement("div");
  page.id = "impression";
  const ligne = (balise: string, texte: string) => {
    if (!texte) return;
    const e = document.createElement(balise);
    e.textContent = texte;
    page.append(e);
  };
  ligne("h1", c.commerce);
  ligne("p", c.adresse);
  ligne("p", `Constaté le ${c.date}${c.site ? ` sur ${c.site}` : ""}`);
  const constats = document.createElement("ul");
  constats.style.cssText = "margin:8mm 0;padding-left:6mm;list-style:disc";
  for (const texte of c.constats) {
    const li = document.createElement("li");
    li.textContent = texte;
    constats.append(li);
  }
  page.append(constats);
  ligne("p", c.offre);
  ligne("h2", [c.nom, c.entreprise].filter(Boolean).join(", "));
  for (const contact of c.contacts) ligne("p", contact);
  ligne("small", c.source);
  document.getElementById("impression")?.remove();
  document.body.append(page);
  document.body.classList.add("imprime-constat");
  addEventListener("afterprint", () => { document.body.classList.remove("imprime-constat"); page.remove(); }, { once: true });
  window.print();
}
