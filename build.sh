#!/bin/sh
# Compile tout OpenDeck : l'APK de la tablette, puis l'exe Windows qui l'embarque.
# Résultat dans dist/ : OpenDeck.exe et OpenDeck.apk
# Prérequis : Git Bash, JDK 17+, Android SDK (build-tools 36, android-37), Python 3 avec psutil et pyinstaller.
set -e
cd "$(dirname "$0")"
ROOT="$(pwd -W 2>/dev/null || pwd)"

echo "== APK tablette"
sh android/build.sh | tail -1

echo "== Exe PC"
rm -rf build-pc/apk && mkdir -p build-pc/apk dist
cp android/OpenDeck.apk build-pc/apk/OpenDeck.apk
python -m PyInstaller --noconfirm --onefile --console --name OpenDeck \
    --add-data "$ROOT/pc/web;web" --add-data "$ROOT/build-pc/apk;apk" \
    --exclude-module pygame --exclude-module tkinter \
    --distpath dist --workpath build-pc --specpath build-pc pc/opendeck.py >build-pc/pyinstaller.log 2>&1 \
    || { tail -20 build-pc/pyinstaller.log; exit 1; }
cp android/OpenDeck.apk dist/OpenDeck.apk
ls -la dist
