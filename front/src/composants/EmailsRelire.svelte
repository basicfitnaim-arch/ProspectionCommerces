<script lang="ts">
  import { onMount } from "svelte";
  import { appli } from "../lib/appli.svelte";
  import { emails } from "../lib/emails.svelte";
  import { nombre, pluriel, typo } from "../lib/format";
  import { reglages } from "../lib/reglages.svelte";
  import Icone from "./Icone.svelte";
  import Progression from "./Progression.svelte";
  import Vide from "./Vide.svelte";

  const id = $props.id();
  let occupe = $state<"" | "regenerer" | "retirer">("");
  const e = $derived(reglages.vue!.reglages.emails);
  const b = $derived(emails.brouillon);
  const redaction = $derived(appli.tache?.kind === "emails" && appli.tache.status === "running" ? appli.tache : null);
  const dernier = $derived(emails.courant >= emails.brouillons.length - 1);

  // Changer d'écran garde ce qui vient d'être tapé.
  onMount(() => () => void emails.garder());

  async function regenerer() {
    occupe = "regenerer";
    await emails.regenerer();
    occupe = "";
  }
  async function retirer() {
    occupe = "retirer";
    await emails.retirer();
    occupe = "";
  }
  const suivant = () => (dernier ? emails.aller("envoyer") : emails.passerA(emails.courant + 1));
</script>

<section aria-label="Relire les brouillons">
  {#if redaction}
    <div class="banner lens encours">
      <span class="spinner" aria-hidden="true"></span>
      <div class="banner-text">
        <strong>Rédaction en cours{redaction.total ? ` : ${nombre(redaction.done)} sur ${nombre(redaction.total)}` : ""}.</strong>
        {emails.brouillons.length ? "Vous pouvez déjà relire les brouillons prêts." : "Les brouillons arrivent ici un par un."}
      </div>
      <div class="barre"><Progression part={redaction.total ? redaction.done / redaction.total : null} etiquette="Rédaction des brouillons" /></div>
      <button class="btn btn-sm btn-lens" type="button" disabled={redaction.cancelling} onclick={() => appli.annulerTache()}>{redaction.cancelling ? "Arrêt en cours…" : "Arrêter la rédaction"}</button>
    </div>
  {/if}

  {#if b}
    <div class="review">
      <nav class="drafts lens" aria-label="Brouillons">
        {#each emails.brouillons as x, i (x.id)}
          <button class="draft" type="button" aria-current={i === emails.courant ? "true" : undefined} title={x.name} disabled={occupe !== ""} onclick={() => emails.passerA(i)}>
            <span class="draft-name">{x.name}</span>
            {#if x.warnings.length}<span class="warn-count num"><Icone nom="alert" taille="md" />{x.warnings.length}<span class="sr">{x.warnings.length > 1 ? "avertissements" : "avertissement"}</span></span>{/if}
          </button>
        {/each}
      </nav>

      <div class="editor glass glass-strong">
        <div class="field">
          <span class="label">À</span>
          {#if e.mode_test}
            <div class="banner banner-test lens mince"><div class="banner-text">{#if e.adresse_test}<span class="num">{e.adresse_test}</span>{:else}Votre adresse de test, à ajouter{/if} <span class="muted">au lieu de {b.to_email}</span></div></div>
          {:else}<div class="input adresse">{b.to_email}</div>{/if}
        </div>
        <div class="field"><label class="label" for="{id}-objet">Objet</label>
          <input class="input" id="{id}-objet" maxlength="150" disabled={occupe !== ""} bind:value={emails.objet} onblur={() => emails.garder()}></div>
        <div class="field"><label class="label" for="{id}-corps">Message</label>
          <textarea class="input corps" id="{id}-corps" disabled={occupe !== ""} bind:value={emails.corps} onblur={() => emails.garder()}></textarea></div>
        {#if emails.pied}
          <details class="pied">
            <summary>Pied de page ajouté à chaque email</summary>
            <pre>{emails.pied}</pre>
            <p class="hint">Il se remplit dans <a href="#reglages/emails">Réglages, Emails</a> et ne peut pas être retiré d’un brouillon.</p>
          </details>
        {/if}

        <div class="avis" role="status">
          {#if b.error}<div class="banner banner-error lens mince"><Icone nom="alert" taille="md" /><div class="banner-text"><strong>Le dernier envoi a échoué.</strong> {typo(b.error)}</div></div>{/if}
          {#each b.warnings as w (w.code + w.texte)}
            <div class={["banner lens mince", w.bloquant && "banner-error"]}><Icone nom="alert" taille="md" /><div class="banner-text">{#if w.bloquant}<strong>À corriger avant l’envoi.</strong> {/if}{typo(w.texte)}</div></div>
          {/each}
        </div>

        <div class="editor-actions">
          <button class="btn btn-lens" type="button" disabled={occupe !== ""} onclick={regenerer}>
            {#if occupe === "regenerer"}<span class="spinner" aria-hidden="true"></span>Rédaction…{:else}<Icone nom="refresh" />Régénérer le texte{/if}</button>
          <button class="btn btn-danger" type="button" disabled={occupe !== ""} onclick={retirer}><Icone nom="trash" />Retirer de l’envoi</button>
          <span class="vide"></span>
          <span class="hint num">{nombre(emails.courant + 1)} sur {nombre(emails.brouillons.length)}</span>
          <button class="btn btn-primary" type="button" disabled={occupe !== ""} onclick={suivant}>{dernier ? "Passer à l’envoi" : "Brouillon suivant"}<Icone nom="arrowRight" taille="md" /></button>
        </div>
        {#if b.origine === "claude"}<p class="hint">Régénérer fait un nouvel appel à Claude, facturé sur votre compte Anthropic.</p>{/if}
      </div>
    </div>
  {:else if !redaction}
    <Vide icone="pen" titre="Aucun brouillon à relire" texte="Choisissez les commerces à contacter, puis lancez la rédaction. Les brouillons arrivent ici.">
      <button class="btn btn-primary btn-lg" type="button" onclick={() => emails.aller("choisir")}>Choisir les commerces</button>
    </Vide>
  {/if}
  {#if appli.etat!.envois_incertains}
    <div class="banner lens incertains"><Icone nom="info" />
      <div class="banner-text">{pluriel(appli.etat!.envois_incertains, "envoi")} au résultat inconnu. Dites dans l’historique s’ils sont partis.</div>
      <button class="btn btn-sm btn-lens" type="button" onclick={() => emails.aller("historique")}>Ouvrir l’historique</button></div>
  {/if}
</section>

<style>
  .encours { margin-bottom: 16px; }
  .barre { width: 160px; }
  .review { display: grid; grid-template-columns: 280px minmax(0, 1fr); gap: 20px; align-items: start; }
  .drafts { padding: 6px; border-radius: var(--radius-group); max-height: calc(100vh - 290px); overflow: auto; }
  .draft { width: 100%; display: flex; align-items: center; gap: 10px; padding: 9px 10px; border: 0; border-radius: var(--radius-row); background: none; text-align: left; transition: background-color var(--dur-hover) var(--ease-out); }
  .draft:hover { background: var(--hover); }
  .draft[aria-current="true"] { background: var(--glass-bg-inner); box-shadow: inset 0 1px 0 var(--glass-rim), inset 0 0 0 1px var(--glass-edge), var(--shadow-lens); }
  .draft-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: var(--weight-medium); }
  .warn-count { display: inline-flex; align-items: center; gap: 3px; font-size: var(--text-caption); color: var(--text-2); }
  .editor { display: flex; flex-direction: column; gap: 14px; border-radius: var(--radius-fiche); padding: 20px; }
  .adresse { display: flex; align-items: center; }
  .corps { min-height: 250px; }
  .mince { padding: 8px 12px; }
  .pied summary { width: fit-content; cursor: pointer; font-size: var(--text-caption); color: var(--text-2); }
  .pied pre { margin: 8px 0; white-space: pre-wrap; overflow-wrap: anywhere; font: inherit; color: var(--text-2); }
  .avis { display: flex; flex-direction: column; gap: 8px; }
  .avis:empty { display: none; }
  .editor-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .vide { flex: 1; }
  .incertains { margin-top: 16px; }
</style>
