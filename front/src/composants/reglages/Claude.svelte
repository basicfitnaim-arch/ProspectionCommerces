<script lang="ts">
  import { api } from "../../lib/api";
  import { reglages } from "../../lib/reglages.svelte";
  import Champ from "./Champ.svelte";
  import Cle from "./Cle.svelte";
  import Essai from "./Essai.svelte";
  import Section from "./Section.svelte";

  const absente = $derived(reglages.vue!.cles.anthropic === "absent");
</script>

<Section id="claude" titre="Rédaction par Claude" intro="Sans clé, l’app remplit votre modèle d’email. Avec une clé, Claude rédige chaque brouillon. L’usage est payant, sur votre compte Anthropic.">
  <div class="group lens">
    <Cle cle="anthropic" libelle="Clé API Anthropic" indication="sk-ant-…" aide="Gardée dans le trousseau du système." suite="Les emails seront préparés avec votre modèle." />
    <Champ libelle="Modèle" aide="Le nom exact donné par Anthropic." valeur={reglages.vue!.reglages.claude_modele} enregistrer={(v) => reglages.enregistrer({ claude_modele: v })} />
    <Essai libelle="Connexion à Claude" aide={absente ? "Enregistrez d’abord une clé." : "Vérifie la clé et le modèle, sans frais."} bouton="Tester la connexion" inactif={absente} essayer={() => api.testerService("anthropic")} />
  </div>
</Section>
