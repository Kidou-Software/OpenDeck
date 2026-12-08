"""OpenDeck — application Windows : fenêtre native (WebView2) + icône dans la zone de notification.

- Fermer la fenêtre la cache : OpenDeck continue de servir la tablette en arrière-plan.
- Double-clic sur l'icône (ou relancer OpenDeck) : la fenêtre revient.
- --minimized : démarre caché (utilisé par le lancement automatique avec Windows).
"""
import os
import sys
import threading
import urllib.request
import winreg

import opendeck

APP_NAME = "OpenDeck"
RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
URL = "http://localhost:%d/editor" % opendeck.HTTP_PORT
ICON = os.path.join(opendeck.BASE_DIR, "assets", "opendeck.ico")


# ---- lancement avec Windows ----
def exe_command():
    if getattr(sys, "frozen", False):
        return '"%s" --minimized' % sys.executable
    return '"%s" "%s" --minimized' % (sys.executable.replace("python.exe", "pythonw.exe"), os.path.abspath(__file__))


def autostart_enabled():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN_KEY) as k:
            winreg.QueryValueEx(k, APP_NAME)
            return True
    except OSError:
        return False


def set_autostart(on):
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN_KEY, 0, winreg.KEY_SET_VALUE) as k:
        if on:
            winreg.SetValueEx(k, APP_NAME, 0, winreg.REG_SZ, exe_command())
        else:
            try:
                winreg.DeleteValue(k, APP_NAME)
            except OSError:
                pass


# ---- fonctions appelables depuis l'éditeur (window.pywebview.api.*) ----
class Api:
    def __init__(self):
        self._window = None          # privé : pywebview ne parcourt pas les attributs « _ »

    def pick_file(self, kind="any"):
        import webview
        types = {"sound": ("Sons (*.mp3;*.wav;*.ogg;*.m4a)", "Tous les fichiers (*.*)"),
                 "program": ("Programmes (*.exe;*.lnk;*.bat;*.cmd)", "Tous les fichiers (*.*)"),
                 "image": ("Images (*.png;*.jpg;*.jpeg;*.gif;*.webp;*.ico)", "Tous les fichiers (*.*)")}.get(kind, ("Tous les fichiers (*.*)",))
        r = self._window.create_file_dialog(webview.FileDialog.OPEN, file_types=types)
        return r[0] if r else None

    def autostart(self, on=None):
        if on is not None:
            set_autostart(bool(on))
        return autostart_enabled()

    def open_external(self, url):
        import webbrowser
        if str(url).startswith(("http://", "https://")):
            webbrowser.open(url)

    def quit(self):
        threading.Timer(0.2, lambda: os._exit(0)).start()


def main():
    minimized = "--minimized" in sys.argv
    if not opendeck.start_server():
        # déjà lancé : on demande à l'instance existante d'afficher sa fenêtre
        try:
            urllib.request.urlopen(urllib.request.Request("http://localhost:%d/api/show" % opendeck.HTTP_PORT,
                                                          data=b"{}", method="POST"), timeout=3)
        except Exception:
            pass
        return

    import webview
    import pystray
    from PIL import Image

    api = Api()
    window = webview.create_window(APP_NAME, URL, js_api=api, width=1440, height=900, min_size=(1100, 680),
                                   background_color="#0b1016", hidden=minimized, text_select=False)
    api._window = window
    state = {"quitting": False, "hinted": False}

    def show():
        window.show()
        window.restore()

    def on_closing():
        if state["quitting"]:
            return True
        window.hide()
        if not state["hinted"]:
            state["hinted"] = True
            try:
                tray.notify("OpenDeck continue en arrière-plan pour ta tablette. Clic droit sur l'icône pour quitter.", APP_NAME)
            except Exception:
                pass
        return False                                  # annule la fermeture : on cache seulement

    def quit_app(icon=None, item=None):
        state["quitting"] = True
        tray.stop()
        os._exit(0)

    def toggle_autostart(icon, item):
        set_autostart(not autostart_enabled())

    window.events.closing += on_closing
    opendeck.SHOW_WINDOW = show

    menu = pystray.Menu(
        pystray.MenuItem("Ouvrir OpenDeck", lambda i, it: show(), default=True),
        pystray.MenuItem(lambda it: "Code d'appairage : %s" % opendeck.PAIR_PIN, None, enabled=False),
        pystray.Menu.SEPARATOR,
        pystray.MenuItem("Lancer au démarrage de Windows", toggle_autostart, checked=lambda it: autostart_enabled()),
        pystray.Menu.SEPARATOR,
        pystray.MenuItem("Quitter OpenDeck", quit_app),
    )
    tray = pystray.Icon(APP_NAME, Image.open(ICON), "OpenDeck — prêt", menu)
    tray.run_detached()

    webview.start(gui="edgechromium", private_mode=False,
                  storage_path=os.path.join(opendeck.APP_DIR, "webview"))
    quit_app()


if __name__ == "__main__":
    main()
