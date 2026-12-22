<script lang="ts">
  import { api } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { emails } from "../lib/emails.svelte";
  import { moment, typo } from "../lib/format";
  import { essayer, reussir } from "../lib/messages.svelte";
  import type { Brouillon } from "../lib/types";
  import Feuille from "./Feuille.svelte";
  import Icone from "./Icone.svelte";
  import Vide from "./Vide.svelte";

  let occupe = $state<number | null>(null);
  let lu = $state.raw<Brouillon | null>(null);
  let ouvert = $state(false);
  /** Un envoi refusé redevient un brouillon, avec la raison. */
  const echecs = $derived(emails.brouillons.filter((b) => b.error));

  async function trancher(b: Brouillon, parti: boolean) {
    occupe = b.id;
    const fait = await essayer(async () => { await api.emailsTrancher(b.id, parti); return true; });
    occupe = null;
    if (!fait) return;
    reussir(parti ? `Envoi noté pour ${b.name}.` : `${b.name} : le brouillon est de nouveau disponible.`);
    await Promise.all([emails.lireHistorique(), emails.lireBrouillons(), appli.actualiser()]);
  }
  async function relire(b: Brouillon) {
    emails.montrer(emails.brouillons.findIndex((x) => x.id === b.id));
    await emails.aller("relire");
  }
  function lire(b: Brouillon) {
    lu = b;
    ouvert = true;
  }
  async function exclure() {
    const email = lu!.to_email;
    if (!(await essayer(() => api.exclure(email)))) return;
    ouvert = false;
    reussir(`Adresse exclue : ${email}. Aucun email ne partira vers elle.`);
  }
</script>

<section class="historique" aria-label="Historique des envois">
  {#if echecs.length}
    <div>
      <h2 class="group-title">Échecs à reprendre</h2>
      <div class="group lens">
        {#each echecs as b (b.id)}
          <div class="row"><span class="row-label">{b.name}<small class="echec">Échec : {typo(b.error)}</small></span>
            <button class="btn btn-sm btn-lens" type="button" aria-label="Relire le brouillon de {b.name}" onclick={() => relire(b)}>Relire le brouillon</button></div>
        {/each}
      </div>
    </div>
  {/if}

  {#if emails.historique === null}
    <p class="attente" role="status"><span class="spinner" aria-hidden="true"></span>Lecture de l’historique…</p>
  {:else if !emails.historique.length}
    <Vide icone="clock" titre="Aucun email envoyé" texte="Les emails envoyés depuis cet ordinateur apparaîtront ici, essais compris." />
  {:else}
    <div>
      <div class="group lens">
        <table class="table plain" aria-label="Historique des envois">
          <thead><tr><th scope="col" style="width: 19%">Date</th><th scope="col" style="width: 24%">Commerce</th><th scope="col" style="width: 31%">Objet</th><th scope="col" style="width: 26%">Statut</th></tr></thead>
          <tbody>
            {#each emails.historique as b (b.id)}
              <tr>
                <td class="num muted">{moment(b.sent_at)}</td>
                <td title={b.name}>{b.name}</td>
                <td><button class="cell-name objet" type="button" aria-haspopup="dialog" title={b.subject} onclick={() => lire(b)}>{b.subject}</button></td>
                <td class="statut">
                  {#if b.status === "incertain"}
                    <div class="question" role="group" aria-label="L’email à {b.name} est-il parti ?">
                      <span>{typo("Est-il parti ?")}</span>
                      <button class="btn btn-sm btn-lens" type="button" disabled={occupe !== null} onclick={() => trancher(b, true)}>Oui</button>
                      <button class="btn btn-sm btn-lens" type="button" disabled={occupe !== null} onclick={() => trancher(b, false)}>Non</button>
                    </div>
                    <small>{b.error ? typo(b.error) : "Résultat inconnu."} Regardez dans les messages envoyés de votre boîte.</small>
                  {:else}{b.test_mode ? "Envoyé en test" : "Envoyé"}{#if b.error}<small>{typo(b.error)}</small>{/if}{/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <p class="group-note">Seuls les envois faits depuis cet ordinateur apparaissent ici et comptent dans le plafond du jour. L’app ne voit pas ceux d’un autre ordinateur.</p>
    </div>
  {/if}
</section>

<Feuille ouverte={ouvert} titre={lu?.subject ?? ""} largeur="560px" fermer={() => (ouvert = false)}
  texte={lu ? `${moment(lu.sent_at)}, vers ${lu.sent_to ?? lu.to_email}${lu.test_mode ? ` au lieu de ${lu.to_email}` : ""}` : ""}>
  {#snippet corps()}{#if lu}<pre class="group lens message">{lu.sent_text ?? lu.body}</pre>{/if}{/snippet}
  {#snippet actions()}
    <button class="btn" type="button" onclick={() => (ouvert = false)}>Fermer</button>
    <button class="btn btn-danger" type="button" onclick={exclure}><Icone nom="x" taille="md" />Exclure cette adresse</button>
  {/snippet}
</Feuille>

<style>
  .historique { display: flex; flex-direction: column; gap: 20px; max-width: 920px; }
  .attente { display: flex; align-items: center; gap: 10px; color: var(--text-2); }
  .plain th { position: static; background: none; -webkit-backdrop-filter: none; backdrop-filter: none; }
  .plain td, .plain th { padding-left: 14px; }
  .plain tr:last-child td { border-bottom: 0; }
  .echec { color: var(--danger); }
  .objet { max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .statut { white-space: normal; padding-top: 6px; padding-bottom: 6px; }
  .statut small { display: block; margin-top: 4px; font-size: var(--text-caption); color: var(--text-2); }
  .question { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .message { max-height: 46vh; overflow: auto; padding: 14px 16px; margin: 0; font: inherit; white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
