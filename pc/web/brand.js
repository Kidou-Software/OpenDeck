/* OpenDeck — écran de démarrage partagé. Usage : ODSplash.show(sousTitre) puis ODSplash.hide() quand l'interface est prête.
   L'animation dure au moins 1,3 s pour être vue en entier, même si l'interface est prête avant. */
(function () {
  "use strict";
  var el = null, shownAt = 0, MIN = 1300;
  function logo(cls) { return '<div class="od-logo ' + (cls || "") + '">' + new Array(10).join("<i></i>") + "</div>"; }
  window.ODSplash = {
    logo: logo,
    show: function (tag) {
      if (el || /nosplash/.test(location.search)) return;     // ?nosplash : pour les captures automatiques
      el = document.createElement("div");
      el.className = "od-splash";
      el.innerHTML = '<div><div class="od-brand">' + logo() + '<div class="od-word">Open<b>Deck</b></div></div>' +
        (tag ? '<div class="od-tag" style="text-align:center">' + tag + "</div>" : "") + "</div>";
      document.body.appendChild(el);
      shownAt = Date.now();
    },
    hide: function () {
      if (!el) return;
      var node = el; el = null;
      setTimeout(function () {
        node.classList.add("out");
        setTimeout(function () { if (node.parentNode) node.parentNode.removeChild(node); }, 500);
      }, Math.max(0, MIN - (Date.now() - shownAt)));
    }
  };
})();
