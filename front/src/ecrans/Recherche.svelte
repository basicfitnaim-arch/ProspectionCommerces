<script lang="ts">
  import { onMount } from "svelte";
  import CarteLieu from "../composants/CarteLieu.svelte";
  import EnTete from "../composants/EnTete.svelte";
  import Icone from "../composants/Icone.svelte";
  import Progression from "../composants/Progression.svelte";
  import Segments from "../composants/Segments.svelte";
  import Vide from "../composants/Vide.svelte";
  import { appli } from "../lib/appli.svelte";
  import { dateCourte, dateLongue, distance, nombre, pluriel, typo } from "../lib/format";
  import { DEPART, liste } from "../lib/liste.svelte";
  import { echouer, essayer } from "../lib/messages.svelte";
  import { recherche as r } from "../lib/recherche.svelte";
  import { partTache, resteTache, titreTache } from "../lib/taches";
  import type { Lieu, Recherche } from "../lib/types";

  const GENRES = [{ valeur: "ville", libelle: "Une ville" }, { valeur: "quartier", libelle: "Un quartier" }, { valeur: "rayon", libelle: "Autour d’une adresse" }] as const;
  const RAYONS = [200, 300, 500, 750, 1000, 1500, 2000, 2500, 3000, 4000, 5000];
  let ouvertes = $state<Record<string, boolean>>({});
  let filtre = $state("");
  let journal = $state<HTMLElement>();
  let lancement = $state(false);
  const id = $props.id();

  onMount(async () => {
    await r.preparer();
    void r.demanderRegion();
    const premiere = r.choix.find((g) => r.coches(g)) ?? r.choix[0];
    if (premiere) ouvertes[premiere.key] = true;
  });

  const t = $derived(appli.tache);
  const encours = $derived(t?.status === "running" && (t.kind === "search" || t.kind === "pending" || t.kind === "weekly") ? t : null);
  const finie = $derived(t && t.status !== "running" && t.kind === "search" ? t : null);
  const resultat = $derived((finie?.result ?? {}) as { found?: number; new?: number; gone?: number; analysed?: number; sites_trouves?: number; sites_possibles?: number; analyse_error?: string; notion_error?: string; remarque?: string; zone_name?: string });
  const autre = $derived(t?.status === "running" && !encours && t.kind !== "preview" ? titreTache(t) : "");
  const mot = $derived(filtre.trim().toLowerCase());
  const total = $derived(r.choix.reduce((n, g) => n + g.types.length, 0));
  const garder = $derived([
    r.telephone ? "avec un téléphone" : "", r.sansEnseignes ? "sans les enseignes nationales" : "", r.sansSite ? "sans site" : "",
    r.maximum ? `${nombre(r.maximum)} au maximum, les plus proches du centre` : "sans maximum",
  ].filter(Boolean).join(", "));
  const types = $derived(!r.nomsTypes.length ? "Aucun type coché" : r.nomsTypes.length > 4 ? `${r.nomsTypes.slice(0, 3).join(", ")} et ${r.nomsTypes.length - 3} autres` : r.nomsTypes.join(", "));
  const retires = $derived.by(() => {
    const x = r.apercu?.removed;
    return x ? [x.enseignes && pluriel(x.enseignes, "enseigne nationale"), x.sans_telephone && `${nombre(x.sans_telephone)} sans téléphone`, x.ont_un_site && `${nombre(x.ont_un_site)} avec un site`, x.au_dela_du_maximum && `${nombre(x.au_dela_du_maximum)} plus loin`].filter(Boolean).join(", ") : "";
  });
  const NIVEAUX: Record<Lieu["level"], string> = { trop_grand: "Zone trop grande : choisissez une commune, un quartier ou un rayon.", ville: "", petit: "" };

  $effect(() => { void encours?.log.length; if (journal) journal.scrollTop = journal.scrollHeight; });

  function verifier(e: Event) {
    e.preventDefault();
    if (r.zone) void r.verifier();
  }
  async function lancer() {
    lancement = true;
    try { await r.lancer(r.criteres, r.reanalyser); } catch (e) { echouer(e); } finally { lancement = false; }
  }
  function relancer(x: Recherche) {
    if (!x.criteres) return;
    r.reprendre(x.criteres);
    document.querySelector(".page")?.scrollTo({ top: 0, behavior: "auto" });
    void r.verifier();
    void r.demanderApercu();
  }
  function voir() {
    const zone = resultat.zone_name;
    void liste.filtrer({ ...DEPART, ...(zone ? { zones: [zone] } : {}) }, zone ? "" : "tous");
    appli.aller("resultats");
  }
  const typesDe = (x: Recherche) => {
    if (!x.criteres) return "";
    const { groups, types } = x.criteres;
    const noms = r.choix.flatMap((g) => (groups.includes(g.key) ? [`${g.label} (tout)`] : g.types.filter((y) => y.tags.some((e) => types.includes(e))).map((y) => y.label)));
    return noms.length > 3 ? `${noms.slice(0, 2).join(", ")} et ${noms.length - 2} autres` : noms.join(", ");
  };
</script>

<main class="page">
  <EnTete titre="Recherche" sousTitre="Quatre questions, puis un aperçu avant de lancer." />
  <div class="page-body">
    <div class="layout">
      <div>
        <section class="q" aria-labelledby="{id}-1">
          <span class="q-num lens" aria-hidden="true">1</span>
          <div class="q-body">
            <h2 class="q-title" id="{id}-1">Où chercher ?</h2>
            <Segments options={[...GENRES]} valeur={r.genre} etiquette="Type de zone" largeur="min(420px, 100%)" changer={(v) => { r.genre = v; r.lieux = []; r.erreurLieu = ""; }} />
            <form onsubmit={verifier}>
              <div class="zone-row">
                {#if r.genre === "rayon"}
                  <div class="field champ"><label class="label" for="{id}-adresse">Adresse</label><input class="input" id="{id}-adresse" placeholder="14 rue Michelet, Saint-Étienne" bind:value={r.adresse} oninput={() => (r.lieux = [])}></div>
                {:else}
                  <div class="field champ"><label class="label" for="{id}-ville">Ville</label><input class="input" id="{id}-ville" placeholder="Saint-Étienne" bind:value={r.ville} oninput={() => (r.lieux = [])}></div>
                  {#if r.genre === "quartier"}<div class="field champ"><label class="label" for="{id}-quartier">Quartier</label><input class="input" id="{id}-quartier" placeholder="Centre-ville" bind:value={r.quartier} oninput={() => (r.lieux = [])}></div>{/if}
                {/if}
                <button class="btn btn-lens" type="submit" disabled={!r.zone || r.verification}>{#if r.verification}<span class="spinner" aria-hidden="true"></span>Vérification…{:else}<Icone nom="eye" />{r.genre === "ville" ? "Vérifier sur la carte" : "Vérifier"}{/if}</button>
              </div>
            </form>
            {#if r.genre === "rayon"}
              <div class="field" style="margin-top: 14px">
                <label class="label" for="{id}-rayon">Rayon : <span class="num">{distance(r.rayon)}</span></label>
                <input class="range" type="range" id="{id}-rayon" min="0" max={RAYONS.length - 1} step="1" value={RAYONS.indexOf(r.rayon)} aria-valuetext={distance(r.rayon)}
                  style:--fill="{(RAYONS.indexOf(r.rayon) / (RAYONS.length - 1)) * 100}%" oninput={(e) => (r.rayon = RAYONS[+e.currentTarget.value]!)}>
              </div>
            {/if}
            {#if r.erreurLieu}<div class="error-text" role="alert" style="margin-top: 8px"><Icone nom="alert" taille="md" />{typo(r.erreurLieu)}</div>{/if}
            {#if r.lieu}
              <div class="mini-map lens"><CarteLieu lieu={r.lieu} rayon={r.genre === "rayon" ? r.rayon : null} /></div>
              <p class="hint" style="margin-top: 8px">{r.lieu.label}</p>
              {#if NIVEAUX[r.lieu.level] && r.genre !== "rayon"}<div class="error-text" style="margin-top: 6px"><Icone nom="alert" taille="md" />{NIVEAUX[r.lieu.level]}</div>{/if}
              {#if r.lieux.length > 1}
                <details class="autres"><summary>Ce n’est pas le bon endroit ?</summary>
                  <div class="group lens">{#each r.lieux as l, i (l.label + i)}{#if i !== r.rang}<div class="row"><span class="row-label">{l.label}</span><button class="btn btn-sm btn-lens" type="button" onclick={() => r.choisirLieu(i)}>Choisir ce lieu</button></div>{/if}{/each}</div>
                </details>
              {/if}
            {/if}
          </div>
        </section>

        <section class="q" aria-labelledby="{id}-2">
          <span class="q-num lens" aria-hidden="true">2</span>
          <div class="q-body">
            <div class="q-tete">
              <h2 class="q-title" id="{id}-2" style="margin: 0">Quels commerces ?</h2>
              <div><span class="muted num" aria-live="polite">{r.typesCoches ? `${pluriel(r.typesCoches, "type coché", "types cochés")} sur ${total}` : `Aucun type coché sur ${total}`}</span>
                <button class="btn btn-sm" type="button" disabled={!r.typesCoches} onclick={() => r.toutDecocher()} style="margin-left: 8px">Tout décocher</button></div>
            </div>
            <input class="input" type="search" aria-label="Chercher un type de commerce" placeholder="Chercher un type : fleuriste, garage, pressing" bind:value={filtre} style="margin-bottom: 10px; width: 100%">
            <div class="cats">
              {#each r.choix as g (g.key)}
                {const n = $derived(r.coches(g))}
                {const vus = $derived(mot ? g.types.filter((x) => x.label.toLowerCase().includes(mot)) : g.types)}
                {const ouverte = $derived(mot ? vus.length > 0 : ouvertes[g.key] === true)}
                {#if vus.length}
                  <div class="cat group lens">
                    <div class="cat-head">
                      <input class="check" type="checkbox" aria-label="Tous les types : {g.label}" checked={n === g.types.length} indeterminate={n > 0 && n < g.types.length} onchange={(e) => r.cocherGroupe(g, e.currentTarget.checked)}>
                      <button class={["disclose", !ouverte && "pliee"]} type="button" aria-expanded={ouverte} onclick={() => (ouvertes[g.key] = !ouverte)}><Icone nom="chevronDown" taille="md" />{g.label}</button>
                      <span class="hint num">{n ? `${n} sur ${g.types.length}` : pluriel(g.types.length, "type")}</span>
                    </div>
                    {#if ouverte}
                      <div class="cat-types">
                        {#each vus as x (x.label)}
                          <label class="check-row"><input class="check" type="checkbox" checked={r.groupes.has(g.key) || x.tags.some((e) => r.tags.has(e))} onchange={(e) => r.cocherType(g, g.types.indexOf(x), e.currentTarget.checked)}>{x.label}</label>
                        {/each}
                      </div>
                    {/if}
                  </div>
                {/if}
              {:else}<p class="hint">Chargement des types…</p>{/each}
              {#if mot && r.choix.length && !r.choix.some((g) => g.types.some((x) => x.label.toLowerCase().includes(mot)))}<p class="hint">Aucun type ne contient « {filtre.trim()} ».</p>{/if}
            </div>
          </div>
        </section>

        <section class="q" aria-labelledby="{id}-3">
          <span class="q-num lens" aria-hidden="true">3</span>
          <div class="q-body">
            <h2 class="q-title" id="{id}-3">Lesquels garder ?</h2>
            <div class="group lens">
              <label class="row"><span class="row-label">Seulement avec un téléphone<small>Ceux sans téléphone restent utiles pour la tournée terrain.</small></span><input class="switch" type="checkbox" bind:checked={r.telephone}></label>
              <label class="row"><span class="row-label">Sans les enseignes nationales<small>Écarte Carrefour, Franck Provost, Afflelou : leur site dépend du siège.</small></span><input class="switch" type="checkbox" bind:checked={r.sansEnseignes}></label>
              <label class="row"><span class="row-label">Seulement sans site<small>Ne garde que les commerces pour qui aucun site n’est connu.</small></span><input class="switch" type="checkbox" bind:checked={r.sansSite}></label>
            </div>
          </div>
        </section>

        <section class="q" aria-labelledby="{id}-4">
          <span class="q-num lens" aria-hidden="true">4</span>
          <div class="q-body">
            <h2 class="q-title" id="{id}-4">Combien ?</h2>
            <div class="group lens">
              <div class="row"><label class="row-label" for="{id}-max">Nombre maximum de commerces<small>Quand il y en a plus, l’app garde les plus proches du centre. 0 : sans maximum.</small></label>
                <input class="input num maximum" id="{id}-max" type="number" min="0" step="50" bind:value={r.maximum} onchange={() => { r.maximum = Math.max(0, Math.round(r.maximum || 0)); }}></div>
              <label class="row"><span class="row-label">Analyser de nouveau les sites déjà vus<small>Sans cette case, un site analysé récemment n’est pas relu.</small></span><input class="switch" type="checkbox" bind:checked={r.reanalyser}></label>
              {#if appli.etat!.notion_pret}<label class="row"><span class="row-label">Envoyer dans Notion à la fin<small>Un statut changé dans Notion est repris par l’app. Vos saisies faites ici partent vers Notion.</small></span><input class="switch" type="checkbox" bind:checked={r.notion}></label>
              {:else}<div class="row"><span class="row-label muted">Notion n’est pas connecté : les commerces restent dans l’app.</span><a class="btn btn-sm btn-lens" href="#reglages/notion">Connecter Notion</a></div>{/if}
            </div>
          </div>
        </section>

        <section class="section" style="margin-top: 12px" aria-labelledby="{id}-recentes">
          <h2 class="section-title" id="{id}-recentes">Dernières recherches</h2>
          {#if appli.etat!.searches.length}
            <div class="group lens">
              <table class="table recent" aria-labelledby="{id}-recentes">
                <thead><tr><th scope="col" style="width: 16%">Date</th><th scope="col" style="width: 29%">Zone</th><th scope="col" style="width: 29%">Types</th><th scope="col" style="width: 11%; text-align: right">Gardés</th><th scope="col" style="width: 15%"><span class="sr">Action</span></th></tr></thead>
                <tbody>
                  {#each appli.etat!.searches as x (x.id)}
                    <tr><td class="num">{dateCourte(x.started_at)}</td><td title={x.zone}>{x.zone}</td><td class="muted" title={typesDe(x) || x.message}>{typesDe(x)}</td><td class="num-cell">{x.found === null ? "" : nombre(x.found)}</td>
                      <td style="text-align: right">{#if x.criteres}<button class="btn btn-sm" type="button" disabled={appli.occupee} aria-label="Relancer : {x.zone}" onclick={() => relancer(x)}>Relancer</button>{/if}</td></tr>
                  {/each}
                </tbody>
              </table>
            </div>
          {:else}<p class="group lens muted" style="padding: 16px">Les recherches lancées apparaîtront ici, avec un bouton pour les relancer.</p>{/if}
        </section>
      </div>

      <aside class="aside glass glass-strong" aria-label="Aperçu de la recherche">
        {#if encours}
          <div class="q-tete" style="align-items: center"><h2 class="sheet-title">{encours.kind === "search" ? "Recherche en cours" : titreTache(encours)}</h2>
            <button class="btn btn-sm btn-danger" type="button" disabled={encours.cancelling} onclick={() => appli.annulerTache()}>{encours.cancelling ? "Arrêt…" : "Annuler"}</button></div>
          <p class="hint" style="margin-top: 4px">{titreTache(encours)}</p>
          <div style="margin-top: 14px"><Progression part={partTache(encours)} etiquette={titreTache(encours)} grande /></div>
          <div class="hint num compteur"><span>{encours.total > 0 ? (encours.total > 1_000_000 ? `${nombre(Math.round(encours.done / 1e6))} Mo sur ${nombre(Math.round(encours.total / 1e6))}` : `${nombre(encours.done)} sur ${nombre(encours.total)}`) : typo(encours.message)}</span><span>{resteTache(encours)}</span></div>
          <ol class="log lens" bind:this={journal} aria-label="Journal" aria-live="polite" aria-relevant="additions">
            {#each encours.log as ligne, i (`${encours.id} ${encours.log_debut + i}`)}<li><time>{ligne.slice(0, 8)}</time><span>{typo(ligne.slice(8).trim())}</span></li>{/each}
          </ol>
          <p class="hint" style="margin-top: 10px">Vous pouvez quitter cet écran : la progression reste visible dans la barre latérale.</p>
        {:else if finie && r.bilanVisible && finie.status === "error"}
          <div role="alert"><Vide icone={/internet|connexion|répond/i.test(finie.message) ? "wifiOff" : "alert"} titre="La recherche s’est arrêtée" texte="{typo(finie.message)} Vos réponses sont gardées.">
            <button class="btn btn-primary" type="button" disabled={!r.zone || !r.typesCoches} onclick={() => r.demanderApercu()}><Icone nom="refresh" />Réessayer</button></Vide></div>
        {:else if finie && r.bilanVisible}
          <h2 class="sheet-title">{finie.status === "cancelled" ? "Recherche annulée" : "Recherche terminée"}</h2>
          <p class="sheet-text">{finie.status === "cancelled" ? "Ce qui était déjà trouvé et analysé est gardé." : resultat.zone_name}</p>
          <div class="big blocks-a">
            {#each [[resultat.found, "commerces gardés"], [resultat.new, "nouveaux"], [resultat.analysed, "sites analysés"]] as [n, nom], i (nom)}<div class="lens enter" style:--i={i}><strong>{nombre(Number(n ?? 0))}</strong><span>{nom}</span></div>{/each}
          </div>
          {#if resultat.sites_trouves || resultat.sites_possibles}<p class="hint">{pluriel(resultat.sites_trouves ?? 0, "site retrouvé", "sites retrouvés")}, {resultat.sites_possibles ?? 0} à confirmer dans la fiche.</p>{/if}
          {#each [resultat.remarque, resultat.analyse_error, resultat.notion_error].filter(Boolean) as avis (avis)}<div class="error-text" style="margin-top: 8px"><Icone nom="info" taille="md" />{typo(avis!)}</div>{/each}
          <div class="boutons"><button class="btn btn-primary btn-lg" type="button" onclick={voir}><Icone nom="table" />Voir les résultats</button>
            <button class="btn btn-lens btn-lg" type="button" disabled={!r.zone || !r.typesCoches || appli.occupee} onclick={() => r.demanderApercu()}><Icone nom="eye" />Préparer une autre recherche</button></div>
        {:else}
          <h2 class="sheet-title">Aperçu</h2>
          <dl class="kv"><dt>Zone</dt><dd>{r.nomZone}</dd><dt>Types</dt><dd>{types}</dd><dt>Garder</dt><dd>{garder}</dd></dl>
          {#if r.apercu && r.aJour}
            {const a = $derived(r.apercu)}
            <div class={r.entree % 2 ? "big blocks-a" : "big blocks-b"}>
              <div class="lens enter" style:--i="0"><strong>{nombre(a.kept)}</strong><span>{a.kept > 1 ? "commerces gardés" : "commerce gardé"}</span></div>
              <div class="lens enter" style:--i="1"><strong>{nombre(a.to_analyze)}</strong><span>{a.to_analyze > 1 ? "sites à analyser" : "site à analyser"}</span></div>
              <div class="lens enter" style:--i="2"><strong>{a.minutes ? `${nombre(a.minutes)} min` : "< 1 min"}</strong><span>environ</span></div>
            </div>
            <p class="hint">{nombre(a.found)} dans la zone.{retires ? ` Écartés : ${retires}.` : ""} {nombre(a.without_site)} sans site{a.social_only ? `, dont ${nombre(a.social_only)} avec une page Facebook ou Instagram` : ""}.</p>
            {#if a.source_date}<p class="hint">Données d’OpenStreetMap du {dateLongue(a.source_date)}.</p>{/if}
            {#if a.source === "locale"}<div class="error-text" style="margin-top: 8px"><Icone nom="info" taille="md" />Compté parmi les commerces déjà connus. {typo(a.source_error)}</div>{/if}
            {#if a.remarque}<div class="error-text" style="margin-top: 8px"><Icone nom="info" taille="md" />{typo(a.remarque)}</div>{/if}
          {:else if r.compte}
            <p class="hint" aria-live="polite">{t?.kind === "preview" && t.message ? typo(t.message) : "Comptage des commerces…"}</p>
            {#if t?.kind === "preview" && t.status === "running" && t.total > 0}<div style="margin-top: 10px"><Progression part={partTache(t)} etiquette="Aperçu" /></div>{/if}
          {:else}<p class="hint">{r.apercu ? "Vos réponses ont changé : recomptez avant de lancer." : "L’aperçu compte les commerces avant de lancer quoi que ce soit. Il prend quelques secondes."}</p>{/if}
          {#if autre}<p class="hint" style="margin-top: 8px">{autre} en cours : attendez la fin, ou annulez dans la barre latérale.</p>{/if}
          <div class="boutons">
            {#if r.compte}<button class="btn btn-lens btn-lg" type="button" onclick={() => appli.annulerTache()}><span class="spinner" aria-hidden="true"></span>Annuler l’aperçu</button>
            {:else}<button class="btn btn-lens btn-lg" type="button" disabled={!r.zone || !r.typesCoches || appli.occupee} onclick={() => r.demanderApercu()}><Icone nom={r.apercu ? "refresh" : "eye"} />{r.apercu ? "Recompter" : "Voir l’aperçu"}</button>{/if}
            <button class="btn btn-primary btn-lg" type="button" disabled={!r.aJour || !r.apercu?.kept || lancement || appli.occupee} onclick={() => essayer(lancer)}><Icone nom="play" taille="md" />{r.aJour && r.apercu && !r.apercu.kept ? "Aucun commerce à garder" : "Lancer la recherche"}</button>
          </div>
        {/if}
      </aside>
    </div>
  </div>
</main>

<style>
  .layout { display: grid; grid-template-columns: minmax(0, 1fr) 360px; gap: 28px; align-items: start; }
  @media (max-width: 1180px) { .layout { grid-template-columns: minmax(0, 1fr) 320px; gap: 20px; } }
  .q { display: flex; gap: 14px; margin-bottom: 28px; }
  .q-num { width: 28px; height: 28px; flex: none; display: grid; place-items: center; border-radius: 50%; font-size: 13px; font-weight: 600; margin-top: -3px; }
  .q-body { flex: 1; min-width: 0; }
  .q-title { font-size: var(--text-title-3); line-height: var(--lh-title-3); font-weight: 600; letter-spacing: var(--tracking-title-3); margin-bottom: 12px; }
  .q-tete { display: flex; align-items: baseline; justify-content: space-between; margin-bottom: 12px; }
  .aside .q-tete { margin-bottom: 0; }
  .zone-row { display: flex; gap: 10px; align-items: flex-end; margin-top: 14px; }
  .champ { flex: 1; }
  .mini-map { position: relative; height: 220px; margin-top: 14px; border-radius: var(--radius-group); overflow: hidden; }
  .autres { margin-top: 8px; font-size: var(--text-caption); }
  .autres summary { cursor: default; color: var(--text-2); }
  .autres .group { margin-top: 8px; font-size: var(--text-body); }
  .cats { display: flex; flex-direction: column; gap: 10px; }
  .cat-head { display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 0 12px 0 16px; }
  .disclose { all: unset; flex: 1; display: flex; align-items: center; gap: 8px; min-height: 32px; font-weight: 600; cursor: default; }
  .disclose:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: 2px; border-radius: 6px; }
  .disclose :global(.ic) { transition: transform var(--dur-spring) var(--ease-spring); }
  .disclose.pliee :global(.ic) { transform: rotate(-90deg); }
  .cat-types { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 2px 16px; padding: 4px 16px 12px 44px; border-top: 1px solid var(--sep); }
  .maximum { width: 100px; text-align: right; }
  .aside { position: sticky; top: 96px; border-radius: var(--radius-fiche); padding: 20px; }
  .kv { display: grid; grid-template-columns: 70px minmax(0, 1fr); gap: 6px 12px; margin: 12px 0 16px; }
  .kv dt { color: var(--text-2); }
  .kv dd { overflow-wrap: anywhere; }
  .big { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; margin: 14px 0 16px; }
  .big div { padding: 12px; border-radius: var(--radius-tile); }
  .big strong { display: block; font-size: 24px; line-height: 28px; font-weight: 700; letter-spacing: -0.02em; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .big span { font-size: var(--text-caption); color: var(--text-2); }
  .boutons { display: flex; flex-direction: column; gap: 8px; margin-top: 14px; }
  .compteur { display: flex; justify-content: space-between; gap: 12px; margin-top: 8px; }
  .log { height: 260px; overflow: auto; margin: 14px 0 0; padding: 10px 12px; list-style: none; border-radius: var(--radius-group); font-size: var(--text-caption); line-height: 20px; }
  .log li { display: flex; gap: 10px; animation: block-in-a var(--dur-block-in) var(--ease-settle) both; }
  .log time { flex: none; color: var(--text-2); font-variant-numeric: tabular-nums; }
  .log span { min-width: 0; overflow-wrap: anywhere; }
  .recent { width: 100%; }
  .recent th { position: static; background: none; -webkit-backdrop-filter: none; backdrop-filter: none; padding-left: 16px; }
  .recent td { padding-left: 16px; }
  .recent tr:last-child td { border-bottom: 0; }
</style>
