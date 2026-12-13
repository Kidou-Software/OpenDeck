/* OpenDeck — éditeur (application PC). */
"use strict";
const $ = (id) => document.getElementById(id);
const esc = ODKeys.esc;
// fonctions natives de la fenêtre OpenDeck (Tauri), absentes dans un navigateur
const TAURI_API = window.__TAURI__ && {
  pick_file: (kind) => window.__TAURI__.core.invoke("pick_file", { kind }),
  autostart: (on) => window.__TAURI__.core.invoke("autostart", { on: on === undefined ? null : !!on }),
};
const PY = () => TAURI_API || (window.pywebview && window.pywebview.api);
let cfg = null, page = 0, sel = null, dirty = false, tab = "button", sideTab = "look", live = {}, settings = null;
let obsLists = { scenes: null, inputs: null }, audioApps = null;
ODSplash.show();
$("miniLogo").innerHTML = ODSplash.logo("od-mini");

/* ======================================================================================
   Bibliothèque d'actions (préréglages façon Stream Deck)
   ====================================================================================== */
const C = { pear: "#5a1f2b", media: "#2b3a55", vol: "#24404a", spot: "#1a3d28", obs: "#3a2b4a", disc: "#3b3f8f", sys: "#553a2f", app: "#3a2f55", info: "#1f2a33", adv: "#2f3b45", snd: "#4a3a24", web: "#24404a" };
const LIB = [
  ["Multimédia", "🎵", [
    { n: "Lecture / Pause", s: "s'allume pendant la lecture", i: "⏯️", c: C.media, a: { type: "media", key: "play_pause" } },
    { n: "Suivant", i: "⏭️", c: C.media, a: { type: "media", key: "next" } },
    { n: "Précédent", i: "⏮️", c: C.media, a: { type: "media", key: "prev" } },
    { n: "Stop", i: "⏹️", c: C.media, a: { type: "media", key: "stop" } },
    { n: "Morceau en cours", s: "pochette, titre, artiste", i: "🎶", c: "#121a23", a: { type: "media", key: "play_pause" }, live: "nowplaying" },
  ]],
  ["Volume", "🔊", [
    { n: "Volume +", i: "🔊", c: C.vol, a: { type: "volume", op: "up", step: 5 } },
    { n: "Volume −", i: "🔉", c: C.vol, a: { type: "volume", op: "down", step: 5 } },
    { n: "Couper le son", s: "s'allume quand c'est coupé", i: "🔇", c: C.vol, a: { type: "volume", op: "mute" } },
    { n: "Niveau du volume", s: "affiche le volume", i: "🎚️", c: C.info, a: { type: "volume", op: "mute" }, live: "volume" },
    { n: "Volume à 50 %", i: "🎛️", c: C.vol, a: { type: "volume", op: "set", value: 50 } },
    { n: "Volume d'une appli", s: "Spotify, jeu, Discord…", i: "🎧", c: C.vol, a: { type: "volume", op: "mute", app: "Spotify.exe" } },
  ]],
  ["Spotify", "💚", [
    { n: "Ouvrir Spotify", i: "💚", c: C.spot, a: { type: "focus", exe: "Spotify.exe", launch: "spotify:" } },
    { n: "Spotify en cours", s: "titre et pochette", i: "🎶", c: "#121a23", a: { type: "media", key: "play_pause" }, live: "nowplaying" },
    { n: "Volume Spotify −", i: "🔉", c: C.spot, a: { type: "volume", app: "Spotify.exe", op: "down", step: 10 } },
    { n: "Volume Spotify +", i: "🔊", c: C.spot, a: { type: "volume", app: "Spotify.exe", op: "up", step: 10 } },
  ]],
  ["YouTube Music (Pear)", "🍐", [
    { n: "Lecture / Pause", s: "s'allume pendant la lecture", i: "⏯️", c: C.pear, a: { type: "pear", op: "toggle_play" } },
    { n: "Suivant", i: "⏭️", c: C.pear, a: { type: "pear", op: "next" } },
    { n: "Précédent", i: "⏮️", c: C.pear, a: { type: "pear", op: "prev" } },
    { n: "J'aime", s: "s'allume si le titre est aimé", i: "👍", c: C.pear, a: { type: "pear", op: "like" } },
    { n: "Je n'aime pas", i: "👎", c: C.pear, a: { type: "pear", op: "dislike" } },
    { n: "Aléatoire", i: "🔀", c: C.pear, a: { type: "pear", op: "shuffle" } },
    { n: "Répétition", i: "🔁", c: C.pear, a: { type: "pear", op: "repeat" } },
    { n: "Volume YT Music +", i: "🔊", c: C.pear, a: { type: "pear", op: "vol_up", step: 10 } },
    { n: "Volume YT Music −", i: "🔉", c: C.pear, a: { type: "pear", op: "vol_down", step: 10 } },
    { n: "Couper YT Music", s: "s'allume quand c'est coupé", i: "🔇", c: C.pear, a: { type: "pear", op: "mute" } },
    { n: "Avancer de 10 s", i: "⏩", c: C.pear, a: { type: "pear", op: "forward", seconds: 10 } },
    { n: "YT Music en cours", s: "titre et pochette", i: "🍐", c: "#121a23", a: { type: "pear", op: "toggle_play" }, live: "nowplaying" },
  ]],
  ["OBS Studio", "🎥", [
    { n: "Démarrer le stream", s: "s'allume quand tu es en direct", i: "📡", c: C.obs, a: { type: "obs", op: "stream_toggle" }, confirm: true },
    { n: "Enregistrer", s: "s'allume pendant l'enregistrement", i: "⏺️", c: C.obs, a: { type: "obs", op: "record_toggle" } },
    { n: "Pause enregistrement", i: "⏸️", c: C.obs, a: { type: "obs", op: "record_pause" } },
    { n: "Changer de scène", s: "s'allume sur la scène active", i: "🎬", c: C.obs, a: { type: "obs", op: "scene", scene: "" } },
    { n: "Couper le micro (OBS)", i: "🎙️", c: C.obs, a: { type: "obs", op: "mute_toggle", source: "Mic/Aux" } },
    { n: "Sauver le replay", i: "💾", c: C.obs, a: { type: "obs", op: "replay_save" } },
    { n: "Caméra virtuelle", i: "📷", c: C.obs, a: { type: "obs", op: "virtualcam_toggle" } },
    { n: "Statut OBS", s: "en direct / REC / prêt", i: "🎥", c: C.info, a: { type: "none" }, live: "obs" },
  ]],
  ["Discord", "💬", [
    { n: "Couper mon micro", s: "raccourci Discord Ctrl+Maj+M", i: "🎙️", c: C.disc, a: { type: "hotkey", keys: "ctrl+shift+m" }, toggle: true, i2: "🔇", l2: "Micro coupé" },
    { n: "Mode sourdine", s: "raccourci Discord Ctrl+Maj+D", i: "🎧", c: C.disc, a: { type: "hotkey", keys: "ctrl+shift+d" }, toggle: true, i2: "🔕", l2: "Sourdine" },
    { n: "Ouvrir Discord", i: "💬", c: C.disc, a: { type: "focus", exe: "Discord.exe", launch: "discord:" } },
  ]],
  ["Streaming", "📺", [
    { n: "Tableau de bord Twitch", i: "💜", c: "#3a2560", a: { type: "url", url: "https://dashboard.twitch.tv/" } },
    { n: "YouTube Studio", i: "▶️", c: "#4a1f22", a: { type: "url", url: "https://studio.youtube.com/" } },
    { n: "Message dans le chat", s: "tape un texte", i: "💬", c: C.app, a: { type: "text", text: "Merci pour le follow ! 💜\n" } },
  ]],
  ["Effets sonores", "🔔", [
    { n: "Jouer un son", s: "mp3, wav…", i: "🔔", c: C.snd, a: { type: "sound", path: "", volume: 100 } },
    { n: "Arrêter les sons", i: "🔕", c: C.snd, a: { type: "sound_stop" } },
  ]],
  ["Applications", "🚀", [
    { n: "Lancer un programme", i: "🚀", c: C.app, a: { type: "launch", path: "", args: "" } },
    { n: "Mettre une appli devant", s: "ou la lancer", i: "🪟", c: C.app, a: { type: "focus", exe: "", launch: "" } },
    { n: "Ouvrir un site", i: "🌐", c: C.web, a: { type: "url", url: "https://" } },
    { n: "Ouvrir un dossier", i: "📁", c: C.app, a: { type: "launch", path: "%USERPROFILE%\\Downloads", args: "" } },
    { n: "Explorateur", i: "🗂️", c: C.app, a: { type: "hotkey", keys: "win+e" } },
    { n: "Calculatrice", i: "🔢", c: C.app, a: { type: "launch", path: "calc.exe", args: "" } },
  ]],
  ["Clavier", "⌨️", [
    { n: "Raccourci clavier", i: "⌨️", c: C.app, a: { type: "hotkey", keys: "" } },
    { n: "Taper un texte", i: "📝", c: C.app, a: { type: "text", text: "" } },
    { n: "Copier", i: "📋", c: C.app, a: { type: "hotkey", keys: "ctrl+c" } },
    { n: "Coller", i: "📌", c: C.app, a: { type: "hotkey", keys: "ctrl+v" } },
    { n: "Annuler", i: "↩️", c: C.app, a: { type: "hotkey", keys: "ctrl+z" } },
    { n: "Capture d'écran", i: "📸", c: C.app, a: { type: "hotkey", keys: "win+shift+s" } },
  ]],
  ["Système", "⚙️", [
    { n: "Afficher le bureau", i: "🖥️", c: C.sys, a: { type: "hotkey", keys: "win+d" } },
    { n: "Gestionnaire des tâches", i: "📊", c: C.sys, a: { type: "hotkey", keys: "ctrl+shift+esc" } },
    { n: "Verrouiller", i: "🔒", c: C.sys, a: { type: "system", op: "lock" } },
    { n: "Veille", i: "🌙", c: C.sys, a: { type: "system", op: "sleep" }, confirm: true },
    { n: "Redémarrer", i: "🔄", c: "#5a2b2b", a: { type: "system", op: "restart" }, confirm: true },
    { n: "Éteindre", i: "🔌", c: "#6b2222", a: { type: "system", op: "shutdown" }, confirm: true },
  ]],
  ["Infos du PC", "📈", [
    { n: "Processeur", i: "📈", c: C.info, a: { type: "none" }, live: "cpu" },
    { n: "Mémoire", i: "💾", c: C.info, a: { type: "none" }, live: "ram" },
    { n: "Carte graphique", i: "🎮", c: C.info, a: { type: "none" }, live: "gpu" },
    { n: "Réseau", i: "📶", c: C.info, a: { type: "none" }, live: "net" },
    { n: "Disque", i: "🗄️", c: C.info, a: { type: "none" }, live: "disk" },
    { n: "Heure", i: "🕒", c: C.info, a: { type: "none" }, live: "time" },
  ]],
  ["Avancé", "🧩", [
    { n: "Actions enchaînées", s: "plusieurs actions d'un coup", i: "🧩", c: C.adv, a: { type: "multi", steps: [] } },
    { n: "Bouton à deux états", s: "une action, puis une autre", i: "🔁", c: C.adv, a: { type: "none" }, toggle: true },
    { n: "Aller à une page", i: "📄", c: C.adv, a: { type: "page", page: 0 } },
    { n: "Requête web", s: "webhook, Home Assistant…", i: "🔗", c: C.adv, a: { type: "http", method: "POST", url: "https://", body: "" } },
    { n: "Commande PowerShell", i: "💻", c: C.adv, a: { type: "command", cmd: "", shell: "powershell" } },
  ]],
];
const PRESETS = {};
LIB.forEach(([, , items], ci) => items.forEach((p, i) => { PRESETS[ci + "." + i] = p; }));

function fromPreset(p) {
  const b = { label: p.n, icon: p.i, color: p.c, action: JSON.parse(JSON.stringify(p.a)) };
  if (p.live) b.live = p.live;
  if (p.confirm) b.confirm = true;
  if (p.toggle) { b.toggle = true; b.action2 = { type: "none" }; if (p.i2) b.icon2 = p.i2; if (p.l2) b.label2 = p.l2; b.color2t = "#6b2222"; }
  return b;
}

function renderLib() {
  const q = $("q").value.trim().toLowerCase(), list = $("libList");
  const closed = JSON.parse(localStorage.getItem("od_closed") || "{}");
  list.innerHTML = "";
  LIB.forEach(([cat, ic, items], ci) => {
    const shown = items.map((p, i) => [p, i]).filter(([p]) => !q || (p.n + " " + (p.s || "") + " " + cat).toLowerCase().includes(q));
    if (!shown.length) return;
    const d = document.createElement("div");
    d.className = "cat" + (closed[cat] && !q ? " closed" : "");
    d.innerHTML = '<div class="ch">' + ic + " " + esc(cat) + '<span class="chev">▾</span></div><div class="items"></div>';
    d.firstChild.onclick = () => { closed[cat] = !closed[cat]; localStorage.setItem("od_closed", JSON.stringify(closed)); renderLib(); };
    shown.forEach(([p, i]) => {
      const it = document.createElement("div");
      it.className = "item"; it.draggable = true;
      it.innerHTML = '<div class="ii" style="background:' + p.c + '">' + p.i + '</div><div><div class="it">' + esc(p.n) + "</div>" + (p.s ? '<div class="is">' + esc(p.s) + "</div>" : "") + "</div>";
      it.ondragstart = (e) => { e.dataTransfer.setData("od/preset", ci + "." + i); e.dataTransfer.effectAllowed = "copy"; };
      it.ondblclick = () => placePreset(ci + "." + i, sel != null && !btns()[sel] ? sel : btns().indexOf(null));
      it.title = "Glisse sur une touche (ou double-clic pour l'ajouter)";
      d.lastChild.appendChild(it);
    });
    list.appendChild(d);
  });
}
$("q").oninput = renderLib;

function placePreset(id, idx) {
  if (idx == null || idx < 0) return toast("Plus de case libre sur cette page");
  btns()[idx] = fromPreset(PRESETS[id]); sel = idx; tab = "button"; setDirty(); render(); animKey(idx, "k-in");
}
function animKey(i, cls) { const c = $("grid").children[i]; if (c) { c.classList.remove("k-in", "k-out", "k-chg"); void c.offsetWidth; c.classList.add(cls); } }
/** Supprime une touche avec l'animation de disparition. */
function removeKey(i) {
  animKey(i, "k-out");
  setTimeout(() => { btns()[i] = null; if (sel === i) sel = null; setDirty(); render(); }, 240);
}

/* ======================================================================================
   Formulaire d'action (action principale, 2e état d'un bouton, étapes enchaînées)
   ====================================================================================== */
const ACTIONS = {
  none:    { n: "Aucune (affichage seul)", f: [] },
  media:   { n: "Lecture multimédia", f: [["key", "Commande", "select", [["play_pause", "Lecture / Pause"], ["next", "Suivant"], ["prev", "Précédent"], ["stop", "Stop"]]]] },
  volume:  { n: "Volume", f: [["op", "Opération", "select", [["up", "Monter"], ["down", "Baisser"], ["mute", "Couper / rétablir"], ["set", "Régler à une valeur"]]],
                              ["value", "Valeur (%)", "number", "", (a) => a.op === "set"], ["step", "Pas (%)", "number", "", (a) => a.op === "up" || a.op === "down"],
                              ["app", "Application (vide = volume général)", "audioapp"]] },
  obs:     { n: "OBS Studio", f: [["op", "Action", "select", [["stream_toggle", "Démarrer / arrêter le stream"], ["record_toggle", "Démarrer / arrêter l'enregistrement"], ["record_pause", "Pause de l'enregistrement"], ["scene", "Changer de scène"], ["mute_toggle", "Couper / rétablir une source"], ["replay_save", "Sauvegarder le replay"], ["virtualcam_toggle", "Caméra virtuelle"]]],
                             ["scene", "Scène", "obsscene", "", (a) => a.op === "scene"], ["source", "Source audio", "obsinput", "", (a) => a.op === "mute_toggle"]] },
  pear:    { n: "YouTube Music (Pear)", f: [["op", "Action", "select", [["toggle_play", "Lecture / Pause"], ["next", "Suivant"], ["prev", "Précédent"], ["like", "J'aime"], ["dislike", "Je n'aime pas"], ["shuffle", "Aléatoire"], ["repeat", "Changer le mode de répétition"], ["vol_up", "Monter le volume"], ["vol_down", "Baisser le volume"], ["vol_set", "Régler le volume"], ["mute", "Couper / rétablir le son"], ["forward", "Avancer"], ["back", "Reculer"]]],
                             ["step", "Pas (%)", "number", "", (a) => a.op === "vol_up" || a.op === "vol_down"], ["value", "Volume (%)", "number", "", (a) => a.op === "vol_set"],
                             ["seconds", "Secondes", "number", "", (a) => a.op === "forward" || a.op === "back"]] },
  sound:   { n: "Jouer un son", f: [["path", "Fichier son", "file:sound"], ["volume", "Volume (%)", "number"]] },
  sound_stop: { n: "Arrêter les sons", f: [] },
  hotkey:  { n: "Raccourci clavier", f: [["keys", "Raccourci (clique puis appuie sur les touches)", "keys"]] },
  text:    { n: "Taper du texte", f: [["text", "Texte", "textarea", "Tapé dans la fenêtre active (retour à la ligne = Entrée)"]] },
  launch:  { n: "Lancer un programme / fichier / dossier", f: [["path", "Chemin", "file:program"], ["args", "Arguments (facultatif)", "text"]] },
  focus:   { n: "Mettre une appli au premier plan", f: [["exe", "Nom du programme (ex. Spotify.exe)", "text"], ["title", "…ou morceau du titre de la fenêtre", "text"], ["launch", "Sinon, lancer (chemin ou lien, ex. spotify:)", "file:program"]] },
  url:     { n: "Ouvrir un site web", f: [["url", "Adresse", "text", "https://…"]] },
  http:    { n: "Requête web (webhook)", f: [["method", "Méthode", "select", [["GET", "GET"], ["POST", "POST"], ["PUT", "PUT"]]], ["url", "Adresse", "text", "https://…"], ["body", "Corps (JSON ou texte)", "textarea", ""]] },
  command: { n: "Commande PowerShell / cmd", f: [["cmd", "Commande", "textarea", "ex. Start-Process notepad"], ["shell", "Interpréteur", "select", [["powershell", "PowerShell"], ["cmd", "cmd.exe"]]], ["visible", "Afficher la fenêtre", "check"]] },
  system:  { n: "Système", f: [["op", "Opération", "select", [["lock", "Verrouiller la session"], ["sleep", "Mettre en veille"], ["restart", "Redémarrer"], ["shutdown", "Éteindre"]]]] },
  page:    { n: "Aller à une page", f: [["page", "Page", "page"]] },
  multi:   { n: "Actions enchaînées", f: [["steps", "", "steps"]] },
};

function el(html) { const t = document.createElement("template"); t.innerHTML = html.trim(); return t.content.firstChild; }
function opts(list, cur) { return list.map(([v, n]) => '<option value="' + esc(v) + '"' + (String(v) === String(cur) ? " selected" : "") + ">" + esc(n) + "</option>").join(""); }

/** Construit le formulaire d'une action dans « box ». onChange(true) demande de redessiner l'inspecteur. */
function actionForm(box, a, onChange, nested) {
  box.innerHTML = "";
  if (!ACTIONS[a.type]) a.type = "none";
  const types = Object.entries(ACTIONS).filter(([k]) => !(nested && (k === "multi" || k === "page"))).map(([k, v]) => [k, v.n]);
  const tsel = el('<label class="f">Type d\'action<select>' + opts(types, a.type) + "</select></label>");
  tsel.querySelector("select").onchange = (e) => {
    for (const k of Object.keys(a)) delete a[k];
    a.type = e.target.value;
    for (const [k, , kind, extra] of ACTIONS[a.type].f) {
      if (kind === "select") a[k] = extra[0][0];
      else if (kind === "page") a[k] = 0;
      else if (kind === "steps") a[k] = [];
      else if (k === "volume") a[k] = 100;
      else if (k === "step") a[k] = 5;
      else if (k === "value") a[k] = 50;
      else if (k === "seconds") a[k] = 10;
    }
    onChange(); actionForm(box, a, onChange, nested);
  };
  box.appendChild(tsel);
  for (const [key, title, kind, extra, when] of ACTIONS[a.type].f) {
    if (when && !when(a)) continue;
    const v = a[key] == null ? "" : a[key];
    const set = (val, rerender) => { a[key] = val; onChange(); if (rerender) actionForm(box, a, onChange, nested); };
    let f;
    if (kind === "select") {
      f = el('<label class="f">' + title + "<select>" + opts(extra, v) + "</select></label>");
      f.querySelector("select").onchange = (e) => set(e.target.value, true);
    } else if (kind === "page") {
      f = el('<label class="f">' + title + "<select>" + opts(cfg.pages.map((p, i) => [i, p.name]), v) + "</select></label>");
      f.querySelector("select").onchange = (e) => set(+e.target.value);
    } else if (kind === "textarea") {
      f = el('<label class="f">' + title + '<textarea rows="3" placeholder="' + esc(extra || "") + '">' + esc(v) + "</textarea></label>");
      f.querySelector("textarea").oninput = (e) => set(e.target.value);
    } else if (kind === "check") {
      f = el('<label class="check"><input type="checkbox"' + (v ? " checked" : "") + ">" + title + "</label>");
      f.querySelector("input").onchange = (e) => set(e.target.checked);
    } else if (kind === "number") {
      f = el('<label class="f">' + title + '<input type="number" min="0" max="100" value="' + esc(v) + '"></label>');
      f.querySelector("input").oninput = (e) => set(+e.target.value);
    } else if (kind === "keys") {
      f = el('<label class="f">' + title + '<div class="rowb"><input type="text" class="keycap" readonly value="' + esc(v) + '" placeholder="ex. ctrl+shift+m"><button>Effacer</button></div></label>');
      const inp = f.querySelector("input");
      inp.onfocus = () => inp.classList.add("rec");
      inp.onblur = () => inp.classList.remove("rec");
      inp.onkeydown = (e) => {
        e.preventDefault();
        const mods = [];
        if (e.ctrlKey) mods.push("ctrl"); if (e.shiftKey) mods.push("shift"); if (e.altKey) mods.push("alt"); if (e.metaKey) mods.push("win");
        const k = e.key.toLowerCase();
        if (["control", "shift", "alt", "meta", "os", "altgraph"].includes(k)) { inp.value = mods.join("+") + "+…"; return; }
        const named = { " ": "space", arrowup: "up", arrowdown: "down", arrowleft: "left", arrowright: "right", escape: "esc" };
        const main = named[k] || (e.code && /^Key[A-Z]$/.test(e.code) ? e.code.slice(3).toLowerCase() : e.code && /^Digit\d$/.test(e.code) ? e.code.slice(5) : k);
        inp.value = mods.concat([main]).join("+"); set(inp.value); inp.blur();
      };
      f.querySelector("button").onclick = (e) => { e.preventDefault(); inp.value = ""; set(""); };
    } else if (kind.startsWith("file:")) {
      f = el('<label class="f">' + title + '<div class="rowb"><input type="text" value="' + esc(v) + '"><button>Parcourir…</button></div></label>');
      const inp = f.querySelector("input");
      inp.oninput = (e) => set(e.target.value);
      f.querySelector("button").onclick = async (e) => {
        e.preventDefault();
        if (!PY()) return toast("Le sélecteur de fichier est disponible dans l'application OpenDeck");
        const p = await PY().pick_file(kind.slice(5));
        if (p) { inp.value = p; set(p); }
      };
    } else if (kind === "audioapp" || kind === "obsscene" || kind === "obsinput") {
      const listId = "dl" + Math.random().toString(36).slice(2);
      f = el('<label class="f">' + title + '<div class="rowb"><input type="text" list="' + listId + '" value="' + esc(v) + '"><button title="Actualiser la liste">↻</button></div><datalist id="' + listId + '"></datalist></label>');
      const inp = f.querySelector("input"), dl = f.querySelector("datalist");
      inp.oninput = (e) => set(e.target.value);
      const fill = (items) => { dl.innerHTML = (items || []).map((x) => '<option value="' + esc(x) + '">').join(""); };
      const load = async (force) => {
        try {
          if (kind === "audioapp") {
            if (!audioApps || force) audioApps = (await (await fetch("/api/audio/apps")).json()).apps;
            fill(audioApps); if (force) toast(audioApps.length ? audioApps.length + " application(s) jouent du son" : "Aucune application ne joue de son");
          } else {
            const k = kind === "obsscene" ? "scenes" : "inputs";
            if (!obsLists[k] || force) {
              const j = await (await fetch("/api/obs/" + k)).json();
              if (!j.ok) { if (force) toast("OBS : " + j.error); return; }
              obsLists[k] = j.items;
            }
            fill(obsLists[k]);
          }
        } catch (err) { }
      };
      f.querySelector("button").onclick = (e) => { e.preventDefault(); load(true); };
      load(false);
    } else if (kind === "steps") {
      f = el('<div class="box"><div class="hint">Les étapes s\'exécutent dans l\'ordre, avec un délai facultatif avant chacune.</div><div class="steps" style="display:flex;flex-direction:column;gap:8px"></div><button>＋ Ajouter une étape</button></div>');
      const steps = f.querySelector(".steps");
      const draw = () => {
        steps.innerHTML = "";
        (a.steps || (a.steps = [])).forEach((s, i) => {
          const st = el('<div class="step"><button class="x ghost" title="Retirer">✕</button><div class="hint">Étape ' + (i + 1) + '</div><label class="f">Délai avant (ms)<input type="number" min="0" max="10000" value="' + (s.delay || 0) + '"></label><div class="sub" style="display:flex;flex-direction:column;gap:8px"></div></div>');
          st.querySelector(".x").onclick = () => { a.steps.splice(i, 1); onChange(); draw(); };
          st.querySelector("input").oninput = (e) => { s.delay = +e.target.value; onChange(); };
          actionForm(st.querySelector(".sub"), s.action || (s.action = { type: "none" }), onChange, true);
          steps.appendChild(st);
        });
      };
      f.querySelector("button").onclick = () => { a.steps.push({ delay: 0, action: { type: "hotkey", keys: "" } }); onChange(); draw(); };
      draw();
    } else {
      f = el('<label class="f">' + title + '<input type="text" value="' + esc(v) + '" placeholder="' + esc(extra || "") + '"></label>');
      f.querySelector("input").oninput = (e) => set(e.target.value);
    }
    box.appendChild(f);
  }
  if (a.type === "pear" && settings && !(settings.pear && settings.pear.enabled))
    box.appendChild(el('<div class="hint">⚠ Pear n\'est pas encore connecté : va dans ⚙️ Réglages (clique à côté de la grille).</div>'));
  if (a.type === "obs" && settings && !(settings.obs && settings.obs.enabled))
    box.appendChild(el('<div class="hint">⚠ OBS n\'est pas encore connecté : va dans ⚙️ Réglages (clique à côté de la grille).</div>'));
  if (a.type === "hotkey" && /^ctrl\+shift\+[md]$/.test(a.keys || ""))
    box.appendChild(el('<div class="hint">Discord : ce raccourci ne marche que si Discord est au premier plan, <b>sauf</b> si tu l\'ajoutes comme raccourci global : Discord → Paramètres → Raccourcis clavier → « Ajouter un raccourci » → action « Activer/désactiver le micro » (ou « la sourdine ») → clique sur « Enregistrer le raccourci » et appuie sur ce bouton de la tablette.</div>'));
}

/* ======================================================================================
   Grille et pages
   ====================================================================================== */
const THEME = { bg: "#0b1016", accent: "#4fc3c7", radius: 18, gap: 14, labels: true, labelSize: 15, iconSize: 100, bar: true, barNet: true, barClock: true, tabs: false };
const theme = () => (cfg.theme = Object.assign({}, THEME, cfg.theme || {}));
const btns = () => cfg.pages[page].buttons;
function fit() { cfg.pages.forEach((p) => { const n = cfg.cols * cfg.rows; p.buttons = (p.buttons || []).slice(0, n); while (p.buttons.length < n) p.buttons.push(null); }); }
let tt;
function toast(m) { const t = $("toast"); t.textContent = m; t.classList.add("show"); clearTimeout(tt); tt = setTimeout(() => t.classList.remove("show"), 2600); }
function setDirty(v = true) { dirty = v; $("save").disabled = !v; $("dirty").textContent = v ? "Modifications non enregistrées" : ""; }
const ctxFor = (i) => ({ live, toggles: {}, key: page + ":" + i, artUrl: (rev) => "/api/media/art?r=" + rev });

function applyPreviewTheme() {
  const th = theme(), f = $("frame"), k = f.clientWidth / 1280;
  f.style.background = th.bg;
  f.style.setProperty("--accent", th.accent);
  f.style.setProperty("--radius", Math.max(0, th.radius * k * 1.2) + "px");
  f.style.setProperty("--icon-scale", th.iconSize / 100);
  f.style.setProperty("--label-scale", th.labelSize / 15);
  $("grid").style.gap = Math.max(3, th.gap * k * 1.2) + "px";
  f.classList.toggle("no-labels", !th.labels);
}
function sizeKeys() {
  const g = $("grid"), gap = parseFloat(g.style.gap) || 10;
  const h = (g.clientHeight - gap * (cfg.rows - 1)) / cfg.rows, w = (g.clientWidth - gap * (cfg.cols - 1)) / cfg.cols;
  g.style.setProperty("--u", Math.max(30, Math.min(h, w * 1.1)) + "px");
}

function decorate(c, b, i) {
  if (sel === i) c.classList.add("sel");
  if (b && b.toggle) c.insertAdjacentHTML("beforeend", '<span class="badge">2 états</span>');
  else if (b && b.action && b.action.type === "multi") c.insertAdjacentHTML("beforeend", '<span class="badge">' + (b.action.steps || []).length + " étape(s)</span>");
}

function render() {
  const pg = $("pages"); pg.innerHTML = "";
  cfg.pages.forEach((p, i) => {
    const b = document.createElement("button"); b.textContent = p.name; if (i === page) b.className = "on";
    b.onclick = () => { page = i; sel = null; render(); }; pg.appendChild(b);
  });
  const g = $("grid");
  g.style.gridTemplateColumns = "repeat(" + cfg.cols + ",1fr)";
  g.style.gridTemplateRows = "repeat(" + cfg.rows + ",1fr)";
  applyPreviewTheme();
  g.innerHTML = "";
  btns().forEach((b, i) => {
    const c = document.createElement("div");
    ODKeys.render(c, b, ctxFor(i));
    decorate(c, b, i);
    c.draggable = !!b;
    c.onclick = () => {
      const isNew = !btns()[i];
      if (isNew) { btns()[i] = { label: "Nouveau", icon: "⭐", color: "#2b3a55", action: { type: "none" } }; setDirty(); }
      sel = i; tab = "button"; render(); if (isNew) animKey(i, "k-in");
    };
    c.ondragstart = (e) => { e.dataTransfer.setData("od/key", i); e.dataTransfer.effectAllowed = "move"; };
    c.ondragover = (e) => { e.preventDefault(); c.classList.add("over"); };
    c.ondragleave = () => c.classList.remove("over");
    c.ondrop = (e) => {
      e.preventDefault(); c.classList.remove("over");
      const pre = e.dataTransfer.getData("od/preset");
      if (pre) return placePreset(pre, i);
      const from = e.dataTransfer.getData("od/key");
      if (from === "" || +from === i) return;
      const a = btns(); [a[+from], a[i]] = [a[i], a[+from]]; sel = i; setDirty(); render();
    };
    g.appendChild(c);
  });
  sizeKeys();
  side();
}
function refreshKey(i) { const c = $("grid").children[i]; if (!c) return; const b = btns()[i]; ODKeys.render(c, b, ctxFor(i)); decorate(c, b, i); }
window.addEventListener("resize", () => { if (cfg) { applyPreviewTheme(); sizeKeys(); } });

/* ======================================================================================
   Inspecteur
   ====================================================================================== */
const EMOJIS = "⏯️ ⏮️ ⏭️ ⏹️ 🔉 🔊 🔇 🎵 🎶 🎧 🎤 🎙️ 🎚️ 🎛️ 🎮 🎬 🎥 📷 📺 📡 ⏺️ ⏸️ 🔴 🟢 🟣 💬 💜 💚 ❤️ 🔥 ⚡ ⭐ ✨ 🎉 🏆 👍 👋 😂 😎 🤖 👾 🚀 🌐 📁 🗂️ 📝 🔢 📸 🖥️ 💻 ⌨️ 🖱️ ⚙️ 🔒 🌙 ☀️ 🔄 🔌 💾 📈 📊 📶 🗄️ 🕒 📅 📧 🔔 🔕 🔗 🧩 🔁 ➡️ ⬅️ ⬆️ ⬇️ 🏠 💡 🛒 🍕 ☕ 🎁 ✅ ❌ ❗ ❓ 💰 🔑 🛡️ 🎯 📌 📋 ↩️".split(" ");
const COLORS = ["#1b2530", "#2b3a55", "#24404a", "#3a2f55", "#3a2b4a", "#553a2f", "#4a3a24", "#1a3d28", "#3b3f8f", "#5a2b2b", "#6b2222", "#4a2450", "#2f4f55", "#333333", "#0b1016"];

function tabsBar(list, cur, onSel) {
  $("tabs").innerHTML = "";
  list.forEach(([k, n]) => { const b = document.createElement("button"); b.textContent = n; if (k === cur) b.className = "on"; b.onclick = () => onSel(k); $("tabs").appendChild(b); });
}

function side() {
  const s = $("side"), b = sel != null ? btns()[sel] : null;
  if (!b) {
    tabsBar([["look", "🎨 Apparence"], ["settings", "⚙️ Réglages"]], sideTab, (k) => { sideTab = k; side(); });
    return sideTab === "settings" ? settingsPanel(s) : appearance(s);
  }
  tabsBar([["button", "Bouton"], ["style", "Style"]], tab, (k) => { tab = k; side(); });
  s.innerHTML = "";
  const ch = (full) => { setDirty(); refreshKey(sel); if (full === true) side(); };
  if (tab === "style") return stylePanel(s, b, ch);

  const ln = el('<label class="f">Nom<input type="text" value="' + esc(b.label) + '"></label>');
  ln.querySelector("input").oninput = (e) => { b.label = e.target.value; ch(); };
  s.appendChild(ln);
  s.appendChild(iconPicker("Icône", b.icon, (v) => { b.icon = v; ch(); }));

  s.appendChild(el("<h3>Action</h3>"));
  const box = el('<div class="box"></div>'); s.appendChild(box);
  actionForm(box, b.action || (b.action = { type: "none" }), () => ch(), false);

  s.appendChild(el("<h3>Options</h3>"));
  const o = el('<div class="box"></div>'); s.appendChild(o);
  const cf = el('<label class="check"><input type="checkbox"' + (b.confirm ? " checked" : "") + ">Demander confirmation sur la tablette</label>");
  cf.querySelector("input").onchange = (e) => { b.confirm = e.target.checked || undefined; ch(); };
  const tg = el('<label class="check"><input type="checkbox"' + (b.toggle ? " checked" : "") + ">Bouton à deux états (une action, puis une autre)</label>");
  tg.querySelector("input").onchange = (e) => { b.toggle = e.target.checked || undefined; if (b.toggle && !b.action2) b.action2 = { type: "none" }; ch(true); };
  const LV = [["", "Rien"], ["nowplaying", "Morceau en cours (pochette)"], ["volume", "Niveau du volume"], ["obs", "Statut OBS"], ["cpu", "Processeur"], ["ram", "Mémoire"], ["gpu", "Carte graphique"], ["net", "Réseau"], ["disk", "Disque"], ["time", "Heure"], ["uptime", "Temps depuis le démarrage"], ["battery", "Batterie"]];
  const lv = el('<label class="f">Afficher en direct sur la touche<select>' + opts(LV, b.live || "") + "</select></label>");
  lv.querySelector("select").onchange = (e) => { b.live = e.target.value || undefined; ch(); };
  o.append(cf, tg, lv);

  if (b.toggle) {
    s.appendChild(el("<h3>Deuxième état</h3>"));
    const t2 = el('<div class="box"><div class="hint">1er appui : l\'action ci-dessus, la touche passe au 2e état. 2e appui : l\'action ci-dessous, la touche revient.</div></div>');
    s.appendChild(t2);
    const l2 = el('<label class="f">Nom au 2e état<input type="text" value="' + esc(b.label2 || "") + '" placeholder="' + esc(b.label) + '"></label>');
    l2.querySelector("input").oninput = (e) => { b.label2 = e.target.value || undefined; ch(); };
    t2.appendChild(l2);
    t2.appendChild(iconPicker("Icône au 2e état", b.icon2 || "", (v) => { b.icon2 = v || undefined; ch(); }, true));
    const c2 = el('<label class="f">Couleur au 2e état<div class="swatches"><input type="color" value="' + (b.color2t || "#6b2222") + '"></div></label>');
    c2.querySelector("input").oninput = (e) => { b.color2t = e.target.value; ch(); };
    t2.appendChild(c2);
    t2.appendChild(el('<div class="hint">Action du 2e appui (« Aucune » = refaire la même action) :</div>'));
    const box2 = el('<div class="box" style="background:var(--panel3)"></div>'); t2.appendChild(box2);
    actionForm(box2, b.action2 || (b.action2 = { type: "none" }), () => ch(), false);
  }

  const row = el('<div class="rowb" style="margin-top:6px"><button>▶ Tester</button><button>Dupliquer</button><button class="danger">Supprimer</button></div>');
  s.appendChild(row);
  const [bt, bd, bx] = row.querySelectorAll("button");
  bt.onclick = async () => {
    const r = await fetch("/api/test", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ action: b.action }) });
    const j = await r.json(); toast(j.ok ? "Action exécutée" : "Erreur : " + j.error);
  };
  bd.onclick = () => { const i = btns().indexOf(null); if (i < 0) return toast("Plus de case libre sur cette page"); btns()[i] = JSON.parse(JSON.stringify(b)); sel = i; setDirty(); render(); animKey(i, "k-in"); };
  bx.onclick = () => removeKey(sel);
}

function iconPicker(title, value, onSet, allowEmpty) {
  const isImg = /^data:/.test(value || "");
  const w = el('<div style="display:flex;flex-direction:column;gap:6px"><label class="f">' + title + '<div class="rowb"><input type="text" value="' + (isImg ? "" : esc(value)) + '" placeholder="' + (isImg ? "image importée" : allowEmpty ? "(même icône)" : "émoji") + '"><button>Image…</button></div></label><div class="emojis"></div></div>');
  const inp = w.querySelector("input");
  inp.oninput = (e) => onSet(e.target.value);
  w.querySelector(".emojis").innerHTML = EMOJIS.map((e) => "<button>" + e + "</button>").join("");
  w.querySelectorAll(".emojis button").forEach((x) => { x.onclick = () => { inp.value = x.textContent; onSet(x.textContent); }; });
  w.querySelector(".rowb button").onclick = () => pickImage(160, (url) => { inp.value = ""; inp.placeholder = "image importée"; onSet(url); });
  return w;
}

function pickImage(size, cb, cover) {
  const inp = document.createElement("input"); inp.type = "file"; inp.accept = "image/*";
  inp.onchange = () => {
    const f = inp.files[0]; if (!f) return;
    const img = new Image();
    img.onload = () => {
      const cv = document.createElement("canvas"); cv.width = cv.height = size;
      const g = cv.getContext("2d");
      const k = cover ? Math.max(size / img.width, size / img.height) : Math.min(size / img.width, size / img.height);
      const w = img.width * k, h = img.height * k;
      g.drawImage(img, (size - w) / 2, (size - h) / 2, w, h);
      cb(cv.toDataURL(cover ? "image/jpeg" : "image/png", .85)); URL.revokeObjectURL(img.src);
    };
    img.src = URL.createObjectURL(f);
  };
  inp.click();
}

function swatches(cur, onSet) {
  const d = el('<div class="swatches">' + COLORS.map((c) => '<button data-c="' + c + '" style="background:' + c + '"></button>').join("") + '<input type="color" value="' + (cur || "#1b2530") + '"></div>');
  d.querySelectorAll("[data-c]").forEach((x) => { x.onclick = () => { d.querySelector("input").value = x.dataset.c; onSet(x.dataset.c); }; });
  d.querySelector("input").oninput = (e) => onSet(e.target.value);
  return d;
}

function stylePanel(s, b, ch) {
  s.appendChild(el("<h3>Fond</h3>"));
  const f1 = el('<div class="box"></div>'); s.appendChild(f1);
  const c1 = el('<label class="f">Couleur</label>'); c1.appendChild(swatches(b.color, (v) => { b.color = v; ch(); })); f1.appendChild(c1);
  const gr = el('<label class="check"><input type="checkbox"' + (b.gradient ? " checked" : "") + ">Dégradé</label>");
  gr.querySelector("input").onchange = (e) => { b.gradient = e.target.checked || undefined; if (b.gradient && !b.color2) b.color2 = "#0b1016"; ch(true); };
  f1.appendChild(gr);
  if (b.gradient) { const g2 = el('<label class="f">Couleur de fin</label>'); g2.appendChild(swatches(b.color2, (v) => { b.color2 = v; ch(); })); f1.appendChild(g2); }
  const im = el('<div class="rowb"><button>' + (b.bgImage ? "Changer l'image de fond" : "Image de fond…") + "</button>" + (b.bgImage ? '<button class="danger">Retirer</button>' : "") + "</div>");
  im.firstChild.onclick = () => pickImage(320, (url) => { b.bgImage = url; ch(true); }, true);
  if (b.bgImage) im.lastChild.onclick = () => { delete b.bgImage; ch(true); };
  f1.appendChild(im);
  if (b.bgImage) {
    const d0 = b.bgDim == null ? 35 : b.bgDim;
    const dim = el('<label class="f">Assombrir l\'image : <b>' + d0 + ' %</b><input type="range" min="0" max="90" value="' + d0 + '"></label>');
    dim.querySelector("input").oninput = (e) => { b.bgDim = +e.target.value; dim.querySelector("b").textContent = e.target.value + " %"; ch(); };
    f1.appendChild(dim);
  }
  s.appendChild(el("<h3>Texte et icône</h3>"));
  const f2 = el('<div class="box"></div>'); s.appendChild(f2);
  const tc = el('<label class="f">Couleur du texte</label>'); tc.appendChild(swatches(b.textColor || "#eef2f5", (v) => { b.textColor = v; ch(); })); f2.appendChild(tc);
  const lp = el('<label class="f">Position du nom<select>' + opts([["", "En bas"], ["top", "En haut"], ["none", "Masqué"]], b.labelPos || "") + "</select></label>");
  lp.querySelector("select").onchange = (e) => { b.labelPos = e.target.value || undefined; ch(); };
  f2.appendChild(lp);
  const isz = el('<label class="f">Taille de l\'icône : <b>' + (b.iconScale || 100) + ' %</b><input type="range" min="50" max="170" value="' + (b.iconScale || 100) + '"></label>');
  isz.querySelector("input").oninput = (e) => { b.iconScale = +e.target.value === 100 ? undefined : +e.target.value; isz.querySelector("b").textContent = e.target.value + " %"; ch(); };
  f2.appendChild(isz);
  const rs = el('<button class="ghost">Réinitialiser le style</button>');
  rs.onclick = () => { for (const k of ["gradient", "color2", "bgImage", "bgDim", "textColor", "labelPos", "iconScale"]) delete b[k]; ch(true); };
  s.appendChild(rs);
}

function appearance(s) {
  const th = theme();
  s.innerHTML = '<div class="hint">Clique sur une touche pour la modifier, ou glisse une action depuis la bibliothèque à gauche.</div>';
  const live = () => { setDirty(); applyPreviewTheme(); sizeKeys(); };
  const color = (k, t) => {
    const d = el('<label class="f">' + t + '<div class="swatches"><input type="color" value="' + th[k] + '"><span class="hint">' + th[k] + "</span></div></label>");
    d.querySelector("input").oninput = (e) => { th[k] = e.target.value; d.querySelector(".hint").textContent = e.target.value; live(); };
    return d;
  };
  const range = (k, t, min, max, unit) => {
    const d = el('<label class="f">' + t + ' : <b>' + th[k] + unit + '</b><input type="range" min="' + min + '" max="' + max + '" value="' + th[k] + '"></label>');
    d.querySelector("input").oninput = (e) => { th[k] = +e.target.value; d.querySelector("b").textContent = e.target.value + unit; live(); };
    return d;
  };
  const check = (k, t) => {
    const d = el('<label class="check"><input type="checkbox"' + (th[k] ? " checked" : "") + ">" + t + "</label>");
    d.querySelector("input").onchange = (e) => { th[k] = e.target.checked; setDirty(); render(); };
    return d;
  };
  const b1 = el('<div class="box"></div>'); s.append(el("<h3>Couleurs</h3>"), b1);
  b1.append(color("bg", "Fond"), color("accent", "Accent (touches actives, jauges, onglets)"));
  const b2 = el('<div class="box"></div>'); s.append(el("<h3>Touches</h3>"), b2);
  b2.append(range("radius", "Arrondi", 0, 40, " px"), range("gap", "Espacement", 2, 30, " px"), range("iconSize", "Taille des icônes", 50, 160, " %"), range("labelSize", "Taille des noms", 10, 26, " px"), check("labels", "Afficher les noms"));
  const b3 = el('<div class="box"></div>'); s.append(el("<h3>Tablette</h3>"), b3);
  b3.append(check("bar", "Barre d'infos du PC en haut"), check("barNet", "Débit réseau dans la barre"), check("barClock", "Horloge"), check("tabs", "Toujours afficher l'indicateur de page (sinon il apparaît au changement de page)"));
  const r = el('<div class="rowb"><button>Couleurs par défaut</button><button class="danger">Repartir de zéro</button></div>');
  r.firstChild.onclick = () => { cfg.theme = Object.assign({}, THEME); setDirty(); render(); };
  r.lastChild.onclick = () => { if (!confirm("Supprimer toutes les pages et tous les boutons ?")) return; cfg.pages = [{ name: "Accueil", buttons: [] }]; fit(); page = 0; sel = null; setDirty(); render(); };
  s.appendChild(r);
}

async function settingsPanel(s) {
  s.innerHTML = '<div class="hint">Chargement…</div>';
  settings = await (await fetch("/api/settings")).json();
  const info = await (await fetch("/api/info")).json();
  if (sideTab !== "settings" || sel != null) return;
  const o = settings.obs || {};
  s.innerHTML = "";
  s.appendChild(el("<h3>OBS Studio</h3>"));
  const ob = el('<div class="box"><div class="hint">Dans OBS : Outils → Paramètres du serveur WebSocket → « Activer le serveur », puis recopie le port et le mot de passe ici.</div>' +
    '<label class="check"><input type="checkbox" id="o_en"' + (o.enabled ? " checked" : "") + ">Connecter OpenDeck à OBS</label>" +
    '<div class="rowb"><label class="f" style="flex:2">Adresse<input type="text" id="o_host" value="' + esc(o.host || "127.0.0.1") + '"></label><label class="f" style="flex:1">Port<input type="number" id="o_port" value="' + (o.port || 4455) + '"></label></div>' +
    '<label class="f">Mot de passe<input type="text" id="o_pw" value="' + esc(o.password || "") + '" style="-webkit-text-security:disc" autocomplete="off"></label>' +
    '<div class="rowb"><button class="primary" id="o_save">Enregistrer et connecter</button><span class="status" id="o_st"><i></i><span></span></span></div></div>');
  s.appendChild(ob);
  const st = () => {
    const x = $("o_st"); if (!x) return;
    const ok = settings.obs_status && settings.obs_status.connected, on = settings.obs && settings.obs.enabled;
    x.className = "status " + (ok ? "ok" : on ? "err" : "");
    x.lastChild.textContent = ok ? "Connecté" + (settings.obs_status.scene ? " · " + settings.obs_status.scene : "") : on ? (settings.obs_error || "Connexion…") : "Désactivé";
  };
  st();
  $("o_save").onclick = async () => {
    await fetch("/api/settings", { method: "POST", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ obs: { enabled: $("o_en").checked, host: $("o_host").value, port: +$("o_port").value, password: $("o_pw").value } }) });
    obsLists = { scenes: null, inputs: null }; toast("Réglages OBS enregistrés");
    $("o_st").lastChild.textContent = "Connexion…";
    setTimeout(async () => { settings = await (await fetch("/api/settings")).json(); st(); }, 3500);
  };

  s.appendChild(el("<h3>YouTube Music (Pear Desktop)</h3>"));
  const p = settings.pear || {};
  const pb = el('<div class="box"><div class="hint">Dans Pear : Extensions → <b>API Server</b> → activer. Garde le port 26538. Au premier « Connecter », Pear demande d\'autoriser OpenDeck : clique sur Autoriser.</div>' +
    '<label class="check"><input type="checkbox" id="p_en"' + (p.enabled ? " checked" : "") + ">Utiliser Pear Desktop</label>" +
    '<div class="rowb"><label class="f" style="flex:2">Adresse<input type="text" id="p_host" value="' + esc(p.host || "127.0.0.1") + '"></label><label class="f" style="flex:1">Port<input type="number" id="p_port" value="' + (p.port || 26538) + '"></label></div>' +
    '<div class="rowb"><button class="primary" id="p_save">Enregistrer et connecter</button><span class="status" id="p_st"><i></i><span></span></span></div></div>');
  s.appendChild(pb);
  const pst = () => {
    const x = $("p_st"); if (!x) return;
    const ok = settings.pear_status && settings.pear_status.connected, on = settings.pear && settings.pear.enabled;
    x.className = "status " + (ok ? "ok" : on ? "err" : "");
    x.lastChild.textContent = ok ? "Connecté" : on ? (settings.pear_error || "Connexion…") : "Désactivé";
  };
  pst();
  $("p_save").onclick = async () => {
    await fetch("/api/settings", { method: "POST", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ pear: { enabled: $("p_en").checked, host: $("p_host").value, port: +$("p_port").value } }) });
    if ($("p_en").checked) {
      $("p_st").lastChild.textContent = "Autorise OpenDeck dans Pear…";
      const j = await (await fetch("/api/pear/connect", { method: "POST", body: "{}" })).json();
      toast(j.ok ? "Pear connecté" : j.error);
    }
    setTimeout(async () => { settings = await (await fetch("/api/settings")).json(); pst(); }, 2500);
  };

  s.appendChild(el("<h3>Application</h3>"));
  const ap = el('<div class="box"></div>'); s.appendChild(ap);
  if (PY()) {
    const as = el('<label class="check"><input type="checkbox">Lancer OpenDeck au démarrage de Windows</label>');
    PY().autostart().then((v) => { as.querySelector("input").checked = v; });
    as.querySelector("input").onchange = (e) => PY().autostart(e.target.checked).then((v) => toast(v ? "OpenDeck démarrera avec Windows" : "Démarrage automatique désactivé"));
    ap.appendChild(as);
  }
  const ok = (v) => (v ? "✅" : "❌");
  ap.appendChild(el('<div class="hint">Modules : morceau en cours ' + ok(settings.integrations.media) + " · volume " + ok(settings.integrations.audio) + " · OBS " + ok(settings.integrations.obs) + "</div>"));
  ap.appendChild(el('<div class="hint">Pupitre en Wi-Fi (navigateur, téléphone) : ' + (info.ips.map((ip) => "http://" + ip + ":" + info.port + "/deck").join(" · ") || "pas de réseau") + "</div>"));
  const un = el('<button class="danger">Révoquer les tablettes appairées en Wi-Fi (' + info.paired + ")</button>");
  un.onclick = async () => { if (!confirm("Les tablettes connectées en Wi-Fi devront ressaisir le code. Continuer ?")) return; await fetch("/api/unpair", { method: "POST", body: "{}" }); toast("Tablettes révoquées"); settingsPanel(s); };
  ap.appendChild(un);

  s.appendChild(el("<h3>Configuration</h3>"));
  const cb = el('<div class="box"><div class="rowb"><button>Exporter…</button><button>Importer…</button></div><div class="hint">Pour sauvegarder ton pupitre ou le partager.</div></div>');
  s.appendChild(cb);
  const [be, bi] = cb.querySelectorAll("button"); be.onclick = exportCfg; bi.onclick = importCfg;

  s.appendChild(el("<h3>À propos</h3>"));
  const ab = el('<div class="box"><div class="rowb"><span>OpenDeck <b>v' + esc(info.version) + '</b></span><div class="grow"></div><button>Vérifier les mises à jour</button></div><div class="hint">github.com/Kidou-Software/OpenDeck</div></div>');
  s.appendChild(ab);
  ab.querySelector("button").onclick = async () => {
    const u = await (await fetch("/api/update/check", { method: "POST", body: "{}" })).json(); showUpdate(u);
    toast(u.error ? "Vérification impossible : " + u.error : u.available ? "Nouvelle version : v" + u.latest : "OpenDeck est à jour");
  };
}

/* ======================================================================================
   Pages, grille, enregistrement, export / import, mises à jour
   ====================================================================================== */
$("addPage").onclick = () => { const n = prompt("Nom de la nouvelle page :", "Page " + (cfg.pages.length + 1)); if (!n) return; cfg.pages.push({ name: n, buttons: [] }); fit(); page = cfg.pages.length - 1; sel = null; setDirty(); render(); };
$("renPage").onclick = () => { const n = prompt("Nouveau nom :", cfg.pages[page].name); if (!n) return; cfg.pages[page].name = n; setDirty(); render(); };
$("delPage").onclick = () => {
  if (cfg.pages.length < 2) return toast("Il faut garder au moins une page");
  if (!confirm("Supprimer la page « " + cfg.pages[page].name + " » et ses boutons ?")) return;
  cfg.pages.splice(page, 1); page = Math.max(0, page - 1); sel = null; setDirty(); render();
};
function movePage(d) {
  const j = page + d; if (j < 0 || j >= cfg.pages.length) return;
  [cfg.pages[page], cfg.pages[j]] = [cfg.pages[j], cfg.pages[page]];
  cfg.pages.forEach((p) => p.buttons.forEach((b) => { if (b && b.action && b.action.type === "page") { if (b.action.page === page) b.action.page = j; else if (b.action.page === j) b.action.page = page; } }));
  page = j; setDirty(); render();
}
$("movL").onclick = () => movePage(-1);
$("movR").onclick = () => movePage(1);
for (const [id, max, min] of [["cols", 8, 2], ["rows", 6, 1]]) for (let i = min; i <= max; i++) $(id).add(new Option(i, i));
$("cols").onchange = $("rows").onchange = () => {
  const nc = +$("cols").value, nr = +$("rows").value;
  const lost = cfg.pages.some((p) => p.buttons.some((b, i) => b && (i % cfg.cols >= nc || Math.floor(i / cfg.cols) >= nr)));
  if (lost && !confirm("Certains boutons sortiront de la grille et seront supprimés. Continuer ?")) { $("cols").value = cfg.cols; $("rows").value = cfg.rows; return; }
  cfg.pages.forEach((p) => { const out = []; for (let r = 0; r < nr; r++) for (let c = 0; c < nc; c++) out.push(r < cfg.rows && c < cfg.cols ? p.buttons[r * cfg.cols + c] || null : null); p.buttons = out; });
  cfg.cols = nc; cfg.rows = nr; sel = null; setDirty(); render();
};
async function save() {
  const r = await fetch("/api/config", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(cfg) });
  const j = await r.json();
  if (j.ok) { setDirty(false); toast("Enregistré — la tablette se met à jour"); } else toast("Erreur : " + j.error);
}
$("save").onclick = save;
document.addEventListener("keydown", (e) => {
  const typing = /INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName);
  if ((e.ctrlKey || e.metaKey) && e.key === "s") { e.preventDefault(); if (dirty) save(); }
  if (e.key === "Delete" && !typing && sel != null && btns()[sel]) removeKey(sel);
  if (e.key === "Escape" && !typing) { sel = null; render(); }
});
window.addEventListener("beforeunload", (e) => { if (dirty) { e.preventDefault(); e.returnValue = ""; } });
$("stage").addEventListener("click", (e) => { if (e.target.id === "stage" || e.target.id === "frame") { sel = null; render(); } });

function exportCfg() {
  const data = JSON.stringify({ opendeck: 1, cols: cfg.cols, rows: cfg.rows, theme: cfg.theme, pages: cfg.pages }, null, 1);
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([data], { type: "application/json" })); a.download = "opendeck-config.json"; a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
function importCfg() {
  const inp = document.createElement("input"); inp.type = "file"; inp.accept = ".json,application/json";
  inp.onchange = async () => {
    try {
      const d = JSON.parse(await inp.files[0].text());
      if (!Array.isArray(d.pages) || !d.pages.length) throw new Error("fichier sans pages");
      if (!confirm("Remplacer le pupitre actuel par ce fichier ?")) return;
      cfg.cols = +d.cols || 5; cfg.rows = +d.rows || 3; cfg.theme = d.theme || {}; cfg.pages = d.pages;
      fit(); page = 0; sel = null; $("cols").value = cfg.cols; $("rows").value = cfg.rows; setDirty(); render();
      toast("Configuration importée — clique sur Enregistrer");
    } catch (e) { toast("Fichier invalide : " + e.message); }
  };
  inp.click();
}

function showUpdate(u) {
  const b = $("updBtn");
  if (u.available) { b.style.display = ""; b.textContent = u.installing ? "Installation…" : "⬆ Mettre à jour (v" + u.latest + ")"; } else b.style.display = "none";
  showUpdate.last = u;
}
$("updBtn").onclick = async () => {
  const u = showUpdate.last; if (!u || !u.available) return;
  if (dirty) return toast("Enregistre tes modifications avant de mettre à jour");
  if (!confirm("Installer OpenDeck v" + u.latest + " ?\n\n" + (u.notes || "") + "\n\nOpenDeck va redémarrer.")) return;
  $("updBtn").textContent = "Téléchargement…";
  const j = await (await fetch("/api/update/install", { method: "POST", body: "{}" })).json();
  if (!j.ok) { toast("Erreur : " + j.error); showUpdate(u); return; }
  toast("Installation… OpenDeck va redémarrer");
};

/* ---------- état en direct : l'aperçu montre le morceau en cours, OBS, le volume… ---------- */
function connectLive() {
  const es = new EventSource("/api/events");
  es.onmessage = (e) => {
    live = JSON.parse(e.data);
    if (!cfg) return;
    const g = $("grid").children;
    btns().forEach((b, i) => { if (b && g[i]) ODKeys.update(g[i], b, ctxFor(i)); });
  };
}

async function load() {
  cfg = await (await fetch("/api/config")).json(); delete cfg.revision; fit();
  const info = await (await fetch("/api/info")).json();
  $("pin").textContent = info.pin;
  $("addr").textContent = info.ips.length ? "Wi-Fi : " + info.ips[0] + ":" + info.port : "Pas de réseau local";
  $("addr").title = "Pupitre dans un navigateur : " + info.ips.map((ip) => "http://" + ip + ":" + info.port + "/deck").join("  ");
  $("cols").value = cfg.cols; $("rows").value = cfg.rows;
  try { settings = await (await fetch("/api/settings")).json(); } catch (e) { }
  renderLib(); render(); connectLive();
  try { showUpdate(await (await fetch("/api/update")).json()); } catch (e) { }
  setInterval(async () => { try { showUpdate(await (await fetch("/api/update")).json()); } catch (e) { } }, 60000);
  ODSplash.hide();
}
load();
