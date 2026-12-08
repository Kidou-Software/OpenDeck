/* OpenDeck — rendu d'une touche, partagé par le pupitre (tablette) et l'aperçu de l'éditeur.
   ODKeys.render(el, btn, ctx)  : dessine la touche (style + contenu).
   ODKeys.update(el, btn, ctx)  : met à jour uniquement les parties dynamiques (appelé chaque seconde).
   ctx = { live: <état envoyé par le PC>, toggles: {"page:index": true}, key: "page:index", artUrl: fn(rev) } */
(function () {
  "use strict";
  var nf1 = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 1 });

  function esc(t) { var s = document.createElement("span"); s.textContent = t == null ? "" : t; return s.innerHTML; }
  function bytes(n) {
    if (n == null) return "–";
    var u = ["o", "Ko", "Mo", "Go", "To"], i = 0;
    while (n >= 1000 && i < u.length - 1) { n /= 1024; i++; }
    return nf1.format(n) + " " + u[i];
  }
  function dur(s) {
    var d = Math.floor(s / 86400), h = Math.floor(s % 86400 / 3600), m = Math.floor(s % 3600 / 60);
    return d ? d + " j " + h + " h" : h + " h " + String(m).padStart(2, "0");
  }
  function clock(s) { s = Math.max(0, Math.round(s || 0)); return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0"); }

  function iconHtml(icon) {
    if (!icon) return "";
    if (/^(data:|https?:)/.test(icon)) return '<img src="' + String(icon).replace(/"/g, "&quot;") + '" alt="">';
    return esc(icon);
  }

  /** Style de fond de la touche (couleur, dégradé, image). */
  function background(b) {
    var c = b.color || "#1b2530";
    var bg = b.gradient ? "linear-gradient(145deg," + c + "," + (b.color2 || "#0b1016") + ")" : c;
    if (b.bgImage) bg = "linear-gradient(rgba(0,0,0," + ((b.bgDim == null ? 35 : b.bgDim) / 100) + "),rgba(0,0,0," +
      ((b.bgDim == null ? 35 : b.bgDim) / 100) + ")),url(\"" + b.bgImage.replace(/"/g, "%22") + "\") center/cover," + c;
    return bg;
  }

  /** La touche est-elle « active » (stream en cours, scène affichée, micro coupé, bouton basculé…) ? */
  function isActive(b, ctx) {
    var a = b.action || {}, L = (ctx && ctx.live) || {};
    if (b.toggle) return !!(ctx && ctx.toggles && ctx.toggles[ctx.key]);
    if (a.type === "obs" && L.obs && L.obs.connected) {
      if (a.op === "stream_toggle") return !!L.obs.streaming;
      if (a.op === "record_toggle") return !!L.obs.recording;
      if (a.op === "record_pause") return !!L.obs.paused;
      if (a.op === "scene") return L.obs.scene === a.scene;
    }
    if (a.type === "pear" && L.pear && L.pear.connected) {
      if (a.op === "toggle_play") return !!(L.media && L.media.source === "pear" && L.media.playing);
      if (a.op === "like") return !!L.pear.liked;
      if (a.op === "dislike") return !!L.pear.disliked;
      if (a.op === "mute") return !!L.pear.muted;
    }
    if (a.type === "volume" && a.op === "mute" && !a.app && L.volume) return !!L.volume.muted;
    if (a.type === "media" && a.key === "play_pause" && L.media && L.media.available) return !!L.media.playing;
    return false;
  }

  /** Valeur affichée par une touche « en direct » : [grand texte, petit texte, jauge 0-100 ou null]. */
  function liveValue(kind, ctx) {
    var L = (ctx && ctx.live) || {}, s = L.stats || {};
    switch (kind) {
      case "cpu": return s.cpu == null ? ["–", "", null] : [Math.round(s.cpu) + " %", "processeur", s.cpu];
      case "ram": return s.ram ? [nf1.format(s.ram.used / 1073741824) + " Go", "sur " + nf1.format(s.ram.total / 1073741824) + " Go", s.ram.percent] : ["–", "", null];
      case "disk": return s.disk ? [Math.round(s.disk.percent) + " %", bytes(s.disk.total - s.disk.used) + " libres", s.disk.percent] : ["–", "", null];
      case "net": return s.net ? ["↓ " + bytes(s.net.down) + "/s", "↑ " + bytes(s.net.up) + "/s", null] : ["–", "", null];
      case "time": { var d = new Date(); return [d.toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" }),
        d.toLocaleDateString("fr-FR", { weekday: "long", day: "numeric", month: "long" }), null]; }
      case "uptime": return s.uptime == null ? ["–", "", null] : [dur(s.uptime), "depuis le démarrage", null];
      case "gpu": return s.gpu ? [Math.round(s.gpu.util) + " %", Math.round(s.gpu.temp) + " °C", s.gpu.util] : ["–", "pas de GPU NVIDIA", null];
      case "battery": return s.battery ? [Math.round(s.battery.percent) + " %", s.battery.plugged ? "sur secteur" : "sur batterie", s.battery.percent] : ["–", "pas de batterie", null];
      case "volume": return L.volume ? [L.volume.muted ? "Muet" : L.volume.level + " %", "volume", L.volume.muted ? 0 : L.volume.level] : ["–", "", null];
      case "obs":
        if (!L.obs || !L.obs.connected) return ["Hors ligne", "OBS", null];
        if (L.obs.streaming) return ["EN DIRECT", L.obs.stream_time || L.obs.scene, null];
        if (L.obs.recording) return [L.obs.paused ? "PAUSE" : "REC", L.obs.scene, null];
        return ["Prêt", L.obs.scene, null];
    }
    return ["–", "", null];
  }

  function render(el, b, ctx) {
    el.className = "key" + (b ? "" : " empty");
    el.removeAttribute("style");
    if (!b) { el.innerHTML = ""; return; }
    var on = isActive(b, ctx), alt = b.toggle && on;
    var label = alt && b.label2 ? b.label2 : b.label, icon = alt && b.icon2 ? b.icon2 : b.icon;
    var bb = alt && b.color2t ? Object.assign({}, b, { color: b.color2t, gradient: false }) : b;
    el.style.background = background(bb);
    if (b.textColor) el.style.color = b.textColor;
    if (b.iconScale) el.style.setProperty("--k-icon", b.iconScale / 100);
    el.classList.toggle("on", on);
    el.classList.toggle("lbl-top", b.labelPos === "top");
    el.classList.toggle("lbl-none", b.labelPos === "none");

    var a = b.action || {}, L = (ctx && ctx.live) || {};
    if (b.live === "nowplaying") {
      el.classList.add("np");
      el.innerHTML = '<div class="np-art"></div><div class="np-shade"></div><div class="np-txt"><div class="np-app"></div>' +
        '<div class="np-title"></div><div class="np-artist"></div></div><div class="np-bar"><i></i></div><div class="np-state"></div>';
    } else if (b.live) {
      el.classList.add("live");
      el.innerHTML = '<div class="ic">' + iconHtml(icon) + '</div><div class="val"></div><div class="sub"></div>' +
        '<div class="lb">' + esc(label) + '</div><div class="gauge"><i></i></div>';
    } else {
      el.innerHTML = '<div class="ic">' + iconHtml(icon) + '</div><div class="lb">' + esc(label) + "</div>";
    }
    if (a.type === "obs" && (a.op === "stream_toggle" || a.op === "record_toggle")) el.insertAdjacentHTML("beforeend", '<span class="dot"></span>');
    update(el, b, ctx);
  }

  function update(el, b, ctx) {
    if (!b) return;
    var on = isActive(b, ctx);
    if (el.classList.contains("on") !== on) {
      if (b.toggle && (b.label2 || b.icon2 || b.color2t)) return render(el, b, ctx);   // changement d'apparence complet
      el.classList.toggle("on", on);
    }
    var L = (ctx && ctx.live) || {};
    if (b.live === "nowplaying") {
      var m = L.media || {}, has = m.available && (m.title || m.artist);
      el.querySelector(".np-title").textContent = has ? m.title : (b.label || "Rien en lecture");
      el.querySelector(".np-artist").textContent = has ? m.artist : "";
      el.querySelector(".np-app").textContent = has ? m.app : "";
      el.querySelector(".np-state").textContent = has ? (m.playing ? "❚❚" : "▶") : "♪";
      var art = el.querySelector(".np-art"), want = has && m.art_rev && ctx.artUrl ? ctx.artUrl(m.art_rev) : "";
      if (art.dataset.src !== want) { art.dataset.src = want; art.style.backgroundImage = want ? 'url("' + want + '")' : ""; }
      var bar = el.querySelector(".np-bar i");
      bar.style.width = has && m.duration ? Math.min(100, 100 * m.position / m.duration) + "%" : "0";
      return;
    }
    if (b.live) {
      var v = liveValue(b.live, ctx);
      var val = el.querySelector(".val"), sub = el.querySelector(".sub"), g = el.querySelector(".gauge");
      if (val.textContent !== v[0]) val.textContent = v[0];
      if (sub.textContent !== v[1]) sub.textContent = v[1] || "";
      g.style.display = v[2] == null ? "none" : "";
      if (v[2] != null) g.firstChild.style.width = Math.min(100, v[2]) + "%";
      el.classList.toggle("alert", b.live === "obs" && !!(L.obs && (L.obs.streaming || L.obs.recording)));
    }
  }

  window.ODKeys = { render: render, update: update, isActive: isActive, background: background, iconHtml: iconHtml, esc: esc, clock: clock };
})();
