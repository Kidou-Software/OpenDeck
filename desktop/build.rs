fn main() {
    // les pages web sont intégrées à l'exe : recompiler quand elles changent
    println!("cargo:rerun-if-changed=../pc/web");
    // commandes natives appelables par l'éditeur (servi par http://localhost:8765)
    let manifest = tauri_build::AppManifest::new().commands(&["pick_file", "autostart"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)).expect("tauri-build");
}
