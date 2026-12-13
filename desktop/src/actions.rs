//! Exécution des actions des boutons.

use crate::config::{vb, vf, vf0, vs};
use crate::{net, win};
use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const NO_WINDOW: u32 = 0x0800_0000;
const EXTENDED: &[u16] = &[
    0x2E, 0x2D, 0x24, 0x23, 0x21, 0x22, 0x26, 0x28, 0x25, 0x27, 0x5B, 0x5D, 0x2C, 0x90, 0xB3, 0xB0, 0xB1, 0xB2, 0xAF,
    0xAE, 0xAD,
];

fn named_vk(name: &str) -> Option<u16> {
    Some(match name {
        "ctrl" | "control" => 0x11,
        "shift" => 0x10,
        "alt" => 0x12,
        "win" | "windows" => 0x5B,
        "enter" | "return" => 0x0D,
        "esc" | "escape" => 0x1B,
        "tab" => 0x09,
        "space" => 0x20,
        "backspace" => 0x08,
        "delete" | "del" => 0x2E,
        "insert" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "up" => 0x26,
        "down" => 0x28,
        "left" => 0x25,
        "right" => 0x27,
        "printscreen" | "prtsc" => 0x2C,
        "pause" => 0x13,
        "capslock" => 0x14,
        "numlock" => 0x90,
        "apps" | "menu" => 0x5D,
        _ => {
            let n: u16 = name.strip_prefix('f')?.parse().ok()?;
            if (1..=24).contains(&n) { 0x6F + n } else { return None }
        }
    })
}

fn media_vk(key: &str) -> Option<u16> {
    Some(match key {
        "play_pause" => 0xB3,
        "next" => 0xB0,
        "prev" => 0xB1,
        "stop" => 0xB2,
        "vol_up" => 0xAF,
        "vol_down" => 0xAE,
        "mute" => 0xAD,
        _ => return None,
    })
}

fn key(vk: u16, up: bool, scan: u16, unicode: bool) -> INPUT {
    let mut f = KEYBD_EVENT_FLAGS(0);
    if up {
        f |= KEYEVENTF_KEYUP;
    }
    if unicode {
        f |= KEYEVENTF_UNICODE;
    } else if EXTENDED.contains(&vk) {
        f |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VIRTUAL_KEY(if unicode { 0 } else { vk }), wScan: if unicode { scan } else { scan_code(vk) }, dwFlags: f, time: 0, dwExtraInfo: 0 },
        },
    }
}

/// Code de touche physique : certains programmes (Discord, jeux) ignorent les touches qui n'en ont pas.
fn scan_code(vk: u16) -> u16 {
    unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16 }
}

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn vk_for(name: &str) -> Result<u16, String> {
    let name = name.trim().to_lowercase();
    if let Some(v) = named_vk(&name) {
        return Ok(v);
    }
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        let r = unsafe { VkKeyScanW(c as u16) };
        if r != -1 {
            return Ok((r & 0xFF) as u16);
        }
    }
    Err(format!("touche inconnue : {name}"))
}

fn do_hotkey(keys: &str) -> Result<(), String> {
    let vks = keys.replace(' ', "").split('+').filter(|k| !k.is_empty()).map(vk_for).collect::<Result<Vec<_>, _>>()?;
    if vks.is_empty() {
        return Err("raccourci vide".into());
    }
    // touches enfoncées une à une puis tenues un instant : Discord et les jeux ratent les raccourcis instantanés
    for &k in &vks {
        send(&[key(k, false, 0, false)]);
        std::thread::sleep(Duration::from_millis(15));
    }
    std::thread::sleep(Duration::from_millis(40));
    for &k in vks.iter().rev() {
        send(&[key(k, true, 0, false)]);
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

fn do_text(text: &str) {
    let mut v = vec![];
    for ch in text.chars() {
        if ch == '\n' {
            v.push(key(0x0D, false, 0, false));
            v.push(key(0x0D, true, 0, false));
            continue;
        }
        let mut b = [0u16; 2];
        for &unit in ch.encode_utf16(&mut b).iter() {
            v.push(key(0, false, unit, true));
            v.push(key(0, true, unit, true));
        }
    }
    send(&v);
}

fn do_system(op: &str) -> Result<(), String> {
    match op {
        "lock" => unsafe { windows::Win32::System::Shutdown::LockWorkStation().map_err(|e| e.to_string()) },
        "sleep" => {
            unsafe {
                let _ = windows::Win32::System::Power::SetSuspendState(0, 0, 0);
            }
            Ok(())
        }
        "shutdown" | "restart" => {
            let flag = if op == "shutdown" { "/s" } else { "/r" };
            Command::new("shutdown").args([flag, "/t", "0"]).creation_flags(NO_WINDOW).spawn().map_err(|e| e.to_string())?;
            Ok(())
        }
        _ => Err(format!("opération inconnue : {op}")),
    }
}

/// Remplace les %VARIABLES% d'environnement, comme l'Explorateur.
pub fn expand_vars(s: &str) -> String {
    let parts: Vec<&str> = s.split('%').collect();
    if parts.len() < 3 {
        return s.to_string();
    }
    let mut out = String::from(parts[0]);
    let mut i = 1;
    while i < parts.len() {
        if i + 1 < parts.len() {
            if let Ok(v) = std::env::var(parts[i]) {
                out.push_str(&v);
                out.push_str(parts[i + 1]);
                i += 2;
                continue;
            }
        }
        out.push('%');
        out.push_str(parts[i]);
        i += 1;
    }
    out
}

pub fn run_action(a: &Value, depth: u32) -> Result<(), String> {
    let t = vs(a, "type", "none");
    match t.as_str() {
        "none" | "page" => {}
        "media" => {
            let k = vs(a, "key", "play_pause");
            let vk = media_vk(&k).ok_or_else(|| format!("touche multimédia inconnue : {k}"))?;
            // d'abord la session média active (Spotify, navigateur…), sinon la touche multimédia du clavier
            if matches!(k.as_str(), "vol_up" | "vol_down" | "mute") || !win::media_control(&k) {
                send(&[key(vk, false, 0, false), key(vk, true, 0, false)]);
            }
        }
        "volume" => {
            let (op, value, step) = (vs(a, "op", "mute"), vf0(a, "value", 50.0), vf(a, "step", 5.0));
            let app = vs(a, "app", "");
            if app.is_empty() { win::set_master(&op, value, step)? } else { win::set_app(&app, &op, value, step)? }
        }
        "obs" => net::obs_action(a)?,
        "pear" => net::pear_action(a)?,
        "sound" => win::play_sound(&expand_vars(&vs(a, "path", "")), vf0(a, "volume", 100.0) as i64)?,
        "sound_stop" => win::stop_sounds(),
        "focus" => {
            let (exe, title) = (vs(a, "exe", ""), vs(a, "title", ""));
            let found = win::focus_window((!exe.is_empty()).then_some(exe.as_str()), (!title.is_empty()).then_some(title.as_str()));
            if !found {
                let launch = vs(a, "launch", "");
                if launch.is_empty() {
                    return Err("fenêtre introuvable".into());
                }
                win::shell_open(&expand_vars(&launch))?;
            }
        }
        "http" => net::http_request(&vs(a, "method", "GET"), &vs(a, "url", ""), &vs(a, "body", ""))?,
        "multi" => {
            if depth > 3 {
                return Err("trop d'actions imbriquées".into());
            }
            for step in a.get("steps").and_then(|v| v.as_array()).map(|v| &v[..v.len().min(30)]).unwrap_or(&[]) {
                let delay = (vf0(step, "delay", 0.0) as u64).min(10_000);
                if delay > 0 {
                    std::thread::sleep(Duration::from_millis(delay));
                }
                run_action(step.get("action").unwrap_or(&Value::Null), depth + 1)?;
            }
        }
        "hotkey" => do_hotkey(&vs(a, "keys", ""))?,
        "text" => do_text(&vs(a, "text", "")),
        "url" => {
            let url = vs(a, "url", "").trim().to_string();
            if url.is_empty() {
                return Err("adresse vide".into());
            }
            win::shell_open(&url)?;
        }
        "launch" => {
            let path = expand_vars(vs(a, "path", "").trim());
            if path.is_empty() {
                return Err("programme vide".into());
            }
            let args = vs(a, "args", "").trim().to_string();
            if args.is_empty() {
                win::shell_open(&path)?;
            } else {
                let mut c = Command::new(&path);
                c.raw_arg(&args);
                if let Some(dir) = std::path::Path::new(&path).parent().filter(|d| !d.as_os_str().is_empty()) {
                    c.current_dir(dir);
                }
                c.spawn().map_err(|e| format!("{path} : {e}"))?;
            }
        }
        "command" => {
            let cmd = vs(a, "cmd", "");
            let mut c = if vs(a, "shell", "powershell") == "powershell" {
                let mut c = Command::new("powershell");
                c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &cmd]);
                c
            } else {
                let mut c = Command::new("cmd");
                c.arg("/c").raw_arg(&cmd);
                c
            };
            if !vb(a, "visible") {
                c.creation_flags(NO_WINDOW);
            }
            c.spawn().map_err(|e| e.to_string())?;
        }
        "system" => do_system(&vs(a, "op", ""))?,
        _ => return Err(format!("type d'action inconnu : {t}")),
    }
    Ok(())
}
