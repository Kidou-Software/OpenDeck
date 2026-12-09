# OpenDeck

**Transforme une vieille tablette Android en pupitre de commandes pour ton PC Windows.**
Des boutons tactiles entièrement personnalisables : contrôle multimédia, raccourcis clavier, lancement de programmes,
commandes, sites web, verrouillage/veille… avec les infos du PC (processeur, mémoire, réseau, disque, GPU) en direct.

- 🎛️ **Intégrations** : morceau en cours avec pochette (Spotify, navigateurs…), YouTube Music via [Pear Desktop](https://github.com/pear-devs/pear-desktop), OBS Studio, Discord, volume par application, effets sonores, webhooks.
- 🖥️ **Un éditeur sur le PC** pour tout configurer : pages, grille, boutons, icônes (émoji ou image), couleurs, apparence.
- 📱 **Une appli Android légère** (Android 7 et plus, même sur de vieilles tablettes) qui trouve le PC toute seule.
- 🔌 **USB ou Wi-Fi** : par câble, rien à régler ; en Wi-Fi, la tablette détecte le PC et s'appaire avec un code.
- 🌐 Le pupitre s'ouvre aussi dans **n'importe quel navigateur** (téléphone, autre PC) : `http://<ip-du-pc>:8765/deck`.
- ⬆️ **Mises à jour intégrées** pour le PC et la tablette, depuis les [Releases](../../releases).

📖 **[Guide complet](docs/GUIDE.md)** : installation, connexion, éditeur, intégrations (OBS, Pear, Discord…), dépannage. Aussi en PDF dans chaque release.

## Installation

1. Télécharge `OpenDeck-Setup.exe` et `OpenDeck.apk` dans la dernière [Release](../../releases/latest).
2. **PC** : lance `OpenDeck-Setup.exe` (pas besoin des droits administrateur). OpenDeck s'ouvre dans sa fenêtre et reste ensuite dans la zone de notification.
   Au premier lancement, Windows demande d'autoriser OpenDeck sur le réseau : accepte pour les réseaux **privés** (nécessaire pour le Wi-Fi).
3. **Tablette** : installe `OpenDeck.apk` (autorise les « sources inconnues »), puis ouvre l'appli.

### ⚠️ Windows 11 : Smart App Control

Sur Windows 11, **Smart App Control** (dans Sécurité Windows) bloque les applications qui ne sont pas signées par un certificat reconnu par Microsoft. OpenDeck n'est pas (encore) signé : si Smart App Control est **Activé**, l'installateur et OpenDeck seront bloqués (« Smart App Control a bloqué une application potentiellement dangereuse »).

Il est souvent en mode **Évaluation** sur les PC neufs : Windows observe ton usage et peut ensuite passer **automatiquement** sur Activé. Pour installer OpenDeck :

1. Ouvre **Sécurité Windows → Contrôle des applications et du navigateur → Paramètres de Smart App Control**.
2. Choisis **Désactivé**, puis relance l'installateur.

> Sur un Windows 11 **à jour** (mises à jour de 2026), Smart App Control peut être réactivé plus tard depuis le même écran. Sur les versions **plus anciennes**, le désactiver est **définitif** (le réactiver demandait de réinstaller Windows) : fais d'abord les mises à jour Windows si tu veux pouvoir revenir en arrière.

Windows 10 n'a pas Smart App Control : rien à faire. Voir le [guide](docs/GUIDE.md#smart-app-control-windows-11) pour les détails.

### Connexion

| Mode | Comment |
|---|---|
| **USB** | Active le *débogage USB* sur la tablette et branche-la. Si [adb](https://developer.android.com/tools/releases/platform-tools) est installé sur le PC, OpenDeck relie la tablette tout seul. |
| **Wi-Fi** | Tablette et PC sur le même réseau. L'appli trouve le PC et demande le **code d'appairage** affiché en haut de l'éditeur. |
| **Manuel** | En dernier recours seulement : saisis l'adresse IP du PC dans l'appli. |

La recherche est **automatique** : USB, puis dernier PC connu, puis appel sur le Wi-Fi, puis analyse de tout le réseau local
(utile quand la box bloque les appels). La tablette retient le PC par son **identifiant**, pas par son IP :
si l'adresse du PC change (DHCP), elle le retrouve seule. Si le PC ne répond plus, elle relance la recherche d'elle-même.
Plusieurs PC sur le réseau ? L'appli propose de choisir.

## Personnalisation

Dans l'éditeur :
- **Pages** : ajoute, renomme, réordonne ; un bouton peut ouvrir une autre page.
- **Grille** : de 2×1 à 8×6 boutons.
- **Bouton** : nom, icône (émoji ou image importée), couleur, action, confirmation avant exécution, info du PC affichée en direct.
- **Apparence** : fond, couleur d'accent, arrondis, espacement, tailles, barre d'infos, onglets.
- **Exporter / Importer** : sauvegarde ou partage ta configuration en un fichier `.json`.

Actions disponibles : touches multimédia, raccourci clavier, texte à taper, programme ou fichier, site web,
commande PowerShell / cmd, verrouillage / veille / redémarrage / arrêt, changement de page.

## Mises à jour

- **PC** : OpenDeck vérifie les nouvelles versions toutes les 6 h ; un bouton apparaît dans l'éditeur, un clic installe et relance.
- **Tablette** : le PC télécharge le nouvel APK et le propose à la tablette (bouton dans la barre du haut).
  Ça fonctionne même si la tablette n'a pas accès à Internet.

## Sécurité

- L'éditeur n'est accessible **que depuis le PC lui-même**.
- En Wi-Fi, un appareil doit être **appairé avec le code** avant de pouvoir déclencher une action.
  « Révoquer les appareils » dans l'éditeur annule tous les appairages.
- Les boutons exécutent ce que **tu** as configuré : n'importe pas de configuration venant d'une source douteuse.

## Compiler depuis les sources

Prérequis : Windows, Git Bash, [Rust](https://rustup.rs) (stable, MSVC), JDK 17+, Android SDK (build-tools 36, plateforme android-37), Python 3 avec Pillow (icônes, guide PDF), Inno Setup 6.

```sh
sh build.sh                      # crée dist/OpenDeck-Setup.exe et dist/OpenDeck.apk
cd desktop && cargo run         # lance OpenDeck depuis les sources
```

L'APK est signé avec `android/opendeck.keystore` et le mot de passe `android/keystore.pass` (créés au premier build, **non versionnés**).
Garde-le précieusement : les mises à jour de l'appli doivent être signées avec la même clé.

## Structure

```
desktop/       application Windows en Rust (Tauri 2) : serveur, intégrations, fenêtre, icône de notification
pc/web/        interface web (pupitre et éditeur), intégrée à l'exe
android/       appli tablette (WebView, sans Gradle)
scripts/       changement de version et publication des releases
build.sh       compilation complète
```

## Licence

[MIT](LICENSE)
