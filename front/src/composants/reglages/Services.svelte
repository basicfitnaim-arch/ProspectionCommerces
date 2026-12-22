<script lang="ts">
  import { api } from "../../lib/api";
  import { appli } from "../../lib/appli.svelte";
  import { dateCourte, pluriel } from "../../lib/format";
  import { confirmer, dire, echouer, essayer } from "../../lib/messages.svelte";
  import { reglages } from "../../lib/reglages.svelte";
  import type { Region } from "../../lib/types";
  import Champ from "./Champ.svelte";
  import Cle from "./Cle.svelte";
  import Essai from "./Essai.svelte";
  import Section from "./Section.svelte";

  const vue = $derived(reglages.vue!);
  const SERVICES = [
    { cle: "nominatim", libelle: "Recherche de lieux", aide: "Nominatim. Reçoit la ville ou l’adresse cherchée." },
    { cle: "tuiles", libelle: "Fond de carte", aide: "L’adresse contient {z}, {x} et {y}. Reçoit la zone regardée." },
    { cle: "geofabrik", libelle: "Fichiers des régions", aide: "Geofabrik. Reçoit le nom de la région téléchargée." },
  ] as const;

  let regions = $state.raw<Region[] | null>(null);
  const lire = async () => { regions = (await essayer(api.regions)) ?? regions; };
  void lire();
  appli.quandFinie(["region", "search", "preview", "weekly"], () => void lire());

  async function telecharger(r: Region) {
    try { await api.telechargerRegion(r.id); dire(`Téléchargement lancé : ${r.nom}.`); } catch (e) { echouer(e); }
  }
  async function supprimer(r: Region) {
    const oui = await confirmer({
      titre: `Supprimer ${r.nom} ?`, texte: "Vos commerces et votre suivi restent. L’app proposera de télécharger la région à la prochaine recherche.", oui: "Supprimer la région", danger: true,
    });
    if (oui) regions = (await essayer(() => api.supprimerRegion(r.id))) ?? regions;
  }
</script>

<Section id="services" titre="Services et cartes" intro="Les adresses des serveurs qui répondent à l’app. Elles conviennent dans la plupart des cas.">
  {#each SERVICES as { cle, libelle, aide } (cle)}
    <div>
      <h3 class="group-title">{libelle}</h3>
      <div class="group lens">
        <Champ libelle="Adresse" {aide} large type="text" indication={vue.par_defaut[cle]} valeur={vue.reglages.services[cle]} enregistrer={(v) => reglages.enregistrer({ services: { [cle]: v } })}>
          {#if vue.reglages.services[cle]}
            <button class="btn btn-sm" type="button" aria-label="{libelle} : revenir à l’adresse par défaut"
              onclick={() => essayer(() => reglages.enregistrer({ services: { [cle]: "" } }))}>Revenir à l’adresse par défaut</button>
          {/if}
        </Champ>
        <Essai libelle="Réponse du serveur" aide={vue.reglages.services[cle] ? "Avec votre adresse." : "Avec l’adresse par défaut."} bouton="Tester" essayer={() => api.testerService(cle)} />
      </div>
    </div>
  {/each}
  <div>
    <h3 class="group-title">Serveur Overpass</h3>
    <div class="group lens">
      <Cle cle="overpass" libelle="Adresse du serveur" masculin indication="https://…" aide="Facultatif. Votre propre serveur, gardé comme un secret car l’adresse peut contenir une clé."
        suite="L’app lira les commerces dans les fichiers des régions." />
      {#if vue.cles.overpass !== "absent"}<Essai libelle="Réponse du serveur" bouton="Tester" essayer={() => api.testerService("overpass")} />{/if}
    </div>
  </div>
  <div>
    <h3 class="group-title">Régions téléchargées</h3>
    <div class="group lens">
      {#each regions ?? [] as r (r.id)}
        <div class="row">
          <span class="row-label">{r.nom}<small class="num">{pluriel(r.commerces, "commerce")}, données du {dateCourte(r.donnees_du)}{r.vieille ? ". À mettre à jour." : ""}</small></span>
          <button class="btn btn-sm btn-lens" type="button" disabled={appli.occupee} aria-label="Mettre à jour {r.nom}" onclick={() => telecharger(r)}>Mettre à jour</button>
          <button class="btn btn-sm btn-danger" type="button" disabled={appli.occupee} aria-label="Supprimer {r.nom}" onclick={() => supprimer(r)}>Supprimer</button>
        </div>
      {:else}
        <p class="row muted">{regions ? "Aucune région. L’app en propose une à la première recherche." : "Lecture des régions…"}</p>
      {/each}
    </div>
    <p class="group-note">Les commerces viennent de fichiers d’OpenStreetMap, gardés sur cet ordinateur.</p>
  </div>
</Section>
