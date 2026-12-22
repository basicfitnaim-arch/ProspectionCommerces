<script lang="ts">
  import { reglages } from "../../lib/reglages.svelte";
  import Champ from "./Champ.svelte";
  import Cle from "./Cle.svelte";
  import Interrupteur from "./Interrupteur.svelte";
  import Section from "./Section.svelte";

  const r = $derived(reglages.vue!.reglages);
</script>

<Section id="recherche" titre="Recherche et analyse">
  <div>
    <h3 class="group-title">Lieu</h3>
    <div class="group lens">
      <Champ libelle="Votre ville" aide="Proposée pour chaque recherche." indication="Lyon" valeur={r.ville} enregistrer={(v) => reglages.enregistrer({ ville: v })} />
      <Champ libelle="Pays" aide="En deux lettres, par exemple « fr »." indication="fr" valeur={r.pays} enregistrer={(v) => reglages.enregistrer({ pays: v.toLowerCase() })} />
      <Champ libelle="Contact pour OpenStreetMap" aide="Adresse email ou page web, envoyée avec chaque recherche de lieu. Sans elle, l’app ne peut pas situer une ville."
        valeur={r.contact_osm} enregistrer={(v) => reglages.enregistrer({ contact_osm: v })} />
    </div>
  </div>
  <div>
    <h3 class="group-title">Analyse des sites</h3>
    <div class="group lens">
      <Interrupteur libelle="Chercher le site des commerces qui n’en ont pas" aide="L’app essaie des adresses probables, puis vérifie que la page parle bien du commerce."
        actif={r.analyse.chercher_sites} changer={(v) => reglages.enregistrer({ analyse: { chercher_sites: v } })} />
      <Champ libelle="Analyser de nouveau un site après" type="number" min={0} max={3650} unite="jours" valeur={r.analyse.reanalyse_apres_jours}
        enregistrer={(v) => reglages.enregistrer({ analyse: { reanalyse_apres_jours: Number(v) } })} />
      <Champ libelle="Sites analysés en même temps" aide="Moins si votre connexion est lente." type="number" min={1} max={64} valeur={r.analyse.concurrence}
        enregistrer={(v) => reglages.enregistrer({ analyse: { concurrence: Number(v) } })} />
      <Champ libelle="Attente par site" aide="Au-delà, le site est noté comme ne répondant pas." type="number" min={2} max={60} unite="secondes" valeur={r.analyse.timeout_site_s}
        enregistrer={(v) => reglages.enregistrer({ analyse: { timeout_site_s: Number(v) } })} />
      <Champ libelle="Rayon d’un quartier" aide="Quand OpenStreetMap connaît le quartier sans ses limites." type="number" min={100} max={5000} unite="mètres" valeur={r.analyse.rayon_quartier_m}
        enregistrer={(v) => reglages.enregistrer({ analyse: { rayon_quartier_m: Number(v) } })} />
    </div>
  </div>
  <div>
    <h3 class="group-title">Vitesse des sites</h3>
    <div class="group lens">
      <Cle cle="pagespeed" libelle="Clé Google PageSpeed" aide="Facultative. Google reçoit l’adresse du site quand vous demandez une mesure dans une fiche."
        suite="La mesure de vitesse ne sera plus disponible dans les fiches." />
    </div>
  </div>
</Section>
