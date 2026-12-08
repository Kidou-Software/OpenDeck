"""OpenDeck — serveur PC.

Transforme une tablette (ou n'importe quel navigateur) en pupitre de commandes pour Windows.
- Interface du pupitre : http://<ip>:8765/deck   (tablette, téléphone…)
- Éditeur des boutons :  http://localhost:8765/editor   (seulement depuis ce PC)
- Découverte automatique : UDP 8766 (« OPENDECK? »)
- USB : si adb est présent, « adb reverse » est fait automatiquement pour les appareils branchés.
"""
import ctypes
import json
import os
import platform
import secrets
import shutil
import socket
import subprocess
import sys
import threading
import time
import urllib.request
import webbrowser
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse

import psutil

import integrations

VERSION = "1.1.0"
UPDATE_REPO = os.environ.get("OPENDECK_REPO", "Kidou-Software/OpenDeck")   # dépôt GitHub qui publie les versions
HTTP_PORT = 8765
UDP_PORT = 8766
APP_DIR = os.path.join(os.environ.get("APPDATA", os.path.expanduser("~")), "OpenDeck")
CONFIG_FILE = os.path.join(APP_DIR, "config.json")
BASE_DIR = getattr(sys, "_MEIPASS", os.path.dirname(os.path.abspath(__file__)))
WEB_DIR = os.path.join(BASE_DIR, "web")
IS_WIN = os.name == "nt"

# ---------------------------------------------------------------------------------------------
# Configuration
# ---------------------------------------------------------------------------------------------

def default_config():
    def b(label, icon, color, action, **extra):
        d = {"label": label, "icon": icon, "color": color, "action": action}
        d.update(extra)
        return d

    return {
        "version": 1,
        "cols": 5,
        "rows": 3,
        "tokens": [],
        "pages": [
            {
                "name": "Accueil",
                "buttons": [
                    b("Lecture / Pause", "⏯️", "#2b3a55", {"type": "media", "key": "play_pause"}),
                    b("Précédent", "⏮️", "#2b3a55", {"type": "media", "key": "prev"}),
                    b("Suivant", "⏭️", "#2b3a55", {"type": "media", "key": "next"}),
                    b("Volume −", "🔉", "#24404a", {"type": "media", "key": "vol_down"}),
                    b("Volume +", "🔊", "#24404a", {"type": "media", "key": "vol_up"}),
                    b("Muet", "🔇", "#24404a", {"type": "media", "key": "mute"}),
                    b("Navigateur", "🌐", "#3a2f55", {"type": "url", "url": "https://www.google.com"}),
                    b("Explorateur", "📁", "#3a2f55", {"type": "hotkey", "keys": "win+e"}),
                    b("Gestionnaire des tâches", "📊", "#3a2f55", {"type": "hotkey", "keys": "ctrl+shift+esc"}),
                    b("Capture d'écran", "📸", "#3a2f55", {"type": "hotkey", "keys": "win+shift+s"}),
                    b("Processeur", "📈", "#1f2a33", {"type": "none"}, live="cpu"),
                    b("Mémoire", "💾", "#1f2a33", {"type": "none"}, live="ram"),
                    b("Bureau", "🖥️", "#3a2f55", {"type": "hotkey", "keys": "win+d"}),
                    b("Système", "⚙️", "#553a2f", {"type": "page", "page": 1}),
                    None,
                ],
            },
            {
                "name": "Système",
                "buttons": [
                    b("Retour", "⬅️", "#2b3a55", {"type": "page", "page": 0}),
                    b("Verrouiller", "🔒", "#553a2f", {"type": "system", "op": "lock"}),
                    b("Veille", "🌙", "#553a2f", {"type": "system", "op": "sleep"}, confirm=True),
                    b("Redémarrer", "🔄", "#5a2b2b", {"type": "system", "op": "restart"}, confirm=True),
                    b("Éteindre", "🔌", "#6b2222", {"type": "system", "op": "shutdown"}, confirm=True),
                    b("Bloc-notes", "📝", "#3a2f55", {"type": "launch", "path": "notepad.exe", "args": ""}),
                    b("Calculatrice", "🔢", "#3a2f55", {"type": "launch", "path": "calc.exe", "args": ""}),
                    b("Réseau", "📶", "#1f2a33", {"type": "none"}, live="net"),
                    b("Disque C:", "🗄️", "#1f2a33", {"type": "none"}, live="disk"),
                    b("Heure", "🕒", "#1f2a33", {"type": "none"}, live="time"),
                ] + [None] * 5,
            },
        ],
    }


class Config:
    def __init__(self):
        self.lock = threading.Lock()
        self.revision = 0
        os.makedirs(APP_DIR, exist_ok=True)
        try:
            with open(CONFIG_FILE, encoding="utf-8") as f:
                self.data = json.load(f)
        except (OSError, ValueError):
            self.data = default_config()
            self.save()
        if not self.data.get("device_id"):          # identifiant stable : la tablette retrouve ce PC même si son IP change
            self.data["device_id"] = secrets.token_hex(8)
            self.save()

    @property
    def device_id(self):
        return self.data["device_id"]

    def save(self):
        tmp = CONFIG_FILE + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(self.data, f, ensure_ascii=False, indent=1)
        os.replace(tmp, CONFIG_FILE)
        self.revision += 1

    def public(self):
        """Configuration envoyée aux pupitres : sans jetons d'appairage ni réglages (mot de passe OBS…)."""
        with self.lock:
            d = {k: v for k, v in self.data.items() if k not in ("tokens", "settings", "device_id")}
            d["revision"] = self.revision
            return d

    def settings(self):
        s = self.data.get("settings") or {}
        s.setdefault("obs", {"enabled": False, "host": "127.0.0.1", "port": 4455, "password": ""})
        s.setdefault("pear", {"enabled": False, "host": "127.0.0.1", "port": 26538, "token": ""})
        return s

    def set_pear_token(self, token):
        with self.lock:
            s = self.settings()
            s["pear"]["token"] = token
            self.data["settings"] = s
            self.save()

    def set_settings(self, new):
        with self.lock:
            cur = self.settings()
            obs = new.get("obs")
            if isinstance(obs, dict):
                cur["obs"] = {"enabled": bool(obs.get("enabled")), "host": str(obs.get("host") or "127.0.0.1")[:100],
                              "port": int(obs.get("port") or 4455), "password": str(obs.get("password") or "")[:200]}
            pear = new.get("pear")
            if isinstance(pear, dict):
                old = cur.get("pear", {})
                cur["pear"] = {"enabled": bool(pear.get("enabled")), "host": str(pear.get("host") or "127.0.0.1")[:100],
                               "port": int(pear.get("port") or 26538),
                               "token": old.get("token", "") if (pear.get("host"), int(pear.get("port") or 26538)) == (old.get("host"), old.get("port")) else ""}
            self.data["settings"] = cur
            self.save()

    def update(self, new):
        with self.lock:
            cols = max(2, min(8, int(new.get("cols", 5))))
            rows = max(1, min(6, int(new.get("rows", 3))))
            pages = new.get("pages") or []
            if not isinstance(pages, list) or not pages:
                raise ValueError("au moins une page est nécessaire")
            clean = []
            for p in pages[:20]:
                btns = list(p.get("buttons") or [])[: cols * rows]
                btns += [None] * (cols * rows - len(btns))
                clean.append({"name": str(p.get("name") or "Page")[:40], "buttons": btns})
            theme = new.get("theme") if isinstance(new.get("theme"), dict) else {}
            theme = {k: v for k, v in theme.items() if isinstance(v, (str, int, float, bool)) and len(str(v)) < 40}
            self.data.update({"cols": cols, "rows": rows, "pages": clean, "theme": theme})
            self.save()

    def add_token(self):
        tok = secrets.token_urlsafe(24)
        with self.lock:
            self.data.setdefault("tokens", []).append(tok)
            self.save()
        return tok

    def has_token(self, tok):
        return bool(tok) and tok in self.data.get("tokens", [])

    def clear_tokens(self):
        with self.lock:
            self.data["tokens"] = []
            self.save()


CONFIG = None
PAIR_PIN = "%06d" % secrets.randbelow(1_000_000)

# ---------------------------------------------------------------------------------------------
# Actions Windows
# ---------------------------------------------------------------------------------------------

VK = {
    "ctrl": 0x11, "control": 0x11, "shift": 0x10, "alt": 0x12, "win": 0x5B, "windows": 0x5B,
    "enter": 0x0D, "return": 0x0D, "esc": 0x1B, "escape": 0x1B, "tab": 0x09, "space": 0x20,
    "backspace": 0x08, "delete": 0x2E, "del": 0x2E, "insert": 0x2D, "home": 0x24, "end": 0x23,
    "pageup": 0x21, "pagedown": 0x22, "up": 0x26, "down": 0x28, "left": 0x25, "right": 0x27,
    "printscreen": 0x2C, "prtsc": 0x2C, "pause": 0x13, "capslock": 0x14, "numlock": 0x90,
    "apps": 0x5D, "menu": 0x5D,
}
for _i in range(1, 25):
    VK["f%d" % _i] = 0x6F + _i
MEDIA = {"play_pause": 0xB3, "next": 0xB0, "prev": 0xB1, "stop": 0xB2,
         "vol_up": 0xAF, "vol_down": 0xAE, "mute": 0xAD}
EXTENDED = {0x2E, 0x2D, 0x24, 0x23, 0x21, 0x22, 0x26, 0x28, 0x25, 0x27, 0x5B, 0x5D, 0x2C, 0x90,
            0xB3, 0xB0, 0xB1, 0xB2, 0xAF, 0xAE, 0xAD}

if IS_WIN:
    user32 = ctypes.WinDLL("user32", use_last_error=True)

    class KEYBDINPUT(ctypes.Structure):
        _fields_ = [("wVk", ctypes.c_ushort), ("wScan", ctypes.c_ushort), ("dwFlags", ctypes.c_ulong),
                    ("time", ctypes.c_ulong), ("dwExtraInfo", ctypes.c_size_t)]

    class _INPUTunion(ctypes.Union):
        _fields_ = [("ki", KEYBDINPUT), ("pad", ctypes.c_byte * 32)]

    class INPUT(ctypes.Structure):
        _fields_ = [("type", ctypes.c_ulong), ("u", _INPUTunion)]

    def _send(inputs):
        arr = (INPUT * len(inputs))(*inputs)
        user32.SendInput(len(inputs), arr, ctypes.sizeof(INPUT))

    def _key(vk, up=False, scan=0, unicode=False):
        flags = (0x0002 if up else 0) | (0x0004 if unicode else 0) | (0x0001 if vk in EXTENDED and not unicode else 0)
        return INPUT(1, _INPUTunion(ki=KEYBDINPUT(0 if unicode else vk, scan, flags, 0, 0)))


def vk_for(name):
    name = name.strip().lower()
    if name in VK:
        return VK[name]
    if len(name) == 1:
        r = user32.VkKeyScanW(ord(name)) if IS_WIN else -1
        if r != -1:
            return r & 0xFF
    raise ValueError("touche inconnue : %s" % name)


def do_hotkey(keys):
    vks = [vk_for(k) for k in keys.replace(" ", "").split("+") if k]
    if not vks:
        raise ValueError("raccourci vide")
    _send([_key(v) for v in vks] + [_key(v, up=True) for v in reversed(vks)])


def do_text(text):
    inputs = []
    for ch in text:
        if ch == "\n":
            inputs += [_key(0x0D), _key(0x0D, up=True)]
            continue
        raw = ch.encode("utf-16-le")
        for i in range(0, len(raw), 2):                       # paires de substitution pour les émojis
            unit = int.from_bytes(raw[i:i + 2], "little")
            inputs += [_key(0, scan=unit, unicode=True), _key(0, up=True, scan=unit, unicode=True)]
    _send(inputs)


def do_system(op):
    if op == "lock":
        user32.LockWorkStation()
    elif op == "sleep":
        ctypes.WinDLL("powrprof").SetSuspendState(False, False, False)
    elif op == "shutdown":
        subprocess.Popen(["shutdown", "/s", "/t", "0"], creationflags=0x08000000)
    elif op == "restart":
        subprocess.Popen(["shutdown", "/r", "/t", "0"], creationflags=0x08000000)
    else:
        raise ValueError("opération inconnue : %s" % op)


def run_action(a, depth=0):
    t = (a or {}).get("type", "none")
    if t in ("none", "page"):
        return "ok"
    if t == "media":
        key = a.get("key", "play_pause")
        # d'abord la session média active (Spotify, navigateur…), sinon la touche multimédia du clavier
        if key in ("vol_up", "vol_down", "mute") or not (MEDIA_SESSION and MEDIA_SESSION.control(key)):
            vk = MEDIA[key]
            _send([_key(vk), _key(vk, up=True)])
    elif t == "volume":
        if not AUDIO or not AUDIO.ok:
            raise RuntimeError("contrôle du volume indisponible")
        if a.get("app"):
            AUDIO.set_app(a["app"], a.get("op", "mute"), a.get("value", 50), a.get("step", 5))
        else:
            AUDIO.set_master(a.get("op", "mute"), a.get("value", 50), a.get("step", 5))
    elif t == "obs":
        if not OBS_I or not OBS_I.ok:
            raise RuntimeError("module OBS indisponible")
        OBS_I.action(a)
    elif t == "pear":
        if not PEAR:
            raise RuntimeError("intégration Pear indisponible")
        PEAR.action(a)
    elif t == "sound":
        SOUNDS.play(a.get("path", ""), a.get("volume", 100))
    elif t == "sound_stop":
        SOUNDS.stop_all()
    elif t == "focus":
        if not integrations.focus_window(exe=a.get("exe") or None, title=a.get("title") or None):
            if a.get("launch"):
                os.startfile(os.path.expandvars(a["launch"]))
            else:
                raise RuntimeError("fenêtre introuvable")
    elif t == "http":
        integrations.http_request(a.get("method", "GET"), a.get("url", ""), a.get("body", ""))
    elif t == "multi":
        if depth > 3:
            raise RuntimeError("trop d'actions imbriquées")
        for step in (a.get("steps") or [])[:30]:
            delay = max(0, min(10000, int(step.get("delay", 0) or 0)))
            if delay:
                time.sleep(delay / 1000)
            run_action(step.get("action"), depth + 1)
    elif t == "hotkey":
        do_hotkey(a.get("keys", ""))
    elif t == "text":
        do_text(a.get("text", ""))
    elif t == "url":
        url = a.get("url", "").strip()
        if not url:
            raise ValueError("adresse vide")
        webbrowser.open(url)
    elif t == "launch":
        path = os.path.expandvars(a.get("path", "").strip())
        if not path:
            raise ValueError("programme vide")
        args = a.get("args", "").strip()
        if args:
            subprocess.Popen('"%s" %s' % (path, args), cwd=os.path.dirname(path) or None)
        else:
            os.startfile(path)
    elif t == "command":
        cmd = a.get("cmd", "")
        if a.get("shell", "powershell") == "powershell":
            argv = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", cmd]
        else:
            argv = ["cmd", "/c", cmd]
        flags = 0 if a.get("visible") else 0x08000000
        subprocess.Popen(argv, creationflags=flags)
    elif t == "system":
        do_system(a.get("op", ""))
    else:
        raise ValueError("type d'action inconnu : %s" % t)
    return "ok"

# ---------------------------------------------------------------------------------------------
# Infos du PC
# ---------------------------------------------------------------------------------------------

class Stats:
    def __init__(self):
        self.data = {}
        self.lock = threading.Lock()
        self.gpu = shutil.which("nvidia-smi")
        psutil.cpu_percent(None)
        self._net = psutil.net_io_counters()
        self._t = time.time()
        threading.Thread(target=self._loop, daemon=True).start()

    def _gpu(self):
        try:
            out = subprocess.run([self.gpu, "--query-gpu=utilization.gpu,temperature.gpu,memory.used,memory.total",
                                  "--format=csv,noheader,nounits"], capture_output=True, text=True, timeout=3,
                                 creationflags=0x08000000).stdout.strip().splitlines()[0]
            u, temp, mu, mt = [float(x) for x in out.split(",")]
            return {"util": u, "temp": temp, "mem_used": mu, "mem_total": mt}
        except Exception:
            return None

    def _loop(self):
        n = 0
        while True:
            time.sleep(1)
            now, net = time.time(), psutil.net_io_counters()
            dt = max(0.1, now - self._t)
            vm = psutil.virtual_memory()
            try:
                du = psutil.disk_usage(os.environ.get("SystemDrive", "C:") + "\\")
                disk = {"used": du.used, "total": du.total, "percent": du.percent}
            except OSError:
                disk = None
            d = {
                "host": platform.node(),
                "cpu": psutil.cpu_percent(None),
                "ram": {"used": vm.total - vm.available, "total": vm.total, "percent": vm.percent},
                "disk": disk,
                "net": {"down": (net.bytes_recv - self._net.bytes_recv) / dt, "up": (net.bytes_sent - self._net.bytes_sent) / dt},
                "uptime": int(now - psutil.boot_time()),
                "time": time.strftime("%H:%M"),
            }
            bat = psutil.sensors_battery() if hasattr(psutil, "sensors_battery") else None
            if bat:
                d["battery"] = {"percent": bat.percent, "plugged": bat.power_plugged}
            if self.gpu and n % 2 == 0:
                self._last_gpu = self._gpu()
            if self.gpu:
                d["gpu"] = getattr(self, "_last_gpu", None)
            self._net, self._t = net, now
            with self.lock:
                self.data = d
            n += 1

    def get(self):
        with self.lock:
            return dict(self.data)


STATS = None
MEDIA_SESSION = AUDIO = OBS_I = PEAR = None
SOUNDS = integrations.Sounds()
TOGGLES = {}            # (page, index) -> état des boutons à deux états


def live_state():
    """Ce que la tablette affiche en direct : infos du PC, morceau en cours, volume, OBS, boutons à deux états."""
    d = {"stats": STATS.get(), "revision": CONFIG.revision,
         "toggles": {"%d:%d" % k: v for k, v in TOGGLES.items() if v}}
    pear_on = PEAR is not None and CONFIG.settings().get("pear", {}).get("enabled")
    pm = PEAR.get() if pear_on else {"available": False}
    if pm.get("available"):
        d["media"] = pm                                   # Pear joue : ses infos sont plus riches
    elif MEDIA_SESSION and MEDIA_SESSION.ok:
        d["media"] = MEDIA_SESSION.get()
    if pear_on:
        d["pear"] = PEAR.status
    if AUDIO and AUDIO.ok:
        d["volume"] = AUDIO.master()
    if OBS_I and OBS_I.ok and CONFIG.settings().get("obs", {}).get("enabled"):
        d["obs"] = OBS_I.status
    return d

# ---------------------------------------------------------------------------------------------
# Mises à jour (GitHub Releases) : exe du PC + APK de la tablette
# ---------------------------------------------------------------------------------------------

def vtuple(v):
    try:
        return tuple(int(x) for x in str(v).lstrip("vV").split("-")[0].split(".")[:3])
    except ValueError:
        return (0, 0, 0)


def vcode(v):
    a, b, c = (vtuple(v) + (0, 0, 0))[:3]
    return a * 10000 + b * 100 + c


class Updater:
    """Interroge GitHub toutes les 6 h. Le PC télécharge aussi l'APK pour le transmettre aux tablettes."""

    def __init__(self):
        self.lock = threading.Lock()
        self.info = {"current": VERSION, "latest": None, "available": False, "notes": "", "url": None,
                     "checked": None, "error": None, "frozen": bool(getattr(sys, "frozen", False)), "repo": UPDATE_REPO}
        self.exe_url = self.apk_url = None
        self.installing = False
        threading.Thread(target=self._loop, daemon=True).start()

    def _get(self, url, timeout=20):
        req = urllib.request.Request(url, headers={"User-Agent": "OpenDeck-updater", "Accept": "application/vnd.github+json"})
        return urllib.request.urlopen(req, timeout=timeout)

    def check(self):
        if UPDATE_REPO.startswith("OWNER/"):
            with self.lock:
                self.info.update(error="dépôt GitHub non configuré", checked=time.strftime("%H:%M"))
            return
        try:
            rel = json.load(self._get("https://api.github.com/repos/%s/releases/latest" % UPDATE_REPO))
            assets = {a["name"]: a["browser_download_url"] for a in rel.get("assets", [])}
            latest = rel.get("tag_name", "")
            with self.lock:
                self.setup_url, self.apk_url = assets.get("OpenDeck-Setup.exe"), assets.get("OpenDeck.apk")
                self.info.update(latest=latest.lstrip("vV"), available=vtuple(latest) > vtuple(VERSION),
                                 notes=(rel.get("body") or "")[:4000], url=rel.get("html_url"),
                                 checked=time.strftime("%H:%M"), error=None)
            self._fetch_apk(latest)
        except Exception as e:
            with self.lock:
                self.info.update(error=str(e)[:200], checked=time.strftime("%H:%M"))

    def _loop(self):
        time.sleep(5)
        while True:
            self.check()
            time.sleep(6 * 3600)

    # -- APK pour les tablettes --
    def _fetch_apk(self, tag):
        """Garde en cache le dernier APK publié s'il est plus récent que celui fourni avec ce PC."""
        if not self.apk_url or vcode(tag) <= self.app_info()["versionCode"]:
            return
        tmp = os.path.join(APP_DIR, "OpenDeck.apk.part")
        with self._get(self.apk_url, timeout=120) as r, open(tmp, "wb") as f:
            shutil.copyfileobj(r, f)
        os.replace(tmp, os.path.join(APP_DIR, "OpenDeck.apk"))
        with open(os.path.join(APP_DIR, "OpenDeck.apk.version"), "w") as f:
            f.write(tag.lstrip("vV"))

    @staticmethod
    def _apk_candidates():
        out = []
        cached = os.path.join(APP_DIR, "OpenDeck.apk")
        try:
            with open(cached + ".version") as f:
                out.append((f.read().strip(), cached))
        except OSError:
            pass
        bundled = os.path.join(BASE_DIR, "apk", "OpenDeck.apk")
        if os.path.isfile(bundled):
            out.append((VERSION, bundled))
        return [(v, p) for v, p in out if os.path.isfile(p)]

    def app_info(self):
        best = max(self._apk_candidates(), key=lambda c: vcode(c[0]), default=None)
        if not best:
            return {"versionCode": 0, "versionName": None, "path": None}
        return {"versionCode": vcode(best[0]), "versionName": best[0], "path": best[1]}

    # -- exe du PC --
    def install(self):
        if not self.info["frozen"]:
            raise RuntimeError("version lancée depuis les sources : mets à jour avec « git pull »")
        if not self.setup_url or not self.info["available"]:
            raise RuntimeError("aucune mise à jour disponible")
        self.installing = True
        tmp = os.environ.get("TEMP", APP_DIR)
        setup = os.path.join(tmp, "OpenDeck-Setup-%s.exe" % self.info["latest"])
        with self._get(self.setup_url, timeout=600) as r, open(setup + ".part", "wb") as f:
            shutil.copyfileobj(r, f)
        os.replace(setup + ".part", setup)
        # Attend la fermeture d'OpenDeck, puis installe en silence ; l'installateur relance OpenDeck à la fin.
        bat = os.path.join(tmp, "opendeck-update.bat")
        with open(bat, "w", encoding="mbcs") as f:
            f.write('@echo off\r\n:wait\r\ntasklist /FI "PID eq %d" | find "%d" >nul && (timeout /t 1 /nobreak >nul & goto wait)\r\n'
                    '"%s" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART\r\ndel "%s"\r\ndel "%%~f0"\r\n' % (os.getpid(), os.getpid(), setup, setup))
        # lancé via WMI : le script ne fait pas partie du groupe de processus d'OpenDeck, il survit donc à sa fermeture
        ps = "Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{CommandLine='cmd /c \"%s\"'}" % bat
        subprocess.run(["powershell", "-NoProfile", "-WindowStyle", "Hidden", "-Command", ps], creationflags=0x08000000, timeout=30)
        threading.Timer(1.0, lambda: os._exit(0)).start()

    def get(self):
        with self.lock:
            d = dict(self.info)
        d["installing"] = self.installing
        return d


UPDATER = None

# ---------------------------------------------------------------------------------------------
# Serveur HTTP
# ---------------------------------------------------------------------------------------------

MIME = {".html": "text/html; charset=utf-8", ".js": "application/javascript; charset=utf-8",
        ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml", ".png": "image/png", ".ico": "image/x-icon"}


class Handler(BaseHTTPRequestHandler):
    server_version = "OpenDeck/" + VERSION
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        pass

    # -- utilitaires --
    @property
    def is_local(self):
        return self.client_address[0] in ("127.0.0.1", "::1", "::ffff:127.0.0.1")

    def authorized(self):
        if self.is_local:
            return True
        tok = self.headers.get("X-OpenDeck-Token") or ""
        if not tok:
            q = urlparse(self.path).query
            for part in q.split("&"):
                if part.startswith("token="):
                    tok = part[6:]
        return CONFIG.has_token(tok)

    def send_json(self, obj, status=200):
        body = json.dumps(obj, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def read_json(self):
        n = int(self.headers.get("Content-Length") or 0)
        if n > 5_000_000:
            raise ValueError("requête trop grosse")
        return json.loads(self.rfile.read(n) or b"{}")

    def send_file(self, name):
        path = os.path.normpath(os.path.join(WEB_DIR, name))
        if not path.startswith(os.path.normpath(WEB_DIR)) or not os.path.isfile(path):
            return self.send_error(404)
        with open(path, "rb") as f:
            body = f.read()
        self.send_response(200)
        self.send_header("Content-Type", MIME.get(os.path.splitext(path)[1], "application/octet-stream"))
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-cache")
        self.end_headers()
        self.wfile.write(body)

    def deny(self):
        self.send_json({"ok": False, "error": "non autorisé"}, 401)

    # -- routes --
    def do_GET(self):
        p = urlparse(self.path).path
        if p == "/":
            self.send_response(302)
            self.send_header("Location", "/editor" if self.is_local and "Android" not in (self.headers.get("User-Agent") or "") else "/deck")
            self.send_header("Content-Length", "0")
            self.end_headers()
        elif p == "/deck":
            self.send_file("deck.html")
        elif p == "/editor":
            self.send_file("editor.html") if self.is_local else self.send_error(403, "Éditeur accessible seulement depuis le PC")
        elif p.startswith("/static/"):
            self.send_file(p[len("/static/"):])
        elif p == "/api/ping":
            self.send_json({"app": "opendeck", "version": VERSION, "host": platform.node(), "id": CONFIG.device_id, "auth": self.authorized()})
        elif p == "/api/config":
            self.send_json(CONFIG.public()) if self.authorized() else self.deny()
        elif p == "/api/stats":
            self.send_json(STATS.get()) if self.authorized() else self.deny()
        elif p == "/api/events":
            self.events() if self.authorized() else self.deny()
        elif p == "/api/media/art":
            if not self.authorized():
                return self.deny()
            pear_on = PEAR is not None and CONFIG.settings().get("pear", {}).get("enabled") and PEAR.get().get("available")
            art = PEAR.get_art() if pear_on else (MEDIA_SESSION.get_art() if MEDIA_SESSION else None)
            if not art:
                return self.send_error(404)
            self.send_response(200)
            self.send_header("Content-Type", "image/png" if art[:4] == b"\x89PNG" else "image/jpeg")
            self.send_header("Content-Length", str(len(art)))
            self.send_header("Cache-Control", "max-age=3600")
            self.end_headers()
            self.wfile.write(art)
        elif p == "/api/settings" and self.is_local:
            s = CONFIG.settings()
            s = dict(s, pear=dict(s.get("pear", {}), token=bool(s.get("pear", {}).get("token"))))
            self.send_json(dict(s, obs_status=OBS_I.status if OBS_I else None, obs_error=OBS_I.error if OBS_I else None,
                                pear_status=PEAR.status if PEAR else None, pear_error=PEAR.error if PEAR else None,
                                integrations={"media": bool(MEDIA_SESSION and MEDIA_SESSION.ok), "audio": bool(AUDIO and AUDIO.ok),
                                              "obs": bool(OBS_I and OBS_I.ok)}))
        elif p == "/api/audio/apps" and self.is_local:
            self.send_json({"apps": AUDIO.apps() if AUDIO else []})
        elif p in ("/api/obs/scenes", "/api/obs/inputs") and self.is_local:
            try:
                self.send_json({"ok": True, "items": OBS_I.scenes() if p.endswith("scenes") else OBS_I.inputs()})
            except Exception as e:
                self.send_json({"ok": False, "error": str(e)})
        elif p == "/api/update" and self.is_local:
            self.send_json(UPDATER.get())
        elif p == "/api/app":
            if not self.authorized():
                return self.deny()
            a = UPDATER.app_info()
            self.send_json({"versionCode": a["versionCode"], "versionName": a["versionName"], "url": "/api/app/apk" if a["path"] else None})
        elif p == "/api/app/apk":
            if not self.authorized():
                return self.deny()
            a = UPDATER.app_info()
            if not a["path"]:
                return self.send_error(404)
            size = os.path.getsize(a["path"])
            self.send_response(200)
            self.send_header("Content-Type", "application/vnd.android.package-archive")
            self.send_header("Content-Length", str(size))
            self.end_headers()
            with open(a["path"], "rb") as f:
                shutil.copyfileobj(f, self.wfile)
        elif p == "/api/info" and self.is_local:
            self.send_json({"pin": PAIR_PIN, "ips": local_ips(), "port": HTTP_PORT, "paired": len(CONFIG.data.get("tokens", [])),
                            "config_file": CONFIG_FILE, "version": VERSION})
        else:
            self.send_error(404)

    def do_POST(self):
        p = urlparse(self.path).path
        try:
            body = self.read_json()
        except ValueError as e:
            return self.send_json({"ok": False, "error": str(e)}, 400)
        if p == "/api/pair":
            if str(body.get("pin", "")).strip() == PAIR_PIN:
                return self.send_json({"ok": True, "token": CONFIG.add_token()})
            time.sleep(1.0)    # freine les essais au hasard
            return self.send_json({"ok": False, "error": "code incorrect"}, 403)
        if p == "/api/press":
            if not self.authorized():
                return self.deny()
            try:
                page = CONFIG.data["pages"][int(body.get("page", 0))]
                pi, bi = int(body.get("page", 0)), int(body.get("index", 0))
                btn = page["buttons"][bi]
                if not btn:
                    raise ValueError("bouton vide")
                if btn.get("toggle"):
                    on = TOGGLES.get((pi, bi), False)
                    run_action(btn.get("action2") if on and btn.get("action2") else btn.get("action"))
                    TOGGLES[(pi, bi)] = not on
                    return self.send_json({"ok": True, "state": not on})
                run_action(btn.get("action"))
                return self.send_json({"ok": True})
            except Exception as e:
                return self.send_json({"ok": False, "error": str(e)}, 500)
        if not self.is_local:
            return self.send_error(403)
        if p == "/api/test":
            try:
                run_action(body.get("action"))
                return self.send_json({"ok": True})
            except Exception as e:
                return self.send_json({"ok": False, "error": str(e)}, 500)
        if p == "/api/config":
            try:
                CONFIG.update(body)
                return self.send_json({"ok": True, "revision": CONFIG.revision})
            except Exception as e:
                return self.send_json({"ok": False, "error": str(e)}, 400)
        if p == "/api/unpair":
            CONFIG.clear_tokens()
            return self.send_json({"ok": True})
        if p == "/api/settings":
            CONFIG.set_settings(body)
            if OBS_I:
                OBS_I.ws = None                     # reconnexion avec les nouveaux réglages
            return self.send_json({"ok": True})
        if p == "/api/pear/connect":
            try:
                PEAR.authorize()
                return self.send_json({"ok": True})
            except Exception as e:
                return self.send_json({"ok": False, "error": "Pear injoignable ou accès refusé (%s)" % e})
        if p == "/api/show":
            if SHOW_WINDOW:
                SHOW_WINDOW()
            return self.send_json({"ok": True})
        if p == "/api/update/check":
            UPDATER.check()
            return self.send_json(UPDATER.get())
        if p == "/api/update/install":
            try:
                UPDATER.install()
                return self.send_json({"ok": True})
            except Exception as e:
                UPDATER.installing = False
                return self.send_json({"ok": False, "error": str(e)}, 500)
        self.send_error(404)

    def events(self):
        """Flux Server-Sent Events : infos du PC chaque seconde + révision de la config."""
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Connection", "keep-alive")
        self.end_headers()
        self.close_connection = True
        try:
            while True:
                payload = live_state()
                self.wfile.write(("data: %s\n\n" % json.dumps(payload, ensure_ascii=False)).encode("utf-8"))
                self.wfile.flush()
                time.sleep(1)
        except (ConnectionError, OSError):
            pass

# ---------------------------------------------------------------------------------------------
# Découverte réseau et USB
# ---------------------------------------------------------------------------------------------

def local_ips():
    ips = []
    for name, addrs in psutil.net_if_addrs().items():
        for a in addrs:
            if a.family == socket.AF_INET and not a.address.startswith(("127.", "169.254.")):
                ips.append(a.address)
    return ips


def discovery_loop():
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("", UDP_PORT))
    while True:
        try:
            data, addr = s.recvfrom(256)
            if data.strip() == b"OPENDECK?":
                s.sendto(json.dumps({"app": "opendeck", "host": platform.node(), "id": CONFIG.device_id, "port": HTTP_PORT}).encode(), addr)
        except OSError:
            time.sleep(1)


def adb_loop():
    """Pour les tablettes branchées en USB avec le débogage activé : rend le PC joignable en 127.0.0.1."""
    adb = shutil.which("adb")
    if not adb:
        return
    flags = 0x08000000 if IS_WIN else 0
    want = "tcp:%d" % HTTP_PORT
    linked = set()
    while True:
        try:
            out = subprocess.run([adb, "devices"], capture_output=True, text=True, timeout=10, creationflags=flags).stdout
            serials = {l.split()[0] for l in out.splitlines()[1:] if l.strip().endswith("device")}
            for sn in serials:
                # la liaison saute quand la tablette redémarre ou que le serveur adb est relancé : on la vérifie à chaque tour
                lst = subprocess.run([adb, "-s", sn, "reverse", "--list"], capture_output=True, text=True,
                                     timeout=10, creationflags=flags).stdout
                if want in lst:
                    continue
                r = subprocess.run([adb, "-s", sn, "reverse", want, want], capture_output=True, text=True,
                                   timeout=10, creationflags=flags)
                if r.returncode == 0 and sn not in linked:
                    print("  USB : tablette %s reliée (adb reverse)" % sn)
                    linked.add(sn)
            linked &= serials
        except Exception:
            pass
        time.sleep(5)


SHOW_WINDOW = None      # fourni par l'interface graphique (app.py) pour réafficher la fenêtre


def start_server():
    """Démarre le serveur et les intégrations en arrière-plan. Renvoie le serveur HTTP, ou None si OpenDeck tourne déjà."""
    global CONFIG, STATS, UPDATER, MEDIA_SESSION, AUDIO, OBS_I, PEAR
    CONFIG = Config()
    try:
        httpd = ThreadingHTTPServer(("0.0.0.0", HTTP_PORT), Handler)
    except OSError:
        return None
    httpd.daemon_threads = True
    STATS = Stats()
    UPDATER = Updater()
    MEDIA_SESSION = integrations.Media()
    AUDIO = integrations.Audio()
    OBS_I = integrations.OBS(lambda: CONFIG.settings().get("obs", {}))
    PEAR = integrations.Pear(lambda: CONFIG.settings().get("pear", {}), CONFIG.set_pear_token)
    threading.Thread(target=discovery_loop, daemon=True).start()
    threading.Thread(target=adb_loop, daemon=True).start()
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    return httpd


def main():
    """Mode console (sans fenêtre) : python opendeck.py [--no-browser]."""
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace", line_buffering=True)
    if not start_server():
        print("OpenDeck tourne déjà (port %d occupé). Ouverture de l'éditeur." % HTTP_PORT)
        webbrowser.open("http://localhost:%d/editor" % HTTP_PORT)
        return
    print("OpenDeck %s" % VERSION)
    print("  Éditeur  : http://localhost:%d/editor" % HTTP_PORT)
    for ip in local_ips():
        print("  Pupitre  : http://%s:%d/deck" % (ip, HTTP_PORT))
    print("  Code d'appairage : %s" % PAIR_PIN)
    print("  Configuration : %s" % CONFIG_FILE)
    if "--no-browser" not in sys.argv:
        threading.Timer(1.0, lambda: webbrowser.open("http://localhost:%d/editor" % HTTP_PORT)).start()
    try:
        while True:
            time.sleep(3600)
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
