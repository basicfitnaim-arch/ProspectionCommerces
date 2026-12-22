<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { emails } from "../lib/emails.svelte";
  import { dateCourte, dateLongue, etatDe, majuscule, moment, NOMS_CANAUX, NOMS_RESULTATS, typo } from "../lib/format";
  import { imprimerConstat } from "../lib/impression";
  import { liste } from "../lib/liste.svelte";
  import { confirmer, dire, echouer, essayer, reussir } from "../lib/messages.svelte";
  import type { Detail, Potentiel, Statut } from "../lib/types";
  import Anneau from "./Anneau.svelte";
  import EtatSite from "./EtatSite.svelte";
  import Feuille from "./Feuille.svelte";
  import Icone from "./Icone.svelte";
  import Note from "./Note.svelte";
  import ResultatContact from "./ResultatContact.svelte";
  import Segments from "./Segments.svelte";

  const f = $derived(liste.fiche);
  const POTENTIELS = (["Fort", "Moyen", "Faible"] as const).map((valeur) => ({ valeur, libelle: valeur }));
  const libelles = $derived(appli.etat!.statuts);
  let occupe = $state("");
  let nouveauSite = $state(false), adresse = $state("");
  let lent = $state(false);
  let boutonSuivant = $state<HTMLButtonElement>();
  const id = $props.id();

  // Un squelette seulement si la fiche tarde (DESIGN.md § 9).
  $effect(() => {
    if (!liste.ouverte || f?.osm_id === liste.choisi) { lent = false; return; }
    const attente = setTimeout(() => (lent = true), 1000);
    return () => clearTimeout(attente);
  });

  const aUnSite = $derived(Boolean(f?.website));
  const note = $derived(f?.pagespeed);
  const lignes = $derived.by(() => {
    if (!f) return [];
    if (f.problems.length) return f.problems.map((p) => typo(p.phrase));
    return f.site_state === "Correct" ? ["Aucun problème trouvé"] : [];
  });
  const quand = $derived(!f ? "" : f.analyzed_at && aUnSite ? `Analysé le ${dateLongue(f.analyzed_at)}`
    : f.situation === "verifie_sans_site" ? `Vérifié le ${dateLongue(f.sans_site_verifie_le)}`
    : aUnSite ? "Pas encore analysé" : `Lu dans OpenStreetMap le ${dateLongue(f.last_seen)}`);
  const texteAppel = $derived(f ? [f.fiche.accroche, f.fiche.constat, f.fiche.question, f.fiche.offre].filter(Boolean).join("\n") : "");
  const recherche = $derived(f ? `https://www.google.com/search?q=${encodeURIComponent(`${f.name} ${f.address || f.city}`)}` : "");

  async function agir(nom: string, action: (id: string) => Promise<Detail>, succes = "") {
    if (!f || occupe) return;
    occupe = nom;
    try {
      const recue = await action(f.osm_id);
      liste.recevoir(recue);
      if (recue.avis) dire(recue.avis); else if (succes) reussir(succes);
      void appli.actualiser();
      return true;
    } catch (e) { echouer(e); return false; } finally { occupe = ""; }
  }
  /** Rend faux si l'app refuse. Le nom est dit : la fiche a pu changer entre-temps. */
  async function changer(changements: Record<string, unknown>) {
    if (!f) return false;
    const { osm_id, name } = f;
    try {
      liste.recevoir(await api.modifierSuivi(osm_id, changements));
      void appli.actualiser();
      return true;
    } catch (e) { dire(`${name}, changement pas enregistré : ${e instanceof Error ? e.message : String(e)}`, { genre: "erreur" }); return false; }
  }
  async function statuer(e: Event) {
    const champ = e.currentTarget as HTMLSelectElement, status = champ.value as Statut;
    if (status === "ne_pas_contacter" && !(await confirmer({
      titre: "Ne plus contacter ce commerce ?", texte: "Il ne sera plus proposé, et son adresse email ne recevra plus rien. Vous pourrez revenir en arrière.", oui: "Ne plus contacter", danger: true,
    }))) { champ.value = f!.status; return; }
    const avant = f!.status;
    if (!(await changer({ status }))) champ.value = avant;
  }
  async function copier(texte: string, message: string) {
    try { await navigator.clipboard.writeText(texte); reussir(message); } catch { dire("La copie n’a pas marché. Sélectionnez le texte, puis Ctrl + C.", { genre: "erreur" }); }
  }
  async function appeler() {
    if (!f?.phone) return;
    await copier(f.phone, `Numéro copié : ${f.phone}`);
    await api.ouvrirLien(`tel:${f.phone.replace(/[^\d+]/g, "")}`).catch(() => {});
  }
  function preparerEmail() {
    if (f) emails.pour(f.osm_id);
  }
  async function constater() {
    const c = await essayer(() => api.constat(f!.osm_id));
    if (c) imprimerConstat(c);
  }
  async function suivant() {
    if (!(await liste.avancer(1))) return dire("C’est le dernier de la liste.");
    await tick();
    boutonSuivant?.focus({ preventScroll: true });
  }
  async function enregistrerSite() {
    if (await agir("site", (x) => api.changerSite(x, adresse.trim()), "Site enregistré et analysé.")) nouveauSite = false;
  }
</script>

{#snippet ligneBouton(nom: string, libelle: string, action: () => void, principal = false)}
  <button class="btn btn-sm {principal ? 'btn-primary' : 'btn-lens'}" type="button" disabled={occupe !== ""} onclick={action}>
    {#if occupe === nom}<span class="spinner" aria-hidden="true"></span>{/if}{libelle}
  </button>
{/snippet}

<aside class={["fiche glass glass-strong", !liste.ouverte && "is-closed"]} inert={!liste.ouverte} aria-label="Fiche du commerce">
  <div class="fiche-scroll">
    {#if f && !(lent && f.osm_id !== liste.choisi)}
      <!-- Un commerce, une fiche : aucun champ ne passe de l'un à l'autre. -->
      {#key f.osm_id}
      <div class={liste.entreeFiche % 2 ? "blocks-b" : "blocks-a"}>
        <div class="fiche-head enter" style:--i="0">
          <div style="flex: 1; min-width: 0">
            <h2 class="fiche-name">{f.name}</h2>
            <p class="fiche-sub">{[f.category, f.address].filter(Boolean).join(", ")}</p>
          </div>
          <button class="btn btn-round lens" type="button" aria-label="Fermer la fiche" onclick={() => liste.fermer()}><Icone nom="x" taille="md" /></button>
        </div>
        <div class="tiles enter" style:--i="1">
          <button class="tile tile-primary" type="button" aria-disabled={!f.phone} disabled={!f.phone} onclick={appeler}><Icone nom="phone" />Appeler</button>
          <button class="tile" type="button" aria-label={aUnSite ? "Ouvrir le site web" : f.social ? "Ouvrir la page du commerce" : "Site web"} aria-disabled={!aUnSite && !f.social} disabled={!aUnSite && !f.social}
            onclick={() => api.ouvrirLien(f.website || f.social).catch(echouer)}><Icone nom="globe" />{aUnSite || !f.social ? "Site web" : "Sa page"}</button>
          <button class="tile" type="button" aria-label="Préparer un email" aria-disabled={!f.email || f.exclu} disabled={!f.email || f.exclu} onclick={preparerEmail}><Icone nom="mail" />Email</button>
          <button class="tile" type="button" aria-disabled={!aUnSite} disabled={!aUnSite || occupe !== ""} onclick={() => agir("analyse", api.analyser, "Site analysé de nouveau.")}>
            {#if occupe === "analyse"}<span class="spinner" aria-hidden="true"></span>En cours{:else}<Icone nom="refresh" />Réanalyser{/if}</button>
        </div>
        {#if f.rdv_at || f.exclu || f.gone || f.is_chain}
          <div class="fiche-section enter avis" style:--i="1">
            {#if f.rdv_at}<div class="banner lens"><Icone nom="calendar" /><div class="banner-text"><strong>Rendez-vous</strong> {moment(f.rdv_at)}</div></div>{/if}
            {#if f.exclu}<div class="banner lens"><Icone nom="mail" /><div class="banner-text">Son adresse est dans la liste d’exclusion : aucun email ne part.</div></div>{/if}
            {#if f.gone}<div class="banner lens"><Icone nom="info" /><div class="banner-text">Ce commerce n’est plus dans OpenStreetMap. Il a peut-être fermé.</div></div>{/if}
            {#if f.is_chain}<div class="banner lens"><Icone nom="info" /><div class="banner-text">Enseigne{f.brand ? ` ${f.brand}` : ""} : son site dépend du siège.</div></div>{/if}
          </div>
        {/if}

        <section class="fiche-section enter" style:--i="2" aria-labelledby="{id}-site">
          <h3 class="group-title" id="{id}-site">Site web</h3>
          <div class="group lens">
            <div class="row entete-site">
              {#if f.score !== null}<Anneau score={f.score} etat={f.site_state} />{:else}<div class="score-none"><Icone nom="globe" taille="lg" /></div>{/if}
              <div class="row-label">
                <div class="etat"><EtatSite etat={f.situation === "verifie_sans_site" ? "Pas de site" : f.site_state} texte={f.situation === "verifie_sans_site" ? "Pas de site" : f.situation === "possible" ? "Site à confirmer" : ""} /></div>
                <div class="hint quand">{quand}</div>
              </div>
            </div>
            {#each lignes as l (l)}<div class="row"><span class="row-label">{l}</span></div>{/each}
            {#if f.site_possible}
              <div class="row row-stack"><span class="label">Site possible</span><a class="lien casse" href={f.site_possible}>{f.site_possible}</a><p class="hint">{typo(f.site_possible_preuve)}</p>
                <div class="actions">{@render ligneBouton("oui", "C’est le bon", () => agir("oui", (x) => api.repondreSitePossible(x, true), "Site enregistré et analysé."), true)}
                  {@render ligneBouton("non", "Ce n’est pas lui", () => agir("non", (x) => api.repondreSitePossible(x, false), "Site écarté."))}</div></div>
            {:else if f.situation === "a_verifier"}
              <div class="row row-stack"><p>OpenStreetMap n’indique pas de site. Cherchez sur le web avant d’en parler.</p>
                <div class="actions"><a class="btn btn-sm btn-lens" href={recherche}><Icone nom="search" taille="md" />Chercher sur le web</a>
                  {@render ligneBouton("sans", "Confirmer : pas de site", () => agir("sans", api.verifierSansSite, "Noté : ce commerce n’a pas de site."))}
                  <button class="btn btn-sm btn-lens" type="button" onclick={() => { adresse = ""; nouveauSite = true; }}>Ajouter son site</button></div></div>
            {:else}
              {#if note?.note !== undefined}<div class="row"><span class="row-label">Vitesse sur téléphone, selon Google</span><span class="row-value num">{note.note} sur 100</span></div>{/if}
              <div class="row row-stack"><div class="actions" style="margin-top: 0">
                {#if aUnSite}{@render ligneBouton("vitesse", "Mesurer la vitesse", () => agir("vitesse", api.mesurerVitesse, "Vitesse mesurée."))}{/if}
                <button class="btn btn-sm btn-lens" type="button" onclick={() => { adresse = f.website; nouveauSite = true; }}>{aUnSite ? "Changer l’adresse" : "Ajouter son site"}</button></div></div>
            {/if}
          </div>
        </section>

        <section class="fiche-section enter" style:--i="3" aria-labelledby="{id}-dem">
          <h3 class="group-title" id="{id}-dem">Démarchage</h3>
          <div class="group lens">
            <div class="row">
              <span class="row-label">Potentiel</span>
              <Segments options={POTENTIELS} valeur={f.potential as "Fort" | "Moyen" | "Faible"} etiquette="Potentiel" largeur="204px" changer={(potential: Potentiel) => changer({ potential })} />
            </div>
            <div class="row"><span class="row-label"><small style="margin: 0">{typo(majuscule(f.potential_reason))}</small></span>
              {#if f.potential_manuel}<button class="btn btn-sm muted" type="button" onclick={() => changer({ potential: "" })}>Revenir au calcul</button>{/if}</div>
            <div class="row"><label class="row-label" for="{id}-statut">Statut</label>
              <select class="select-discret" id="{id}-statut" value={f.status} onchange={statuer}>
                {#each Object.entries(libelles) as [cle, libelle] (cle)}<option value={cle}>{libelle}</option>{/each}
              </select></div>
            {#if appli.etat!.a_plusieurs}
              <div class="row"><label class="row-label" for="{id}-qui">Assigné à</label><input class="champ-discret" id="{id}-qui" value={f.assigned} placeholder="Personne" onchange={(e) => changer({ assigned: e.currentTarget.value })}></div>
            {/if}
            <div class="row"><label class="row-label" for="{id}-relance">Relance</label><input class="champ-discret num" type="date" id="{id}-relance" value={f.relance ?? ""} onchange={(e) => changer({ relance: e.currentTarget.value })}></div>
            <div class="row"><label class="row-label" for="{id}-contact">Personne à demander</label><input class="champ-discret" id="{id}-contact" value={f.contact_name} placeholder="Inconnue" onchange={(e) => changer({ contact_name: e.currentTarget.value })}></div>
          </div>
        </section>

        <section class="fiche-section enter" style:--i="4" aria-labelledby="{id}-appel">
          <div class="group-head">
            <h3 class="group-title" id="{id}-appel">Fiche d’appel</h3>
            <button class="btn btn-sm muted" type="button" onclick={() => copier(texteAppel, "Fiche d’appel copiée.")}><Icone nom="copy" taille="md" />Copier</button>
          </div>
          <div class="group lens">
            <div class="row row-stack appel">
              {#each f.fiche.avant as avis (avis)}<p class="hint">{typo(avis)}</p>{/each}
              <p><span class="muted">Accroche.</span> {typo(f.fiche.accroche)}</p>
              {#if f.fiche.constat}<p><span class="muted">Constat.</span> {typo(f.fiche.constat)}</p>{/if}
              <p><span class="muted">Question.</span> {typo(f.fiche.question)}</p>
              {#if f.fiche.offre}<p><span class="muted">Offre.</span> {typo(f.fiche.offre)}</p>{/if}
              {#if f.constat_possible}<div class="actions"><button class="btn btn-sm btn-lens" type="button" onclick={constater}><Icone nom="printer" taille="md" />Imprimer le constat</button></div>{/if}
            </div>
          </div>
        </section>

        <section class="fiche-section enter" style:--i="5" aria-labelledby="{id}-res">
          <div class="group-head"><h3 class="group-title" id="{id}-res">Résultat du contact</h3>
            <button class="btn btn-sm muted" type="button" bind:this={boutonSuivant} onclick={suivant}>Commerce suivant<Icone nom="arrowRight" taille="md" /></button></div>
          <ResultatContact fiche={f} canalDeDepart={f.phone ? "appel" : "visite"} />
        </section>

        <section class="fiche-section enter" style:--i="6" aria-labelledby="{id}-coord">
          <h3 class="group-title" id="{id}-coord">Coordonnées</h3>
          <div class="group lens">
            <div class="row row-stack"><span class="label">Téléphone</span><div class="num">{f.phone || "Aucun numéro dans OpenStreetMap"}</div></div>
            <div class="row row-stack"><span class="label">Adresse</span><div>{f.address || "Inconnue"}</div></div>
            {#if f.email}<div class="row row-stack"><span class="label">Email</span><div class="casse">{f.email}</div></div>{/if}
            <div class="row row-stack"><span class="label">Site</span>{#if aUnSite}<a class="lien casse" href={f.website}>{f.website.replace(/^https?:\/\/|\/$/g, "")}</a>{#if f.website_source === "app"}<p class="hint">Trouvé par l’app</p>{/if}{:else}<div>Aucun site connu</div>{/if}</div>
            {#if f.social}<div class="row row-stack"><span class="label">Réseau social</span><a class="lien casse" href={f.social}>{f.social.replace(/^https?:\/\/(www\.)?/, "")}</a></div>{/if}
            {#if f.opening_hours}<div class="row row-stack"><span class="label">Horaires</span><div>{f.opening_hours}</div></div>{/if}
            <div class="row"><a class="lien" href={f.osm_url}>Voir dans OpenStreetMap</a></div>
          </div>
        </section>

        <section class="fiche-section enter" style:--i="7">
          <h3 class="group-title"><label for="{id}-note">Note</label></h3>
          <div class="group lens">
            <Note fiche={f} id="{id}-note" />
          </div>
        </section>

        {#if f.historique.length}
          <section class="fiche-section enter" style:--i="8" aria-labelledby="{id}-histo">
            <h3 class="group-title" id="{id}-histo">Historique</h3>
            <div class="group lens">
              {#each f.historique as h (h.id)}
                <div class={["row", h.annulee && "annulee"]}><span class="row-label">{NOMS_RESULTATS[h.resultat] ?? h.resultat}{h.note ? ` : ${h.note}` : ""}<small>{NOMS_CANAUX[h.canal] ?? h.canal}, {moment(h.at)}</small></span>
                  {#if h.annulee}<span class="hint">Annulé</span>{:else}<button class="btn btn-sm muted" type="button" aria-label="Annuler : {NOMS_RESULTATS[h.resultat] ?? h.resultat}, {dateCourte(h.at)}" onclick={() => agir("annuler", () => api.annulerResultat(h.id), "Résultat annulé.")}>Annuler</button>{/if}</div>
              {/each}
            </div>
          </section>
        {/if}
      </div>
      {/key}
    {:else if lent}
      <div class="squelette" aria-hidden="true">
        <span class="skeleton" style="width: 70%; height: 20px"></span><span class="skeleton" style="width: 45%; margin-top: 10px"></span>
        <div class="tuiles">{#each [1, 2, 3, 4] as i (i)}<span class="skeleton" style="height: 64px; border-radius: 16px"></span>{/each}</div>
        <span class="skeleton" style="height: 220px; border-radius: 16px"></span><span class="skeleton" style="height: 160px; border-radius: 16px; margin-top: 20px"></span>
      </div>
    {/if}
  </div>
</aside>

<Feuille ouverte={nouveauSite} titre={aUnSite ? "Changer l’adresse du site" : "Ajouter le site"} texte="L’app l’enregistre, puis l’analyse aussitôt." fermer={() => (nouveauSite = false)}>
  {#snippet corps()}
    <form class="field" onsubmit={(e) => { e.preventDefault(); void enregistrerSite(); }}><label class="label" for="{id}-adresse">Adresse du site</label>
      <input class="input" id="{id}-adresse" placeholder="www.exemple.fr" autocomplete="off" spellcheck="false" bind:value={adresse}></form>
  {/snippet}
  {#snippet actions()}
    <button class="btn" type="button" onclick={() => (nouveauSite = false)}>Annuler</button>
    <button class="btn btn-primary" type="button" disabled={!adresse.trim() || occupe !== ""} onclick={enregistrerSite}>
      {#if occupe === "site"}<span class="spinner" aria-hidden="true"></span>Analyse en cours…{:else}Enregistrer le site{/if}</button>
  {/snippet}
</Feuille>

<!-- Le halo prend la couleur d'état du commerce choisi (M6). -->
<div class="glow glow-state" aria-hidden="true" style:background-color={etatDe(f?.site_state ?? null).couleur} style:opacity={liste.ouverte ? undefined : 0}></div>

<style>
  .avis { display: flex; flex-direction: column; gap: 8px; }
  .entete-site { gap: 14px; padding-top: 14px; padding-bottom: 14px; }
  .etat { font-size: var(--text-headline); font-weight: var(--weight-semibold); }
  .quand { margin-top: 3px; }
  .actions { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 10px; }
  .casse { overflow-wrap: anywhere; }
  .appel { line-height: 1.5; padding-top: 12px; padding-bottom: 12px; }
  .appel p + p { margin-top: 6px; }
  .annulee .row-label { text-decoration: line-through; color: var(--text-2); }
  .squelette { padding: 26px 24px; }
  .tuiles { display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; margin: 24px 0; }
  @media (max-width: 1279px) { .fiche { top: 196px; } }
</style>
