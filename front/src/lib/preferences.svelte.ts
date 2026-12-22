/** Thème et préférences d'affichage. Sombre au départ, l'utilisateur peut choisir clair ou celui du système (DESIGN.md § 5.6, 6.4, 12). */
export type Theme = "system" | "light" | "dark";

const CLE = "prospection.affichage";
const media = (requete: string) => window.matchMedia(requete);
const sombre = media("(prefers-color-scheme: dark)");
const calme = media("(prefers-reduced-motion: reduce)");
const opaque = media("(prefers-reduced-transparency: reduce)");
const contraste = media("(prefers-contrast: more)");

function lire(): { theme: Theme; opaque: boolean } {
  try {
    const { theme, opaque } = JSON.parse(localStorage.getItem(CLE) ?? "{}");
    return { theme: ["light", "system"].includes(theme) ? theme : "dark", opaque: opaque === true };
  } catch {
    return { theme: "dark", opaque: false };
  }
}

class Preferences {
  #garde = $state(lire());

  get theme() { return this.#garde.theme; }
  set theme(theme: Theme) { this.#garde.theme = theme; this.#poser(); }
  get opaque() { return this.#garde.opaque; }
  set opaque(opaque: boolean) { this.#garde.opaque = opaque; this.#poser(); }
  /** Vrai si le système demande moins d'animations. */
  get calme() { return document.documentElement.dataset.motion === "reduce"; }

  #poser() {
    localStorage.setItem(CLE, JSON.stringify(this.#garde));
    this.appliquer();
  }

  appliquer = () => {
    const { theme } = this.#garde;
    Object.assign(document.documentElement.dataset, {
      theme: theme === "system" ? (sombre.matches ? "dark" : "light") : theme,
      motion: calme.matches ? "reduce" : "full",
      transparency: this.#garde.opaque || opaque.matches ? "reduce" : "full",
      contrast: contraste.matches ? "more" : "normal",
    });
  };
}

export const preferences = new Preferences();
preferences.appliquer();
for (const m of [sombre, calme, opaque, contraste]) m.addEventListener("change", preferences.appliquer);

// Un focus donné par le script après un clic ne montre pas d'anneau.
addEventListener("pointerdown", () => (document.documentElement.dataset.input = "pointer"), true);
addEventListener("keydown", () => (document.documentElement.dataset.input = "keyboard"), true);
