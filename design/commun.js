/* ==========================================================================
   Prospection : script commun des maquettes
   - thème et préférences système (data-theme, data-motion, data-transparency, data-contrast)
   - icônes Lucide en ligne (<i data-icon="search"></i>)
   - barre latérale, contrôles segmentés, feuilles modales, popovers, toasts
   - barre « Maquette » pour passer d'un état à l'autre (outil de revue, pas un élément de l'app)
   ========================================================================== */
(function () {
  "use strict";

  /* ---- Icônes (tracés Lucide, 24 × 24, trait 1,75) ------------------------ */
  const P = {
    search: '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
    table: '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 9h18M3 15h18M12 3v18"/>',
    map: '<path d="M3 6l6-3 6 3 6-3v15l-6 3-6-3-6 3z"/><path d="M9 3v15M15 6v15"/>',
    mail: '<rect width="20" height="16" x="2" y="4" rx="2"/><path d="m22 7-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 7"/>',
    chart: '<path d="M3 3v16a2 2 0 0 0 2 2h16"/><path d="M18 17V9M13 17V5M8 17v-3"/>',
    database: '<ellipse cx="12" cy="5" rx="9" ry="3"/><path d="M3 5v14a9 3 0 0 0 18 0V5"/><path d="M3 12a9 3 0 0 0 18 0"/>',
    settings: '<path d="M20 7h-9M14 17H5"/><circle cx="17" cy="17" r="3"/><circle cx="7" cy="7" r="3"/>',
    x: '<path d="M18 6 6 18M6 6l12 12"/>',
    chevronDown: '<path d="m6 9 6 6 6-6"/>',
    chevronRight: '<path d="m9 18 6-6-6-6"/>',
    updown: '<path d="m7 15 5 5 5-5M7 9l5-5 5 5"/>',
    arrowDown: '<path d="M12 5v14M19 12l-7 7-7-7"/>',
    arrowLeft: '<path d="m12 19-7-7 7-7M19 12H5"/>',
    arrowRight: '<path d="M5 12h14m-7-7 7 7-7 7"/>',
    phone: '<path d="M22 16.92v3a2 2 0 0 1-2.18 2 19.79 19.79 0 0 1-8.63-3.07 19.5 19.5 0 0 1-6-6 19.79 19.79 0 0 1-3.07-8.67A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72c.13.96.36 1.9.7 2.81a2 2 0 0 1-.45 2.11L8.09 9.91a16 16 0 0 0 6 6l1.27-1.27a2 2 0 0 1 2.11-.45c.91.34 1.85.57 2.81.7A2 2 0 0 1 22 16.92z"/>',
    globe: '<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20M2 12h20"/>',
    refresh: '<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>',
    route: '<circle cx="6" cy="19" r="3"/><path d="M9 19h8.5a3.5 3.5 0 0 0 0-7h-11a3.5 3.5 0 0 1 0-7H15"/><circle cx="18" cy="5" r="3"/>',
    download: '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5M12 15V3"/>',
    upload: '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m17 8-5-5-5 5M12 3v12"/>',
    copy: '<rect width="14" height="14" x="8" y="8" rx="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',
    plus: '<path d="M12 5v14M5 12h14"/>',
    minus: '<path d="M5 12h14"/>',
    check: '<path d="M20 6 9 17l-5-5"/>',
    lock: '<rect width="18" height="11" x="3" y="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>',
    key: '<circle cx="7.5" cy="15.5" r="5.5"/><path d="m21 2-9.6 9.6M15.5 7.5l3 3L22 7l-3-3"/>',
    alert: '<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4M12 17h.01"/>',
    info: '<circle cx="12" cy="12" r="10"/><path d="M12 16v-4M12 8h.01"/>',
    clock: '<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>',
    printer: '<path d="M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2"/><path d="M6 9V3a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v6"/><rect x="6" y="14" width="12" height="8" rx="1"/>',
    user: '<circle cx="12" cy="8" r="5"/><path d="M20 21a8 8 0 0 0-16 0"/>',
    users: '<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75"/>',
    send: '<path d="M14.536 21.686a.5.5 0 0 0 .937-.024l6.5-19a.496.496 0 0 0-.635-.635l-19 6.5a.5.5 0 0 0-.024.937l7.93 3.18a2 2 0 0 1 1.112 1.11z"/><path d="m21.854 2.147-10.94 10.939"/>',
    trash: '<path d="M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>',
    pen: '<path d="M12 20h9"/><path d="M16.376 3.622a1 1 0 0 1 3.002 3.002L7.368 18.635a2 2 0 0 1-.855.506l-2.872.838a.5.5 0 0 1-.62-.62l.838-2.872a2 2 0 0 1 .506-.854z"/>',
    pin: '<path d="M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0"/><circle cx="12" cy="10" r="3"/>',
    calendar: '<rect width="18" height="18" x="3" y="4" rx="2"/><path d="M16 2v4M8 2v4M3 10h18"/>',
    wifiOff: '<path d="M12 20h.01M8.5 16.429a5 5 0 0 1 7 0M5 12.859a10 10 0 0 1 5.17-2.69M19 12.859a10 10 0 0 0-2.007-1.523M2 8.82a15 15 0 0 1 4.177-2.643M22 8.82a15 15 0 0 0-11.288-3.764M2 2l20 20"/>',
    inbox: '<path d="M22 12h-6l-2 3h-4l-2-3H2"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>',
    external: '<path d="M15 3h6v6M10 14 21 3M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>',
    filter: '<path d="M21 4h-7M10 4H3M21 12h-9M8 12H3M21 20h-5M12 20H3M14 2v4M8 10v4M16 18v4"/>',
    bookmark: '<path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z"/>',
    eye: '<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/>',
    activity: '<path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2"/>',
    link: '<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>',
    locate: '<circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3"/>',
    sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/>',
    moon: '<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>',
    play: '<path d="m6 3 14 9-14 9z"/>',
    file: '<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/>',
    storefront: '<path d="M3 9h18l-1.5-5h-15z"/><path d="M5 9v11h14V9"/><path d="M10 20v-6h4v6"/>'
  };
  function icon(name, cls) {
    return '<svg class="ic' + (cls ? " " + cls : "") + '" viewBox="0 0 24 24" aria-hidden="true">' + (P[name] || "") + "</svg>";
  }
  function hydrateIcons(root) {
    (root || document).querySelectorAll("i[data-icon]").forEach(function (el) {
      const tpl = document.createElement("template");
      tpl.innerHTML = icon(el.dataset.icon, el.className);
      const svg = tpl.content.firstChild;
      if (el.getAttribute("style")) svg.setAttribute("style", el.getAttribute("style"));
      el.replaceWith(svg);
    });
  }

  /* ---- Paramètres d'adresse : ?theme=dark&etat=vide&motion=reduce&transparency=reduce ---- */
  const params = new URLSearchParams(location.search);
  const root = document.documentElement;
  function mq(q) { return window.matchMedia(q); }

  function applyTheme(t) { root.dataset.theme = t; }
  applyTheme(params.get("theme") || (mq("(prefers-color-scheme: dark)").matches ? "dark" : "light"));

  /* Préférences du système copiées sur <html>, suivies en direct (sauf si la barre Maquette les force) */
  const forced = { motion: params.get("motion"), transparency: params.get("transparency") };
  function syncPrefs() {
    root.dataset.motion = forced.motion || (mq("(prefers-reduced-motion: reduce)").matches ? "reduce" : "full");
    root.dataset.transparency = forced.transparency || (mq("(prefers-reduced-transparency: reduce)").matches ? "reduce" : "full");
    root.dataset.contrast = mq("(prefers-contrast: more)").matches ? "more" : "normal";
  }
  syncPrefs();
  ["(prefers-reduced-motion: reduce)", "(prefers-reduced-transparency: reduce)", "(prefers-contrast: more)"].forEach(function (q) {
    mq(q).addEventListener("change", syncPrefs);
  });

  /* ---- Barre latérale ---------------------------------------------------------------- */
  const NAV = [
    { id: "recherche", label: "Recherche", icon: "search", href: "02-recherche.html" },
    { id: "resultats", label: "Résultats", icon: "table", href: "03-resultats.html", count: "14\u202f212" },
    { id: "emails", label: "Emails", icon: "mail", href: "05-emails.html", tag: "Test" },
    { id: "tableau", label: "Tableau de bord", icon: "chart", href: "06-tableau-de-bord.html" },
    { id: "notion", label: "Notion", icon: "database", href: "07-notion.html" },
    { id: "reglages", label: "Réglages", icon: "settings", href: "08-reglages.html" }
  ];
  function buildSidebar() {
    const nav = document.getElementById("sidebar");
    if (!nav) return;
    const current = nav.dataset.current;
    nav.classList.add("sidebar", "glass");
    nav.setAttribute("aria-label", "Navigation principale");
    let html = '<div class="sidebar-title">Prospection</div><div class="nav">';
    NAV.forEach(function (n) {
      html += '<a class="nav-item" href="' + n.href + keepParams() + '"' + (n.id === current ? ' aria-current="page"' : "") + ">" +
        icon(n.icon) + n.label +
        (n.count ? '<span class="nav-count num">' + n.count + "</span>" : "") +
        (n.tag ? '<span class="tag" title="Mode test activé">' + n.tag + "</span>" : "") + "</a>";
    });
    html += "</div>";
    html += '<div class="task lens" id="task" hidden>' +
      '<div class="task-head"><div class="task-title" id="task-title"></div>' +
      '<button class="btn btn-xs" id="task-cancel" aria-label="Annuler la tâche">' + icon("x", "ic-sm") + "</button></div>" +
      '<div class="progress" role="progressbar" aria-labelledby="task-title" aria-valuemin="0" aria-valuemax="100"><div class="progress-fill" id="task-fill"></div></div>' +
      '<div class="task-meta num" id="task-meta"></div></div>';
    html += '<button class="update-link" id="update-link">Version 1.4 disponible, <strong>installer</strong></button>';
    nav.innerHTML = html;
    const t = nav.dataset.task;
    if (t !== "aucune") setTask(TASKS[t] || TASKS.analyse);
    document.getElementById("task-cancel").addEventListener("click", function () {
      setTask(null);
      toast({ text: "Analyse annulée. 54 sites restent à analyser.", action: "Reprendre", onAction: function () { setTask(TASKS.analyse); } });
    });
    document.getElementById("update-link").addEventListener("click", function () {
      toast({ text: "La version 1.4 s’installera à la prochaine fermeture de l’app." });
    });
  }
  const TASKS = {
    analyse: { title: "Analyse des sites", meta: "86 sur 140, environ 1 min", pct: 61 },
    recherche: { title: "Recherche en cours", meta: "Boulangeries, 214 trouvées", pct: 38 },
    synchro: { title: "Synchronisation Notion", meta: "412 sur 1\u202f284", pct: 32 },
    redaction: { title: "Rédaction des emails", meta: "12 sur 38 brouillons", pct: 32 }
  };
  function setTask(task) {
    const box = document.getElementById("task");
    if (!box) return;
    if (!task) { box.hidden = true; return; }
    box.hidden = false;
    document.getElementById("task-title").textContent = task.title;
    document.getElementById("task-meta").textContent = task.meta;
    document.getElementById("task-fill").style.width = task.pct + "%";
    box.querySelector(".progress").setAttribute("aria-valuenow", task.pct);
    box.classList.toggle("is-paused", !!task.paused);
  }
  function keepParams() {
    const p = new URLSearchParams();
    if (params.get("theme")) p.set("theme", root.dataset.theme);
    const s = p.toString();
    return s ? "?" + s : "";
  }

  /* ---- Contrôles segmentés ------------------------------------------------------------- */
  function initSegmented(seg) {
    const buttons = Array.from(seg.querySelectorAll(":scope > button"));
    seg.style.setProperty("--count", buttons.length);
    if (!seg.querySelector(".segmented-thumb")) {
      const th = document.createElement("span");
      th.className = "segmented-thumb lens";
      th.setAttribute("aria-hidden", "true");
      seg.prepend(th);
    }
    function select(i, silent) {
      buttons.forEach(function (b, j) { b.setAttribute("aria-pressed", j === i ? "true" : "false"); });
      seg.style.setProperty("--index", i);
      if (!silent) seg.dispatchEvent(new CustomEvent("segment", { detail: { index: i, value: buttons[i].dataset.value } }));
    }
    let start = buttons.findIndex(function (b) { return b.getAttribute("aria-pressed") === "true"; });
    select(start < 0 ? 0 : start, true);
    buttons.forEach(function (b, i) { b.addEventListener("click", function () { select(i); }); });
    seg.selectIndex = select;
  }

  /* ---- Feuilles modales ------------------------------------------------------------------ */
  let opener = null;
  function scrim() {
    let s = document.getElementById("scrim");
    if (!s) { s = document.createElement("div"); s.id = "scrim"; s.className = "scrim"; document.body.appendChild(s); s.addEventListener("click", closeSheets); }
    return s;
  }
  function openSheet(id) {
    const sheet = document.getElementById(id);
    if (!sheet) return;
    opener = document.activeElement;
    scrim().classList.add("is-open");
    sheet.classList.add("is-open");
    sheet.setAttribute("aria-hidden", "false");
    const first = sheet.querySelector("input, textarea, button:not([data-close-sheet]), [href]") || sheet.querySelector("button");
    setTimeout(function () { if (first) first.focus(); }, 30);
    sheet.dispatchEvent(new CustomEvent("open"));
  }
  function closeSheets() {
    document.querySelectorAll(".sheet.is-open").forEach(function (s) { s.classList.remove("is-open"); s.setAttribute("aria-hidden", "true"); });
    const s = document.getElementById("scrim");
    if (s) s.classList.remove("is-open");
    if (opener && opener.focus) opener.focus();
  }
  function trapFocus(e) {
    const sheet = document.querySelector(".sheet.is-open");
    if (!sheet || e.key !== "Tab") return;
    const f = Array.from(sheet.querySelectorAll("button, [href], input, textarea, select")).filter(function (el) { return !el.disabled && el.offsetParent !== null; });
    if (!f.length) return;
    const first = f[0], last = f[f.length - 1];
    if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  }

  /* ---- Popovers ---------------------------------------------------------------------- */
  function togglePopover(id, btn) {
    const pop = document.getElementById(id);
    if (!pop) return;
    const open = !pop.classList.contains("is-open");
    closePopovers();
    if (open) {
      /* Le popover vit au niveau de <body> : un parent qui a déjà un backdrop-filter
         empêcherait son verre de flouter ce qu'il y a derrière. On l'aligne sur son bouton. */
      const r = btn.getBoundingClientRect();
      pop.style.position = "fixed";
      pop.style.top = (r.bottom + 8) + "px";
      if (pop.dataset.align === "start") { pop.style.left = r.left + "px"; pop.style.right = "auto"; pop.style.transformOrigin = "top left"; }
      else { pop.style.right = (window.innerWidth - r.right) + "px"; pop.style.left = "auto"; }
      pop.classList.add("is-open"); btn.setAttribute("aria-expanded", "true");
    }
  }
  function closePopovers() {
    document.querySelectorAll(".popover.is-open").forEach(function (p) { p.classList.remove("is-open"); });
    document.querySelectorAll("[data-popover][aria-expanded=true]").forEach(function (b) { b.setAttribute("aria-expanded", "false"); });
  }

  /* ---- Toasts ------------------------------------------------------------------------- */
  function toast(o) {
    let zone = document.querySelector(".toast-zone");
    if (!zone) { zone = document.createElement("div"); zone.className = "toast-zone"; zone.setAttribute("role", "status"); zone.setAttribute("aria-live", "polite"); document.body.appendChild(zone); }
    const t = document.createElement("div");
    t.className = "toast" + (o.kind === "error" ? " toast-error" : "");
    t.innerHTML = icon(o.kind === "error" ? "alert" : o.kind === "success" ? "check" : "info") +
      '<span style="flex:1">' + o.text + "</span>" +
      (o.action ? '<button class="btn btn-sm btn-lens">' + o.action + "</button>" : "") +
      '<button class="btn btn-round" aria-label="Fermer">' + icon("x", "ic-md") + "</button>";
    zone.appendChild(t);
    function close() { t.classList.add("is-leaving"); setTimeout(function () { t.remove(); }, 220); }
    const btns = t.querySelectorAll("button");
    if (o.action) btns[0].addEventListener("click", function () { if (o.onAction) o.onAction(); close(); });
    btns[btns.length - 1].addEventListener("click", close);
    setTimeout(close, o.duration || 5000);
  }

  /* ---- Barre Maquette : états, thème, préférences ------------------------------------- */
  const ETATS = { normal: "Normal", vide: "Vide", chargement: "Chargement", erreur: "Erreur réseau", cle: "Clé manquante", longue: "Liste longue", long: "Textes longs" };
  function setEtat(e) {
    document.body.dataset.etat = e;
    document.querySelectorAll("[data-show]").forEach(function (el) {
      el.classList.toggle("is-shown", el.dataset.show.split(/\s+/).indexOf(e) >= 0);
    });
    document.querySelectorAll(".mq [data-etat]").forEach(function (b) { b.setAttribute("aria-pressed", b.dataset.etat === e ? "true" : "false"); });
    const p = new URLSearchParams(location.search);
    if (e === "normal") p.delete("etat"); else p.set("etat", e);
    history.replaceState(null, "", location.pathname + (p.toString() ? "?" + p : ""));
    document.dispatchEvent(new CustomEvent("etat", { detail: e }));
  }
  function buildBar() {
    const list = (document.body.dataset.etats || "normal").split(/\s+/);
    const bar = document.createElement("div");
    bar.className = "mq";
    bar.setAttribute("aria-label", "Barre de revue de la maquette");
    let html = '<button class="mq-label" title="Replier">Maquette</button>';
    list.forEach(function (e) { html += '<button data-etat="' + e + '">' + (ETATS[e] || e) + "</button>"; });
    html += '<span class="mq-sep"></span><button data-mq="theme">' + icon("sun", "ic-sm") + "</button>";
    html += '<button data-mq="motion" title="Simuler « réduire les animations »">Moins d’animations</button>';
    html += '<button data-mq="transparency" title="Simuler « réduire la transparence »">Moins de transparence</button>';
    bar.innerHTML = html;
    document.body.appendChild(bar);
    bar.querySelector(".mq-label").addEventListener("click", function () { bar.classList.toggle("is-folded"); });
    bar.querySelectorAll("[data-etat]").forEach(function (b) { b.addEventListener("click", function () { setEtat(b.dataset.etat); }); });
    const themeBtn = bar.querySelector('[data-mq="theme"]');
    function paintTheme() {
      themeBtn.innerHTML = icon(root.dataset.theme === "dark" ? "moon" : "sun", "ic-sm") + (root.dataset.theme === "dark" ? " Sombre" : " Clair");
    }
    paintTheme();
    themeBtn.addEventListener("click", function () {
      applyTheme(root.dataset.theme === "dark" ? "light" : "dark");
      const p = new URLSearchParams(location.search); p.set("theme", root.dataset.theme);
      history.replaceState(null, "", location.pathname + "?" + p);
      paintTheme();
      document.dispatchEvent(new CustomEvent("theme"));
    });
    ["motion", "transparency"].forEach(function (k) {
      const b = bar.querySelector('[data-mq="' + k + '"]');
      function paint() { b.setAttribute("aria-pressed", root.dataset[k] === "reduce" ? "true" : "false"); }
      paint();
      b.addEventListener("click", function () {
        forced[k] = root.dataset[k] === "reduce" ? "full" : "reduce";
        syncPrefs(); paint();
      });
    });
  }

  /* ---- Démarrage ------------------------------------------------------------------------ */
  function boot() {
    /* Mode de saisie courant : sert à n'afficher l'anneau de focus qu'au clavier */
    document.addEventListener("keydown", function () { root.dataset.input = "keyboard"; }, true);
    document.addEventListener("pointerdown", function () { root.dataset.input = "pointer"; }, true);
    buildSidebar();
    hydrateIcons();
    document.querySelectorAll(".segmented").forEach(initSegmented);
    document.addEventListener("click", function (e) {
      const o = e.target.closest("[data-open-sheet]");
      if (o) { e.preventDefault(); openSheet(o.dataset.openSheet); return; }
      if (e.target.closest("[data-close-sheet]")) { closeSheets(); return; }
      const pb = e.target.closest("[data-popover]");
      if (pb) { e.stopPropagation(); togglePopover(pb.dataset.popover, pb); return; }
      if (!e.target.closest(".popover")) closePopovers();
    });
    document.addEventListener("keydown", function (e) {
      if (e.key === "Escape") { closeSheets(); closePopovers(); }
      trapFocus(e);
    });
    buildBar();
    setEtat(params.get("etat") || "normal");
  }

  window.App = { icon: icon, hydrateIcons: hydrateIcons, toast: toast, setTask: setTask, TASKS: TASKS, openSheet: openSheet, closeSheets: closeSheets, initSegmented: initSegmented, setEtat: setEtat };
  window.toast = toast;
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", boot); else boot();
})();
