<script lang="ts">
  import { api } from "../../lib/api";
  import { pluriel, typo } from "../../lib/format";
  import { confirmer, essayer, reussir } from "../../lib/messages.svelte";
  import { reglages } from "../../lib/reglages.svelte";
  import type { NotionEtat } from "../../lib/types";
  import Icone from "../Icone.svelte";
  import Champ from "./Champ.svelte";
  import Cle from "./Cle.svelte";
  import Essai from "./Essai.svelte";
  import Interrupteur from "./Interrupteur.svelte";
  import Section from "./Section.svelte";

  const vue = $derived(reglages.vue!);
  const n = $derived(vue.reglages.notion);
  const absente = $derived(vue.cles.notion === "absent");
  const statuts = $derived(vue.reglages.statuts);
  let etat = $state.raw<NotionEtat | null>(null);
  let occupe = $state(false);
  // Une autre base ou une autre clé : l'ancienne vérification ne vaut plus rien.
  const cible = $derived(`${n.base_id} ${n.page_parente_id} ${vue.cles.notion}`);
  $effect(() => { void cible; etat = null; });

  async function verifier() {
    etat = await api.notionEtat();
    return etat.message;
  }
  const relire = () => essayer(verifier);
  async function agir(action: () => Promise<unknown>, message: string) {
    if (occupe) return;
    occupe = true;
    if (await essayer(async () => { await action(); return true; })) { reussir(message); await relire(); }
    occupe = false;
  }
  async function ajouter() {
    const noms = etat!.manquantes;
    const oui = await confirmer({
      titre: "Ajouter ces colonnes à Notion ?", texte: `${noms.join(", ")}. Les colonnes et les fiches déjà présentes ne changent pas.`, oui: "Ajouter les colonnes",
    });
    if (oui) await agir(api.notionColonnes, `${pluriel(noms.length, "colonne ajoutée")} dans Notion.`);
  }
  // « ID OSM » relie chaque fiche à son commerce : l'app ne peut pas s'en passer.
  const refusables = $derived(etat?.manquantes.filter((c) => c !== "ID OSM") ?? []);
  const refuser = () => agir(async () => { await api.notionRefuserColonnes(refusables); await reglages.charger(); }, "L’app continuera sans ces colonnes.");
  const associer = (colonne: string, nom: string) =>
    agir(() => reglages.enregistrer({ notion: { colonnes: { ...n.colonnes, [colonne]: nom } } }), `« ${nom} » servira pour « ${colonne} ».`);
  function dissocier(colonne: string) {
    const { [colonne]: _, ...colonnes } = n.colonnes;
    return agir(() => reglages.enregistrer({ notion: { colonnes } }), "Association retirée.");
  }
  const associees = $derived(Object.entries(n.colonnes).filter(([, nom]) => nom));
</script>

<Section id="notion" titre="Notion" intro="Facultatif. Sans Notion, tout votre suivi reste dans l’app.">
  <div>
    <div class="group lens">
      <Cle cle="notion" libelle="Jeton d’intégration" masculin indication="ntn_…" aide="Gardé dans le trousseau du système." suite="La synchronisation s’arrêtera. Vos fiches restent dans Notion et dans l’app." />
      <Champ libelle="Lien de la base" aide="Si vous avez déjà une base de prospection." valeur={n.base_id} enregistrer={(v) => reglages.enregistrer({ notion: { base_id: v } })} />
      <Champ libelle="Lien de la page" aide="Si vous n’avez pas de base : l’app en crée une dans cette page à la première synchronisation." valeur={n.page_parente_id}
        enregistrer={(v) => reglages.enregistrer({ notion: { page_parente_id: v } })} />
      <Essai libelle="Connexion et colonnes" aide={absente ? "Enregistrez d’abord un jeton." : "Vérifie l’accès et les colonnes. Rien n’est écrit dans Notion."} bouton="Vérifier la base" inactif={absente} essayer={verifier} />
      {#if etat?.database_url}
        <div class="row"><span class="row-label">Base trouvée</span><a class="btn btn-sm" href={etat.database_url}>{etat.database_title || "Ouvrir dans Notion"}<Icone nom="external" taille="sm" /></a></div>
      {/if}
      <Interrupteur libelle="Synchroniser automatiquement" aide="Coche d’avance « Envoyer dans Notion à la fin » à l’ouverture de l’app." actif={n.synchro_auto} changer={(v) => reglages.enregistrer({ notion: { synchro_auto: v } })} />
    </div>
    <p class="group-note">Partagez la base ou la page avec votre intégration dans Notion, sinon l’app ne la voit pas.</p>
  </div>

  {#if etat?.manquantes.length}
    <div>
      <h3 class="group-title">Colonnes manquantes</h3>
      <div class="group lens">
        {#each etat.manquantes as colonne (colonne)}
          <div class="row">
            <span class="row-label">{colonne}</span>
            <select class="input choix" aria-label="Colonne de Notion à utiliser pour {colonne}" disabled={occupe}
              onchange={(e) => { const nom = e.currentTarget.value; if (nom) void associer(colonne, nom); }}>
              <option value="">Aucune colonne associée</option>
              {#each etat.colonnes as c (c.id)}<option value={c.nom}>{c.nom}</option>{/each}
            </select>
          </div>
        {/each}
        <div class="row">
          <span class="row-label"><small>L’app n’écrit rien dans Notion tant que vous n’avez pas choisi.</small></span>
          {#if refusables.length}<button class="btn btn-sm" type="button" disabled={occupe} onclick={refuser}>Continuer sans elles</button>{/if}
          <button class="btn btn-sm btn-primary" type="button" disabled={occupe} onclick={ajouter}>Ajouter les colonnes</button>
        </div>
      </div>
    </div>
  {/if}

  {#if etat && (etat.mauvais_types.length || etat.roles_absents.length || etat.libelles_inconnus.length || etat.envoi_bloque)}
    <div>
      <h3 class="group-title">À corriger dans Notion</h3>
      <div class="group lens">
        {#each etat.mauvais_types as phrase (phrase)}<p class="row">{typo(phrase)}</p>{/each}
        {#if etat.roles_absents.length}<p class="row">Statuts de l’app absents de Notion : {etat.roles_absents.map((s) => statuts[s]).join(", ")}.</p>{/if}
        {#if etat.libelles_inconnus.length}<p class="row">Statuts de Notion que l’app ne connaît pas : {etat.libelles_inconnus.join(", ")}.</p>{/if}
        {#if etat.envoi_bloque}<p class="row">{typo(etat.envoi_bloque)}</p>{/if}
      </div>
      <p class="group-note">Les noms des statuts se changent aussi dans l’app, dans « Vous et votre offre ».</p>
    </div>
  {/if}

  {#if associees.length || n.colonnes_refusees.length}
    <div>
      <h3 class="group-title">Vos choix de colonnes</h3>
      <div class="group lens">
        {#each associees as [colonne, nom] (colonne)}
          <div class="row"><span class="row-label">{colonne}<small>Remplacée par « {nom} »</small></span>
            <button class="btn btn-sm" type="button" disabled={occupe} aria-label="Retirer l’association de {colonne}" onclick={() => dissocier(colonne)}>Retirer</button></div>
        {/each}
        {#if n.colonnes_refusees.length}
          <div class="row"><span class="row-label">Colonnes laissées de côté<small>{n.colonnes_refusees.join(", ")}</small></span>
            <button class="btn btn-sm btn-lens" type="button" disabled={occupe} onclick={() => agir(() => reglages.enregistrer({ notion: { colonnes_refusees: [] } }), "L’app proposera de nouveau ces colonnes.")}>Proposer de nouveau</button></div>
        {/if}
      </div>
    </div>
  {/if}
</Section>

<style>
  .choix { width: 230px; }
</style>
