<script lang="ts">
  import { tick } from "svelte";
  import type { FullAutoFill } from "svelte/elements";
  import Icone from "../composants/Icone.svelte";
  import Segments from "../composants/Segments.svelte";
  import { api } from "../lib/api";
  import { appli } from "../lib/appli.svelte";
  import { pluriel, typo } from "../lib/format";
  import { confirmer, essayer, reussir } from "../lib/messages.svelte";
  import { reglages } from "../lib/reglages.svelte";
  import type { Changements, NomCle, NotionEtat, ReglagesEmails } from "../lib/types";

  type NomEtape = "identite" | "ville" | "offres" | "claude" | "emails" | "notion";
  type AvecCle = "anthropic" | "smtp" | "notion";
  interface Essai { etat: "encours" | "ok" | "echec"; texte: string }

  /** `court` nomme l'étape dans la liste de ce qui reste à faire. */
  const ETAPES: { nom: NomEtape; titre: string; texte: string; court: string; facultative: boolean; cle?: AvecCle }[] = [
    { nom: "identite", titre: "Qui signe les emails ?", court: "votre identité", facultative: true,
      texte: "Ces informations forment la signature de vos emails et ouvrent votre fiche d’appel. Sans votre nom, votre entreprise et un moyen de contact, l’envoi aux commerces reste bloqué." },
    { nom: "ville", titre: "Votre ville", court: "votre ville", facultative: false,
      texte: "Elle préremplit chaque recherche. Vous pourrez en chercher d’autres à tout moment." },
    { nom: "offres", titre: "Vos offres", court: "vos offres", facultative: true,
      texte: "Une phrase par situation, reprise dans la fiche d’appel et les emails. Sans offre, l’app reprend votre activité." },
    { nom: "claude", titre: "Rédaction par Claude", court: "la clé Claude", facultative: true, cle: "anthropic",
      texte: "Avec une clé, Claude rédige un brouillon par commerce, que vous relisez avant tout envoi. L’usage est payant, sur votre compte Anthropic. Sans clé, l’app remplit votre modèle d’email." },
    { nom: "emails", titre: "Le compte qui envoie", court: "l’envoi des emails", facultative: true, cle: "smtp",
      texte: "L’adresse d’où partiront vos emails. Sans cette étape, l’app prépare vos emails mais ne les envoie pas." },
    { nom: "notion", titre: "Connexion à Notion", court: "Notion", facultative: true, cle: "notion",
      texte: "Pour partager le suivi de vos commerces dans une base Notion. Sans Notion, tout votre suivi reste dans l’app." },
  ];
  const DERNIERE = ETAPES.length;
  const NOMS_CLES: Record<NomCle, string> = {
    notion: "Clé Notion", anthropic: "Clé Claude", smtp: "Mot de passe des emails", overpass: "Adresse Overpass", pagespeed: "Clé PageSpeed",
  };
  const id = $props.id();

  const vue = $derived(reglages.vue!);
  /** Assistant rouvert depuis Réglages : il se ferme à tout moment. */
  const rouvert = $derived(vue.reglages.assistant.termine);

  function premiereEtape() {
    const { termine, etape } = reglages.vue!.reglages.assistant;
    return termine ? 1 : Math.min(Math.max(etape, 1), DERNIERE);
  }
  /** Pays du système, proposé tant que l'utilisateur n'a rien répondu (PL-3). */
  const paysSysteme = () => (navigator.language.split("-").find((p) => /^[A-Z]{2}$/.test(p)) ?? "fr").toLowerCase();
  function lireFormulaire() {
    const r = reglages.vue!.reglages, e = r.emails;
    return {
      nom: r.nom, entreprise: r.entreprise, activite: r.activite, adresse: r.adresse, telephone: r.telephone, site: r.site,
      ville: r.ville, pays: r.ville || r.assistant.termine ? r.pays : paysSysteme(), contact_osm: r.contact_osm,
      pas_de_site: r.offres.pas_de_site, casse: r.offres.casse, faible: r.offres.faible, correct: r.offres.correct,
      hote: e.hote, envoi: e.adresse, identifiant: e.identifiant === e.adresse ? "" : e.identifiant,
      lien: r.notion.base_id || r.notion.page_parente_id,
    };
  }
  type Texte = keyof ReturnType<typeof lireFormulaire>;

  let etape = $state(premiereEtape());
  let f = $state(lireFormulaire());
  let port = $state<number | null>(reglages.vue!.reglages.emails.port);
  let securite = $state<ReglagesEmails["securite"]>(reglages.vue!.reglages.emails.securite);
  let cible = $state<"base" | "page">(!reglages.vue!.reglages.notion.base_id && reglages.vue!.reglages.notion.page_parente_id ? "page" : "base");
  let occupe = $state(false);
  let erreur = $state("");
  let hauteurs = $state<number[]>([]);

  const courante = $derived(ETAPES[etape - 1]!);
  const faites = $derived<Record<NomEtape, boolean>>({
    identite: !vue.identite_incomplete,
    ville: !!vue.reglages.ville && !!vue.reglages.contact_osm,
    offres: Object.values(vue.reglages.offres).some(Boolean),
    claude: vue.cles.anthropic !== "absent",
    emails: !!vue.reglages.emails.hote && vue.cles.smtp !== "absent",
    notion: !!appli.etat?.notion_pret,
  });
  const restent = $derived(ETAPES.filter((e) => e.court && e.nom !== "notion" && !faites[e.nom]).map((e) => e.court));
  const signature = $derived([f.nom, f.entreprise, [f.telephone, f.site].filter((v) => v.trim()).join(", "), f.adresse].filter((v) => v.trim()).join("\n"));
  const nomPays = $derived.by(() => {
    const code = f.pays.trim().toUpperCase();
    if (!/^[A-Z]{2}$/.test(code)) return "";
    const nom = new Intl.DisplayNames(["fr"], { type: "region" }).of(code);
    return nom && nom !== code ? nom : "";
  });

  /* Clés : saisies dans un champ masqué, envoyées à l'app, puis oubliées ici. */
  const saisies = $state<Record<AvecCle, string>>({ anthropic: "", smtp: "", notion: "" });
  const remplacer = $state<Record<AvecCle, boolean>>({ anthropic: false, smtp: false, notion: false });
  const aTester = $state<Record<AvecCle, boolean>>({ anthropic: false, smtp: false, notion: false });
  const essais = $state<Record<AvecCle, Essai | null>>({ anthropic: null, smtp: null, notion: null });
  let notion = $state.raw<NotionEtat | null>(null);

  function change(service: AvecCle) {
    aTester[service] = true;
    essais[service] = null;
    if (service === "notion") notion = null;
  }
  async function essayerService(service: AvecCle): Promise<boolean> {
    aTester[service] = false;
    essais[service] = { etat: "encours", texte: "Test de la connexion en cours…" };
    try {
      let texte: string;
      if (service === "notion") {
        notion = await api.notionEtat();
        texte = notion.message;
      } else texte = await api.testerService(service);
      essais[service] = { etat: "ok", texte: typo(texte) };
      return true;
    } catch (e) {
      essais[service] = { etat: "echec", texte: typo(e instanceof Error ? e.message : String(e)) };
      return false;
    }
  }
  async function garderCle(service: AvecCle) {
    if (!saisies[service].trim()) return;
    reglages.vue = await api.enregistrerCle(service, saisies[service]);
    saisies[service] = "";
    remplacer[service] = false;
    aTester[service] = true;
  }
  /** Une seule action à la fois. Un refus de l'app s'affiche dans l'étape. */
  async function faire(action: () => Promise<void>) {
    if (occupe) return;
    occupe = true;
    erreur = "";
    try { await action(); } catch (e) { erreur = typo(e instanceof Error ? e.message : String(e)); } finally { occupe = false; }
  }
  const tester = (service: AvecCle) => faire(async () => {
    await garderCle(service);
    await reglages.enregistrer(changements());
    await essayerService(service);
  });
  async function supprimerCle(service: AvecCle) {
    const oui = await confirmer({
      titre: "Supprimer cette clé ?", texte: `${NOMS_CLES[service]} : l’app ne pourra plus s’en servir.`, oui: "Supprimer la clé", non: "Garder la clé", danger: true,
    });
    if (oui) await faire(async () => { reglages.vue = await api.effacerCle(service); change(service); await appli.actualiser(); });
  }

  /* Emails : ce qu'il faut savoir sur ce fournisseur, avant le test. */
  let aide = $state("");
  $effect(() => {
    const hotes = [f.hote.trim(), f.envoi.split("@")[1]?.trim() ?? ""].filter(Boolean);
    let perime = false;
    const attente = setTimeout(async () => {
      let trouvee = "";
      for (const hote of hotes) trouvee ||= (await api.aideSmtp(hote).catch(() => null)) ?? "";
      if (!perime) aide = typo(trouvee);
    }, 300);
    return () => { perime = true; clearTimeout(attente); };
  });
  function changerSecurite(valeur: ReglagesEmails["securite"]) {
    securite = valeur;
    if (valeur === "tls" && port === 587) port = 465;
    else if (valeur === "starttls" && port === 465) port = 587;
    change("smtp");
  }

  /* Notion : colonnes manquantes. */
  const ajouterColonnes = () => faire(async () => {
    const ajoutees = await api.notionColonnes();
    reussir(`${pluriel(ajoutees.length, "colonne ajoutée")} à votre base Notion.`);
    await essayerService("notion");
  });
  const refuserColonnes = () => faire(async () => {
    await api.notionRefuserColonnes(notion?.manquantes ?? []);
    await essayerService("notion");
  });

  /* Navigation. */
  function changements(): Changements {
    switch (courante.nom) {
      case "identite":
        return { nom: f.nom.trim(), entreprise: f.entreprise.trim(), activite: f.activite.trim(), adresse: f.adresse.trim(), telephone: f.telephone.trim(), site: f.site.trim() };
      case "ville":
        return { ville: f.ville.trim(), pays: f.pays.trim().toLowerCase(), contact_osm: f.contact_osm.trim() };
      case "offres":
        return { offres: { pas_de_site: f.pas_de_site.trim(), casse: f.casse.trim(), faible: f.faible.trim(), correct: f.correct.trim() } };
      case "emails": {
        const adresse = f.envoi.trim();
        return { emails: {
          hote: f.hote.trim(), port: port ?? 0, securite, adresse, identifiant: f.identifiant.trim() || adresse,
          adresse_test: vue.reglages.emails.adresse_test || adresse,
        } };
      }
      case "notion":
        return { notion: cible === "base" ? { base_id: f.lien.trim() } : { base_id: "", page_parente_id: f.lien.trim() } };
      default:
        return {};
    }
  }
  async function montrer(numero: number) {
    etape = numero;
    erreur = "";
    await tick();
    document.getElementById(`${id}-t${numero}`)?.focus({ preventScroll: true });
  }
  async function avancer(aGarder: Changements) {
    if (etape < DERNIERE) {
      await reglages.enregistrer({ ...aGarder, assistant: { etape: etape + 1 } });
      await montrer(etape + 1);
      return;
    }
    const premiere = !rouvert;
    await reglages.enregistrer({ ...aGarder, assistant: { etape: DERNIERE, termine: true } });
    appli.assistant = false;
    if (premiere) appli.aller("recherche");
  }
  const plusTard = () => faire(() => avancer({}));
  const retour = () => faire(async () => {
    await reglages.enregistrer({ assistant: { etape: etape - 1 } });
    await montrer(etape - 1);
  });

  const service = $derived(courante.cle);
  const aEssayer = $derived(!!service && (!!saisies[service].trim() || (aTester[service] && vue.cles[service] !== "absent")));
  const libelle = $derived.by(() => {
    const suite = etape === DERNIERE ? "Commencer" : "Continuer";
    if (aEssayer) return `Tester et ${suite.toLowerCase()}`;
    return service && essais[service]?.etat === "echec" ? `${suite} quand même` : suite;
  });
  const enAttente = $derived(aEssayer || (service && essais[service]?.etat === "encours") ? "Test en cours…" : libelle);

  let manqueVille = $state(false);
  let manqueContact = $state(false);
  function valider(e: Event) {
    e.preventDefault();
    if (courante.nom === "ville") {
      manqueVille = !f.ville.trim();
      manqueContact = !f.contact_osm.trim();
      if (manqueVille || manqueContact) {
        document.getElementById(`${id}-${manqueVille ? "ville" : "contact_osm"}`)?.focus();
        return;
      }
    }
    void faire(async () => {
      if (service && aEssayer) {
        await garderCle(service);
        await reglages.enregistrer(changements());
        // Un échec s'affiche et n'empêche pas de continuer au clic suivant (PL-5).
        if (!(await essayerService(service))) return;
        if (service === "notion" && notion?.manquantes.length) return;
        reussir(essais[service]?.texte ?? "Connexion réussie.");
      }
      await avancer(changements());
    });
  }
  const fermer = () => essayer(async () => { appli.assistant = false; await appli.actualiser(); });
</script>

{#snippet champ(cle: Texte, libelleChamp: string, plus: { exemple?: string; aide?: string; service?: AvecCle; auto?: FullAutoFill; max?: number; faute?: string } = {})}
  <div class="field">
    <label class="label" for="{id}-{cle}">{libelleChamp}</label>
    <input class="input" id="{id}-{cle}" type="text" bind:value={f[cle]} placeholder={plus.exemple} autocomplete={plus.auto ?? "off"} spellcheck="false"
      maxlength={plus.max ?? 300} aria-invalid={plus.faute ? "true" : undefined} aria-describedby={plus.faute || plus.aide ? `${id}-${cle}-aide` : undefined}
      oninput={() => { if (plus.service) change(plus.service); }} />
    {#if plus.faute}<span class="error-text" id="{id}-{cle}-aide" role="alert"><Icone nom="alert" taille="sm" />{plus.faute}</span>
    {:else if plus.aide}<span class="hint" id="{id}-{cle}-aide">{plus.aide}</span>{/if}
  </div>
{/snippet}

{#snippet champCle(cle: AvecCle, libelleChamp: string, exemple: string, indication: string)}
  {#if vue.cles[cle] !== "absent" && !remplacer[cle]}
    <div class="field">
      <span class="label">{libelleChamp}</span>
      <div class="cle lens">
        <Icone nom="lock" taille="md" />
        <span class="cle-etat">{vue.cles[cle] === "enregistre" ? "Enregistré dans le trousseau" : "Gardé jusqu’à la fermeture de l’app"}</span>
        <button class="btn btn-sm" type="button" disabled={occupe} onclick={() => tester(cle)}>Tester</button>
        <button class="btn btn-sm" type="button" disabled={occupe} onclick={() => (remplacer[cle] = true)}>Remplacer</button>
        <button class="btn btn-sm btn-danger" type="button" disabled={occupe} onclick={() => supprimerCle(cle)}>Supprimer</button>
      </div>
      {#if vue.cles[cle] === "en_memoire"}<span class="hint">Le trousseau du système n’est pas disponible : il faudra la saisir de nouveau.</span>{/if}
    </div>
  {:else}
    <div class="field">
      <label class="label" for="{id}-cle-{cle}">{libelleChamp}</label>
      <input class="input" id="{id}-cle-{cle}" type="password" bind:value={saisies[cle]} placeholder={exemple} autocomplete="new-password" spellcheck="false"
        aria-describedby="{id}-cle-{cle}-aide" oninput={() => change(cle)} />
      <span class="hint" id="{id}-cle-{cle}-aide">{indication}</span>
    </div>
  {/if}
{/snippet}

{#snippet resultatEssai(cle: AvecCle)}
  <div aria-live="polite">
    {#if essais[cle]?.etat === "echec"}<p class="error-text"><Icone nom="alert" taille="sm" />{essais[cle].texte}</p>
    {:else if essais[cle]}<p class="hint essai">{#if essais[cle].etat === "encours"}<span class="spinner" aria-hidden="true"></span>{:else}<Icone nom="check" taille="sm" />{/if}{essais[cle].texte}</p>{/if}
  </div>
{/snippet}

<main class="scene">
  <div class="carte glass glass-strong">
    <div class="tete">
      <div class="marque">
        <span>{rouvert ? "Prospection, assistant" : "Prospection, premier lancement"}</span>
        {#if rouvert}<button class="btn btn-round" type="button" aria-label="Fermer l’assistant" disabled={occupe} onclick={fermer}><Icone nom="x" taille="md" /></button>{/if}
      </div>
      <div class="rail" aria-hidden="true">
        {#each ETAPES as e, i (e.nom)}<span class={i + 1 >= etape ? "" : faites[e.nom] ? "est-faite" : "est-passee"}></span>{/each}
      </div>
    </div>

    <div class="cadre" style:height={hauteurs[etape - 1] ? `${hauteurs[etape - 1]}px` : null}>
      <div class="piste" style:transform="translateX({-100 * (etape - 1)}%)">
        {#each ETAPES as e, i (e.nom)}
          <form class="etape" id="{id}-f{i + 1}" aria-labelledby="{id}-t{i + 1}" inert={i + 1 !== etape} novalidate onsubmit={valider} bind:offsetHeight={hauteurs[i]}>
            <p class="surtitre">Étape {i + 1} sur {DERNIERE}</p>
            <h1 class="titre" id="{id}-t{i + 1}" tabindex="-1">{e.titre}{#if e.facultative}<span class="facultatif">Facultatif</span>{/if}</h1>
            <p class="texte">{e.texte}</p>

            <div class="champs">
              {#if e.nom === "identite"}
                <div class="input-group">
                  {@render champ("nom", "Votre nom", { exemple: "Prénom Nom", auto: "name" })}
                  {@render champ("entreprise", "Entreprise", { auto: "organization" })}
                </div>
                {@render champ("activite", "Votre activité en une phrase", { exemple: "Je crée des sites pour les commerces du quartier." })}
                <div class="input-group">
                  {@render champ("telephone", "Téléphone", { auto: "tel" })}
                  {@render champ("site", "Site", { exemple: "https://www.…", auto: "url" })}
                </div>
                {@render champ("adresse", "Adresse postale", { auto: "street-address", aide: "Le téléphone, le site ou l’adresse : un seul suffit." })}
                {#if signature}<div class="signature lens" role="group" aria-label="Aperçu de la signature">{signature}</div>{/if}

              {:else if e.nom === "ville"}
                <div class="input-group">
                  {@render champ("ville", "Ville", { exemple: "Lyon", auto: "address-level2", faute: manqueVille && !f.ville.trim() ? "Indiquez votre ville." : "" })}
                  {@render champ("pays", "Pays, en deux lettres", { exemple: "fr", max: 2, aide: nomPays })}
                </div>
                {@render champ("contact_osm", "Contact pour OpenStreetMap", {
                  exemple: "vous@exemple.fr", faute: manqueContact && !f.contact_osm.trim() ? "Indiquez une adresse email ou une page web." : "",
                  aide: "Adresse email ou page web. Ce service gratuit la reçoit quand vous cherchez un lieu, pour vous joindre si l’app l’utilise trop.",
                })}

              {:else if e.nom === "offres"}
                {@render champ("pas_de_site", "Commerce sans site", { exemple: "Je crée votre premier site." })}
                {@render champ("casse", "Site cassé", { exemple: "Je remets votre site en état." })}
                {@render champ("faible", "Site faible", { exemple: "Je refais votre site pour les téléphones." })}
                {@render champ("correct", "Site correct", { exemple: "Je m’occupe de l’entretien de votre site." })}

              {:else if e.nom === "claude"}
                {@render champCle("anthropic", "Clé API Anthropic", "Collez la clé ici", "Vous pourrez l’ajouter plus tard dans Réglages.")}
                <p class="hint">La clé se crée sur platform.claude.com, page API Keys.</p>
                {@render resultatEssai("anthropic")}

              {:else if e.nom === "emails"}
                <div class="input-group">
                  {@render champ("envoi", "Adresse d’envoi", { exemple: "vous@exemple.fr", auto: "email", service: "smtp" })}
                  {@render champ("identifiant", "Identifiant", { exemple: "Vide : votre adresse d’envoi", service: "smtp" })}
                </div>
                <div class="input-group">
                  {@render champ("hote", "Serveur SMTP", { exemple: "smtp.exemple.fr", service: "smtp" })}
                  <div class="field">
                    <label class="label" for="{id}-port">Port</label>
                    <input class="input num" id="{id}-port" type="number" min="1" max="65535" bind:value={port} oninput={() => change("smtp")} />
                  </div>
                </div>
                <div class="field">
                  <span class="label">Chiffrement</span>
                  <Segments etiquette="Chiffrement" valeur={securite} changer={changerSecurite}
                    options={[{ valeur: "starttls", libelle: "STARTTLS, port 587" }, { valeur: "tls", libelle: "TLS, port 465" }]} />
                </div>
                {#if aide}<div class="banner lens" role="status"><Icone nom="info" taille="md" /><p class="banner-text">{aide}</p></div>{/if}
                {@render champCle("smtp", "Mot de passe", "Collez le mot de passe ici", "Souvent un mot de passe d’application, différent de celui de votre boîte.")}
                {@render resultatEssai("smtp")}
                <p class="hint">Le test ouvre une connexion et n’envoie aucun email.{vue.reglages.emails.mode_test ? " Le mode test est actif : vos envois n’iront qu’à votre adresse de test." : ""}</p>

              {:else}
                <ol class="pas">
                  <li>Créez une intégration interne dans <a href="https://www.notion.so/my-integrations">vos intégrations Notion</a>, avec le droit de lire, modifier et créer du contenu.</li>
                  <li>Dans Notion, ouvrez votre base ou votre page, menu « ••• », « Connexions », puis ajoutez cette intégration.</li>
                  <li>Collez ici la clé de l’intégration, puis le lien de la base ou de la page.</li>
                </ol>
                {@render champCle("notion", "Clé de l’intégration", "Collez la clé ici", "Elle est affichée dans les réglages de votre intégration.")}
                <div class="field">
                  <span class="label">Où ranger vos commerces</span>
                  <Segments etiquette="Où ranger vos commerces" valeur={cible} changer={(v) => { cible = v; change("notion"); }}
                    options={[{ valeur: "base", libelle: "Dans une base existante" }, { valeur: "page", libelle: "Dans une nouvelle base" }]} />
                </div>
                {@render champ("lien", cible === "base" ? "Lien de la base" : "Lien de la page où créer la base", { exemple: "https://www.notion.so/…", service: "notion", max: 500 })}
                {@render resultatEssai("notion")}
                {#if notion?.manquantes.length}
                  <div class="bilan lens">
                    <p>Colonnes absentes de votre base : {notion.manquantes.join(", ")}.</p>
                    <div class="actions">
                      <button class="btn btn-sm btn-lens" type="button" disabled={occupe} onclick={ajouterColonnes}>Ajouter ces colonnes</button>
                      <button class="btn btn-sm" type="button" disabled={occupe} onclick={refuserColonnes}>Continuer sans elles</button>
                    </div>
                  </div>
                {/if}
                {#if notion?.mauvais_types.length}<p class="error-text"><Icone nom="alert" taille="sm" />Colonnes d’un autre type que prévu : {notion.mauvais_types.join(", ")}.</p>{/if}
                {#if notion?.envoi_bloque}<p class="error-text"><Icone nom="alert" taille="sm" />{typo(notion.envoi_bloque)}</p>{/if}
                {#if restent.length}<p class="hint">À reprendre plus tard dans Réglages : {restent.join(", ")}.</p>{/if}
              {/if}
              {#if erreur && i + 1 === etape}<p class="error-text" role="alert"><Icone nom="alert" taille="sm" />{erreur}</p>{/if}
            </div>
          </form>
        {/each}
      </div>
    </div>

    <div class="pied">
      {#if etape > 1}<button class="btn" type="button" disabled={occupe} onclick={retour}><Icone nom="arrowLeft" taille="md" />Retour</button>{/if}
      <span class="vide"></span>
      {#if courante.facultative}<button class="btn" type="button" disabled={occupe} onclick={plusTard}>Plus tard</button>{/if}
      <button class="btn btn-primary" type="submit" form="{id}-f{etape}" disabled={occupe}>
        {#if occupe}<span class="spinner" aria-hidden="true"></span>{enAttente}{:else}{libelle}{/if}
      </button>
    </div>
    <p class="trousseau"><Icone nom="lock" taille="md" />Les mots de passe et les clés sont gardés dans le trousseau sécurisé du système, jamais dans un fichier de l’app.</p>
  </div>
</main>

<style>
  .scene { position: fixed; inset: 0; z-index: 1; display: grid; grid-template-columns: minmax(0, 1fr); place-items: center; overflow: auto; overflow-x: clip; padding: 40px 16px 60px; }
  .carte { position: relative; width: min(600px, 100%); border-radius: var(--radius-sheet); padding: 28px 0 22px; }
  .tete { padding: 0 32px; }
  .marque { display: flex; align-items: center; justify-content: space-between; min-height: 30px; font-weight: 600; color: var(--text-2); }
  .rail { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 6px; margin-top: 12px; }
  .rail span { position: relative; height: 4px; border-radius: 2px; background: var(--sep-2); overflow: hidden; }
  .rail span::after { content: ""; position: absolute; inset: 0; background: var(--ink); transform: scaleX(0); transform-origin: left; transition: transform var(--dur-spring) var(--ease-spring); }
  .rail .est-faite::after { transform: scaleX(1); }
  .rail .est-passee::after { transform: scaleX(1); opacity: 0.3; }

  /* clip et non hidden : un champ qui reçoit le focus ne fait pas défiler le rail. */
  .cadre { overflow: clip; min-height: 300px; }
  .piste { display: flex; align-items: flex-start; transition: transform var(--dur-spring) var(--ease-spring); }
  .etape { flex: 0 0 100%; min-width: 0; padding: 22px 32px 4px; }
  .surtitre { color: var(--text-2); font-size: var(--text-caption); font-weight: 500; }
  .titre { margin-top: 4px; font-size: var(--text-title-2); line-height: var(--lh-title-2); font-weight: 700; letter-spacing: var(--tracking-title-2); outline: none; }
  .facultatif { display: inline-block; margin-left: 8px; padding: 0 7px; border-radius: var(--radius-badge); background: var(--chip); font-size: var(--text-mini); line-height: 18px; font-weight: 500; letter-spacing: 0; color: var(--text-2); vertical-align: 3px; }
  .texte { margin-top: 8px; max-width: 500px; color: var(--text-2); }
  .champs { display: flex; flex-direction: column; gap: 14px; margin-top: 20px; }
  .champs a { color: inherit; text-decoration: underline; text-underline-offset: 2px; }

  .signature { padding: 14px 16px; border-radius: var(--radius-group); white-space: pre-line; line-height: 1.5; overflow-wrap: anywhere; }
  .bilan { display: flex; flex-direction: column; gap: 8px; padding: 14px 16px; border-radius: var(--radius-group); }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; }
  .cle { display: flex; align-items: center; gap: 6px; padding: 7px 8px 7px 14px; border-radius: var(--radius-group); }
  .cle-etat { flex: 1; min-width: 0; margin-left: 4px; }
  .essai { display: flex; align-items: center; gap: 8px; }
  .pas { display: flex; flex-direction: column; gap: 6px; margin: 0; padding-left: 20px; list-style: decimal; color: var(--text-2); }

  .pied { display: flex; align-items: center; gap: 8px; padding: 18px 32px 0; }
  .vide { flex: 1; }
  .trousseau { display: flex; align-items: center; gap: 8px; margin: 18px 32px 0; padding-top: 14px; border-top: 1px solid var(--sep); font-size: var(--text-caption); color: var(--text-2); }
  .trousseau :global(.ic) { flex: none; }

  :global(:root[data-motion="reduce"]) .piste, :global(:root[data-motion="reduce"]) .rail span::after { transition: none; }
  @media (prefers-reduced-motion: reduce) { .piste, .rail span::after { transition: none; } }
</style>
