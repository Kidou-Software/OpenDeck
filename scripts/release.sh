#!/bin/sh
# Publie une version sur GitHub : sh scripts/release.sh
# Compile, vérifie que tout est commité, crée le tag vX.Y.Z et la Release avec OpenDeck-Setup.exe, OpenDeck.apk et le guide PDF.
# Prérequis : GitHub CLI (gh) connecté avec « gh auth login ».
set -e
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' desktop/Cargo.toml | head -1)
grep -q "android:versionName=\"$V\"" android/AndroidManifest.xml || { echo "Version différente entre pc/ et android/ : lance scripts/set-version.sh"; exit 1; }
grep -q "^## $V" CHANGELOG.md || { echo "Ajoute une section « ## $V » dans CHANGELOG.md"; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "Il reste des modifications non commitées"; exit 1; }
git rev-parse "v$V" >/dev/null 2>&1 && { echo "Le tag v$V existe déjà"; exit 1; }

sh build.sh
python docs/make_pdf.py dist/OpenDeck-Guide.pdf
# Notes de version = section du CHANGELOG
awk -v v="## $V" '$0==v{f=1;next} /^## /{f=0} f' CHANGELOG.md > build-pc/notes.md

git tag -a "v$V" -m "OpenDeck $V"
git push origin HEAD "v$V"
gh release create "v$V" dist/OpenDeck-Setup.exe dist/OpenDeck.apk dist/OpenDeck-Guide.pdf --title "OpenDeck $V" --notes-file build-pc/notes.md
echo "Release v$V publiée."
