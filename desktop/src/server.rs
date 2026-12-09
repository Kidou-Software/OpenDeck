//! Serveur HTTP (pupitre, éditeur, API, flux en direct), découverte réseau (UDP) et liaison USB (adb reverse).

use crate::config::{self, HTTP_PORT, UDP_PORT, VERSION};
use crate::{actions, net, stats, updater, win};
use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit};
use axum::http::{header, HeaderMap, Method, StatusCode, Uri};
use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Response};
use axum::Router;
use include_dir::{include_dir, Dir};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::net::SocketAddr;
use std::os::windows::process::CommandExt;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

static WEB: Dir = include_dir!("$CARGO_MANIFEST_DIR/../pc/web");
static TOGGLES: LazyLock<Mutex<HashMap<(usize, usize), bool>>> = LazyLock::new(Default::default);

// ---------------------------------------------------------------------------------------------
// État en direct
// ---------------------------------------------------------------------------------------------

fn pear_on() -> bool {
    config::settings()["pear"]["enabled"].as_bool().unwrap_or(false)
}

/// Ce que la tablette affiche en direct : infos du PC, morceau en cours, volume, OBS, boutons à deux états.
fn live_state() -> Value {
    let toggles: serde_json::Map<String, Value> =
        TOGGLES.lock().unwrap().iter().filter(|(_, v)| **v).map(|((p, i), _)| (format!("{p}:{i}"), json!(true))).collect();
    let mut d = json!({"stats": stats::STATS.lock().unwrap().clone(), "revision": config::revision(), "toggles": toggles});
    let pear = pear_on();
    let pm = if pear { net::PEAR.lock().unwrap().info.clone() } else { json!({"available": false}) };
    if pm["available"] == true {
        d["media"] = pm; // Pear joue : ses infos sont plus riches
    } else {
        let m = win::MEDIA.lock().unwrap();
        if m.ok {
            d["media"] = m.info.clone();
        }
    }
    if pear {
        d["pear"] = net::PEAR.lock().unwrap().status.clone();
    }
    if let Some(v) = stats::VOLUME.lock().unwrap().clone() {
        d["volume"] = v;
    }
    if config::settings()["obs"]["enabled"] == true {
        d["obs"] = net::OBS.lock().unwrap().status.clone();
    }
    d
}

// ---------------------------------------------------------------------------------------------
// Réponses
// ---------------------------------------------------------------------------------------------

fn send_json(status: u16, v: Value) -> Response {
    (StatusCode::from_u16(status).unwrap_or(StatusCode::OK), [(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-store")], v.to_string())
        .into_response()
}
fn ok() -> Response {
    send_json(200, json!({"ok": true}))
}
fn err(status: u16, e: impl ToString) -> Response {
    send_json(status, json!({"ok": false, "error": e.to_string()}))
}
fn status(code: u16, msg: &str) -> Response {
    (StatusCode::from_u16(code).unwrap(), msg.to_string()).into_response()
}
fn deny() -> Response {
    err(401, "non autorisé")
}

fn mime(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

fn send_file(name: &str) -> Response {
    match WEB.get_file(name) {
        Some(f) if !name.contains("..") => {
            ([(header::CONTENT_TYPE, mime(name)), (header::CACHE_CONTROL, "no-cache")], f.contents()).into_response()
        }
        _ => status(404, "Not Found"),
    }
}

fn image(art: Vec<u8>) -> Response {
    let ct = if art.starts_with(b"\x89PNG") { "image/png" } else { "image/jpeg" };
    ([(header::CONTENT_TYPE, ct), (header::CACHE_CONTROL, "max-age=3600")], art).into_response()
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(f).await.expect("tâche interrompue")
}

// ---------------------------------------------------------------------------------------------
// Routes
// ---------------------------------------------------------------------------------------------

async fn handle(ConnectInfo(addr): ConnectInfo<SocketAddr>, method: Method, uri: Uri, headers: HeaderMap, body: Bytes) -> Response {
    let local = addr.ip().is_loopback();
    let path = uri.path().to_string();
    let mut tok = headers.get("x-opendeck-token").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    if tok.is_empty() {
        if let Some(q) = uri.query() {
            tok = q.split('&').find_map(|p| p.strip_prefix("token=")).unwrap_or("").to_string();
        }
    }
    let authorized = local || config::has_token(&tok);
    if method == Method::GET {
        get(&path, local, authorized, &headers).await
    } else if method == Method::POST {
        let body: Value = if body.is_empty() {
            json!({})
        } else {
            match serde_json::from_slice(&body) {
                Ok(v) => v,
                Err(e) => return err(400, e),
            }
        };
        post(&path, local, authorized, body).await
    } else {
        status(405, "Method Not Allowed")
    }
}

async fn get(p: &str, local: bool, authorized: bool, headers: &HeaderMap) -> Response {
    match p {
        "/" => {
            let android = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("").contains("Android");
            let to = if local && !android { "/editor" } else { "/deck" };
            (StatusCode::FOUND, [(header::LOCATION, to)]).into_response()
        }
        "/deck" => send_file("deck.html"),
        "/editor" if local => send_file("editor.html"),
        "/editor" => status(403, "Éditeur accessible seulement depuis le PC"),
        _ if p.starts_with("/static/") => send_file(&p["/static/".len()..]),
        "/api/ping" => send_json(200, json!({"app": "opendeck", "version": VERSION, "host": config::host(), "id": config::device_id(), "auth": authorized})),
        _ if p.starts_with("/api/") && !authorized && !matches!(p, "/api/settings" | "/api/update" | "/api/info") => deny(),
        "/api/config" => send_json(200, config::public()),
        "/api/stats" => send_json(200, stats::STATS.lock().unwrap().clone()),
        "/api/events" => events(),
        "/api/media/art" => {
            let art = if pear_on() && net::PEAR.lock().unwrap().info["available"] == true {
                net::PEAR.lock().unwrap().art.clone()
            } else {
                win::MEDIA.lock().unwrap().art.clone()
            };
            art.map(image).unwrap_or_else(|| status(404, "Not Found"))
        }
        "/api/app" => {
            let (code, name, path) = updater::app_info();
            send_json(200, json!({"versionCode": code, "versionName": name, "url": path.map(|_| "/api/app/apk")}))
        }
        "/api/app/apk" => match updater::app_info().2.and_then(|p| std::fs::read(p).ok()) {
            Some(b) => ([(header::CONTENT_TYPE, "application/vnd.android.package-archive")], b).into_response(),
            None => status(404, "Not Found"),
        },
        _ if !local => status(404, "Not Found"),
        // ---- réservé à l'éditeur (ce PC) ----
        "/api/settings" => {
            let mut s = config::settings();
            s["pear"]["token"] = json!(!s["pear"]["token"].as_str().unwrap_or("").is_empty());
            let (o, pe) = (net::OBS.lock().unwrap(), net::PEAR.lock().unwrap());
            s["obs_status"] = o.status.clone();
            s["obs_error"] = json!(o.error);
            s["pear_status"] = pe.status.clone();
            s["pear_error"] = json!(pe.error);
            s["integrations"] = json!({"media": win::MEDIA.lock().unwrap().ok, "audio": stats::VOLUME.lock().unwrap().is_some(), "obs": true});
            send_json(200, s)
        }
        "/api/audio/apps" => send_json(200, json!({"apps": blocking(win::apps).await})),
        "/api/obs/scenes" | "/api/obs/inputs" => {
            let what = if p.ends_with("scenes") { "scenes" } else { "inputs" };
            match blocking(move || net::obs_list(what)).await {
                Ok(items) => send_json(200, json!({"ok": true, "items": items})),
                Err(e) => send_json(200, json!({"ok": false, "error": e})),
            }
        }
        "/api/update" => send_json(200, updater::get_info()),
        "/api/info" => send_json(200, json!({"pin": *config::PIN, "ips": local_ips(), "port": HTTP_PORT, "paired": config::token_count(),
                                             "config_file": config::config_file(), "version": VERSION})),
        _ => status(404, "Not Found"),
    }
}

async fn post(p: &str, local: bool, authorized: bool, body: Value) -> Response {
    match p {
        "/api/pair" => {
            let pin = match &body["pin"] {
                Value::String(s) => s.trim().to_string(),
                Value::Number(n) => n.to_string(),
                _ => String::new(),
            };
            if pin == *config::PIN {
                return send_json(200, json!({"ok": true, "token": config::add_token()}));
            }
            tokio::time::sleep(Duration::from_secs(1)).await; // freine les essais au hasard
            err(403, "code incorrect")
        }
        "/api/press" => {
            if !authorized {
                return deny();
            }
            let (pi, bi) = (body["page"].as_u64().unwrap_or(0) as usize, body["index"].as_u64().unwrap_or(0) as usize);
            let Some(btn) = config::button(pi, bi) else { return err(500, "bouton vide") };
            if btn["toggle"] == true {
                let on = *TOGGLES.lock().unwrap().get(&(pi, bi)).unwrap_or(&false);
                let a = if on && btn["action2"].is_object() { btn["action2"].clone() } else { btn["action"].clone() };
                return match blocking(move || actions::run_action(&a, 0)).await {
                    Ok(()) => {
                        TOGGLES.lock().unwrap().insert((pi, bi), !on);
                        send_json(200, json!({"ok": true, "state": !on}))
                    }
                    Err(e) => err(500, e),
                };
            }
            let a = btn["action"].clone();
            match blocking(move || actions::run_action(&a, 0)).await {
                Ok(()) => ok(),
                Err(e) => err(500, e),
            }
        }
        _ if !local => status(403, "Forbidden"),
        "/api/test" => {
            let a = body["action"].clone();
            match blocking(move || actions::run_action(&a, 0)).await {
                Ok(()) => ok(),
                Err(e) => err(500, e),
            }
        }
        "/api/config" => match config::update(&body) {
            Ok(rev) => send_json(200, json!({"ok": true, "revision": rev})),
            Err(e) => err(400, e),
        },
        "/api/unpair" => {
            config::clear_tokens();
            ok()
        }
        "/api/settings" => {
            config::set_settings(&body);
            blocking(net::obs_reset).await; // reconnexion avec les nouveaux réglages
            ok()
        }
        "/api/pear/connect" => match blocking(net::pear_authorize).await {
            Ok(()) => ok(),
            Err(e) => send_json(200, json!({"ok": false, "error": format!("Pear injoignable ou accès refusé ({e})")})),
        },
        "/api/show" => {
            crate::show_window();
            ok()
        }
        "/api/update/check" => {
            blocking(updater::check).await;
            send_json(200, updater::get_info())
        }
        "/api/update/install" => match blocking(updater::install).await {
            Ok(()) => ok(),
            Err(e) => {
                updater::INSTALLING.store(false, std::sync::atomic::Ordering::Relaxed);
                err(500, e)
            }
        },
        _ => status(404, "Not Found"),
    }
}

/// Flux Server-Sent Events : état en direct chaque seconde.
fn events() -> Response {
    let stream = futures_util::stream::unfold(true, |first| async move {
        if !first {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        Some((Ok::<_, Infallible>(Event::default().data(live_state().to_string())), false))
    });
    let mut r = Sse::new(stream).into_response();
    r.headers_mut().insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    r
}

// ---------------------------------------------------------------------------------------------
// Découverte réseau et USB
// ---------------------------------------------------------------------------------------------

pub fn local_ips() -> Vec<String> {
    let mut ips = vec![];
    let Ok(nets) = sysinfo::Networks::new_with_refreshed_list() else { return ips };
    let mut found: Vec<(bool, String)> = vec![];
    for (name, n) in nets.iter() {
        // cartes virtuelles (VirtualBox, Hyper-V, VMware, WSL) en dernier : la tablette ne les voit pas
        let low = name.to_string_lossy().to_lowercase();
        let virt = ["virtualbox", "vethernet", "vmware", "wsl", "hyper-v", "loopback"].iter().any(|k| low.contains(k));
        for ip in n.ip_networks() {
            if let std::net::IpAddr::V4(v4) = ip.addr {
                let virt = virt || v4.octets()[..3] == [192, 168, 56];
                if !v4.is_loopback() && !v4.is_link_local() && !found.iter().any(|(_, x)| *x == v4.to_string()) {
                    found.push((virt, v4.to_string()));
                }
            }
        }
    }
    found.sort_by_key(|(v, _)| *v);
    ips.extend(found.into_iter().map(|(_, ip)| ip));
    ips
}

fn discovery_loop() {
    let Ok(s) = std::net::UdpSocket::bind(("0.0.0.0", UDP_PORT)) else { return };
    let mut buf = [0u8; 256];
    loop {
        match s.recv_from(&mut buf) {
            Ok((n, addr)) => {
                if buf[..n].trim_ascii() == b"OPENDECK?" {
                    let r = json!({"app": "opendeck", "host": config::host(), "id": config::device_id(), "port": HTTP_PORT});
                    let _ = s.send_to(r.to_string().as_bytes(), addr);
                }
            }
            Err(_) => std::thread::sleep(Duration::from_secs(1)),
        }
    }
}

/// Pour les tablettes branchées en USB avec le débogage activé : rend le PC joignable en 127.0.0.1.
fn adb_loop() {
    let Some(adb) = std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("adb.exe")).find(|p| p.is_file()))
    else {
        return;
    };
    let run = |args: &[&str]| -> Option<(bool, String)> {
        let o = std::process::Command::new(&adb).args(args).creation_flags(0x0800_0000).output().ok()?;
        Some((o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned()))
    };
    let want = format!("tcp:{HTTP_PORT}");
    loop {
        if let Some((_, out)) = run(&["devices"]) {
            let serials: HashSet<String> = out
                .lines()
                .skip(1)
                .filter(|l| l.trim().ends_with("device"))
                .filter_map(|l| l.split_whitespace().next().map(String::from))
                .collect();
            for sn in &serials {
                // la liaison saute quand la tablette redémarre ou que le serveur adb est relancé : on la vérifie à chaque tour
                if run(&["-s", sn, "reverse", "--list"]).is_some_and(|(_, l)| l.contains(&want)) {
                    continue;
                }
                let _ = run(&["-s", sn, "reverse", &want, &want]);
            }
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}

/// Démarre le serveur et les intégrations en arrière-plan.
pub fn start(listener: std::net::TcpListener) {
    config::init();
    stats::start();
    updater::start();
    win::media_start();
    net::obs_start();
    net::pear_start();
    std::thread::spawn(discovery_loop);
    std::thread::spawn(adb_loop);
    tauri::async_runtime::spawn(async move {
        listener.set_nonblocking(true).ok();
        let l = tokio::net::TcpListener::from_std(listener).expect("port HTTP");
        let app = Router::new().fallback(handle).layer(DefaultBodyLimit::max(5_000_000));
        let _ = axum::serve(l, app.into_make_service_with_connect_info::<SocketAddr>()).await;
    });
}
