<script lang="ts">
  import { onMount } from "svelte";
  import Choisir from "../composants/EmailsChoisir.svelte";
  import Envoyer from "../composants/EmailsEnvoyer.svelte";
  import Historique from "../composants/EmailsHistorique.svelte";
  import Relire from "../composants/EmailsRelire.svelte";
  import EnTete from "../composants/EnTete.svelte";
  import Icone from "../composants/Icone.svelte";
  import Segments from "../composants/Segments.svelte";
  import { appli } from "../lib/appli.svelte";
  import { emails, type Etape } from "../lib/emails.svelte";
  import { confirmer, essayer, reussir } from "../lib/messages.svelte";
  import { reglages } from "../lib/reglages.svelte";

  const e = $derived(reglages.vue!.reglages.emails);
  const ETAPES: { valeur: Etape; libelle: string }[] = [
    { valeur: "choisir", libelle: "1. Choisir" }, { valeur: "relire", libelle: "2. Relire" }, { valeur: "envoyer", libelle: "3. Envoyer" }, { valeur: "historique", libelle: "Historique" }];

  onMount(() => { void emails.ouvrir(); });
  // Les brouillons arrivent un par un pendant la rédaction.
  const rediges = $derived(appli.tache?.kind === "emails" && appli.tache.status === "running" ? appli.tache.done : 0);
  $effect(() => { if (rediges) void emails.lireBrouillons(); });

  async function modeTest() {
    if (e.mode_test) {
      const oui = await confirmer({
        titre: "Désactiver le mode test ?", texte: "Les prochains envois partiront vraiment vers les commerces.", oui: "Désactiver le mode test", non: "Garder le mode test", danger: true, mot: "ENVOYER",
      });
      if (!oui) return;
      await essayer(() => reglages.enregistrer({ emails: { mode_test: false } }, "ENVOYER"));
    } else if (await essayer(async () => { await reglages.enregistrer({ emails: { mode_test: true } }); return true; })) reussir("Mode test réactivé.");
    if (emails.etape === "envoyer") await emails.controler();
  }
</script>

<main class="page">
  <EnTete titre="Emails" sousTitre="Choisir, relire, envoyer. Rien ne part sans confirmation.">
    <div class="capsule glass"><Segments options={ETAPES} valeur={emails.etape} etiquette="Étapes" capsule largeur="452px" changer={(v) => emails.aller(v)} /></div>
  </EnTete>
  <div class="page-body">
    <div class={["banner lens", e.mode_test && "banner-test"]} style="margin-bottom: 22px">
      <Icone nom="mail" />
      <div class="banner-text">
        {#if e.mode_test}<strong>Mode test activé.</strong> {#if e.adresse_test}Tous les envois partent vers <span class="num">{e.adresse_test}</span>. Aucun commerce ne reçoit rien.{:else}Aucun commerce ne reçoit rien. Ajoutez votre adresse de test pour recevoir les essais.{/if}
        {:else}<strong>Mode test désactivé.</strong> Les emails partent vraiment vers les commerces.{/if}
      </div>
      {#if e.mode_test && !e.adresse_test}<a class="btn btn-sm btn-lens" href="#reglages/emails">Ajouter l’adresse</a>{/if}
      <button class="btn btn-sm btn-lens" type="button" onclick={modeTest}>{e.mode_test ? "Désactiver…" : "Réactiver le mode test"}</button>
    </div>
    {#if emails.etape === "choisir"}<Choisir />
    {:else if emails.etape === "relire"}<Relire />
    {:else if emails.etape === "envoyer"}<Envoyer />
    {:else}<Historique />{/if}
  </div>
</main>
