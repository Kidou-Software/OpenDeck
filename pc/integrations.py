"""Intégrations d'OpenDeck avec Windows et les applications.

- Media   : morceau en cours (Spotify, Deezer, navigateurs, VLC… tout ce qui s'affiche dans le panneau média de Windows),
            pochette, contrôle lecture/pause/suivant/précédent de la session active.
- Audio   : volume général et volume par application (pycaw).
- OBS     : obs-websocket v5 (intégré à OBS 28+) : stream, enregistrement, scènes, sources, replay, caméra virtuelle.
- Sons    : lecture de fichiers mp3/wav (soundboard) via MCI.
- Fenêtres: mettre une application au premier plan.
Chaque intégration est facultative : si une bibliothèque manque, le reste d'OpenDeck fonctionne.
"""
import asyncio
import base64
import ctypes
import hashlib
import json
import os
import threading
import time
import urllib.error
import urllib.request

IS_WIN = os.name == "nt"

# ---------------------------------------------------------------------------------------------
# Morceau en cours (Windows Global System Media Transport Controls)
# ---------------------------------------------------------------------------------------------

APP_NAMES = {"spotify": "Spotify", "chrome": "Chrome", "msedge": "Edge", "firefox": "Firefox", "vlc": "VLC",
             "deezer": "Deezer", "zunemusic": "Lecteur multimédia", "music.ui": "Musique", "foobar": "foobar2000",
             "applemusic": "Apple Music", "itunes": "iTunes", "opera": "Opera", "brave": "Brave", "tidal": "TIDAL"}


def app_label(aumid):
    low = (aumid or "").lower()
    for k, v in APP_NAMES.items():
        if k in low:
            return v
    return (aumid or "").split("!")[0].split(".")[-1][:24] or "Média"


class Media:
    def __init__(self):
        self.lock = threading.Lock()
        self.info = {"available": False}
        self.art = None
        self.art_rev = 0
        self._last_key = None
        self.loop = None
        self.ok = False
        try:
            from winrt.windows.media.control import GlobalSystemMediaTransportControlsSessionManager  # noqa: F401
            self.ok = True
        except Exception:
            return
        threading.Thread(target=self._run, daemon=True).start()

    def _run(self):
        self.loop = asyncio.new_event_loop()
        asyncio.set_event_loop(self.loop)
        self.loop.run_until_complete(self._poll())

    async def _session(self):
        from winrt.windows.media.control import GlobalSystemMediaTransportControlsSessionManager as M
        if not hasattr(self, "_mgr"):
            self._mgr = await M.request_async()
        return self._mgr.get_current_session()

    async def _read_thumb(self, ref):
        from winrt.windows.storage.streams import DataReader, InputStreamOptions
        stream = await ref.open_read_async()
        size = stream.size
        if not size or size > 4_000_000:
            return None
        reader = DataReader(stream.get_input_stream_at(0))
        reader.input_stream_options = InputStreamOptions.READ_AHEAD
        await reader.load_async(size)
        buf = bytearray(size)
        reader.read_bytes(buf)
        return bytes(buf)

    async def _poll(self):
        while True:
            try:
                s = await self._session()
                if s is None:
                    with self.lock:
                        self.info = {"available": False}
                else:
                    p = await s.try_get_media_properties_async()
                    pb = s.get_playback_info()
                    status = int(pb.playback_status)            # 4 = lecture, 5 = pause
                    tl = s.get_timeline_properties()
                    key = (p.title, p.artist, p.album_title)
                    if key != self._last_key:
                        self._last_key = key
                        art = None
                        if p.thumbnail is not None:
                            try:
                                art = await self._read_thumb(p.thumbnail)
                            except Exception:
                                art = None
                        with self.lock:
                            self.art = art
                            self.art_rev += 1
                    pos = dur = 0
                    try:
                        dur = tl.end_time.duration / 1e7
                        pos = tl.position.duration / 1e7
                    except Exception:
                        pass
                    with self.lock:
                        self.info = {"available": True, "title": p.title or "", "artist": p.artist or "",
                                     "album": p.album_title or "", "app": app_label(s.source_app_user_model_id),
                                     "playing": status == 4, "art_rev": self.art_rev if self.art else 0,
                                     "position": round(pos), "duration": round(dur)}
            except Exception:
                with self.lock:
                    self.info = {"available": False}
            await asyncio.sleep(1)

    def get(self):
        with self.lock:
            return dict(self.info)

    def get_art(self):
        with self.lock:
            return self.art

    def control(self, op):
        """Pilote la session active ; renvoie False si aucune session (l'appelant utilisera les touches multimédia)."""
        if not self.ok or self.loop is None:
            return False

        async def go():
            s = await self._session()
            if s is None:
                return False
            fn = {"play_pause": s.try_toggle_play_pause_async, "next": s.try_skip_next_async,
                  "prev": s.try_skip_previous_async, "stop": s.try_stop_async}.get(op)
            return bool(fn and await fn())

        try:
            return asyncio.run_coroutine_threadsafe(go(), self.loop).result(timeout=3)
        except Exception:
            return False


# ---------------------------------------------------------------------------------------------
# Volume (pycaw)
# ---------------------------------------------------------------------------------------------

class Audio:
    def __init__(self):
        self.ok = False
        try:
            from pycaw.pycaw import AudioUtilities  # noqa: F401
            self.ok = True
        except Exception:
            pass

    @staticmethod
    def _com():
        import comtypes
        try:
            comtypes.CoInitialize()
        except OSError:
            pass

    def _endpoint(self):
        from pycaw.pycaw import AudioUtilities
        self._com()
        return AudioUtilities.GetSpeakers().EndpointVolume

    def master(self):
        if not self.ok:
            return None
        try:
            v = self._endpoint()
            return {"level": round(v.GetMasterVolumeLevelScalar() * 100), "muted": bool(v.GetMute())}
        except Exception:
            return None

    def set_master(self, op, value=None, step=5):
        v = self._endpoint()
        cur = v.GetMasterVolumeLevelScalar() * 100
        if op == "set":
            v.SetMasterVolumeLevelScalar(max(0, min(100, float(value))) / 100, None)
        elif op == "up":
            v.SetMasterVolumeLevelScalar(min(100, cur + float(step)) / 100, None)
        elif op == "down":
            v.SetMasterVolumeLevelScalar(max(0, cur - float(step)) / 100, None)
        elif op == "mute":
            v.SetMute(0 if v.GetMute() else 1, None)
        else:
            raise ValueError("opération de volume inconnue : %s" % op)

    def apps(self):
        """Applications qui jouent du son en ce moment (pour l'éditeur)."""
        if not self.ok:
            return []
        from pycaw.pycaw import AudioUtilities
        self._com()
        out = set()
        for s in AudioUtilities.GetAllSessions():
            if s.Process:
                out.add(s.Process.name())
        return sorted(out, key=str.lower)

    def set_app(self, exe, op, value=None, step=5):
        from pycaw.pycaw import AudioUtilities
        self._com()
        found = False
        for s in AudioUtilities.GetAllSessions():
            if s.Process and s.Process.name().lower() == exe.lower():
                found = True
                sv = s.SimpleAudioVolume
                cur = sv.GetMasterVolume() * 100
                if op == "set":
                    sv.SetMasterVolume(max(0, min(100, float(value))) / 100, None)
                elif op == "up":
                    sv.SetMasterVolume(min(100, cur + float(step)) / 100, None)
                elif op == "down":
                    sv.SetMasterVolume(max(0, cur - float(step)) / 100, None)
                elif op == "mute":
                    sv.SetMute(0 if sv.GetMute() else 1, None)
        if not found:
            raise RuntimeError("%s ne joue pas de son en ce moment" % exe)


# ---------------------------------------------------------------------------------------------
# OBS Studio (obs-websocket v5)
# ---------------------------------------------------------------------------------------------

class OBS:
    def __init__(self, get_settings):
        self.get_settings = get_settings          # fonction -> {"host","port","password","enabled"}
        self.ws = None
        self.lock = threading.Lock()
        self.status = {"connected": False}
        self.error = None
        self._id = 0
        try:
            import websocket  # noqa: F401
            self.ok = True
        except Exception:
            self.ok = False
            return
        threading.Thread(target=self._loop, daemon=True).start()

    def _connect(self):
        import websocket
        st = self.get_settings()
        ws = websocket.create_connection("ws://%s:%s" % (st.get("host") or "127.0.0.1", st.get("port") or 4455), timeout=3)
        hello = json.loads(ws.recv())["d"]
        ident = {"rpcVersion": 1, "eventSubscriptions": 0}
        auth = hello.get("authentication")
        if auth:
            pw = st.get("password") or ""
            secret = base64.b64encode(hashlib.sha256((pw + auth["salt"]).encode()).digest()).decode()
            ident["authentication"] = base64.b64encode(hashlib.sha256((secret + auth["challenge"]).encode()).digest()).decode()
        ws.send(json.dumps({"op": 1, "d": ident}))
        r = json.loads(ws.recv())
        if r.get("op") != 2:
            ws.close()
            raise RuntimeError("authentification OBS refusée (mot de passe ?)")
        return ws

    def request(self, rtype, data=None):
        with self.lock:
            if self.ws is None:
                self.ws = self._connect()
            self._id += 1
            rid = str(self._id)
            try:
                self.ws.send(json.dumps({"op": 6, "d": {"requestType": rtype, "requestId": rid, "requestData": data or {}}}))
                while True:
                    m = json.loads(self.ws.recv())
                    if m.get("op") == 7 and m["d"].get("requestId") == rid:
                        st = m["d"]["requestStatus"]
                        if not st.get("result"):
                            raise RuntimeError(st.get("comment") or "erreur OBS %s" % st.get("code"))
                        return m["d"].get("responseData") or {}
            except (OSError, ValueError, ConnectionError) as e:
                try:
                    self.ws.close()
                except Exception:
                    pass
                self.ws = None
                raise RuntimeError("OBS injoignable : %s" % e)

    def _loop(self):
        while True:
            st = self.get_settings()
            if not st.get("enabled"):
                self.status = {"connected": False, "disabled": True}
                time.sleep(3)
                continue
            try:
                stream = self.request("GetStreamStatus")
                rec = self.request("GetRecordStatus")
                scene = self.request("GetCurrentProgramScene")
                self.status = {"connected": True, "streaming": stream.get("outputActive", False),
                               "recording": rec.get("outputActive", False), "paused": rec.get("outputPaused", False),
                               "scene": scene.get("currentProgramSceneName") or scene.get("sceneName", ""),
                               "stream_time": stream.get("outputTimecode", "")[:8]}
                self.error = None
            except Exception as e:
                self.status = {"connected": False}
                self.error = str(e)[:160]
                time.sleep(3)
            time.sleep(1.5)

    def scenes(self):
        return [s["sceneName"] for s in reversed(self.request("GetSceneList").get("scenes", []))]

    def inputs(self):
        return [i["inputName"] for i in self.request("GetInputList").get("inputs", [])]

    def action(self, a):
        op = a.get("op")
        if op == "stream_toggle":
            self.request("ToggleStream")
        elif op == "record_toggle":
            self.request("ToggleRecord")
        elif op == "record_pause":
            self.request("ToggleRecordPause")
        elif op == "scene":
            self.request("SetCurrentProgramScene", {"sceneName": a.get("scene", "")})
        elif op == "mute_toggle":
            self.request("ToggleInputMute", {"inputName": a.get("source", "")})
        elif op == "replay_save":
            self.request("SaveReplayBuffer")
        elif op == "virtualcam_toggle":
            self.request("ToggleVirtualCam")
        else:
            raise ValueError("action OBS inconnue : %s" % op)


# ---------------------------------------------------------------------------------------------
# Pear Desktop (lecteur YouTube Music open source) — extension « API Server »
# https://github.com/pear-devs/pear-desktop  ·  port 26538 par défaut
# ---------------------------------------------------------------------------------------------

class Pear:
    CLIENT_ID = "OpenDeck"

    def __init__(self, get_settings, save_token):
        self.get_settings = get_settings      # fonction -> {"enabled","host","port","token"}
        self.save_token = save_token          # fonction(token) : mémorise le jeton accordé par Pear
        self.lock = threading.Lock()
        self.status = {"connected": False}
        self.error = None
        self.info = {"available": False}
        self.art = None
        self.art_rev = 0
        self._song_key = None
        threading.Thread(target=self._loop, daemon=True).start()

    def _base(self):
        st = self.get_settings()
        return "http://%s:%s" % (st.get("host") or "127.0.0.1", st.get("port") or 26538)

    def _http(self, method, path, body=None, auth=True, timeout=3):
        st = self.get_settings()
        headers = {"User-Agent": "OpenDeck"}
        if auth and st.get("token"):
            headers["Authorization"] = "Bearer " + st["token"]
        data = None
        if body is not None:
            data = json.dumps(body).encode()
            headers["Content-Type"] = "application/json"
        req = urllib.request.Request(self._base() + path, data=data, method=method, headers=headers)
        with urllib.request.urlopen(req, timeout=timeout) as r:
            raw = r.read()
            return json.loads(raw) if raw and r.headers.get("Content-Type", "").startswith("application/json") else None

    def authorize(self):
        """Demande l'accès : Pear affiche « Autoriser / Refuser » (sauf en mode « No authorization »)."""
        r = self._http("POST", "/auth/" + self.CLIENT_ID, auth=False, timeout=60)
        token = (r or {}).get("accessToken")
        if not token:
            raise RuntimeError("Pear a refusé l'accès")
        self.save_token(token)
        return True

    def call(self, method, path, body=None):
        try:
            return self._http(method, path, body)
        except urllib.error.HTTPError as e:
            if e.code in (401, 403):
                raise RuntimeError("Pear demande une autorisation : clique sur « Connecter » dans les réglages d'OpenDeck")
            raise RuntimeError("Pear : erreur %s" % e.code)
        except OSError as e:
            raise RuntimeError("Pear injoignable (lancé, avec l'extension API Server activée ?) : %s" % getattr(e, "reason", e))

    def _loop(self):
        while True:
            if not self.get_settings().get("enabled"):
                self.status = {"connected": False, "disabled": True}
                with self.lock:
                    self.info = {"available": False}
                time.sleep(3)
                continue
            try:
                song = self._http("GET", "/api/v1/song") or {}
                vol = self._http("GET", "/api/v1/volume") or {}
                try:
                    like = (self._http("GET", "/api/v1/like-state") or {}).get("state")
                except Exception:
                    like = None
                key = (song.get("videoId"), song.get("title"))
                if key != self._song_key:
                    self._song_key = key
                    art = None
                    if song.get("imageSrc"):
                        try:
                            with urllib.request.urlopen(urllib.request.Request(song["imageSrc"], headers={"User-Agent": "OpenDeck"}), timeout=5) as r:
                                art = r.read(3_000_000)
                        except Exception:
                            art = None
                    with self.lock:
                        self.art = art
                        self.art_rev += 1
                with self.lock:
                    self.info = {"available": bool(song.get("title")), "title": song.get("title", ""), "artist": song.get("artist", ""),
                                 "album": song.get("album") or "", "app": "YouTube Music", "playing": song.get("isPaused") is False,
                                 "art_rev": (100000 + self.art_rev) if self.art else 0,
                                 "position": round(song.get("elapsedSeconds") or 0), "duration": round(song.get("songDuration") or 0),
                                 "source": "pear"}
                self.status = {"connected": True, "liked": like == "LIKE", "disliked": like == "DISLIKE",
                               "volume": vol.get("state"), "muted": bool(vol.get("isMuted"))}
                self.error = None
                time.sleep(1)
            except urllib.error.HTTPError as e:
                self.status = {"connected": False}
                self.error = "autorisation nécessaire" if e.code in (401, 403) else "erreur %s" % e.code
                time.sleep(3)
            except Exception as e:
                self.status = {"connected": False}
                self.error = "Pear injoignable"
                with self.lock:
                    self.info = {"available": False}
                time.sleep(3)

    def get(self):
        with self.lock:
            return dict(self.info)

    def get_art(self):
        with self.lock:
            return self.art

    def action(self, a):
        op = a.get("op", "toggle_play")
        simple = {"toggle_play": "/api/v1/toggle-play", "next": "/api/v1/next", "prev": "/api/v1/previous",
                  "like": "/api/v1/like", "dislike": "/api/v1/dislike", "shuffle": "/api/v1/shuffle", "mute": "/api/v1/toggle-mute"}
        if op in simple:
            self.call("POST", simple[op])
        elif op == "repeat":
            self.call("POST", "/api/v1/switch-repeat", {"iteration": 1})
        elif op in ("vol_up", "vol_down", "vol_set"):
            cur = (self.call("GET", "/api/v1/volume") or {}).get("state", 50)
            step = float(a.get("step", 10))
            v = float(a.get("value", 50)) if op == "vol_set" else cur + (step if op == "vol_up" else -step)
            self.call("POST", "/api/v1/volume", {"volume": max(0, min(100, round(v)))})
        elif op in ("forward", "back"):
            self.call("POST", "/api/v1/go-forward" if op == "forward" else "/api/v1/go-back", {"seconds": int(a.get("seconds", 10))})
        else:
            raise ValueError("action Pear inconnue : %s" % op)


# ---------------------------------------------------------------------------------------------
# Sons (soundboard) et fenêtres
# ---------------------------------------------------------------------------------------------

class Sounds:
    def __init__(self):
        self.n = 0
        self.lock = threading.Lock()
        self.mci = ctypes.WinDLL("winmm").mciSendStringW if IS_WIN else None

    def _cmd(self, s):
        buf = ctypes.create_unicode_buffer(256)
        err = self.mci(s, buf, 255, 0)
        if err:
            err_buf = ctypes.create_unicode_buffer(256)
            ctypes.WinDLL("winmm").mciGetErrorStringW(err, err_buf, 255)
            raise RuntimeError(err_buf.value or "erreur audio %d" % err)
        return buf.value

    def play(self, path, volume=100):
        path = os.path.expandvars(path or "")
        if not os.path.isfile(path):
            raise RuntimeError("fichier son introuvable : %s" % path)
        with self.lock:
            self.n += 1
            alias = "od%d" % self.n
            self._cmd('open "%s" type mpegvideo alias %s' % (path, alias))
            try:
                self._cmd("setaudio %s volume to %d" % (alias, max(0, min(1000, int(volume) * 10))))
            except RuntimeError:
                pass
            self._cmd("play %s" % alias)
            # libère le son une fois terminé
            length = int(self._cmd("status %s length" % alias) or 0)
            threading.Timer(length / 1000 + 1, lambda: self._close(alias)).start()

    def _close(self, alias):
        with self.lock:
            try:
                self._cmd("close %s" % alias)
            except RuntimeError:
                pass

    def stop_all(self):
        with self.lock:
            try:
                self._cmd("close all")
            except RuntimeError:
                pass


def focus_window(exe=None, title=None):
    """Met au premier plan la fenêtre d'une application (par nom d'exe ou morceau de titre)."""
    import psutil
    user32 = ctypes.WinDLL("user32")
    found = []
    pids = None
    if exe:
        pids = {p.pid for p in psutil.process_iter(["name"]) if (p.info["name"] or "").lower() == exe.lower()}

    @ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
    def cb(hwnd, _):
        if not user32.IsWindowVisible(hwnd):
            return True
        n = user32.GetWindowTextLengthW(hwnd)
        if n == 0:
            return True
        buf = ctypes.create_unicode_buffer(n + 1)
        user32.GetWindowTextW(hwnd, buf, n + 1)
        pid = ctypes.c_ulong()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if (pids is not None and pid.value in pids) or (title and title.lower() in buf.value.lower()):
            found.append(hwnd)
            return False
        return True

    user32.EnumWindows(cb, 0)
    if not found:
        return False
    h = found[0]
    if user32.IsIconic(h):
        user32.ShowWindow(h, 9)                    # SW_RESTORE
    # astuce Windows : une touche Alt « débloque » SetForegroundWindow depuis un processus en arrière-plan
    user32.keybd_event(0x12, 0, 0, 0)
    user32.keybd_event(0x12, 0, 2, 0)
    user32.SetForegroundWindow(h)
    return True


def http_request(method, url, body="", headers=None):
    data = body.encode("utf-8") if body else None
    req = urllib.request.Request(url, data=data, method=(method or "GET").upper(),
                                 headers=dict({"User-Agent": "OpenDeck"}, **(headers or {})))
    if data and "Content-Type" not in req.headers:
        req.add_header("Content-Type", "application/json" if body.strip().startswith(("{", "[")) else "text/plain")
    with urllib.request.urlopen(req, timeout=8) as r:
        return r.status
