<script lang="ts">
  import { api } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { emails } from "../lib/emails.svelte";
  import { duree, nombre, pluriel, typo } from "../lib/format";
  import { echouer, essayer, reussir } from "../lib/messages.svelte";
  import Feuille from "./Feuille.svelte";
  import Icone from "./Icone.svelte";
  import Progression from "./Progression.svelte";
  import Vide from "./Vide.svelte";

  /** La pause entre deux emails va d'une fois à 1,8 fois le réglage. */
  const PAUSE_MOYENNE = 1.4;
  const id = $props.id();
  let feuille = $state(false), lancement = $state(false), exclusion = $state(false);
  let adresse = $state("");
  const c = $derived(emails.controle);
  const n = $derived(c?.to_send.length ?? 0);
  const restants = $derived(c ? Math.max(0, c.daily_max - c.sent_today) : 0);
  const temps = $derived(c ? duree(Math.max(0, n - 1) * c.delay_s * PAUSE_MOYENNE) : "");
  const envoi = $derived(appli.tache?.kind === "send" && appli.tache.status === "running" ? appli.tache : null);
  const pret = $derived(c !== null && n > 0 && !c.blocked && !c.missing.length);

  async function envoyer() {
    if (!c) return;
    lancement = true;
    try {
      await api.emailsEnvoyer(c.to_send.map((x) => x.id), c.test_mode, emails.relance);
      feuille = false;
    } catch (e) {
      // Le mode ou les réglages ont pu changer : la liste est relue avant une nouvelle confirmation.
      echouer(e);
      feuille = false;
      void emails.controler();
    } finally { lancement = false; }
  }
  async function exclure(ev: SubmitEvent) {
    ev.preventDefault();
    const email = adresse.trim();
    exclusion = true;
    const fait = await essayer(() => api.exclure(email));
    exclusion = false;
    if (!fait) return;
    adresse = "";
    reussir(`Adresse exclue : ${email}. Aucun email ne partira vers elle.`);
    void emails.lireChoix(true);
    if (!envoi) await emails.controler();
  }
  async function corriger(brouillon: number) {
    const rang = emails.brouillons.findIndex((b) => b.id === brouillon);
    if (rang < 0) return;
    emails.montrer(rang);
    await emails.aller("relire");
  }
</script>

<section class="envoyer" aria-label="Envoyer">
  {#if envoi}
    <div class="group lens encours" role="status">
      <div class="encours-tete"><span class="spinner" aria-hidden="true"></span><strong>Envoi en cours{envoi.total ? ` : ${nombre(envoi.done)} sur ${nombre(envoi.total)}` : ""}</strong></div>
      <Progression part={envoi.total ? envoi.done / envoi.total : null} etiquette="Envoi des emails" />
      {#if envoi.message}<p class="hint">{typo(envoi.message)}</p>{/if}
      <div><button class="btn btn-lens" type="button" disabled={envoi.cancelling} onclick={() => appli.annulerTache()}>{envoi.cancelling ? "Arrêt en cours…" : "Arrêter l’envoi"}</button></div>
      <p class="hint">Les emails déjà partis ne reviennent pas. Les autres brouillons sont gardés.</p>
    </div>
  {:else if !emails.brouillons.length}
    <Vide icone="send" titre="Aucun email à envoyer" texte="Rédigez et relisez des brouillons avant de les envoyer.">
      <button class="btn btn-primary btn-lg" type="button" onclick={() => emails.aller("choisir")}>Choisir les commerces</button>
    </Vide>
  {:else if emails.controleEnCours}
    <p class="attente" role="status"><span class="spinner" aria-hidden="true"></span>Vérification des adresses et des règles…</p>
  {:else if !c}
    <div class="banner banner-error lens" role="alert"><Icone nom="alert" />
      <div class="banner-text"><strong>La vérification n’a pas abouti.</strong> Aucun email n’est parti.</div>
      <button class="btn btn-sm btn-lens" type="button" onclick={() => emails.controler()}>Relancer la vérification</button></div>
  {:else}
    {#if c.blocked}
      <div class="banner banner-error lens" role="alert"><Icone nom="alert" />
        <div class="banner-text"><strong>Envoi réel bloqué.</strong> {typo(c.blocked)}</div>
        <a class="btn btn-sm btn-lens" href="#notion">Ouvrir Notion</a></div>
    {/if}
    {#if c.missing.length}
      <div class="banner banner-error lens" role="alert"><Icone nom="alert" />
        <div class="banner-text"><strong>Réglages à compléter avant l’envoi.</strong> Il manque : {typo(c.missing.join(", "))}.</div>
        <a class="btn btn-sm btn-lens" href="#reglages/emails">Compléter les réglages</a></div>
    {/if}
    {#if !n && restants === 0}
      <div class="banner lens"><Icone nom="clock" /><div class="banner-text"><strong>Plafond du jour atteint.</strong> Les brouillons sont gardés. Vous pourrez les envoyer demain.</div></div>
    {/if}

    <div class="stats">
      <div class="lens"><strong>{nombre(n)}</strong><span>{n > 1 ? "emails prêts" : "email prêt"}</span></div>
      <div class="lens"><strong>{nombre(restants)}</strong><span>{restants > 1 ? "restants" : "restant"} aujourd’hui</span></div>
      <div class="lens"><strong>{nombre(c.excluded.length)}</strong><span>{c.excluded.length > 1 ? "exclus" : "exclu"}</span></div>
    </div>

    {#if n}
      <div>
        <h2 class="group-title">Destinataires</h2>
        <div class="group lens liste"><ul class="recipients">
          {#each c.to_send as x (x.id)}
            <li>
              <span class="qui">{x.name}{#if x.previous_to}<small>Adresse changée depuis la rédaction. Avant : {x.previous_to}</small>{/if}{#each x.warnings as w (w.code + w.texte)}<small>{typo(w.texte)}</small>{/each}</span>
              <span class="ou" title={x.to}>{x.actual_to || "Adresse de test à ajouter"}{#if c.test_mode}<small>au lieu de {x.to}</small>{/if}</span>
            </li>
          {/each}
        </ul></div>
        {#if c.sender}<p class="group-note">Envoyés depuis {c.sender}.</p>{/if}
      </div>
    {/if}
    {#if c.excluded.length}
      <div>
        <h2 class="group-title">Exclus de cet envoi</h2>
        <div class="group lens liste"><ul class="recipients">
          {#each c.excluded as x (x.id)}
            <li><span class="qui">{x.name}<small>{typo(x.reason)}</small></span>
              {#if x.code === "texte"}<button class="btn btn-sm btn-lens" type="button" aria-label="Corriger le brouillon de {x.name}" onclick={() => corriger(x.id)}>Corriger le texte</button>
              {:else if x.code === "redaction"}<button class="btn btn-sm btn-lens" type="button" aria-label="Revoir le brouillon de {x.name}" onclick={() => corriger(x.id)}>Revoir le texte</button>{/if}</li>
          {/each}
        </ul></div>
      </div>
    {/if}
  {/if}

  {#if envoi || emails.brouillons.length}
    <form class="group lens stop" onsubmit={exclure}>
      <h2 class="stop-titre">Réponses « STOP »</h2>
      <p class="hint">L’app ne lit pas votre boîte de réception. Avant chaque envoi, lisez les réponses et notez ici les adresses qui ne veulent plus d’email.</p>
      <div class="field"><label class="label" for="{id}-stop">Adresse à exclure</label>
        <div class="ligne"><input class="input" type="email" id="{id}-stop" required autocomplete="off" spellcheck="false" bind:value={adresse}>
          <button class="btn btn-lens" type="submit" disabled={exclusion || !adresse.trim()}>Exclure l’adresse</button></div></div>
    </form>
  {/if}

  {#if c && !envoi && !emails.controleEnCours && emails.brouillons.length}
    <div>
      <button class="btn btn-primary btn-lg" type="button" aria-haspopup="dialog" disabled={!pret || appli.occupee} onclick={() => (feuille = true)}><Icone nom="send" />Envoyer…</button>
      {#if appli.occupee}<p class="hint apres">Une tâche est en cours. L’envoi sera possible quand elle sera finie.</p>{/if}
    </div>
  {/if}
</section>

<Feuille ouverte={feuille && c !== null} titre={typo(`Envoyer ${pluriel(n, "email")} ?`)} fermer={() => (feuille = false)}
  texte={c?.test_mode ? typo(`Mode test : ${n > 1 ? `les ${nombre(n)} emails partiront` : "l’email partira"} vers ${c.test_address}, pas vers ${n > 1 ? "les commerces" : "le commerce"}.`)
    : `${n > 1 ? `Les ${nombre(n)} emails partiront vers les commerces listés` : "L’email partira vers le commerce listé"}. Un email envoyé ne se rattrape pas.`}>
  {#snippet corps()}
    {#if c}
      <div class="group lens">
        <div class="row"><span class="row-label">Destinataires réels</span><span class="row-value num">{c.test_mode ? 0 : nombre(n)}</span></div>
        <div class="row"><span class="row-label">Plafond du jour après envoi</span><span class="row-value num">{nombre(c.sent_today + n)} sur {nombre(c.daily_max)}</span></div>
        <div class="row"><span class="row-label">Durée de l’envoi<small>Une pause sépare deux emails</small></span><span class="row-value">{temps}</span></div>
        <div class="row"><span class="row-label">Commerces exclus</span><span class="row-value num">{nombre(c.excluded.length)}</span></div>
      </div>
    {/if}
  {/snippet}
  {#snippet actions()}
    <button class="btn" type="button" onclick={() => (feuille = false)}>Annuler</button>
    <button class="btn btn-primary" type="button" disabled={!pret || lancement} onclick={envoyer}>
      {#if lancement}<span class="spinner" aria-hidden="true"></span>{:else}<Icone nom="send" />{/if}Envoyer {pluriel(n, "email")}</button>
  {/snippet}
</Feuille>

<style>
  .envoyer { display: flex; flex-direction: column; gap: 18px; max-width: 640px; }
  .attente { display: flex; align-items: center; gap: 10px; color: var(--text-2); }
  .stats { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
  .stats div { padding: 12px; border-radius: var(--radius-tile); }
  .stats strong { display: block; font-size: 24px; line-height: 28px; font-weight: 700; letter-spacing: -0.02em; font-variant-numeric: tabular-nums; }
  .stats span { font-size: var(--text-caption); color: var(--text-2); }
  .liste { padding: 6px 16px; }
  .recipients { max-height: 260px; overflow: auto; }
  .recipients li { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 6px 0; border-top: 1px solid var(--sep); font-size: var(--text-body); }
  .recipients li:first-child { border-top: 0; }
  .recipients small { display: block; font-size: var(--text-caption); color: var(--text-2); overflow-wrap: anywhere; }
  .qui { flex: 1; min-width: 0; }
  .ou { max-width: 55%; color: var(--text-2); text-align: right; overflow-wrap: anywhere; }
  .encours { display: flex; flex-direction: column; gap: 12px; padding: 16px; }
  .encours-tete { display: flex; align-items: center; gap: 10px; }
  .stop { display: flex; flex-direction: column; gap: 10px; padding: 16px; }
  .stop-titre { font-size: var(--text-body); font-weight: var(--weight-medium); }
  .ligne { display: flex; gap: 8px; }
  .ligne .input { flex: 1; min-width: 0; }
  .apres { margin-top: 8px; }
</style>
