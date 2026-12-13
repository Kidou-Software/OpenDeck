//! OpenDeck — application Windows : serveur du pupitre + fenêtre de l'éditeur + icône dans la zone de notification.
//!
//! - Fermer la fenêtre la cache : OpenDeck continue de servir la tablette en arrière-plan.
//! - Clic sur l'icône (ou relancer OpenDeck) : la fenêtre revient.
//! - --minimized : démarre caché (lancement automatique avec Windows).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod config;
mod net;
mod server;
mod stats;
mod updater;
mod win;

use std::sync::OnceLock;
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
use winreg::RegKey;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

pub fn show_window() {
    if let Some(w) = APP.get().and_then(|a| a.get_webview_window("main")) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

// ---- lancement avec Windows ----
fn autostart_enabled() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .and_then(|k| k.get_value::<String, _>("OpenDeck"))
        .is_ok()
}

fn set_autostart(on: bool) {
    if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE) {
        if on {
            let exe = std::env::current_exe().unwrap_or_default();
            let _ = k.set_value("OpenDeck", &format!("\"{}\" --minimized", exe.display()));
        } else {
            let _ = k.delete_value("OpenDeck");
        }
    }
}

// ---- fonctions appelables depuis l'éditeur ----
#[tauri::command]
async fn pick_file(kind: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let d = rfd::FileDialog::new();
        let d = match kind.as_str() {
            "sound" => d.add_filter("Sons", &["mp3", "wav", "ogg", "m4a"]),
            "program" => d.add_filter("Programmes", &["exe", "lnk", "bat", "cmd"]),
            "image" => d.add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp", "ico"]),
            _ => d,
        };
        d.add_filter("Tous les fichiers", &["*"]).pick_file().map(|p| p.display().to_string())
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
fn autostart(on: Option<bool>) -> bool {
    if let Some(on) = on {
        set_autostart(on);
    }
    autostart_enabled()
}

fn main() {
    // Une seule instance : si le port est pris, on demande à l'instance existante d'afficher sa fenêtre.
    let listener = match std::net::TcpListener::bind(("0.0.0.0", config::HTTP_PORT)) {
        Ok(l) => l,
        Err(_) => {
            let _ = ureq::post(&format!("http://127.0.0.1:{}/api/show", config::HTTP_PORT))
                .timeout(Duration::from_secs(3))
                .send_string("{}");
            return;
        }
    };
    let minimized = std::env::args().any(|a| a == "--minimized");

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![pick_file, autostart])
        .setup(move |app| {
            let _ = APP.set(app.handle().clone());
            server::start(listener);

            let url = format!("http://localhost:{}/editor", config::HTTP_PORT).parse().unwrap();
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("OpenDeck")
                .inner_size(1440.0, 900.0)
                .min_inner_size(1100.0, 680.0)
                .background_color(tauri::window::Color(11, 16, 22, 255))
                .visible(!minimized)
                .center()
                .data_directory(config::app_dir().join("webview"))
                // sinon Tauri intercepte le glisser-déposer et celui de l'éditeur (touches, bibliothèque) ne marche plus
                .disable_drag_drop_handler()
                .build()?;

            let open = MenuItem::with_id(app, "open", "Ouvrir OpenDeck", true, None::<&str>)?;
            let pin = MenuItem::with_id(app, "pin", format!("Code d'appairage : {}", *config::PIN), false, None::<&str>)?;
            let auto = CheckMenuItem::with_id(app, "auto", "Lancer au démarrage de Windows", true, autostart_enabled(), None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quitter OpenDeck", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&open, &pin, &sep1, &auto, &sep2, &quit])?;
            let auto2 = auto.clone();
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().cloned().expect("icône"))
                .tooltip("OpenDeck — prêt")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |_, e| match e.id().as_ref() {
                    "open" => show_window(),
                    "auto" => {
                        let on = !autostart_enabled();
                        set_autostart(on);
                        let _ = auto2.set_checked(on);
                    }
                    "quit" => std::process::exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|_, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_window();
                    }
                })
                .build(app)?;

            // Mise à jour disponible : on le signale dans l'infobulle de l'icône.
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(30));
                let i = updater::get_info();
                if i["available"] == true {
                    if let Some(t) = handle.tray_by_id("tray") {
                        let _ = t.set_tooltip(Some(format!("OpenDeck — mise à jour {} disponible", i["latest"].as_str().unwrap_or(""))));
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("démarrage d'OpenDeck")
        .run(|_, e| {
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = e {
                api.prevent_exit();
            }
        });
}
