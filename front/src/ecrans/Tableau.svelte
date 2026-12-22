<script lang="ts">
  import EnTete from "../composants/EnTete.svelte";
  import EtatSite from "../composants/EtatSite.svelte";
  import Icone from "../composants/Icone.svelte";
  import Segments from "../composants/Segments.svelte";
  import Vide from "../composants/Vide.svelte";
  import { api } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { classePotentiel, ETATS, etatDe, majuscule, moment, nombre, NON_ANALYSE, pluriel, pourcent } from "../lib/format";
  import { DEPART, liste } from "../lib/liste.svelte";
  import type { Contacts, Potentiel, Statut, Tableau } from "../lib/types";

  const PERIODES = [{ valeur: 7, libelle: "7 jours" }, { valeur: 30, libelle: "30 jours" }, { valeur: 0, libelle: "Depuis le début" }];
  const STATUTS: Statut[] = ["a_contacter", "contacte", "relance", "interesse", "client", "pas_interesse", "ne_pas_contacter"];
  const POTENTIELS: Potentiel[] = ["Fort", "Moyen", "Faible", "Aucun"];

  let jours = $state(30);
  let t = $state.raw<Tableau | null>(null);
  let panne = $state("");
  let demande = 0;

  async function charger() {
    const numero = ++demande;
    try {
      const recu = await api.tableau(jours);
      if (numero !== demande) return;
      t = recu;
      panne = "";
    } catch (e) {
      if (numero === demande) panne = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => { void jours; void appli.version; void charger(); });

  const libelles = $derived(appli.etat!.statuts);
  const vide = $derived(appli.etat!.count === 0);
  /** Un nombre que l'app n'a pas donné reste vide : jamais un faux zéro. */
  const chiffre = (n: number | null | undefined) => (typeof n === "number" ? nombre(n) : "");

  const contacts = $derived(t ? t.periode.appels + t.periode.visites + t.periode.emails : 0);
  const avant = $derived(t?.precedente ?? null);
  function ecart(cle: "rendez_vous" | "appels" | "visites" | "emails") {
    if (!t || !avant) return "";
    const n = t.periode[cle] - avant[cle];
    return n === 0 ? "autant qu’avant" : `${nombre(Math.abs(n))} de ${n > 0 ? "plus" : "moins"}`;
  }
  const comparaison = $derived.by(() => {
    if (!t) return "";
    if (!avant) return t.jours ? "" : "depuis le début";
    const n = t.periode.rendez_vous - avant.rendez_vous;
    return `${n === 0 ? "autant" : `${nombre(Math.abs(n))} de ${n > 0 ? "plus" : "moins"}`} que les ${t.jours} jours d’avant`;
  });
  const CARTES: { cle: keyof Contacts & ("appels" | "visites" | "emails"); libelle: string }[] = [
    { cle: "appels", libelle: "Appels" }, { cle: "visites", libelle: "Visites" }, { cle: "emails", libelle: "Emails" }];

  const statuts = $derived(STATUTS.map((s) => ({ cle: s, n: t?.statuses[s] ?? 0 })));
  const suivis = $derived(statuts.reduce((somme, s) => somme + s.n, 0));
  const plusGrand = $derived(Math.max(1, ...statuts.map((s) => s.n)));
  const etats = $derived([...Object.keys(ETATS), NON_ANALYSE].map((nom) => ({ nom, n: t?.states[nom] ?? 0 })).filter((e) => e.n > 0));
  const totalEtats = $derived(etats.reduce((somme, e) => somme + e.n, 0));
  const potentiels = $derived(POTENTIELS.map((nom) => ({ nom, n: t?.potentials[nom] ?? 0 })).filter((p) => p.n > 0 || p.nom !== "Aucun"));
  const couleur = (nom: string) => (nom === NON_ANALYSE ? "var(--sep-2)" : etatDe(nom).couleur);

  function voirRelances() {
    void liste.filtrer({ ...DEPART, relance_due: true, sort: "relance", dir: "asc" }, "relance");
    appli.aller("resultats");
  }
  function voirMeilleurs() {
    void liste.filtrer({ ...DEPART, potentials: ["Fort"] }, "fort");
    appli.aller("resultats");
  }
  function ouvrirFiche(id: string) {
    void liste.choisir(id);
    appli.aller("resultats");
  }
</script>

{#snippet attente(largeur: number)}<span class="skeleton" style="width: {largeur}px; display: inline-block"></span>{/snippet}

<main class="page">
  <EnTete titre="Tableau de bord" sousTitre="Vos rendez-vous, vos contacts et ce qu’il reste à faire.">
    {#if !vide}<div class="capsule glass"><Segments options={PERIODES} bind:valeur={jours} etiquette="Période" capsule largeur="330px" /></div>{/if}
  </EnTete>
  <div class="page-body">
    {#if vide}
      <Vide icone="chart" titre="Rien à mesurer pour l’instant" texte="Le tableau de bord se remplit quand vous avez des commerces et que vous notez vos appels et vos visites.">
        <a class="btn btn-primary btn-lg" href="#recherche"><Icone nom="search" />Lancer une recherche</a>
      </Vide>
    {:else}
      {#if panne}
        <div class="banner banner-error lens" role="alert" style="margin-bottom: 20px">
          <Icone nom="alert" /><div class="banner-text"><strong>Le tableau de bord n’a pas pu être calculé.</strong> {panne}</div>
          <button class="btn btn-sm btn-lens" type="button" onclick={charger}>Réessayer</button>
        </div>
      {/if}
      {#if t || !panne}
        <section class="kpis" aria-label="Contacts de la période" aria-busy={!t}>
          <div class="kpi lens">
            <div class="kpi-label">Rendez-vous pris</div>
            <div class="kpi-value">{#if t}{nombre(t.periode.rendez_vous)}{:else}{@render attente(56)}{/if}</div>
            <div class="kpi-delta">{comparaison}</div>
          </div>
          <div class="kpi lens">
            <div class="kpi-label">Contacts par rendez-vous</div>
            <div class={["kpi-value", { sans: t && t.periode.contacts_par_rdv === null }]}>
              {#if !t}{@render attente(56)}{:else if t.periode.contacts_par_rdv === null}Pas de rendez-vous{:else}{nombre(t.periode.contacts_par_rdv)}{/if}
            </div>
            <div class="kpi-delta">{#if t}{contacts ? pluriel(contacts, "contact") : "Aucun contact noté"}{/if}</div>
          </div>
          {#each CARTES as c (c.cle)}
            <div class="kpi lens">
              <div class="kpi-label">{c.libelle}</div>
              <div class="kpi-value">{#if t}{nombre(t.periode[c.cle])}{:else}{@render attente(56)}{/if}</div>
              <div class="kpi-delta">{ecart(c.cle)}</div>
            </div>
          {/each}
        </section>

        {#if t && !contacts && !t.periode.rendez_vous}
          <div class="banner lens" style="margin-bottom: 28px">
            <Icone nom="phone" />
            <div class="banner-text"><strong>Aucun contact noté {t.jours ? "sur cette période" : "pour l’instant"}.</strong> Après un appel ou une visite, notez le résultat dans la fiche du commerce : il compte ici.</div>
            <button class="btn btn-sm btn-lens" type="button" onclick={voirMeilleurs}>Voir les commerces à fort potentiel</button>
          </div>
        {/if}

        <div class="cols">
          <section aria-labelledby="t-rdv">
            <h2 class="group-title" id="t-rdv">Prochains rendez-vous</h2>
            <div class="group lens">
              {#if !t}
                <div class="row">{@render attente(180)}</div>
              {:else}
                {#each t.prochains as r (r.osm_id)}
                  <button class="row row-lien" type="button" onclick={() => ouvrirFiche(r.osm_id)}>
                    <span class="row-label nom" title={r.name}>{r.name}</span><span class="row-value num">{moment(r.rdv_at)}</span><Icone nom="chevronRight" taille="md" couleur="var(--text-2)" />
                  </button>
                {:else}
                  <div class="row muted">Aucun rendez-vous à venir.</div>
                {/each}
              {/if}
            </div>
          </section>
          <section aria-labelledby="t-relances">
            <h2 class="group-title" id="t-relances">Relances</h2>
            <div class="group lens">
              {#if !t}
                <div class="row">{@render attente(180)}</div>
              {:else if t.relances}
                <button class="row row-lien" type="button" onclick={voirRelances}>
                  <span class="row-label">À relancer aujourd’hui{#if t.relances_en_retard}<small>dont {nombre(t.relances_en_retard)} en retard</small>{/if}</span>
                  <span class="big-n">{nombre(t.relances)}</span><Icone nom="chevronRight" taille="md" couleur="var(--text-2)" />
                </button>
              {:else}
                <div class="row muted">Aucune relance due aujourd’hui.</div>
              {/if}
            </div>
          </section>
        </div>

        <div class="cols">
          <section aria-labelledby="t-statut">
            <h2 class="group-title" id="t-statut">Par statut</h2>
            <div class="group lens">
              {#each statuts as s (s.cle)}
                <div class="row">
                  <span class="row-label barre">{libelles[s.cle]}<span class="mini-bar" aria-hidden="true"><span style:width="{s.n ? Math.max(2, (s.n / plusGrand) * 100) : 0}%"></span></span></span>
                  <span class="big-n">{#if t}{nombre(s.n)}{:else}{@render attente(36)}{/if}</span>
                </div>
              {/each}
            </div>
            {#if t}<p class="group-note">{suivis ? `Sur ${pluriel(suivis, "commerce")}. « ${libelles.a_contacter} » ne compte ni les enseignes nationales ni les commerces disparus.` : "Aucun commerce pour l’instant."}</p>{/if}
          </section>
          <div>
            <section aria-labelledby="t-sites">
              <h2 class="group-title" id="t-sites">État des sites</h2>
              <div class="group lens" style="padding-top: 14px">
                <div class="stack" aria-hidden="true">
                  {#each etats as e (e.nom)}<span style:flex={e.n} style:background={couleur(e.nom)}></span>{:else}<span style="flex: 1; background: var(--chip)"></span>{/each}
                </div>
                {#each etats as e (e.nom)}
                  <div class="row"><span class="row-label"><EtatSite etat={e.nom} /></span><span class="row-value num">{pourcent(e.n, totalEtats)}</span><span class="big-n colonne">{nombre(e.n)}</span></div>
                {/each}
              </div>
              <p class="group-note">Sans les enseignes nationales ni les commerces disparus.</p>
            </section>
            <section aria-labelledby="t-pot" style="margin-top: 22px">
              <h2 class="group-title" id="t-pot">Par potentiel</h2>
              <div class="group lens">
                {#each potentiels as p (p.nom)}
                  <div class="row"><span class="row-label"><span class={classePotentiel(p.nom)}>{p.nom}</span></span><span class="big-n">{#if t}{nombre(p.n)}{:else}{@render attente(36)}{/if}</span></div>
                {/each}
              </div>
            </section>
          </div>
        </div>

        {#if t?.categories.length}
          <section class="section" aria-labelledby="t-cat">
            <h2 class="group-title" id="t-cat">Par catégorie</h2>
            <div class="group lens">
              <table class="table plain" aria-labelledby="t-cat">
                <thead><tr><th scope="col" style="width: 40%">Catégorie</th><th scope="col" class="droite">Commerces</th><th scope="col" class="droite">Sans site</th><th scope="col" class="droite">{libelles.interesse}</th><th scope="col" class="droite">{libelles.client}</th></tr></thead>
                <tbody>
                  {#each t.categories as c (c.nom)}
                    <tr><td title={c.nom}>{majuscule(c.nom)}</td><td class="num-cell">{chiffre(c.commerces)}</td><td class="num-cell">{chiffre(c.sans_site)}</td><td class="num-cell">{chiffre(c.interesses)}</td><td class="num-cell">{chiffre(c.clients)}</td></tr>
                  {/each}
                </tbody>
              </table>
            </div>
            <p class="group-note">« Sans site » compte les sites non trouvés, à vérifier avant d’en parler.</p>
          </section>
        {/if}

        {#if appli.etat!.a_plusieurs && t}
          <section class="section" aria-labelledby="t-pers">
            <h2 class="group-title" id="t-pers">Par personne</h2>
            <div class="group lens">
              {#if t.assigned.length}
                <table class="table plain" aria-labelledby="t-pers">
                  <thead><tr><th scope="col" style="width: 40%">Personne</th><th scope="col" class="droite">Commerces</th><th scope="col" class="droite">Contactés</th><th scope="col" class="droite">{libelles.interesse}</th><th scope="col" class="droite">{libelles.client}</th></tr></thead>
                  <tbody>
                    {#each t.assigned as p (p.nom)}
                      <tr><td title={p.nom}>{p.nom}</td><td class="num-cell">{chiffre(p.fiches)}</td><td class="num-cell">{chiffre(p.contactees)}</td><td class="num-cell">{chiffre(p.interesses)}</td><td class="num-cell">{chiffre(p.clients)}</td></tr>
                    {/each}
                  </tbody>
                </table>
              {:else}
                <div class="row muted">Aucun commerce assigné. Le champ « Assigné à » est dans la fiche.</div>
              {/if}
            </div>
          </section>
        {/if}
      {/if}
    {/if}
  </div>
</main>

<style>
  .kpis { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 12px; margin-bottom: 28px; }
  .kpi { padding: 16px 18px; border-radius: var(--radius-group); }
  .kpi-label { color: var(--text-2); }
  /* À 1280, un libellé passe sur deux lignes : les chiffres restent alignés. */
  @media (max-width: 1400px) { .kpi-label { min-height: 36px; } }
  .kpi-value { min-height: 36px; margin-top: 6px; font-size: 32px; line-height: 36px; font-weight: 700; letter-spacing: -0.025em; font-variant-numeric: tabular-nums; }
  .kpi-value.sans { font-size: var(--text-headline); font-weight: 500; letter-spacing: 0; color: var(--text-2); }
  .kpi-delta { min-height: 16px; margin-top: 4px; font-size: var(--text-caption); color: var(--text-2); }
  .cols { display: grid; grid-template-columns: repeat(auto-fit, minmax(320px, 1fr)); gap: 24px; margin-bottom: 28px; }
  .row-lien { width: calc(100% - 16px); border: 0; background: none; text-align: left; border-radius: 0; }
  .row-lien + .row-lien { border-top: 1px solid var(--sep); }
  .row-lien:hover .row-label { text-decoration: underline; text-underline-offset: 3px; }
  .nom { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .barre { display: flex; flex-direction: column; gap: 6px; }
  .mini-bar { height: 4px; border-radius: 2px; background: var(--chip); overflow: hidden; }
  .mini-bar span { display: block; height: 100%; border-radius: 2px; background: var(--ink); opacity: 0.55; transition: width var(--dur-settle) var(--ease-settle); }
  .stack { display: flex; height: 10px; border-radius: 5px; overflow: hidden; gap: 2px; margin: 4px 16px 14px; }
  .stack span { height: 100%; min-width: 2px; }
  .plain th { position: static; background: none; -webkit-backdrop-filter: none; backdrop-filter: none; }
  .plain th, .plain td { padding-left: 16px; }
  .plain th:last-child, .plain td:last-child { padding-right: 16px; }
  .plain tr:last-child td { border-bottom: 0; }
  .droite { text-align: right; }
  .big-n { font-size: var(--text-headline); font-weight: 600; font-variant-numeric: tabular-nums; }
  .colonne { width: 56px; text-align: right; }
</style>
