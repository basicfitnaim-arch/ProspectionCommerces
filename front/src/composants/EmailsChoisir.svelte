<script lang="ts">
  import { appli } from "../lib/appli.svelte";
  import { emails, type Source } from "../lib/emails.svelte";
  import { classePotentiel, majuscule, nombre, pluriel, typo } from "../lib/format";
  import { confirmer } from "../lib/messages.svelte";
  import { reglages } from "../lib/reglages.svelte";
  import type { Origine } from "../lib/types";
  import EtatSite from "./EtatSite.svelte";
  import Icone from "./Icone.svelte";
  import Segments from "./Segments.svelte";
  import Vide from "./Vide.svelte";

  /** Lignes montrées d'un coup : une sélection peut en compter des milliers. */
  const PAR_PAGE = 200;
  const ORIGINES: { valeur: Origine; libelle: string }[] = [{ valeur: "claude", libelle: "Rédigé par Claude" }, { valeur: "modele", libelle: "Votre modèle" }];
  const VIDES: Record<Source, { titre: string; texte: string }> = {
    potentiel: { titre: "Aucun commerce à contacter", texte: "Aucun commerce à fort potentiel n’a d’adresse email connue. Choisissez-en d’autres avec les filtres de Résultats." },
    resultats: { titre: "Aucun commerce à contacter", texte: "Aucun commerce de vos filtres n’a d’adresse email connue. Changez les filtres dans Résultats, puis revenez ici." },
    relance: { titre: "Aucun commerce à relancer", texte: "Aucun commerce déjà contacté n’a d’adresse email connue." },
    fiche: { titre: "Aucune adresse email", texte: "Ce commerce n’a pas d’adresse email connue." },
  };

  let montres = $state(PAR_PAGE);
  let lancement = $state(false);
  const choix = $derived(emails.choix);
  const e = $derived(reglages.vue!.reglages.emails);
  const n = $derived(emails.retenus.length);
  const total = $derived(choix ? choix.retenus.length + choix.ecartes.length : 0);
  const trop = $derived(choix !== null && n > choix.estimation.max);
  const sansCle = $derived(emails.origine === "claude" && !appli.etat!.claude_pret);
  const deja = $derived(choix ? Math.max(0, e.max_par_jour - choix.restants) : 0);
  const sources = $derived([
    ...(emails.fiches.length ? [{ valeur: "fiche" as Source, libelle: "Commerce choisi" }] : []),
    { valeur: "potentiel" as Source, libelle: "Fort potentiel" }, { valeur: "resultats" as Source, libelle: "Filtres de Résultats" }, { valeur: "relance" as Source, libelle: "À relancer" },
  ]);
  const cout = $derived.by(() => {
    const unite = choix?.estimation.per_email_usd;
    if (unite === null || unite === undefined) return "coût inconnu pour ce modèle";
    const prix = unite * n;
    return prix < 0.01 ? typo("moins de 0,01 $") : typo(`environ ${prix.toLocaleString("fr-FR", { minimumFractionDigits: 2, maximumFractionDigits: 2 })} $`);
  });

  function changerSource(source: Source) {
    montres = PAR_PAGE;
    emails.changerSource(source);
  }
  async function rediger() {
    const claude = emails.origine === "claude", anciens = emails.brouillons.length;
    if (claude || anciens) {
      const phrases = [
        ...(claude ? [
          `Coût estimé : ${cout}, facturé sur votre compte Anthropic.`,
          `Claude reçoit le nom du commerce, sa catégorie, sa ville, l’état et les problèmes de son site, votre offre${emails.source === "relance" ? " et la date du dernier email" : ""}. Il ne reçoit pas l’adresse email.`,
        ] : []),
        ...(anciens ? [`${anciens > 1 ? `Les ${nombre(anciens)} brouillons actuels seront remplacés` : "Le brouillon actuel sera remplacé"}.`] : []),
        "Rien n’est envoyé aux commerces.",
      ];
      const oui = await confirmer({ titre: typo(`Rédiger ${pluriel(n, "brouillon")} ?`), texte: typo(phrases.join(" ")), oui: `Rédiger ${pluriel(n, "brouillon")}`, non: "Annuler" });
      if (!oui) return;
    }
    lancement = true;
    await emails.rediger();
    lancement = false;
  }
</script>

<section aria-label="Choisir les commerces">
  <div class="sources"><Segments options={sources} valeur={emails.source} etiquette="Commerces à contacter" changer={changerSource} /></div>

  {#if emails.panneChoix}
    <div class="banner banner-error lens" role="alert">
      <Icone nom="alert" />
      <div class="banner-text"><strong>La sélection n’a pas pu être lue.</strong> {typo(emails.panneChoix)}</div>
      <button class="btn btn-sm btn-lens" type="button" onclick={() => emails.lireChoix(true)}>Relire la sélection</button>
    </div>
  {:else if !choix}
    <p class="attente" role="status"><span class="spinner" aria-hidden="true"></span>Lecture des commerces…</p>
  {:else if !total}
    <Vide icone="inbox" titre={VIDES[emails.source].titre} texte={VIDES[emails.source].texte}>
      <a class="btn btn-primary btn-lg" href="#resultats"><Icone nom="table" />Ouvrir les résultats</a>
    </Vide>
  {:else}
    <div class="two" aria-busy={emails.choixEnCours}>
      <div>
        <div class="group-head"><h2 class="group-title">Commerces sélectionnés</h2><span class="hint num">{nombre(n)} sur {nombre(total)}</span></div>
        <div class="group lens">
          <table class="table plain" aria-label="Commerces sélectionnés">
            <thead><tr>
              <th scope="col" style="width: 7%"><input class="check" type="checkbox" aria-label="Inclure tous les commerces" disabled={!choix.retenus.length}
                checked={n > 0 && n === choix.retenus.length} indeterminate={n > 0 && n < choix.retenus.length}
                onchange={(ev) => emails.cocherPremiers(ev.currentTarget.checked ? choix.retenus.length : 0)}></th>
              <th scope="col" style="width: 33%">Nom</th><th scope="col" style="width: 20%">État du site</th>
              <th scope="col" style="width: 12%">Potentiel</th><th scope="col" style="width: 28%">Adresse email</th>
            </tr></thead>
            <tbody>
              {#each choix.retenus.slice(0, montres) as r (r.osm_id)}
                <tr>
                  <td><input class="check" type="checkbox" aria-label="Inclure {r.name}" checked={!emails.decoches.has(r.osm_id)} onchange={(ev) => emails.cocher(r.osm_id, ev.currentTarget.checked)}></td>
                  <td title={r.name}><span class="nom">{r.name}</span></td>
                  <td><EtatSite etat={r.site_state} /></td>
                  <td><span class={classePotentiel(r.potential)}>{r.potential}</span></td>
                  <td class="muted" title={r.email}>{r.email}</td>
                </tr>
              {/each}
              {#each choix.ecartes.slice(0, Math.max(0, montres - choix.retenus.length)) as x (x.osm_id)}
                <tr class="exclu">
                  <td><input class="check" type="checkbox" aria-label="{x.name}, exclu" disabled></td>
                  <td title={x.name}><span class="nom">{x.name}</span></td>
                  <td colspan="3" class="raison">Exclu : {typo(x.reason)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if total > montres}<button class="btn btn-lens suite" type="button" onclick={() => (montres += PAR_PAGE)}>Afficher la suite ({nombre(total - montres)})</button>{/if}
      </div>

      <div>
        <div class="stats">
          <div class="lens"><strong>{nombre(n)}</strong><span>{n > 1 ? "emails" : "email"} à rédiger</span></div>
          <div class="lens"><strong>{nombre(choix.ecartes.length)}</strong><span>{choix.ecartes.length > 1 ? "exclus" : "exclu"}</span></div>
          <div class="lens"><strong>{nombre(choix.restants)}</strong><span>{choix.restants > 1 ? "restants" : "restant"} aujourd’hui</span></div>
        </div>

        <h2 class="group-title">Règles appliquées</h2>
        <div class="group lens">
          <div class="row"><span class="row-label">Plafond par jour<small>{deja ? `${pluriel(deja, "email parti", "emails partis")} aujourd’hui` : "Aucun email parti aujourd’hui"}</small></span><span class="row-value num">{nombre(e.max_par_jour)}</span></div>
          {#each choix.estimation.excluded as x (x.code)}
            <div class="row"><span class="row-label">{majuscule(typo(x.label))}<small>Exclus automatiquement</small></span><span class="row-value num">{nombre(x.count)}</span></div>
          {/each}
          <div class="row"><span class="row-label">Mode test<small>{e.mode_test ? "Envois redirigés vers votre adresse" : "Les emails partent vers les commerces"}</small></span><span class="row-value">{e.mode_test ? "Activé" : "Désactivé"}</span></div>
        </div>
        <p class="group-note">Le plafond et le mode test se changent dans <a href="#reglages/emails">Réglages, Emails</a>.</p>

        <h2 class="group-title texte">Texte des emails</h2>
        <Segments options={ORIGINES} valeur={emails.origine} etiquette="Texte des emails" changer={(v) => emails.changerOrigine(v)} />
        <p class="group-note">
          {#if emails.origine === "claude"}Un texte différent pour chaque commerce, tiré des constats sur son site. {majuscule(cout)}.
          {:else}Votre modèle, rempli avec les informations de chaque commerce. Gratuit, sans clé. <a href="#reglages/emails">Modifier le modèle</a>{/if}
        </p>

        {#if sansCle}
          <div class="banner lens avis">
            <Icone nom="key" />
            <div class="banner-text"><strong>Clé Claude manquante.</strong> Ajoutez-la, ou utilisez votre modèle : il marche sans clé.</div>
          </div>
        {/if}
        {#if trop}
          <div class="banner lens avis">
            <Icone nom="info" />
            <div class="banner-text">L’app rédige {nombre(choix.estimation.max)} emails au plus à la fois.</div>
            <button class="btn btn-sm btn-lens" type="button" onclick={() => emails.cocherPremiers(choix.estimation.max)}>Garder les {nombre(choix.estimation.max)} premiers</button>
          </div>
        {/if}

        <div class="actions">
          <button class="btn btn-primary btn-lg" type="button" disabled={!n || trop || sansCle || lancement || emails.choixEnCours || appli.occupee} onclick={rediger}>
            {#if lancement}<span class="spinner" aria-hidden="true"></span>{:else}<Icone nom="pen" />{/if}Rédiger {n ? pluriel(n, "brouillon") : "les brouillons"}
          </button>
          {#if sansCle}<a class="btn btn-lens" href="#reglages/claude"><Icone nom="key" />Ajouter une clé Claude</a>{/if}
          {#if appli.occupee}<p class="hint">Une tâche est en cours. La rédaction sera possible quand elle sera finie.</p>{/if}
          {#if n > choix.restants}<p class="hint">Vous pouvez tout rédiger maintenant. Au-delà du plafond du jour, l’envoi attendra un autre jour.</p>{/if}
        </div>
      </div>
    </div>
  {/if}
</section>

<style>
  .sources { max-width: 560px; margin-bottom: 20px; }
  .attente { display: flex; align-items: center; gap: 10px; color: var(--text-2); }
  .two { display: grid; grid-template-columns: minmax(0, 1fr) 340px; gap: 24px; align-items: start; }
  .plain th { position: static; background: none; -webkit-backdrop-filter: none; backdrop-filter: none; }
  .plain td, .plain th { padding-left: 14px; }
  .plain tr:last-child td { border-bottom: 0; }
  .nom { font-weight: var(--weight-medium); }
  .exclu td { color: var(--text-2); }
  .raison { white-space: normal; }
  .suite { margin-top: 12px; }
  .stats { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; margin-bottom: 20px; }
  .stats div { padding: 12px; border-radius: var(--radius-tile); }
  .stats strong { display: block; font-size: 24px; line-height: 28px; font-weight: 700; letter-spacing: -0.02em; font-variant-numeric: tabular-nums; }
  .stats span { font-size: var(--text-caption); color: var(--text-2); }
  .texte { margin-top: 20px; }
  .avis { margin-top: 16px; }
  .actions { display: flex; flex-direction: column; gap: 8px; margin-top: 16px; }
  @media (max-width: 1080px) { .two { grid-template-columns: minmax(0, 1fr); } }
</style>
