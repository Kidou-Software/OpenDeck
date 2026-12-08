#!/bin/sh
# Compile l'appli OpenDeck (tablette) sans Gradle : aapt2 -> javac -> d8 -> zipalign -> apksigner
# Prérequis : JDK 17+, Android SDK (build-tools 36, plateforme android-37). Lancer depuis Git Bash.
set -e
cd "$(dirname "$0")"
SDK="${ANDROID_HOME:-$LOCALAPPDATA/Android/Sdk}"
BT="$SDK/build-tools/36.0.0"
JAR="$SDK/platforms/android-37.0/android.jar"
rm -rf build && mkdir -p build/res build/classes build/dex

# écran de recherche : même animation que le PC (fichiers partagés copiés depuis pc/web)
cp ../pc/web/brand.css ../pc/web/brand.js assets/
"$BT/aapt2" compile --dir res -o build/res/res.zip
"$BT/aapt2" link -I "$JAR" --manifest AndroidManifest.xml --min-sdk-version 24 --target-sdk-version 25 \
    -A assets -o build/base.apk build/res/res.zip --java build/gen
javac -encoding UTF-8 --release 8 -nowarn -classpath "$JAR" -d build/classes \
    $(find build/gen src -name '*.java')
"$BT/d8.bat" --min-api 24 --lib "$JAR" --output build/dex $(find build/classes -name '*.class')
cp build/base.apk build/unsigned.apk
(cd build/dex && jar uf ../unsigned.apk classes.dex)
"$BT/zipalign" -f 4 build/unsigned.apk build/aligned.apk
# Clé de signature : android/opendeck.keystore + mot de passe dans android/keystore.pass (tous deux hors du dépôt).
# Créés au premier build. À SAUVEGARDER : les mises à jour de l'appli doivent être signées avec la même clé.
if [ ! -f opendeck.keystore ]; then
    python -c "import secrets;print(secrets.token_urlsafe(24))" > keystore.pass
    keytool -genkeypair -keystore opendeck.keystore -storepass "$(cat keystore.pass)" -keypass "$(cat keystore.pass)"         -alias opendeck -keyalg RSA -keysize 3072 -validity 15000 -dname "CN=OpenDeck, O=Kidou Software" >/dev/null 2>&1
fi
"$BT/apksigner.bat" sign --ks opendeck.keystore --ks-pass file:keystore.pass --out OpenDeck.apk build/aligned.apk
rm -f OpenDeck.apk.idsig
echo "OK -> $(pwd)/OpenDeck.apk"
