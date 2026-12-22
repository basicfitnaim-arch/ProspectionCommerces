<script lang="ts" module>
  /** Ce qui a été demandé en dernier, pour reprendre la même synchronisation. */
  let demandee: { quoi: "tout" | "filtres"; recreees?: string[] } = { quoi: "tout" };
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import EnTete from "../composants/EnTete.svelte";
  import Icone from "../composants/Icone.svelte";
  import Progression from "../composants/Progression.svelte";
  import Vide from "../composants/Vide.svelte";
  import { api } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { bilanNotion } from "../lib/bilan.svelte";
  import { moment, nombre, pluriel, typo } from "../lib/format";
  import { liste } from "../lib/liste.svelte";
  import { confirmer, essayer, reussir } from "../lib/messages.svelte";
  import { partTache, texteTache } from "../lib/taches";
  import type { NotionEtat, NotionResume } from "../lib/types";

  let resume = $state.raw<NotionResume | null>(null);
  let etat = $state.raw<NotionEtat | null>(null);
  let panne = $state("");
  let quoi = $state<"tout" | "filtres">(demandee.quoi);
  let totaux = $state.raw<{ tout: number; filtres: number } | null>(null);
  let occupe = $state(false);

  const t = $derived(appli.tache?.kind === "sync" ? appli.tache : null);
  const enCours = $derived(t?.status === "running" ? t : null);
  const echec = $derived(t?.status === "error" ? t : null);
  const garde = $derived(bilanNotion.garde);
  const bilan = $derived(garde?.bilan ?? null);
  const manquantes = $derived(etat?.manquantes ?? []);
  /** Cette colonne relie chaque fiche à son commerce : l'app ne peut pas s'en passer. */
  const INDISPENSABLE = "ID OSM";
  const refusables = $derived(!manquantes.length || manquantes.some((c) => c !== INDISPENSABLE));
  const filtresActifs = $derived(liste.jeu === "tous" ? "vue « Tous »" : liste.jeu === "" ? pluriel(liste.nombreDeFiltres, "filtre actif") : "filtre choisi dans Résultats");

  async function lireResume() {
    resume = (await essayer(api.notionResume)) ?? resume;
  }
  /** Demande à Notion le nom de la base et ses colonnes. Rien n'est écrit. */
  async function lireEtat() {
    if (!resume?.pret) return;
    try {
      etat = await api.notionEtat();
      panne = "";
    } catch (e) {
      panne = e instanceof Error ? e.message : String(e);
    }
  }
  async function compter() {
    totaux = (await essayer(async () => {
      const [tout, filtres] = await Promise.all([api.commerces({}, 0, 1), api.commerces(liste.filtres, 0, 1)]);
      return { tout: tout.total, filtres: filtres.total };
    })) ?? totaux;
  }

  onMount(async () => {
    // Une synchronisation finie pendant qu'un autre écran était ouvert.
    if (appli.tache?.kind === "sync" && appli.tache.status !== "running") bilanNotion.garder(appli.tache);
    await lireResume();
    if (resume?.pret) await Promise.all([lireEtat(), compter()]);
  });
  appli.quandFinie(["sync"], () => {
    void lireResume().then(lireEtat);
    void compter();
  });

  /** `recreees` : seulement ces commerces, dont la fiche a été supprimée dans Notion. */
  async function synchroniser(choix: typeof quoi = quoi, recreees?: string[]) {
    demandee = recreees ? { quoi: choix, recreees } : { quoi: choix };
    occupe = true;
    await essayer(async () => {
      if (recreees) await api.synchroniser({ ids: recreees, hide_chains: false, hide_dnc: false, show_gone: true }, true);
      else await api.synchroniser(choix === "filtres" ? liste.filtres : undefined);
      const lancee = await api.tache();
      // Une synchronisation très courte peut être déjà finie : l'événement l'a alors dite.
      if (lancee?.status === "running") appli.recevoir(lancee);
    });
    occupe = false;
  }
  const reprendre = () => synchroniser(demandee.quoi, demandee.recreees);

  async function ajouterColonnes() {
    occupe = true;
    const ajoutees = await essayer(api.notionColonnes);
    occupe = false;
    if (!ajoutees) return;
    if (ajoutees.length) reussir(`${pluriel(ajoutees.length, "colonne ajoutée")} dans Notion.`);
    await reprendre();
  }
  async function sePasserDesColonnes() {
    occupe = true;
    const fait = await essayer(async () => {
      // La liste vient de la base elle-même, telle qu'elle est maintenant.
      const { manquantes: noms } = await api.notionEtat();
      const refusees = noms.filter((nom) => nom !== INDISPENSABLE);
      if (refusees.length) await api.notionRefuserColonnes(refusees);
      return !noms.includes(INDISPENSABLE);
    });
    occupe = false;
    if (fait) await reprendre();
    else await lireEtat();
  }
  async function recreer() {
    const n = bilan!.supprimees.length;
    const oui = await confirmer({
      titre: `Recréer ${pluriel(n, "fiche")} ?`, texte: "Ces fiches ont été supprimées dans Notion. Elles reviendront avec le dernier statut connu de l’app.",
      oui: n > 1 ? "Recréer les fiches" : "Recréer la fiche", non: "Ne pas recréer",
    });
    if (oui) await synchroniser(demandee.quoi, bilan!.supprimees_ids);
  }
  /** « Nom du commerce : raison ». */
  function couper(erreur: string): [string, string] {
    const i = erreur.indexOf(" : ");
    return i < 0 ? [erreur, ""] : [erreur.slice(0, i), erreur.slice(i + 3)];
  }
  const erreurs = $derived(bilan?.errors.map(couper) ?? []);
</script>

<main class="page">
  <EnTete titre="Notion" sousTitre="Partager vos commerces, leurs statuts et leurs notes dans une base Notion." />
  <div class="page-body narrow">
    {#if !resume}
      <span class="skeleton" style="width: 240px"></span>
    {:else if !resume.pret}
      <Vide icone="link" titre="Notion n’est pas connecté" texte="Notion est facultatif : sans lui, tout votre suivi reste dans l’app.">
        <a class="btn btn-primary btn-lg" href="#reglages/notion"><Icone nom="link" />Connecter Notion</a>
      </Vide>
    {:else}
      <section class="section" aria-labelledby="t-base">
        <h2 class="group-title" id="t-base">Base</h2>
        {#if panne}
          <div class="banner banner-error lens" role="alert" style="margin-bottom: 12px">
            <Icone nom="wifiOff" /><div class="banner-text"><strong>La base n’a pas pu être lue.</strong> {typo(panne)}</div>
            <button class="btn btn-sm btn-lens" type="button" onclick={lireEtat}>Réessayer</button>
          </div>
        {/if}
        <div class="group lens">
          <div class="row"><span class="row-label">Base Notion</span>
            {#if etat?.database_title || etat?.database_url}
              <span class="row-value">{etat.database_title || "Sans titre"}</span>
              {#if etat.database_url}<a class="btn btn-sm btn-icon" href={etat.database_url} aria-label="Ouvrir la base dans Notion"><Icone nom="external" taille="md" /></a>{/if}
            {:else if etat}<span class="row-value">Elle sera créée à la première synchronisation</span>
            {:else if panne}<span class="row-value">Non lue</span>
            {:else}<span class="skeleton" style="width: 140px"></span>{/if}
          </div>
          {#if etat?.database_url}
            <div class="row"><span class="row-label">Colonnes{#if manquantes.length}<small>Absentes : {manquantes.join(", ")}</small>{/if}{#each etat.mauvais_types as m (m)}<small>{typo(m)}</small>{/each}</span>
              <span class="row-value">{manquantes.length ? pluriel(manquantes.length, "colonne absente") : etat.mauvais_types.length ? "À corriger" : "Toutes reconnues"}</span></div>
          {/if}
          <div class="row"><span class="row-label">Commerces qui ont une fiche</span><span class="row-value num">{nombre(resume.fiches)}</span></div>
          {#if resume.en_attente}
            <div class="row"><span class="row-label">Saisies à envoyer<small>Elles partent à la prochaine synchronisation, quel que soit votre choix ci-dessous.</small></span><span class="row-value num">{nombre(resume.en_attente)}</span></div>
          {/if}
          <div class="row"><span class="row-label">Dernière synchronisation</span><span class="row-value num">{resume.lu_le ? moment(resume.lu_le) : "Jamais"}</span></div>
        </div>
        <p class="group-note">Pour associer d’autres colonnes ou changer de base : <a href="#reglages/notion">Réglages, Notion</a>.</p>
        {#if etat?.envoi_bloque}
          <div class="banner lens" style="margin-top: 12px"><Icone nom="mail" /><div class="banner-text"><strong>L’envoi réel d’emails est bloqué.</strong> {typo(etat.envoi_bloque)}</div>
            <a class="btn btn-sm btn-lens" href="#reglages/notion">Associer les statuts</a></div>
        {/if}
      </section>

      <section class="section" aria-labelledby="t-quoi">
        <h2 class="group-title" id="t-quoi">Que synchroniser ?</h2>
        <div class="choix" role="radiogroup" aria-labelledby="t-quoi">
          <label class="lens"><input type="radio" name="quoi" value="tout" bind:group={quoi} disabled={Boolean(enCours)}>
            <span><strong>Tous les commerces</strong><span class="muted num">{totaux ? pluriel(totaux.tout, "commerce") : "Comptage…"}</span></span></label>
          <label class="lens"><input type="radio" name="quoi" value="filtres" bind:group={quoi} disabled={Boolean(enCours)}>
            <span><strong>Seulement les commerces filtrés dans Résultats</strong><span class="muted num">{totaux ? `${pluriel(totaux.filtres, "commerce")}, ${filtresActifs}` : "Comptage…"}</span></span></label>
        </div>
        <p class="group-note">Un statut ou une note que vous changez dans Notion n’est pas écrasé : l’app le reprend. Ce que vous saisissez dans l’app part vers Notion. « {appli.etat!.statuts.ne_pas_contacter} » l’emporte toujours, d’où qu’il vienne.</p>

        {#if enCours}
          <div class="group lens" style="padding: 16px; margin-top: 16px">
            <div class="ligne"><strong>Synchronisation en cours</strong>
              <button class="btn btn-sm btn-danger" type="button" disabled={enCours.cancelling} onclick={() => appli.annulerTache()}>Arrêter la synchronisation</button></div>
            <div style="margin-top: 12px"><Progression part={partTache(enCours)} etiquette="Synchronisation" grande /></div>
            <div class="hint num" style="margin-top: 8px" role="status">{texteTache(enCours)}</div>
          </div>
        {:else}
          {#if echec?.code === "notion_colonnes"}
            <div class="banner lens" role="alert" style="margin-top: 16px">
              <Icone nom="database" />
              <div class="banner-text"><strong>Il manque des colonnes dans votre base.</strong> {manquantes.length ? `${manquantes.join(", ")}.` : typo(echec.message)} Rien n’a été écrit. {manquantes.includes(INDISPENSABLE) ? `« ${INDISPENSABLE} » est nécessaire : elle évite les fiches en double.` : "Sans elles, ces informations restent dans l’app."}</div>
              {#if refusables}<button class="btn btn-sm btn-lens" type="button" disabled={occupe || appli.occupee} onclick={sePasserDesColonnes}>Continuer sans elles</button>{/if}
              <button class="btn btn-sm btn-primary" type="button" disabled={occupe || appli.occupee} onclick={ajouterColonnes}>Ajouter les colonnes</button>
            </div>
          {:else if echec}
            <div class="banner banner-error lens" role="alert" style="margin-top: 16px">
              <Icone nom="alert" /><div class="banner-text"><strong>La synchronisation s’est arrêtée.</strong> {typo(echec.message)}</div>
              {#if echec.code.startsWith("notion_")}<a class="btn btn-sm btn-lens" href="#reglages/notion">Ouvrir les réglages</a>
              {:else}<button class="btn btn-sm btn-lens" type="button" disabled={occupe || appli.occupee} onclick={reprendre}>Reprendre la synchronisation</button>{/if}
            </div>
          {/if}
          <div class="ligne-bouton">
            <button class="btn btn-primary btn-lg" type="button" disabled={occupe || appli.occupee || (quoi === "filtres" && totaux?.filtres === 0)} onclick={() => synchroniser()}><Icone nom="refresh" />Synchroniser les commerces</button>
            {#if appli.occupee}<span class="hint">Une autre tâche est en cours. Attendez sa fin.</span>{/if}
          </div>
        {/if}
      </section>

      <section class="section" aria-labelledby="t-bilan">
        <h2 class="group-title" id="t-bilan">Bilan de la dernière synchronisation</h2>
        {#if !garde || !bilan}
          <p class="group lens muted" style="padding: 16px">Aucun bilan pour l’instant. Vous verrez ici les fiches créées, mises à jour, inchangées et les erreurs.</p>
        {:else}
          <p class="hint num" style="margin: 0 6px 10px">{moment(garde.le)}{garde.status === "cancelled" ? ", arrêtée avant la fin" : garde.status === "error" ? ", interrompue par une erreur" : ""}</p>
          <div class="stats">
            <div class="lens"><strong>{nombre(bilan.created)}</strong><span>{bilan.created > 1 ? "fiches créées" : "fiche créée"}</span></div>
            <div class="lens"><strong>{nombre(bilan.updated)}</strong><span>{bilan.updated > 1 ? "mises à jour" : "mise à jour"}</span></div>
            <div class="lens"><strong>{nombre(bilan.unchanged)}</strong><span>{bilan.unchanged > 1 ? "inchangées" : "inchangée"}</span></div>
            <div class="lens"><strong>{nombre(bilan.excluded)}</strong><span>{bilan.excluded > 1 ? "exclues" : "exclue"}</span></div>
            <div class="lens"><strong>{nombre(bilan.errors.length)}</strong><span>{bilan.errors.length > 1 ? "erreurs" : "erreur"}</span></div>
          </div>
          {#if bilan.excluded}<p class="group-note" style="margin-bottom: 14px">Exclues : des commerces disparus d’OpenStreetMap, sans fiche dans Notion. L’app n’en crée pas.</p>{/if}

          {#if bilan.supprimees.length && !garde.laissees}
            <div class="group lens bloc">
              <strong>{pluriel(bilan.supprimees.length, "fiche supprimée")} dans Notion</strong>
              <p class="muted">{bilan.supprimees.slice(0, 8).join(", ")}{bilan.supprimees.length > 8 ? ` et ${nombre(bilan.supprimees.length - 8)} de plus` : ""}. L’app ne les recrée pas sans votre accord.</p>
              <div class="actions">
                <button class="btn btn-sm btn-lens" type="button" onclick={() => bilanNotion.laisser()}>Ne pas les recréer</button>
                <button class="btn btn-sm btn-primary" type="button" disabled={occupe || appli.occupee} onclick={recreer}>Recréer ces fiches</button>
              </div>
            </div>
          {/if}

          {#if bilan.errors.length}
            <h3 class="group-title">Erreurs</h3>
            <div class="group lens liste">
              {#each erreurs as [nom, raison], i (i)}
                <div class="row haut"><Icone nom="alert" couleur="var(--danger)" /><span class="row-label"><span class="gras">{nom}</span>{#if raison}<small>{typo(raison)}</small>{/if}</span></div>
              {/each}
            </div>
          {/if}

          {#if bilan.doublons.length}
            <h3 class="group-title">En double dans Notion</h3>
            <div class="group lens liste">
              {#each bilan.doublons as d (d.osm_id)}
                <div class="row haut"><span class="row-label"><span class="gras">{d.name}</span><small>{pluriel(d.urls.length, "fiche")}. Gardez-en une et supprimez les autres dans Notion.</small></span>
                  <span class="liens">{#each d.urls as url, i (url)}<a class="btn btn-sm" href={url} aria-label="Ouvrir la fiche {i + 1} de {d.name} dans Notion"><Icone nom="external" taille="md" />{i + 1}</a>{/each}</span></div>
              {/each}
            </div>
          {/if}

          {#if bilan.avertissements.length}
            <h3 class="group-title">À savoir</h3>
            <div class="group lens liste">
              {#each bilan.avertissements as a (a)}<div class="row haut"><Icone nom="info" /><span class="row-label">{typo(a)}</span></div>{/each}
            </div>
          {/if}
        {/if}
      </section>
    {/if}
  </div>
</main>

<style>
  .stats { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 8px; margin-bottom: 14px; }
  .stats div { padding: 12px 14px; border-radius: var(--radius-tile); }
  .stats strong { display: block; font-size: 24px; line-height: 28px; font-weight: 700; letter-spacing: -0.02em; font-variant-numeric: tabular-nums; }
  .stats span { font-size: var(--text-caption); color: var(--text-2); }
  .choix { display: flex; flex-direction: column; gap: 8px; }
  .choix label { display: flex; gap: 12px; align-items: flex-start; padding: 14px 16px; border-radius: var(--radius-group); transition: box-shadow var(--dur-state) var(--ease-out); }
  .choix input { appearance: none; -webkit-appearance: none; width: 18px; height: 18px; margin: 1px 0 0; flex: none; display: grid; place-items: center; border-radius: 50%; background: var(--glass-bg-inner); box-shadow: inset 0 0 0 1.5px var(--sep-2); }
  .choix input::after { content: ""; width: 8px; height: 8px; border-radius: 50%; background: var(--on-ink); transform: scale(0); transition: transform var(--dur-release) var(--ease-spring); }
  .choix input:checked { background: var(--ink); box-shadow: none; }
  .choix input:checked::after { transform: scale(1); }
  .choix label:has(input:checked) { box-shadow: inset 0 0 0 1.5px var(--ink), inset 0 1px 0 var(--glass-rim); }
  .choix strong { display: block; font-weight: 600; }
  .ligne { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .ligne-bouton { display: flex; align-items: center; gap: 12px; margin-top: 16px; }
  .bloc { padding: 14px 16px; margin-bottom: 18px; }
  .bloc p { margin-top: 4px; }
  .actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 12px; }
  .liste { max-height: 320px; margin-bottom: 18px; overflow-y: auto; }
  .haut { align-items: flex-start; }
  .gras { font-weight: 500; }
  .liens { display: flex; flex-wrap: wrap; gap: 4px; }
</style>
