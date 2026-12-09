//! Configuration (boutons, pages, réglages, jetons d'appairage) : %APPDATA%\OpenDeck\config.json

use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const UPDATE_REPO: &str = "Kidou-Software/OpenDeck";
pub const HTTP_PORT: u16 = 8765;
pub const UDP_PORT: u16 = 8766;

pub fn app_dir() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("OpenDeck")
}
pub fn config_file() -> PathBuf {
    app_dir().join("config.json")
}
pub fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default()
}
pub fn host() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into())
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    for x in b.iter_mut() {
        *x = rand::random();
    }
    b
}

pub static PIN: LazyLock<String> = LazyLock::new(|| {
    let n = u32::from_le_bytes(random_bytes::<4>()) % 1_000_000;
    format!("{n:06}")
});

// ---- petits utilitaires de lecture JSON (les actions viennent de l'éditeur, champs parfois en texte) ----
pub fn vs(v: &Value, k: &str, d: &str) -> String {
    match v.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => d.to_string(),
    }
}
pub fn vf(v: &Value, k: &str, d: f64) -> f64 {
    match v.get(k) {
        Some(Value::Number(n)) => n.as_f64().filter(|x| *x != 0.0).unwrap_or(d),
        Some(Value::String(s)) => s.trim().parse().ok().filter(|x: &f64| *x != 0.0).unwrap_or(d),
        _ => d,
    }
}
/// Comme vf, mais 0 est une valeur valable (volume à 0 %).
pub fn vf0(v: &Value, k: &str, d: f64) -> f64 {
    match v.get(k) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(d),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(d),
        _ => d,
    }
}
pub fn vb(v: &Value, k: &str) -> bool {
    match v.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        Some(Value::String(s)) => !s.is_empty(),
        _ => false,
    }
}

fn b(label: &str, icon: &str, color: &str, action: Value) -> Value {
    json!({"label": label, "icon": icon, "color": color, "action": action})
}
fn with(mut v: Value, k: &str, x: Value) -> Value {
    v[k] = x;
    v
}

fn default_config() -> Value {
    let mut sys = vec![
        b("Retour", "⬅️", "#2b3a55", json!({"type": "page", "page": 0})),
        b("Verrouiller", "🔒", "#553a2f", json!({"type": "system", "op": "lock"})),
        with(b("Veille", "🌙", "#553a2f", json!({"type": "system", "op": "sleep"})), "confirm", json!(true)),
        with(b("Redémarrer", "🔄", "#5a2b2b", json!({"type": "system", "op": "restart"})), "confirm", json!(true)),
        with(b("Éteindre", "🔌", "#6b2222", json!({"type": "system", "op": "shutdown"})), "confirm", json!(true)),
        b("Bloc-notes", "📝", "#3a2f55", json!({"type": "launch", "path": "notepad.exe", "args": ""})),
        b("Calculatrice", "🔢", "#3a2f55", json!({"type": "launch", "path": "calc.exe", "args": ""})),
        with(b("Réseau", "📶", "#1f2a33", json!({"type": "none"})), "live", json!("net")),
        with(b("Disque C:", "🗄️", "#1f2a33", json!({"type": "none"})), "live", json!("disk")),
        with(b("Heure", "🕒", "#1f2a33", json!({"type": "none"})), "live", json!("time")),
    ];
    sys.resize(15, Value::Null);
    json!({
        "version": 1, "cols": 5, "rows": 3, "tokens": [],
        "pages": [
            {"name": "Accueil", "buttons": [
                b("Lecture / Pause", "⏯️", "#2b3a55", json!({"type": "media", "key": "play_pause"})),
                b("Précédent", "⏮️", "#2b3a55", json!({"type": "media", "key": "prev"})),
                b("Suivant", "⏭️", "#2b3a55", json!({"type": "media", "key": "next"})),
                b("Volume −", "🔉", "#24404a", json!({"type": "media", "key": "vol_down"})),
                b("Volume +", "🔊", "#24404a", json!({"type": "media", "key": "vol_up"})),
                b("Muet", "🔇", "#24404a", json!({"type": "media", "key": "mute"})),
                b("Navigateur", "🌐", "#3a2f55", json!({"type": "url", "url": "https://www.google.com"})),
                b("Explorateur", "📁", "#3a2f55", json!({"type": "hotkey", "keys": "win+e"})),
                b("Gestionnaire des tâches", "📊", "#3a2f55", json!({"type": "hotkey", "keys": "ctrl+shift+esc"})),
                b("Capture d'écran", "📸", "#3a2f55", json!({"type": "hotkey", "keys": "win+shift+s"})),
                with(b("Processeur", "📈", "#1f2a33", json!({"type": "none"})), "live", json!("cpu")),
                with(b("Mémoire", "💾", "#1f2a33", json!({"type": "none"})), "live", json!("ram")),
                b("Bureau", "🖥️", "#3a2f55", json!({"type": "hotkey", "keys": "win+d"})),
                b("Système", "⚙️", "#553a2f", json!({"type": "page", "page": 1})),
                Value::Null
            ]},
            {"name": "Système", "buttons": sys}
        ]
    })
}

struct State {
    data: Value,
    revision: u64,
}

static CFG: LazyLock<Mutex<State>> = LazyLock::new(|| {
    let _ = std::fs::create_dir_all(app_dir());
    let mut st = State { data: Value::Null, revision: 0 };
    match std::fs::read(config_file()).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
        Some(v) if v.is_object() => st.data = v,
        _ => {
            st.data = default_config();
            save(&mut st);
        }
    }
    if st.data.get("device_id").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
        st.data["device_id"] = json!(hex(&random_bytes::<8>()));
        save(&mut st);
    }
    Mutex::new(st)
});

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn save(st: &mut State) {
    let tmp = config_file().with_extension("json.tmp");
    if let Ok(s) = serde_json::to_string_pretty(&st.data) {
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, config_file());
        }
    }
    st.revision += 1;
}

pub fn init() {
    LazyLock::force(&CFG);
}
pub fn device_id() -> String {
    CFG.lock().unwrap().data["device_id"].as_str().unwrap_or("").to_string()
}
pub fn revision() -> u64 {
    CFG.lock().unwrap().revision
}

/// Configuration envoyée aux pupitres : sans jetons, réglages (mot de passe OBS…) ni identifiant.
pub fn public() -> Value {
    let st = CFG.lock().unwrap();
    let mut m: Map<String, Value> = st.data.as_object().cloned().unwrap_or_default();
    for k in ["tokens", "settings", "device_id"] {
        m.remove(k);
    }
    m.insert("revision".into(), json!(st.revision));
    Value::Object(m)
}

fn settings_of(data: &Value) -> Value {
    let mut s = data.get("settings").filter(|v| v.is_object()).cloned().unwrap_or(json!({}));
    if s.get("obs").is_none() {
        s["obs"] = json!({"enabled": false, "host": "127.0.0.1", "port": 4455, "password": ""});
    }
    if s.get("pear").is_none() {
        s["pear"] = json!({"enabled": false, "host": "127.0.0.1", "port": 26538, "token": ""});
    }
    s
}
pub fn settings() -> Value {
    settings_of(&CFG.lock().unwrap().data)
}

pub fn set_pear_token(token: &str) {
    let mut st = CFG.lock().unwrap();
    let mut s = settings_of(&st.data);
    s["pear"]["token"] = json!(token);
    st.data["settings"] = s;
    save(&mut st);
}

fn clip(s: String, n: usize) -> String {
    s.chars().take(n).collect()
}

pub fn set_settings(new: &Value) {
    let mut st = CFG.lock().unwrap();
    let mut cur = settings_of(&st.data);
    if let Some(obs) = new.get("obs").filter(|v| v.is_object()) {
        cur["obs"] = json!({
            "enabled": vb(obs, "enabled"),
            "host": clip(vs(obs, "host", "").trim().to_string(), 100),
            "port": vf(obs, "port", 4455.0) as i64,
            "password": clip(vs(obs, "password", ""), 200),
        });
        if cur["obs"]["host"].as_str() == Some("") {
            cur["obs"]["host"] = json!("127.0.0.1");
        }
    }
    if let Some(pear) = new.get("pear").filter(|v| v.is_object()) {
        let old = cur["pear"].clone();
        let host = vs(pear, "host", "");
        let port = vf(pear, "port", 26538.0) as i64;
        let same = Some(host.as_str()) == old["host"].as_str() && Some(port) == old["port"].as_i64();
        cur["pear"] = json!({
            "enabled": vb(pear, "enabled"),
            "host": if host.is_empty() { "127.0.0.1".to_string() } else { clip(host, 100) },
            "port": port,
            "token": if same { old["token"].clone() } else { json!("") },
        });
    }
    st.data["settings"] = cur;
    save(&mut st);
}

pub fn update(new: &Value) -> Result<u64, String> {
    let cols = (vf(new, "cols", 5.0) as i64).clamp(2, 8) as usize;
    let rows = (vf(new, "rows", 3.0) as i64).clamp(1, 6) as usize;
    let pages = new.get("pages").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if pages.is_empty() {
        return Err("au moins une page est nécessaire".into());
    }
    let mut clean = vec![];
    for p in pages.iter().take(20) {
        let mut btns: Vec<Value> = p.get("buttons").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        btns.truncate(cols * rows);
        btns.resize(cols * rows, Value::Null);
        clean.push(json!({"name": clip(vs(p, "name", "Page"), 40), "buttons": btns}));
    }
    let mut theme = Map::new();
    if let Some(t) = new.get("theme").and_then(|v| v.as_object()) {
        for (k, v) in t {
            let ok = match v {
                Value::String(s) => s.chars().count() < 40,
                Value::Number(_) | Value::Bool(_) => true,
                _ => false,
            };
            if ok {
                theme.insert(k.clone(), v.clone());
            }
        }
    }
    let mut st = CFG.lock().unwrap();
    st.data["cols"] = json!(cols);
    st.data["rows"] = json!(rows);
    st.data["pages"] = json!(clean);
    st.data["theme"] = Value::Object(theme);
    save(&mut st);
    Ok(st.revision)
}

pub fn add_token() -> String {
    use base64::Engine;
    let tok = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random_bytes::<24>());
    let mut st = CFG.lock().unwrap();
    if !st.data["tokens"].is_array() {
        st.data["tokens"] = json!([]);
    }
    st.data["tokens"].as_array_mut().unwrap().push(json!(tok));
    save(&mut st);
    tok
}
pub fn has_token(tok: &str) -> bool {
    !tok.is_empty()
        && CFG.lock().unwrap().data["tokens"].as_array().is_some_and(|a| a.iter().any(|t| t.as_str() == Some(tok)))
}
pub fn token_count() -> usize {
    CFG.lock().unwrap().data["tokens"].as_array().map_or(0, |a| a.len())
}
pub fn clear_tokens() {
    let mut st = CFG.lock().unwrap();
    st.data["tokens"] = json!([]);
    save(&mut st);
}

/// Le bouton (page, index), s'il existe.
pub fn button(page: usize, index: usize) -> Option<Value> {
    let st = CFG.lock().unwrap();
    st.data["pages"].get(page)?["buttons"].get(index).filter(|v| v.is_object()).cloned()
}
