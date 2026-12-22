<script lang="ts">
  import { reglages } from "../../lib/reglages.svelte";
  import type { Changements, Reglages, Statut } from "../../lib/types";
  import Icone from "../Icone.svelte";
  import Champ from "./Champ.svelte";
  import Interrupteur from "./Interrupteur.svelte";
  import Section from "./Section.svelte";

  const r = $derived(reglages.vue!.reglages);
  const manque = $derived(reglages.vue!.identite_incomplete);
  type Texte = "nom" | "entreprise" | "activite" | "adresse" | "telephone" | "site";
  function changer(cle: Texte, valeur: string) {
    const changement: Partial<Record<Texte, string>> = {};
    changement[cle] = valeur;
    return reglages.enregistrer(changement satisfies Changements);
  }
  const IDENTITE: { cle: Texte; libelle: string; type?: "text" | "tel"; aide?: string }[] = [
    { cle: "nom", libelle: "Prénom et nom", aide: "Signe vos emails et ouvre votre fiche d’appel." },
    { cle: "entreprise", libelle: "Entreprise" },
    { cle: "telephone", libelle: "Téléphone", type: "tel" },
    { cle: "adresse", libelle: "Adresse postale" },
    { cle: "site", libelle: "Votre site" },
  ];
  const OFFRES: { cle: keyof Reglages["offres"]; libelle: string }[] = [
    { cle: "pas_de_site", libelle: "Commerce sans site" }, { cle: "casse", libelle: "Site cassé" },
    { cle: "faible", libelle: "Site faible" }, { cle: "correct", libelle: "Site correct" },
  ];
  const STATUTS: { cle: Statut; libelle: string }[] = [
    { cle: "a_contacter", libelle: "Pas encore contacté" }, { cle: "contacte", libelle: "Contacté une fois" }, { cle: "relance", libelle: "Relancé" },
    { cle: "interesse", libelle: "Intéressé" }, { cle: "client", libelle: "Devenu client" }, { cle: "pas_interesse", libelle: "Pas intéressé" },
    { cle: "ne_pas_contacter", libelle: "À ne plus contacter" },
  ];
</script>

<Section id="vous" titre="Vous et votre offre">
  {#if manque}
    <div class="banner lens"><Icone nom="info" /><div class="banner-text">Avant un envoi réel d’emails, il manque {manque}.</div></div>
  {/if}
  <div>
    <h3 class="group-title">Identité</h3>
    <div class="group lens">
      {#each IDENTITE as { cle, libelle, type, aide } (cle)}
        <Champ {libelle} {type} {aide} valeur={r[cle]} enregistrer={(v) => changer(cle, v)} />
      {/each}
    </div>
    <p class="group-note">Pour un envoi réel, votre nom, votre entreprise et un moyen de contact (adresse, téléphone ou site) sont demandés.</p>
  </div>
  <div>
    <h3 class="group-title">Activité et offres</h3>
    <div class="group lens">
      <Champ libelle="Votre activité" aide="En une phrase, telle que vous la diriez à un commerçant." indication="Je crée des sites pour les commerces" lignes={2}
        valeur={r.activite} enregistrer={(v) => reglages.enregistrer({ activite: v.replace(/\s+/g, " ").trim() })} />
      {#each OFFRES as { cle, libelle } (cle)}
        <Champ {libelle} lignes={2} valeur={r.offres[cle]} enregistrer={(v) => reglages.enregistrer({ offres: { [cle]: v.replace(/\s+/g, " ").trim() } })} />
      {/each}
    </div>
    <p class="group-note">Chaque offre est citée selon l’état du site du commerce. Une offre laissée vide est remplacée par votre activité.</p>
  </div>
  <div>
    <h3 class="group-title">Suivi</h3>
    <div class="group lens">
      <Interrupteur libelle="Travailler à plusieurs" aide="Ajoute « Assigné à » dans les fiches et les filtres." actif={r.a_plusieurs}
        changer={(v) => reglages.enregistrer({ a_plusieurs: v })} />
      <details>
        <summary class="row"><span class="row-label">Noms des statuts<small>À changer si votre équipe ou votre base Notion emploie d’autres mots.</small></span><Icone nom="updown" taille="md" /></summary>
        {#each STATUTS as { cle, libelle } (cle)}
          <Champ {libelle} valeur={r.statuts[cle]} enregistrer={(v) => reglages.enregistrer({ statuts: { [cle]: v } })} />
        {/each}
      </details>
    </div>
  </div>
</Section>

<style>
  details { border-top: 1px solid var(--sep); }
  summary { list-style: none; }
  summary::-webkit-details-marker { display: none; }
  details :global(.row) { border-top: 1px solid var(--sep); }
  details > summary { border-top: 0; }
</style>
