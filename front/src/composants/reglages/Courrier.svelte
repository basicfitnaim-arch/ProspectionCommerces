<script lang="ts">
  import { api } from "../../lib/api";
  import { appli } from "../../lib/appli.svelte";
  import { typo } from "../../lib/format";
  import { confirmer, essayer } from "../../lib/messages.svelte";
  import { reglages } from "../../lib/reglages.svelte";
  import type { ReglagesEmails } from "../../lib/types";
  import Icone from "../Icone.svelte";
  import Segments from "../Segments.svelte";
  import Champ from "./Champ.svelte";
  import Cle from "./Cle.svelte";
  import Essai from "./Essai.svelte";
  import Exclusions from "./Exclusions.svelte";
  import Interrupteur from "./Interrupteur.svelte";
  import Section from "./Section.svelte";

  const e = $derived(reglages.vue!.reglages.emails);
  const garder = (emails: Partial<ReglagesEmails>) => reglages.enregistrer({ emails });
  const pret = $derived(e.hote !== "" && reglages.vue!.cles.smtp !== "absent");

  // Ce que le fournisseur demande, dit avant le premier essai (MAIL-4).
  let aide = $state("");
  const serveur = $derived(e.hote || e.identifiant || e.adresse);
  $effect(() => {
    const demande = serveur;
    if (!demande) { aide = ""; return; }
    api.aideSmtp(demande).then((a) => { if (demande === serveur) aide = a ? typo(a) : ""; }, () => { aide = ""; });
  });

  let pied = $state("");
  $effect(() => {
    void appli.version;
    void essayer(api.piedEmail).then((p) => { if (p !== undefined) pied = p; });
  });

  /** Le port suit la sécurité quand il a encore sa valeur habituelle. */
  const securite = (v: ReglagesEmails["securite"]) => essayer(() => {
    const port = v === "tls" && e.port === 587 ? 465 : v === "starttls" && e.port === 465 ? 587 : e.port;
    return garder({ securite: v, port });
  });
  async function modeTest(actif: boolean) {
    if (actif) return garder({ mode_test: true });
    const oui = await confirmer({
      titre: "Désactiver le mode test ?", texte: "Les prochains envois partiront vraiment vers les commerces.",
      oui: "Désactiver le mode test", non: "Garder le mode test", danger: true, mot: "ENVOYER",
    });
    if (oui) await reglages.enregistrer({ emails: { mode_test: false } }, "ENVOYER");
  }
</script>

<Section id="emails" titre="Emails">
  <div>
    <h3 class="group-title">Serveur d’envoi</h3>
    <div class="group lens">
      <Champ libelle="Serveur SMTP" indication="smtp.exemple.fr" valeur={e.hote} enregistrer={(v) => garder({ hote: v })} />
      <div class="row">
        <span class="row-label">Sécurité<small>TLS utilise en général le port 465, STARTTLS le port 587.</small></span>
        <Segments options={[{ valeur: "starttls", libelle: "STARTTLS" }, { valeur: "tls", libelle: "TLS" }]} valeur={e.securite} etiquette="Sécurité" largeur="220px" changer={securite} />
      </div>
      <Champ libelle="Port" type="number" min={1} max={65535} valeur={e.port} enregistrer={(v) => garder({ port: Number(v) })} />
      <Champ libelle="Identifiant" aide="Souvent votre adresse email." valeur={e.identifiant} enregistrer={(v) => garder({ identifiant: v })} />
      <Champ libelle="Adresse d’envoi" type="email" valeur={e.adresse} enregistrer={(v) => garder({ adresse: v })} />
      <Champ libelle="Adresse de réponse" aide="Vide : les réponses arrivent à l’adresse d’envoi." type="email" valeur={e.adresse_reponse} enregistrer={(v) => garder({ adresse_reponse: v })} />
      <Cle cle="smtp" libelle="Mot de passe" masculin aide="Gardé dans le trousseau du système." suite="L’app ne pourra plus envoyer d’emails. Vos brouillons restent." />
    </div>
    {#if aide}<div class="banner lens aide"><Icone nom="info" /><div class="banner-text">{aide}</div></div>{/if}
  </div>
  <div>
    <h3 class="group-title">Essais</h3>
    <div class="group lens">
      <Essai libelle="Connexion au serveur" aide={pret ? "Aucun email ne part." : "Indiquez d’abord le serveur et le mot de passe."} bouton="Tester la connexion" inactif={!pret} essayer={() => api.testerService("smtp")} />
      <Champ libelle="Adresse de test" aide="La vôtre. Elle reçoit tous les emails en mode test." type="email" valeur={e.adresse_test} enregistrer={(v) => garder({ adresse_test: v })} />
      <Essai libelle="Email d’essai" aide={e.adresse_test ? `Un seul email, envoyé à ${e.adresse_test}.` : "Indiquez d’abord l’adresse de test."} bouton="Envoyer un essai"
        inactif={!pret || !e.adresse_test} essayer={api.emailsEssai} />
      <Interrupteur libelle="Mode test" actif={e.mode_test} changer={modeTest}
        aide={!e.mode_test ? "Désactivé : les emails partent vraiment vers les commerces." : e.adresse_test ? `Tous les envois partent vers ${e.adresse_test}.` : "Aucun commerce ne reçoit rien."} />
    </div>
  </div>
  <div>
    <h3 class="group-title">Rythme</h3>
    <div class="group lens">
      <Champ libelle="Délai entre deux emails" type="number" min={0} max={3600} unite="secondes" valeur={e.delai_s} enregistrer={(v) => garder({ delai_s: Number(v) })} />
      <Champ libelle="Plafond par jour" aide="Pour cette adresse d’envoi. L’app ne voit pas les emails envoyés depuis un autre ordinateur." type="number" min={1} max={500} unite="emails"
        valeur={e.max_par_jour} enregistrer={(v) => garder({ max_par_jour: Number(v) })} />
      <Champ libelle="Rappel après un envoi" aide="Le commerce passe « Contacté » avec cette date de rappel. 0 : aucun rappel." type="number" min={0} max={365} unite="jours"
        valeur={e.rappel_jours} enregistrer={(v) => garder({ rappel_jours: Number(v) })} />
    </div>
  </div>
  <div>
    <h3 class="group-title">Modèle d’email</h3>
    <div class="group lens">
      <Champ libelle="Objet" large valeur={e.modele_objet} enregistrer={(v) => garder({ modele_objet: v })} />
      <Champ libelle="Texte" large lignes={11} valeur={e.modele_corps} enregistrer={(v) => garder({ modele_corps: v })} />
      <div class="row row-stack"><span class="label">Ajouté à la fin de chaque email</span><p class="pied">{pied}</p></div>
    </div>
    <p class="group-note">Utilisé quand Claude ne rédige pas. L’app remplace {"{nom}"}, {"{ville}"}, {"{categorie}"}, {"{constat}"} et {"{activite}"} pour chaque commerce.</p>
  </div>
  <div>
    <h3 class="group-title">Désinscription</h3>
    <div class="group lens">
      <Champ libelle="Page de désinscription" aide="Facultative, en « https:// ». Vide : le lien ouvre un email de réponse." type="url" valeur={e.desinscription_url}
        enregistrer={(v) => garder(v ? { desinscription_url: v } : { desinscription_url: "", desinscription_un_clic: false })} />
      <Interrupteur libelle="La page accepte la désinscription en un clic" actif={e.desinscription_un_clic} inactif={!e.desinscription_url} changer={(v) => garder({ desinscription_un_clic: v })} />
    </div>
  </div>
  <Exclusions />
</Section>

<style>
  .aide { margin-top: 10px; }
  .pied { white-space: pre-wrap; color: var(--text-2); overflow-wrap: anywhere; }
</style>
