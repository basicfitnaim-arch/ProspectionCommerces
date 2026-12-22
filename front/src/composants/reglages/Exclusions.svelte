<script lang="ts">
  /** Adresses qui ne reçoivent plus aucun email. */
  import { api } from "../../lib/api";
  import { appli } from "../../lib/appli.svelte";
  import { dateCourte, pluriel, typo } from "../../lib/format";
  import { confirmer, essayer, reussir } from "../../lib/messages.svelte";
  import type { Exclusion } from "../../lib/types";
  import Icone from "../Icone.svelte";

  const id = $props.id();
  let liste = $state.raw<Exclusion[] | null>(null);
  let saisie = $state(""), erreur = $state(""), cherche = $state("");
  const LIMITE = 50;
  const trouvees = $derived((liste ?? []).filter((x) => x.email.toLowerCase().includes(cherche.trim().toLowerCase())));

  // Une désinscription notée ailleurs dans l'app se voit ici aussi.
  $effect(() => {
    void appli.version;
    void essayer(api.exclusions).then((l) => { if (l) liste = l; });
  });
  async function ajouter(e: SubmitEvent) {
    e.preventDefault();
    if (!saisie.trim()) { erreur = "Écrivez une adresse email."; return; }
    try {
      liste = await api.exclure(saisie.trim());
      saisie = erreur = "";
      reussir("Liste d’exclusion à jour.");
    } catch (x) {
      erreur = typo(x instanceof Error ? x.message : String(x));
    }
  }
  async function retirer(email: string) {
    const oui = await confirmer({ titre: "Retirer cette adresse ?", texte: `${email} pourra de nouveau recevoir vos emails.`, oui: "Retirer l’adresse", danger: true });
    if (!oui) return;
    const recue = await essayer(() => api.retirerExclusion(email));
    if (recue) liste = recue;
  }
</script>

<div>
  <div class="group-head"><h3 class="group-title">Liste d’exclusion</h3>{#if liste?.length}<span class="hint">{pluriel(liste.length, "adresse")}</span>{/if}</div>
  <div class="group lens">
    <form class="row" onsubmit={ajouter}>
      <div class="row-label">
        <label for="{id}-ajout">Adresses à exclure</label>
        <small>Une adresse, ou plusieurs collées ensemble. Elles ne recevront plus aucun email.</small>
        {#if erreur}<small class="error-text" id="{id}-erreur" role="alert"><Icone nom="alert" taille="sm" />{erreur}</small>{/if}
      </div>
      <textarea class="input" id="{id}-ajout" rows="1" placeholder="contact@exemple.fr" spellcheck="false" bind:value={saisie}
        aria-invalid={erreur ? "true" : undefined} aria-describedby={erreur ? `${id}-erreur` : undefined}></textarea>
      <button class="btn btn-sm btn-lens" type="submit">Exclure</button>
    </form>
    {#if (liste?.length ?? 0) > 10}
      <div class="row"><label class="row-label" for="{id}-cherche">Chercher une adresse</label><input class="input cherche" id="{id}-cherche" type="search" bind:value={cherche}></div>
    {/if}
    {#each trouvees.slice(0, LIMITE) as x (x.email)}
      <div class="row">
        <span class="row-label adresse">{x.email}<small>{[x.raison && typo(x.raison), dateCourte(x.ajoutee_le)].filter(Boolean).join(", ")}</small></span>
        <button class="btn btn-sm" type="button" aria-label="Retirer {x.email}" onclick={() => retirer(x.email)}>Retirer</button>
      </div>
    {:else}
      {#if liste}<p class="row muted">{liste.length ? "Aucune adresse ne correspond." : "Aucune adresse exclue."}</p>{/if}
    {/each}
  </div>
  {#if trouvees.length > LIMITE}<p class="group-note">{pluriel(trouvees.length - LIMITE, "autre adresse", "autres adresses")}. Utilisez la recherche pour les trouver.</p>{/if}
</div>

<style>
  .row-label .error-text { display: flex; margin-top: 4px; color: var(--danger); }
  textarea.input { width: 230px; min-height: 36px; padding: 8px 12px; }
  .cherche { width: 230px; }
  .adresse { overflow-wrap: anywhere; }
</style>
