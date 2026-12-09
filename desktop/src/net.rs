//! OBS Studio (obs-websocket v5), Pear Desktop (YouTube Music, extension « API Server ») et requêtes HTTP.

use crate::config::{self, vf, vs};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::thread;
use std::time::Duration;
use tungstenite::{Message, WebSocket};

// =============================================================================================
// OBS
// =============================================================================================

pub struct ObsState {
    pub status: Value,
    pub error: Option<String>,
}
pub static OBS: LazyLock<Mutex<ObsState>> =
    LazyLock::new(|| Mutex::new(ObsState { status: json!({"connected": false}), error: None }));
static OBS_WS: Mutex<Option<WebSocket<TcpStream>>> = Mutex::new(None);
static OBS_ID: AtomicU64 = AtomicU64::new(0);

fn sha_b64(s: &str) -> String {
    B64.encode(Sha256::digest(s.as_bytes()))
}

fn ws_read(ws: &mut WebSocket<TcpStream>) -> Result<Value, String> {
    loop {
        match ws.read().map_err(|e| e.to_string())? {
            Message::Text(t) => return serde_json::from_str(&t).map_err(|e| e.to_string()),
            Message::Close(_) => return Err("connexion fermée".into()),
            _ => continue,
        }
    }
}

fn obs_connect() -> Result<WebSocket<TcpStream>, String> {
    let st = config::settings()["obs"].clone();
    let host = Some(vs(&st, "host", "127.0.0.1")).filter(|h| !h.is_empty()).unwrap_or("127.0.0.1".into());
    let port = vf(&st, "port", 4455.0) as u16;
    let addr = (host.as_str(), port).to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("adresse OBS invalide")?;
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).map_err(|e| e.to_string())?;
    tcp.set_read_timeout(Some(Duration::from_secs(3))).ok();
    tcp.set_write_timeout(Some(Duration::from_secs(3))).ok();
    let (mut ws, _) = tungstenite::client(format!("ws://{host}:{port}"), tcp).map_err(|e| e.to_string())?;
    let hello = ws_read(&mut ws)?["d"].clone();
    let mut ident = json!({"rpcVersion": 1, "eventSubscriptions": 0});
    if let Some(auth) = hello.get("authentication").filter(|a| a.is_object()) {
        let secret = sha_b64(&(vs(&st, "password", "") + auth["salt"].as_str().unwrap_or("")));
        ident["authentication"] = json!(sha_b64(&(secret + auth["challenge"].as_str().unwrap_or(""))));
    }
    ws.send(Message::Text(json!({"op": 1, "d": ident}).to_string().into())).map_err(|e| e.to_string())?;
    if ws_read(&mut ws)?["op"].as_i64() != Some(2) {
        let _ = ws.close(None);
        return Err("authentification OBS refusée (mot de passe ?)".into());
    }
    Ok(ws)
}

pub fn obs_request(rtype: &str, data: Value) -> Result<Value, String> {
    let mut guard = OBS_WS.lock().unwrap();
    if guard.is_none() {
        *guard = Some(obs_connect()?);
    }
    let ws = guard.as_mut().unwrap();
    let rid = (OBS_ID.fetch_add(1, Ordering::Relaxed) + 1).to_string();
    let r = (|| -> Result<Value, String> {
        let msg = json!({"op": 6, "d": {"requestType": rtype, "requestId": rid, "requestData": data}});
        ws.send(Message::Text(msg.to_string().into())).map_err(|e| e.to_string())?;
        loop {
            let m = ws_read(ws)?;
            if m["op"].as_i64() == Some(7) && m["d"]["requestId"].as_str() == Some(rid.as_str()) {
                return Ok(m);
            }
        }
    })();
    match r {
        Ok(m) => {
            let st = &m["d"]["requestStatus"];
            if st["result"].as_bool() != Some(true) {
                return Err(st["comment"].as_str().map(String::from).unwrap_or_else(|| format!("erreur OBS {}", st["code"])));
            }
            Ok(m["d"].get("responseData").cloned().filter(|v| !v.is_null()).unwrap_or(json!({})))
        }
        Err(e) => {
            *guard = None;
            Err(format!("OBS injoignable : {e}"))
        }
    }
}

pub fn obs_reset() {
    *OBS_WS.lock().unwrap() = None;
}

pub fn obs_start() {
    thread::spawn(|| loop {
        if !config::settings()["obs"]["enabled"].as_bool().unwrap_or(false) {
            OBS.lock().unwrap().status = json!({"connected": false, "disabled": true});
            thread::sleep(Duration::from_secs(3));
            continue;
        }
        let r = (|| -> Result<Value, String> {
            let stream = obs_request("GetStreamStatus", json!({}))?;
            let rec = obs_request("GetRecordStatus", json!({}))?;
            let scene = obs_request("GetCurrentProgramScene", json!({}))?;
            let name = scene["currentProgramSceneName"].as_str().or(scene["sceneName"].as_str()).unwrap_or("");
            let tc: String = stream["outputTimecode"].as_str().unwrap_or("").chars().take(8).collect();
            Ok(json!({"connected": true, "streaming": stream["outputActive"].as_bool().unwrap_or(false),
                      "recording": rec["outputActive"].as_bool().unwrap_or(false), "paused": rec["outputPaused"].as_bool().unwrap_or(false),
                      "scene": name, "stream_time": tc}))
        })();
        match r {
            Ok(s) => *OBS.lock().unwrap() = ObsState { status: s, error: None },
            Err(e) => {
                *OBS.lock().unwrap() = ObsState { status: json!({"connected": false}), error: Some(e.chars().take(160).collect()) };
                thread::sleep(Duration::from_secs(3));
            }
        }
        thread::sleep(Duration::from_millis(1500));
    });
}

pub fn obs_list(what: &str) -> Result<Vec<String>, String> {
    Ok(if what == "scenes" {
        let r = obs_request("GetSceneList", json!({}))?;
        r["scenes"].as_array().map(|a| a.iter().rev().filter_map(|s| s["sceneName"].as_str().map(String::from)).collect()).unwrap_or_default()
    } else {
        let r = obs_request("GetInputList", json!({}))?;
        r["inputs"].as_array().map(|a| a.iter().filter_map(|s| s["inputName"].as_str().map(String::from)).collect()).unwrap_or_default()
    })
}

pub fn obs_action(a: &Value) -> Result<(), String> {
    let op = vs(a, "op", "");
    let (rt, data) = match op.as_str() {
        "stream_toggle" => ("ToggleStream", json!({})),
        "record_toggle" => ("ToggleRecord", json!({})),
        "record_pause" => ("ToggleRecordPause", json!({})),
        "scene" => ("SetCurrentProgramScene", json!({"sceneName": vs(a, "scene", "")})),
        "mute_toggle" => ("ToggleInputMute", json!({"inputName": vs(a, "source", "")})),
        "replay_save" => ("SaveReplayBuffer", json!({})),
        "virtualcam_toggle" => ("ToggleVirtualCam", json!({})),
        _ => return Err(format!("action OBS inconnue : {op}")),
    };
    obs_request(rt, data).map(|_| ())
}

// =============================================================================================
// Pear Desktop — https://github.com/pear-devs/pear-desktop · port 26538 par défaut
// =============================================================================================

pub struct PearState {
    pub status: Value,
    pub error: Option<String>,
    pub info: Value,
    pub art: Option<Vec<u8>>,
    art_rev: u64,
    song_key: (String, String),
}
pub static PEAR: LazyLock<Mutex<PearState>> = LazyLock::new(|| {
    Mutex::new(PearState {
        status: json!({"connected": false}),
        error: None,
        info: json!({"available": false}),
        art: None,
        art_rev: 0,
        song_key: Default::default(),
    })
});

enum PearErr {
    Status(u16),
    Net(String),
}

fn pear_http(method: &str, path: &str, body: Option<Value>, auth: bool, timeout: u64) -> Result<Option<Value>, PearErr> {
    let st = config::settings()["pear"].clone();
    let host = Some(vs(&st, "host", "127.0.0.1")).filter(|h| !h.is_empty()).unwrap_or("127.0.0.1".into());
    let url = format!("http://{host}:{}{path}", vf(&st, "port", 26538.0) as u16);
    let mut req = ureq::request(method, &url).timeout(Duration::from_secs(timeout)).set("User-Agent", "OpenDeck");
    let tok = vs(&st, "token", "");
    if auth && !tok.is_empty() {
        req = req.set("Authorization", &format!("Bearer {tok}"));
    }
    let r = match body {
        Some(b) => req.send_json(b),
        None => req.call(),
    };
    match r {
        Ok(resp) => {
            if resp.content_type().starts_with("application/json") {
                Ok(resp.into_json::<Value>().ok())
            } else {
                Ok(None)
            }
        }
        Err(ureq::Error::Status(code, _)) => Err(PearErr::Status(code)),
        Err(e) => Err(PearErr::Net(e.to_string())),
    }
}

/// Demande l'accès : Pear affiche « Autoriser / Refuser » (sauf en mode « No authorization »).
pub fn pear_authorize() -> Result<(), String> {
    let r = pear_http("POST", "/auth/OpenDeck", None, false, 60).map_err(|e| match e {
        PearErr::Status(c) => format!("erreur {c}"),
        PearErr::Net(s) => s,
    })?;
    let tok = r.as_ref().and_then(|v| v["accessToken"].as_str()).ok_or("Pear a refusé l'accès")?;
    config::set_pear_token(tok);
    Ok(())
}

fn pear_call(method: &str, path: &str, body: Option<Value>) -> Result<Option<Value>, String> {
    pear_http(method, path, body, true, 3).map_err(|e| match e {
        PearErr::Status(401 | 403) => "Pear demande une autorisation : clique sur « Connecter » dans les réglages d'OpenDeck".into(),
        PearErr::Status(c) => format!("Pear : erreur {c}"),
        PearErr::Net(s) => format!("Pear injoignable (lancé, avec l'extension API Server activée ?) : {s}"),
    })
}

pub fn pear_start() {
    thread::spawn(|| loop {
        if !config::settings()["pear"]["enabled"].as_bool().unwrap_or(false) {
            let mut p = PEAR.lock().unwrap();
            p.status = json!({"connected": false, "disabled": true});
            p.info = json!({"available": false});
            drop(p);
            thread::sleep(Duration::from_secs(3));
            continue;
        }
        let r = (|| -> Result<(), PearErr> {
            let song = pear_http("GET", "/api/v1/song", None, true, 3)?.unwrap_or(json!({}));
            let vol = pear_http("GET", "/api/v1/volume", None, true, 3)?.unwrap_or(json!({}));
            let like = pear_http("GET", "/api/v1/like-state", None, true, 3).ok().flatten().and_then(|v| v["state"].as_str().map(String::from));
            let key = (vs(&song, "videoId", ""), vs(&song, "title", ""));
            if PEAR.lock().unwrap().song_key != key {
                let mut art = None;
                if let Some(src) = song["imageSrc"].as_str().filter(|s| !s.is_empty()) {
                    if let Ok(resp) = ureq::get(src).timeout(Duration::from_secs(5)).set("User-Agent", "OpenDeck").call() {
                        let mut buf = vec![];
                        if resp.into_reader().take(3_000_000).read_to_end(&mut buf).is_ok() {
                            art = Some(buf);
                        }
                    }
                }
                let mut p = PEAR.lock().unwrap();
                p.song_key = key;
                p.art = art;
                p.art_rev += 1;
            }
            let mut p = PEAR.lock().unwrap();
            let rev = if p.art.is_some() { 100_000 + p.art_rev } else { 0 };
            p.info = json!({"available": !vs(&song, "title", "").is_empty(), "title": vs(&song, "title", ""),
                            "artist": vs(&song, "artist", ""), "album": vs(&song, "album", ""), "app": "YouTube Music",
                            "playing": song["isPaused"].as_bool() == Some(false), "art_rev": rev,
                            "position": song["elapsedSeconds"].as_f64().unwrap_or(0.0).round() as i64,
                            "duration": song["songDuration"].as_f64().unwrap_or(0.0).round() as i64, "source": "pear"});
            p.status = json!({"connected": true, "liked": like.as_deref() == Some("LIKE"), "disliked": like.as_deref() == Some("DISLIKE"),
                              "volume": vol.get("state").cloned().unwrap_or(Value::Null), "muted": vol["isMuted"].as_bool().unwrap_or(false)});
            p.error = None;
            Ok(())
        })();
        match r {
            Ok(()) => thread::sleep(Duration::from_secs(1)),
            Err(e) => {
                let mut p = PEAR.lock().unwrap();
                p.status = json!({"connected": false});
                match e {
                    PearErr::Status(c) => p.error = Some(if c == 401 || c == 403 { "autorisation nécessaire".into() } else { format!("erreur {c}") }),
                    PearErr::Net(_) => {
                        p.error = Some("Pear injoignable".into());
                        p.info = json!({"available": false});
                    }
                }
                drop(p);
                thread::sleep(Duration::from_secs(3));
            }
        }
    });
}

pub fn pear_action(a: &Value) -> Result<(), String> {
    let op = vs(a, "op", "toggle_play");
    let simple = match op.as_str() {
        "toggle_play" => Some("/api/v1/toggle-play"),
        "next" => Some("/api/v1/next"),
        "prev" => Some("/api/v1/previous"),
        "like" => Some("/api/v1/like"),
        "dislike" => Some("/api/v1/dislike"),
        "shuffle" => Some("/api/v1/shuffle"),
        "mute" => Some("/api/v1/toggle-mute"),
        _ => None,
    };
    if let Some(p) = simple {
        return pear_call("POST", p, None).map(|_| ());
    }
    match op.as_str() {
        "repeat" => pear_call("POST", "/api/v1/switch-repeat", Some(json!({"iteration": 1}))),
        "vol_up" | "vol_down" | "vol_set" => {
            let cur = pear_call("GET", "/api/v1/volume", None)?.and_then(|v| v["state"].as_f64()).unwrap_or(50.0);
            let step = vf(a, "step", 10.0);
            let v = match op.as_str() {
                "vol_set" => crate::config::vf0(a, "value", 50.0),
                "vol_up" => cur + step,
                _ => cur - step,
            };
            pear_call("POST", "/api/v1/volume", Some(json!({"volume": v.round().clamp(0.0, 100.0) as i64})))
        }
        "forward" | "back" => {
            let path = if op == "forward" { "/api/v1/go-forward" } else { "/api/v1/go-back" };
            pear_call("POST", path, Some(json!({"seconds": vf(a, "seconds", 10.0) as i64})))
        }
        _ => return Err(format!("action Pear inconnue : {op}")),
    }
    .map(|_| ())
}

// =============================================================================================
// Requête HTTP (webhooks, domotique…)
// =============================================================================================

pub fn http_request(method: &str, url: &str, body: &str) -> Result<(), String> {
    let method = if method.is_empty() { "GET".to_string() } else { method.to_uppercase() };
    let req = ureq::request(&method, url).timeout(Duration::from_secs(8)).set("User-Agent", "OpenDeck");
    let r = if body.is_empty() {
        req.call()
    } else {
        let t = body.trim_start();
        let ct = if t.starts_with('{') || t.starts_with('[') { "application/json" } else { "text/plain" };
        req.set("Content-Type", ct).send_string(body)
    };
    r.map(|_| ()).map_err(|e| e.to_string())
}
