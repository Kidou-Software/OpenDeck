#!/bin/sh
# Compile tout OpenDeck. Résultat dans dist/ :
#   OpenDeck-Setup.exe   installateur Windows (à distribuer)
#   OpenDeck/            le logiciel compilé (dossier, démarrage rapide)
#   OpenDeck.apk         l'appli tablette
# Prérequis : Git Bash, JDK 17+, Android SDK (build-tools 36, android-37), Python 3 avec les dépendances de
# pc/requirements.txt, Inno Setup 6 (ISCC.exe dans le PATH, dans %LOCALAPPDATA% ou dans C:\Users\<toi>\tools\InnoSetup6).
set -e
cd "$(dirname "$0")"
ROOT="$(pwd -W 2>/dev/null || pwd)"
V=$(sed -n 's/^VERSION = "\(.*\)"/\1/p' pc/opendeck.py)
echo "== OpenDeck $V"

echo "== Icône"
python pc/make_icon.py >/dev/null

echo "== APK tablette"
sh android/build.sh | tail -1

echo "== Logiciel PC"
rm -rf build-pc dist/OpenDeck && mkdir -p build-pc/apk dist
cp android/OpenDeck.apk build-pc/apk/OpenDeck.apk
python installer/version_info.py "$V" build-pc/version.txt
python -m PyInstaller --noconfirm --onedir --windowed --name OpenDeck \
    --icon "$ROOT/pc/assets/opendeck.ico" --version-file "$ROOT/build-pc/version.txt" \
    --add-data "$ROOT/pc/web;web" --add-data "$ROOT/pc/assets;assets" --add-data "$ROOT/build-pc/apk;apk" \
    --paths "$ROOT/pc" \
    --hidden-import pystray._win32 \
    --collect-submodules winrt.windows.media.control --collect-submodules winrt.windows.storage.streams \
    --collect-submodules winrt.windows.foundation --collect-submodules winrt.windows.foundation.collections \
    --exclude-module pygame --exclude-module tkinter --exclude-module matplotlib --exclude-module numpy \
    --distpath dist --workpath build-pc --specpath build-pc pc/app.py >build-pc/pyinstaller.log 2>&1 \
    || { tail -25 build-pc/pyinstaller.log; exit 1; }
cp android/OpenDeck.apk dist/OpenDeck.apk

echo "== Installateur"
ISCC=$(command -v ISCC.exe || true)
for c in "$LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe" "$USERPROFILE/tools/InnoSetup6/ISCC.exe" "/c/Program Files (x86)/Inno Setup 6/ISCC.exe"; do
    [ -z "$ISCC" ] && [ -f "$c" ] && ISCC="$c"
done
[ -n "$ISCC" ] || { echo "Inno Setup introuvable : installe-le (https://jrsoftware.org/isinfo.php)"; exit 1; }
"$ISCC" -Q "-DAppVersion=$V" installer/opendeck.iss
ls -la dist
