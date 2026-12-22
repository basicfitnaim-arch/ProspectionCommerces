<script lang="ts">
  import { appli } from "../../lib/appli.svelte";
  import { typo } from "../../lib/format";
  import { reglages } from "../../lib/reglages.svelte";
  import { preferences, type Theme } from "../../lib/preferences.svelte";
  import Segments from "../Segments.svelte";
  import Essai from "./Essai.svelte";
  import Interrupteur from "./Interrupteur.svelte";
  import Section from "./Section.svelte";

  const THEMES: { valeur: Theme; libelle: string }[] = [
    { valeur: "system", libelle: "Système" }, { valeur: "light", libelle: "Clair" }, { valeur: "dark", libelle: "Sombre" }];
  const m = $derived(appli.miseAJour);
  let installe = $state(false);

  async function chercher() {
    const { disponible } = await appli.chercherMiseAJour();
    return disponible ? `La version ${disponible} est disponible.` : "L’app est à jour.";
  }
  async function installer() {
    if (installe) return;
    installe = true;
    await appli.installerMiseAJour();
    installe = false;
  }
</script>

<Section id="app" titre="L’app">
  <div>
    <h3 class="group-title">Apparence</h3>
    <div class="group lens">
      <div class="row"><span class="row-label">Thème</span>
        <Segments options={THEMES} valeur={preferences.theme} etiquette="Thème" largeur="260px" changer={(v) => (preferences.theme = v)} /></div>
      <Interrupteur libelle="Réduire la transparence" aide="Rend les surfaces de verre opaques, même si le système ne le demande pas." actif={preferences.opaque}
        changer={(v) => { preferences.opaque = v; }} />
    </div>
    <p class="group-note">Les animations suivent les réglages d’accessibilité du système.</p>
  </div>
  <div>
    <h3 class="group-title">Version</h3>
    <div class="group lens">
      <div class="row"><span class="row-label">Version installée</span><span class="row-value num">{appli.etat!.version}</span></div>
      <Interrupteur libelle="Chercher une mise à jour au démarrage" aide="L’app demande la dernière version à GitHub. Elle n’installe rien sans votre accord."
        actif={reglages.vue!.reglages.maj_auto} changer={(v) => reglages.enregistrer({ maj_auto: v })} />
      <Essai libelle="Chercher maintenant" bouton="Rechercher une mise à jour" essayer={chercher} />
      {#if m?.disponible}
        <div class="row">
          <span class="row-label">Version {m.disponible}<small class="nouveautes">{m.nouveautes ? typo(m.nouveautes) : ""}</small>
            <small role="status">{appli.occupee ? "Attendez la fin de la tâche en cours." : installe ? "Téléchargement, puis installation. L’app se relancera." : "L’app se fermera, puis se relancera."}</small></span>
          <button class="btn btn-sm btn-primary" type="button" disabled={installe || appli.occupee} onclick={installer}>
            {#if installe}<span class="spinner" aria-hidden="true"></span>Installation…{:else}Installer la mise à jour{/if}</button>
        </div>
      {/if}
    </div>
  </div>
  <div class="group lens">
    <div class="row"><span class="row-label">Assistant du premier lancement<small>Vos réglages y sont déjà remplis.</small></span>
      <button class="btn btn-sm btn-lens" type="button" onclick={() => (appli.assistant = true)}>Rouvrir l’assistant</button></div>
  </div>
</Section>

<style>
  .nouveautes { white-space: pre-line; }
</style>
