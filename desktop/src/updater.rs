//! Mises à jour via GitHub Releases : installateur du PC + APK transmis aux tablettes.

use crate::config::{app_dir, exe_dir, UPDATE_REPO, VERSION};
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

struct Upd {
    info: Value,
    setup_url: Option<String>,
    apk_url: Option<String>,
}
static UPD: LazyLock<Mutex<Upd>> = LazyLock::new(|| {
    Mutex::new(Upd {
        info: json!({"current": VERSION, "latest": null, "available": false, "notes": "", "url": null, "checked": null,
                     "error": null, "frozen": !cfg!(debug_assertions), "repo": UPDATE_REPO}),
        setup_url: None,
        apk_url: None,
    })
});
pub static INSTALLING: AtomicBool = AtomicBool::new(false);

pub fn vtuple(v: &str) -> (u32, u32, u32) {
    let v = v.trim_start_matches(['v', 'V']).split('-').next().unwrap_or("");
    let p: Vec<u32> = v.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    (p.first().copied().unwrap_or(0), p.get(1).copied().unwrap_or(0), p.get(2).copied().unwrap_or(0))
}
pub fn vcode(v: &str) -> u32 {
    let (a, b, c) = vtuple(v);
    a * 10000 + b * 100 + c
}

fn get(url: &str, secs: u64) -> Result<ureq::Response, String> {
    ureq::get(url)
        .timeout(Duration::from_secs(secs))
        .set("User-Agent", "OpenDeck-updater")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())
}

fn download(url: &str, dest: &std::path::Path, secs: u64) -> Result<(), String> {
    let part = dest.with_extension("part");
    let mut f = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    std::io::copy(&mut get(url, secs)?.into_reader(), &mut f).map_err(|e| e.to_string())?;
    drop(f);
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

fn now() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

pub fn check() {
    let r = (|| -> Result<String, String> {
        let rel: Value = get(&format!("https://api.github.com/repos/{UPDATE_REPO}/releases/latest"), 20)?
            .into_json()
            .map_err(|e| e.to_string())?;
        let asset = |name: &str| {
            rel["assets"].as_array()?.iter().find(|a| a["name"] == name)?["browser_download_url"].as_str().map(String::from)
        };
        let tag = rel["tag_name"].as_str().unwrap_or("").to_string();
        let mut u = UPD.lock().unwrap();
        u.setup_url = asset("OpenDeck-Setup.exe");
        u.apk_url = asset("OpenDeck.apk");
        let notes: String = rel["body"].as_str().unwrap_or("").chars().take(4000).collect();
        let i = &mut u.info;
        i["latest"] = json!(tag.trim_start_matches(['v', 'V']));
        i["available"] = json!(vtuple(&tag) > vtuple(VERSION));
        i["notes"] = json!(notes);
        i["url"] = rel["html_url"].clone();
        i["checked"] = json!(now());
        i["error"] = Value::Null;
        Ok(tag)
    })();
    match r {
        Ok(tag) => {
            if let Err(e) = fetch_apk(&tag) {
                UPD.lock().unwrap().info["error"] = json!(format!("APK : {e}"));
            }
        }
        Err(e) => {
            let mut u = UPD.lock().unwrap();
            u.info["error"] = json!(e.chars().take(200).collect::<String>());
            u.info["checked"] = json!(now());
        }
    }
}

pub fn start() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(5));
        loop {
            check();
            std::thread::sleep(Duration::from_secs(6 * 3600));
        }
    });
}

pub fn get_info() -> Value {
    let mut d = UPD.lock().unwrap().info.clone();
    d["installing"] = json!(INSTALLING.load(Ordering::Relaxed));
    d
}

// ---- APK pour les tablettes ----

/// Garde en cache le dernier APK publié s'il est plus récent que celui fourni avec ce PC.
fn fetch_apk(tag: &str) -> Result<(), String> {
    let Some(url) = UPD.lock().unwrap().apk_url.clone() else { return Ok(()) };
    if vcode(tag) <= app_info().0 {
        return Ok(());
    }
    download(&url, &app_dir().join("OpenDeck.apk"), 120)?;
    std::fs::write(app_dir().join("OpenDeck.apk.version"), tag.trim_start_matches(['v', 'V'])).map_err(|e| e.to_string())
}

/// (versionCode, versionName, chemin) du meilleur APK disponible.
pub fn app_info() -> (u32, Option<String>, Option<PathBuf>) {
    let mut c: Vec<(String, PathBuf)> = vec![];
    let cached = app_dir().join("OpenDeck.apk");
    if let Ok(v) = std::fs::read_to_string(app_dir().join("OpenDeck.apk.version")) {
        c.push((v.trim().to_string(), cached));
    }
    c.push((VERSION.to_string(), exe_dir().join("apk").join("OpenDeck.apk")));
    c.retain(|(_, p)| p.is_file());
    match c.into_iter().max_by_key(|(v, _)| vcode(v)) {
        Some((v, p)) => (vcode(&v), Some(v), Some(p)),
        None => (0, None, None),
    }
}

// ---- installateur du PC ----

pub fn install() -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Err("version de développement : mets à jour avec « git pull »".into());
    }
    let (url, latest, available) = {
        let u = UPD.lock().unwrap();
        (u.setup_url.clone(), u.info["latest"].as_str().unwrap_or("").to_string(), u.info["available"] == true)
    };
    let url = url.filter(|_| available).ok_or("aucune mise à jour disponible")?;
    INSTALLING.store(true, Ordering::Relaxed);
    let tmp = PathBuf::from(std::env::var("TEMP").unwrap_or_else(|_| app_dir().to_string_lossy().into()));
    let setup = tmp.join(format!("OpenDeck-Setup-{latest}.exe"));
    download(&url, &setup, 600)?;
    // Attend la fermeture d'OpenDeck, puis installe en silence ; l'installateur relance OpenDeck à la fin.
    let pid = std::process::id();
    let bat = tmp.join("opendeck-update.bat");
    let s = setup.display();
    let script = format!(
        "@echo off\r\n:wait\r\ntasklist /FI \"PID eq {pid}\" | find \"{pid}\" >nul && (timeout /t 1 /nobreak >nul & goto wait)\r\n\
         \"{s}\" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART\r\ndel \"{s}\"\r\ndel \"%~f0\"\r\n"
    );
    std::fs::write(&bat, script).map_err(|e| e.to_string())?;
    // lancé via WMI : le script ne fait pas partie du groupe de processus d'OpenDeck, il survit donc à sa fermeture
    let ps = format!(
        "Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{{CommandLine='cmd /c \"{}\"'}}",
        bat.display()
    );
    std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .creation_flags(0x0800_0000)
        .status()
        .map_err(|e| e.to_string())?;
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(1));
        std::process::exit(0);
    });
    Ok(())
}
