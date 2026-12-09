//! Intégrations Windows : morceau en cours (GSMTC), volume (Core Audio), sons (MCI), fenêtres, batterie.

use serde_json::{json, Value};
use std::sync::{mpsc, LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{Interface, HSTRING, PCWSTR, PWSTR};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
};
use windows::Storage::Streams::{DataReader, InputStreamOptions};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
    MMDeviceEnumerator,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

pub fn com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

// =============================================================================================
// Morceau en cours (Spotify, navigateurs, VLC… tout ce qui apparaît dans le panneau média de Windows)
// =============================================================================================

pub struct MediaState {
    pub ok: bool,
    pub info: Value,
    pub art: Option<Vec<u8>>,
    art_rev: u64,
    last_key: (String, String, String),
}
pub static MEDIA: LazyLock<Mutex<MediaState>> = LazyLock::new(|| {
    Mutex::new(MediaState { ok: false, info: json!({"available": false}), art: None, art_rev: 0, last_key: Default::default() })
});

fn app_label(aumid: &str) -> String {
    const NAMES: &[(&str, &str)] = &[
        ("spotify", "Spotify"), ("chrome", "Chrome"), ("msedge", "Edge"), ("firefox", "Firefox"), ("vlc", "VLC"),
        ("deezer", "Deezer"), ("zunemusic", "Lecteur multimédia"), ("music.ui", "Musique"), ("foobar", "foobar2000"),
        ("applemusic", "Apple Music"), ("itunes", "iTunes"), ("opera", "Opera"), ("brave", "Brave"), ("tidal", "TIDAL"),
    ];
    let low = aumid.to_lowercase();
    for (k, v) in NAMES {
        if low.contains(k) {
            return v.to_string();
        }
    }
    let s: String = aumid.split('!').next().unwrap_or("").rsplit('.').next().unwrap_or("").chars().take(24).collect();
    if s.is_empty() { "Média".into() } else { s }
}

fn manager() -> windows::core::Result<Manager> {
    Manager::RequestAsync()?.join()
}

fn read_thumb(session_props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Vec<u8>> {
    let r = session_props.Thumbnail().ok()?;
    let stream = r.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 4_000_000 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    reader.SetInputStreamOptions(InputStreamOptions::ReadAhead).ok()?;
    reader.LoadAsync(size as u32).ok()?.join().ok()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf).ok()?;
    Some(buf)
}

fn poll_once(mgr: &Manager) -> windows::core::Result<()> {
    let s: Session = match mgr.GetCurrentSession() {
        Ok(s) => s,
        Err(_) => {
            MEDIA.lock().unwrap().info = json!({"available": false});
            return Ok(());
        }
    };
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let status = s.GetPlaybackInfo()?.PlaybackStatus()?.0; // 4 = lecture, 5 = pause
    let key = (p.Title()?.to_string_lossy(), p.Artist()?.to_string_lossy(), p.AlbumTitle()?.to_string_lossy());
    let changed = MEDIA.lock().unwrap().last_key != key;
    if changed {
        let art = read_thumb(&p);
        let mut m = MEDIA.lock().unwrap();
        m.last_key = key.clone();
        m.art = art;
        m.art_rev += 1;
    }
    let (mut pos, mut dur) = (0.0f64, 0.0f64);
    if let Ok(tl) = s.GetTimelineProperties() {
        dur = tl.EndTime().map(|t| t.duration as f64 / 1e7).unwrap_or(0.0);
        pos = tl.Position().map(|t| t.duration as f64 / 1e7).unwrap_or(0.0);
    }
    let app = app_label(&s.SourceAppUserModelId().map(|h| h.to_string_lossy()).unwrap_or_default());
    let mut m = MEDIA.lock().unwrap();
    let rev = if m.art.is_some() { m.art_rev } else { 0 };
    m.info = json!({"available": true, "title": key.0, "artist": key.1, "album": key.2, "app": app,
                    "playing": status == 4, "art_rev": rev, "position": pos.round() as i64, "duration": dur.round() as i64});
    Ok(())
}

pub fn media_start() {
    thread::spawn(|| {
        com();
        let Ok(mgr) = manager() else { return };
        MEDIA.lock().unwrap().ok = true;
        loop {
            if poll_once(&mgr).is_err() {
                MEDIA.lock().unwrap().info = json!({"available": false});
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
}

/// Pilote la session active ; false si aucune session (l'appelant utilisera les touches multimédia).
pub fn media_control(op: &str) -> bool {
    if !MEDIA.lock().unwrap().ok {
        return false;
    }
    com();
    let go = || -> windows::core::Result<bool> {
        let s = manager()?.GetCurrentSession()?;
        Ok(match op {
            "play_pause" => s.TryTogglePlayPauseAsync()?.join()?,
            "next" => s.TrySkipNextAsync()?.join()?,
            "prev" => s.TrySkipPreviousAsync()?.join()?,
            "stop" => s.TryStopAsync()?.join()?,
            _ => false,
        })
    };
    go().unwrap_or(false)
}

// =============================================================================================
// Volume
// =============================================================================================

fn endpoint() -> windows::core::Result<IAudioEndpointVolume> {
    com();
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        en.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)
    }
}

pub fn master() -> Option<Value> {
    let v = endpoint().ok()?;
    unsafe {
        let level = v.GetMasterVolumeLevelScalar().ok()?;
        let muted = v.GetMute().ok()?.as_bool();
        Some(json!({"level": (level * 100.0).round() as i64, "muted": muted}))
    }
}

fn new_level(op: &str, cur: f64, value: f64, step: f64) -> Result<f64, String> {
    Ok(match op {
        "set" => value.clamp(0.0, 100.0),
        "up" => (cur + step).min(100.0),
        "down" => (cur - step).max(0.0),
        _ => return Err(format!("opération de volume inconnue : {op}")),
    })
}

pub fn set_master(op: &str, value: f64, step: f64) -> Result<(), String> {
    let v = endpoint().map_err(|e| e.to_string())?;
    unsafe {
        if op == "mute" {
            let m = v.GetMute().map_err(|e| e.to_string())?.as_bool();
            return v.SetMute(!m, std::ptr::null()).map_err(|e| e.to_string());
        }
        let cur = v.GetMasterVolumeLevelScalar().map_err(|e| e.to_string())? as f64 * 100.0;
        let n = new_level(op, cur, value, step)?;
        v.SetMasterVolumeLevelScalar((n / 100.0) as f32, std::ptr::null()).map_err(|e| e.to_string())
    }
}

pub fn proc_name(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        let path = String::from_utf16_lossy(&buf[..n as usize]);
        path.rsplit('\\').next().map(|s| s.to_string())
    }
}

fn sessions() -> windows::core::Result<Vec<(String, ISimpleAudioVolume)>> {
    com();
    let mut out = vec![];
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let mgr: IAudioSessionManager2 = en.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let list = mgr.GetSessionEnumerator()?;
        for i in 0..list.GetCount()? {
            let Ok(ctl) = list.GetSession(i) else { continue };
            let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
            let pid = ctl2.GetProcessId().unwrap_or(0);
            if pid == 0 {
                continue;
            }
            if let (Some(name), Ok(vol)) = (proc_name(pid), ctl.cast::<ISimpleAudioVolume>()) {
                out.push((name, vol));
            }
        }
    }
    Ok(out)
}

/// Applications qui jouent du son en ce moment (pour l'éditeur).
pub fn apps() -> Vec<String> {
    let mut v: Vec<String> = sessions().unwrap_or_default().into_iter().map(|(n, _)| n).collect();
    v.sort_by_key(|s| s.to_lowercase());
    v.dedup();
    v
}

pub fn set_app(exe: &str, op: &str, value: f64, step: f64) -> Result<(), String> {
    let mut found = false;
    for (name, sv) in sessions().map_err(|e| e.to_string())? {
        if !name.eq_ignore_ascii_case(exe) {
            continue;
        }
        found = true;
        unsafe {
            if op == "mute" {
                let m = sv.GetMute().map_err(|e| e.to_string())?.as_bool();
                sv.SetMute(!m, std::ptr::null()).map_err(|e| e.to_string())?;
            } else {
                let cur = sv.GetMasterVolume().map_err(|e| e.to_string())? as f64 * 100.0;
                let n = new_level(op, cur, value, step)?;
                sv.SetMasterVolume((n / 100.0) as f32, std::ptr::null()).map_err(|e| e.to_string())?;
            }
        }
    }
    if found { Ok(()) } else { Err(format!("{exe} ne joue pas de son en ce moment")) }
}

// =============================================================================================
// Sons (soundboard) : toutes les commandes MCI passent par un seul fil
// =============================================================================================

enum SoundCmd {
    Play(String, i64, mpsc::Sender<Result<(), String>>),
    StopAll,
}

static SOUND_TX: LazyLock<Mutex<mpsc::Sender<SoundCmd>>> = LazyLock::new(|| {
    let (tx, rx) = mpsc::channel::<SoundCmd>();
    thread::spawn(move || {
        let mut n = 0u64;
        let mut open: Vec<(String, Instant)> = vec![];
        loop {
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(SoundCmd::Play(path, vol, reply)) => {
                    n += 1;
                    let alias = format!("od{n}");
                    let r = (|| {
                        mci(&format!("open \"{path}\" type mpegvideo alias {alias}"))?;
                        let _ = mci(&format!("setaudio {alias} volume to {}", (vol * 10).clamp(0, 1000)));
                        mci(&format!("play {alias}"))?;
                        let len: u64 = mci(&format!("status {alias} length")).unwrap_or_default().parse().unwrap_or(0);
                        open.push((alias.clone(), Instant::now() + Duration::from_millis(len + 1000)));
                        Ok(())
                    })();
                    let _ = reply.send(r);
                }
                Ok(SoundCmd::StopAll) => {
                    let _ = mci("close all");
                    open.clear();
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
            let now = Instant::now();
            open.retain(|(a, t)| {
                if *t <= now {
                    let _ = mci(&format!("close {a}"));
                    false
                } else {
                    true
                }
            });
        }
    });
    Mutex::new(tx)
});

fn mci(cmd: &str) -> Result<String, String> {
    use windows::Win32::Media::Multimedia::{mciGetErrorStringW, mciSendStringW};
    let mut buf = [0u16; 256];
    let err = unsafe { mciSendStringW(&HSTRING::from(cmd), Some(&mut buf), None) };
    if err != 0 {
        let mut e = [0u16; 256];
        unsafe {
            let _ = mciGetErrorStringW(err, &mut e);
        }
        let msg = String::from_utf16_lossy(&e).trim_end_matches('\0').to_string();
        return Err(if msg.is_empty() { format!("erreur audio {err}") } else { msg });
    }
    Ok(String::from_utf16_lossy(&buf).trim_end_matches('\0').to_string())
}

pub fn play_sound(path: &str, volume: i64) -> Result<(), String> {
    if !std::path::Path::new(path).is_file() {
        return Err(format!("fichier son introuvable : {path}"));
    }
    let (tx, rx) = mpsc::channel();
    SOUND_TX.lock().unwrap().send(SoundCmd::Play(path.to_string(), volume, tx)).map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "le son ne répond pas".to_string())?
}

pub fn stop_sounds() {
    let _ = SOUND_TX.lock().unwrap().send(SoundCmd::StopAll);
}

// =============================================================================================
// Fenêtres et batterie
// =============================================================================================

struct FindCtx {
    pids: Option<Vec<u32>>,
    title: Option<String>,
    found: Option<HWND>,
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> windows::core::BOOL {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let ctx = &mut *(lp.0 as *mut FindCtx);
    if !IsWindowVisible(hwnd).as_bool() {
        return true.into();
    }
    let n = GetWindowTextLengthW(hwnd);
    if n == 0 {
        return true.into();
    }
    let mut buf = vec![0u16; n as usize + 1];
    let len = GetWindowTextW(hwnd, &mut buf);
    let text = String::from_utf16_lossy(&buf[..len.max(0) as usize]).to_lowercase();
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let by_pid = ctx.pids.as_ref().is_some_and(|p| p.contains(&pid));
    let by_title = ctx.title.as_ref().is_some_and(|t| text.contains(t.as_str()));
    if by_pid || by_title {
        ctx.found = Some(hwnd);
        return false.into();
    }
    true.into()
}

/// Met au premier plan la fenêtre d'une application (par nom d'exe ou morceau de titre).
pub fn focus_window(exe: Option<&str>, title: Option<&str>) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP};
    use windows::Win32::UI::WindowsAndMessaging::*;
    let pids = exe.map(|e| {
        let Ok(mut sys) = sysinfo::System::new() else { return vec![] };
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        sys.processes()
            .iter()
            .filter(|(_, p)| p.name().to_string_lossy().eq_ignore_ascii_case(e))
            .map(|(pid, _)| pid.as_u32())
            .collect::<Vec<u32>>()
    });
    let mut ctx = FindCtx { pids, title: title.map(|t| t.to_lowercase()), found: None };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut FindCtx as isize));
        let Some(h) = ctx.found else { return false };
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        // astuce Windows : une touche Alt « débloque » SetForegroundWindow depuis un processus en arrière-plan
        keybd_event(0x12, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(0x12, 0, KEYEVENTF_KEYUP, 0);
        let _ = SetForegroundWindow(h);
    }
    true
}

pub fn battery() -> Option<Value> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    if s.BatteryFlag & 128 != 0 || s.BatteryLifePercent > 100 {
        return None;
    }
    Some(json!({"percent": s.BatteryLifePercent, "plugged": s.ACLineStatus == 1}))
}

/// Ouvre un fichier, un programme ou une adresse comme un double-clic.
pub fn shell_open(target: &str) -> Result<(), String> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let r = unsafe {
        ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(target), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
    };
    if r.0 as isize > 32 { Ok(()) } else { Err(format!("impossible d'ouvrir « {target} »")) }
}
