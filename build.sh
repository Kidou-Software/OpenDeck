#!/bin/sh
# Compile tout OpenDeck. Résultat dans dist/ :
#   OpenDeck-Setup.exe   installateur Windows (à distribuer)
#   OpenDeck/            le logiciel compilé (dossier, démarrage rapide)
#   OpenDeck.apk         l'appli tablette
# Prérequis : Git Bash, Rust (stable, MSVC), JDK 17+, Android SDK (build-tools 36, android-37), Python 3 + Pillow
# (icônes et guide PDF), Inno Setup 6 (ISCC.exe dans le PATH, dans %LOCALAPPDATA% ou dans C:\Users\<toi>\tools\InnoSetup6).
set -e
cd "$(dirname "$0")"
ROOT="$(pwd -W 2>/dev/null || pwd)"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' desktop/Cargo.toml | head -1)
echo "== OpenDeck $V"

echo "== Icône"
python pc/make_icon.py >/dev/null
cp pc/assets/opendeck.ico desktop/icons/icon.ico

echo "== APK tablette"
sh android/build.sh | tail -1

echo "== Logiciel PC (Rust + Tauri)"
(cd desktop && cargo build --release --quiet)
rm -rf dist/OpenDeck && mkdir -p dist/OpenDeck/apk
cp desktop/target/release/OpenDeck.exe dist/OpenDeck/OpenDeck.exe
cp android/OpenDeck.apk dist/OpenDeck/apk/OpenDeck.apk
cp android/OpenDeck.apk dist/OpenDeck.apk

echo "== Installateur"
ISCC=$(command -v ISCC.exe || true)
for c in "$LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe" "$USERPROFILE/tools/InnoSetup6/ISCC.exe" "/c/Program Files (x86)/Inno Setup 6/ISCC.exe"; do
    [ -z "$ISCC" ] && [ -f "$c" ] && ISCC="$c"
done
[ -n "$ISCC" ] || { echo "Inno Setup introuvable : installe-le (https://jrsoftware.org/isinfo.php)"; exit 1; }
"$ISCC" -Q "-DAppVersion=$V" installer/opendeck.iss
ls -la dist
