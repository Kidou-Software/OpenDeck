#!/bin/sh
# Change la version partout : sh scripts/set-version.sh 1.2.0
# (desktop/Cargo.toml, android/AndroidManifest.xml ; versionCode = majeur*10000 + mineur*100 + correctif)
set -e
cd "$(dirname "$0")/.."
V="$1"
echo "$V" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || { echo "usage : sh scripts/set-version.sh X.Y.Z"; exit 1; }
CODE=$(echo "$V" | awk -F. '{ print $1*10000 + $2*100 + $3 }')
sed -i "0,/^version = /s/^version = \".*\"/version = \"$V\"/" desktop/Cargo.toml
sed -i "s/android:versionCode=\"[0-9]*\"/android:versionCode=\"$CODE\"/; s/android:versionName=\"[^\"]*\"/android:versionName=\"$V\"/" android/AndroidManifest.xml
grep -n '^version' desktop/Cargo.toml
grep -n 'version' android/AndroidManifest.xml
echo "Pense à compléter CHANGELOG.md pour la $V."
