/** Fermeture de la fenêtre : la saisie en cours est enregistrée avant (B13). */
import { api, ecrituresFinies, suivre } from "./api";
import { confirmer, essayer } from "./messages.svelte";
import { enregistrerNotes } from "./notes";

/** Un champ s'enregistre quand on le quitte. La croix de la fenêtre ne le fait pas quitter : l'app le fait à sa place. */
let saisi: EventTarget | null = null;

async function enregistrerSaisies() {
  const champ = saisi;
  champ?.dispatchEvent(new Event("change", { bubbles: true }));
  champ?.dispatchEvent(new FocusEvent("blur"));
  const notes = await enregistrerNotes();
  return (await ecrituresFinies()) && notes;
}

export function suivreFermeture() {
  addEventListener("input", (e) => { saisi = e.target; }, true);
  addEventListener("change", (e) => { if (e.target === saisi) saisi = null; }, true);
  suivre("fermeture", async (t) => {
    if (t && !(await confirmer({
      titre: "Fermer l’app ?", texte: `Une tâche est en cours : ${t.label}. Ce qui est déjà fait est gardé.`,
      oui: "Arrêter et fermer", non: "Garder l’app ouverte", danger: true,
    }))) return void essayer(api.rester);
    if (!(await enregistrerSaisies())) {
      await essayer(api.rester);
      if (!(await confirmer({
        titre: "Fermer sans enregistrer ?", texte: "Ce que vous venez de taper n’a pas pu être enregistré. Il sera perdu si l’app se ferme.",
        oui: "Fermer quand même", non: "Garder l’app ouverte", danger: true,
      }))) return;
    }
    await essayer(api.quitter);
  });
}
