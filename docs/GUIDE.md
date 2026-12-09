# Guide d'OpenDeck

OpenDeck transforme une tablette Android (même ancienne) en **pupitre de commandes** pour un PC Windows, à la manière d'un Stream Deck :
des touches tactiles entièrement personnalisables qui lancent des actions sur le PC, avec des infos en direct (morceau en cours, OBS, volume, processeur…).

Il se compose de deux parties :

| Partie | Rôle |
|---|---|
| **OpenDeck pour Windows** | Exécute les actions, envoie les infos du PC, et fournit l'**éditeur** pour configurer les touches. |
| **OpenDeck pour Android** | Affiche les touches sur la tablette et envoie les appuis au PC. |

---

## 1. Installation

### Sur le PC (Windows 10 ou 11)

1. Télécharge **`OpenDeck-Setup.exe`** dans la dernière version publiée sur GitHub (onglet *Releases*).
2. Lance-le. Aucun droit administrateur n'est nécessaire.
   - Si Windows affiche « Windows a protégé votre ordinateur » (SmartScreen) : clique sur **Informations complémentaires → Exécuter quand même**. Ce message apparaît pour les logiciels récents non signés.
3. Choisis les options : raccourci sur le Bureau, **lancement au démarrage de Windows** (recommandé : la tablette retrouve le PC dès qu'il est allumé).
4. À la fin, OpenDeck s'ouvre. Au premier lancement, Windows peut demander l'accès au réseau : **autorise les réseaux privés** (indispensable pour le Wi-Fi).

OpenDeck s'installe dans `%LOCALAPPDATA%\Programs\OpenDeck`. Il se désinstalle depuis *Paramètres → Applications*.

### Smart App Control (Windows 11)

**Smart App Control** est une protection de Windows 11 qui bloque toute application non signée par un certificat reconnu par Microsoft. OpenDeck n'est pas encore signé : si cette protection est **activée**, Windows bloque l'installateur et OpenDeck, avec un message du type « Smart App Control a bloqué une application potentiellement dangereuse ». Contrairement à SmartScreen, il n'y a **pas** de bouton « Exécuter quand même ».

**Vérifier son état** : *Sécurité Windows → Contrôle des applications et du navigateur → Paramètres de Smart App Control*. Trois états possibles :

| État | Effet sur OpenDeck |
|---|---|
| **Désactivé** | Aucun blocage. |
| **Évaluation** | Pas de blocage pour l'instant, mais Windows peut passer **tout seul** sur *Activé* au bout de quelques semaines s'il juge que tu installes peu d'applications externes. |
| **Activé** | OpenDeck est bloqué. |

**Pour installer OpenDeck** : choisis **Désactivé**, puis relance `OpenDeck-Setup.exe`. Le reste de la protection de Windows (antivirus Microsoft Defender, SmartScreen) continue de fonctionner normalement.

> **Peut-on le réactiver ensuite ?** Sur un Windows 11 à jour (mises à jour de 2026), oui : le même écran permet de le remettre sur *Activé* (OpenDeck sera alors de nouveau bloqué). Sur les versions **plus anciennes** de Windows 11, la désactivation est **définitive** : le réactiver demandait de réinstaller Windows. Si tu tiens à pouvoir revenir en arrière, installe d'abord les mises à jour Windows.

Windows 10 n'a pas Smart App Control : rien à faire.

*Pour les utilisateurs avancés* : l'état se lit aussi dans le registre, `HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy`, valeur `VerifiedAndReputablePolicyState` (0 = désactivé, 1 = activé, 2 = évaluation). Ne la modifie pas à la main : passe par Sécurité Windows.

### Sur la tablette (Android 7.0 ou plus)

1. Copie **`OpenDeck.apk`** sur la tablette (câble, clé USB, téléchargement…).
2. Ouvre-le. Android demande d'autoriser l'installation depuis cette source (« sources inconnues ») : accepte.
3. Lance **OpenDeck**. L'écran de démarrage apparaît, puis la tablette cherche le PC toute seule.

> Astuce : branche la tablette sur secteur et laisse OpenDeck ouvert, l'écran reste allumé tant que l'appli est affichée.

---

## 2. Connecter la tablette au PC

La tablette cherche le PC **automatiquement**, dans cet ordre :

1. **USB** (si le débogage USB est activé, voir plus bas) ;
2. le **dernier PC utilisé** ;
3. un **appel sur le Wi-Fi** ;
4. une **analyse de tout le réseau local** (si la box bloque l'appel).

Le PC est reconnu par un **identifiant unique**, pas par son adresse IP : si l'IP du PC change, la tablette le retrouve quand même.
Si plusieurs PC ont OpenDeck, la tablette propose une liste. En dernier recours, un champ permet de saisir l'adresse IP du PC.

### En Wi-Fi

- La tablette et le PC doivent être sur **le même réseau**.
- À la première connexion, la tablette demande un **code d'appairage à 6 chiffres** : il est affiché en haut de l'éditeur (et dans le menu de l'icône OpenDeck, près de l'horloge).
- Le code change à chaque démarrage d'OpenDeck, mais une tablette appairée reste autorisée.

### En USB (le plus fiable, aucun code)

1. Sur la tablette : *Paramètres → À propos → appuie 7 fois sur « Numéro de build »*, puis *Options pour les développeurs → Débogage USB*.
2. Installe **adb** sur le PC ([Android Platform Tools](https://developer.android.com/tools/releases/platform-tools)) et ajoute-le au `PATH`.
3. Branche la tablette et accepte « Autoriser le débogage USB ».

OpenDeck relie alors la tablette tout seul (`adb reverse`), même après un redémarrage.

---

## 3. Utiliser la tablette

| Geste | Effet |
|---|---|
| **Appui** sur une touche | Lance l'action (la touche s'enfonce, un contour vert confirme, rouge en cas d'erreur). |
| **Glisser vers la gauche / la droite** | Page suivante / précédente. Le nom de la page s'affiche un instant, des petits points indiquent la position. |
| Touche avec **confirmation** | Une fenêtre demande de confirmer (pratique pour « Éteindre »). |
| Bouton **Retour** d'Android | Se déconnecte et revient à l'écran de recherche. |

Les touches **s'allument toutes seules** selon l'état réel : stream OBS en cours, enregistrement, scène active, son coupé, morceau en lecture, titre aimé dans YouTube Music, bouton à deux états activé.

La **barre du haut** affiche le nom du PC, le processeur, la mémoire, le réseau, la carte graphique (NVIDIA) et l'heure. Un badge **● EN DIRECT** apparaît pendant un stream OBS.

Toute modification enregistrée dans l'éditeur arrive **instantanément** sur la tablette, avec une animation (apparition, disparition, mise à jour des touches).

---

## 4. L'éditeur (sur le PC)

Ouvre OpenDeck (menu Démarrer, ou double-clic sur l'icône près de l'horloge). Fermer la fenêtre **ne quitte pas** OpenDeck : il reste en arrière-plan pour la tablette. Pour le quitter : clic droit sur l'icône → **Quitter OpenDeck**.

### Organisation

- **À gauche : la bibliothèque d'actions**, rangée par catégorie, avec une recherche. **Glisse** une action sur une touche (ou double-clique dessus pour l'ajouter à la première case libre).
- **Au centre : l'aperçu de la tablette**, fidèle au rendu réel, avec les infos en direct. Glisse une touche sur une autre pour les échanger.
- **À droite : l'inspecteur** de la touche sélectionnée (onglets *Bouton* et *Style*), ou, si aucune touche n'est sélectionnée, l'*Apparence* et les *Réglages*.
- **En haut :** le code d'appairage, l'adresse Wi-Fi, le bouton **Enregistrer**.

### Raccourcis

| Touche | Effet |
|---|---|
| **Ctrl + S** | Enregistrer (et envoyer à la tablette) |
| **Suppr** | Supprimer la touche sélectionnée |
| **Échap** | Désélectionner |

### Onglet « Bouton »

- **Nom** et **icône** : un émoji (palette fournie) ou une **image** importée (PNG, JPG…).
- **Action** : le type d'action et ses réglages (voir la liste plus bas). **▶ Tester** lance l'action sur le PC sans passer par la tablette.
- **Raccourci clavier** : clique dans le champ puis appuie sur la combinaison (ex. Ctrl+Maj+M), elle est enregistrée telle quelle.
- **Options** :
  - *Demander confirmation sur la tablette* ;
  - *Bouton à deux états* : au 1er appui une action et la touche change d'apparence (nom, icône, couleur), au 2e appui une autre action (ou la même) et elle revient ;
  - *Afficher en direct* : morceau en cours, volume, statut OBS, processeur, mémoire, GPU, réseau, disque, heure, batterie…
- **Actions enchaînées** : plusieurs actions d'affilée, avec un délai facultatif avant chacune (ex. « changer de scène OBS, attendre 2 s, démarrer l'enregistrement »).

### Onglet « Style »

Couleur ou **dégradé**, **image de fond** (avec réglage d'assombrissement), couleur du texte, position du nom (en bas, en haut, masqué), taille de l'icône. *Réinitialiser le style* revient au style simple.

### Pages et grille

- Les pages s'ajoutent avec **＋**, se renomment, se réordonnent (◀ ▶) et se suppriment. Sur la tablette, on passe de l'une à l'autre en glissant.
- Une touche **« Aller à une page »** permet aussi d'y accéder (ex. un dossier « Stream »).
- La **grille** va de 2×1 à 8×6 touches. Réduire la grille demande confirmation si des touches doivent disparaître.

### Apparence

Couleur de fond, couleur d'accent (touches actives, jauges), arrondi et espacement des touches, taille des icônes et des noms, barre d'infos, horloge, indicateur de page. **Repartir de zéro** vide tout pour construire ton pupitre.

### Exporter / importer

*Réglages → Configuration* : exporte ton pupitre en fichier `.json` (sauvegarde, partage) ou importe celui de quelqu'un d'autre.
N'importe que des fichiers de confiance : une touche peut lancer n'importe quelle commande.

---

## 5. Liste des actions

| Catégorie | Actions |
|---|---|
| **Multimédia** | Lecture/Pause, Suivant, Précédent, Stop (pilote le lecteur actif de Windows : Spotify, navigateur, VLC…), tuile « Morceau en cours ». |
| **Volume** | Monter, baisser, couper, régler à une valeur ; **volume d'une application** précise (Spotify, jeu, Discord…). |
| **Spotify** | Ouvrir / mettre Spotify au premier plan, morceau en cours, volume de Spotify. |
| **YouTube Music (Pear)** | Lecture/Pause, suivant, précédent, j'aime, je n'aime pas, aléatoire, répétition, volume, muet, avancer/reculer, morceau en cours. |
| **OBS Studio** | Stream, enregistrement, pause, changer de scène, couper une source, sauver le replay, caméra virtuelle, statut. |
| **Discord** | Couper le micro, sourdine, ouvrir Discord. |
| **Streaming** | Tableau de bord Twitch, YouTube Studio, message prêt à taper. |
| **Effets sonores** | Jouer un son (mp3, wav…) avec un volume, arrêter tous les sons. |
| **Applications** | Lancer un programme / fichier / dossier, mettre une appli au premier plan (ou la lancer), ouvrir un site. |
| **Clavier** | N'importe quel raccourci, taper un texte, copier, coller, annuler, capture d'écran. |
| **Système** | Bureau, gestionnaire des tâches, verrouiller, veille, redémarrer, éteindre. |
| **Infos du PC** | Processeur, mémoire, carte graphique, réseau, disque, heure (tuiles en direct). |
| **Avancé** | Actions enchaînées, bouton à deux états, aller à une page, requête web (webhook), commande PowerShell / cmd. |

---

## 6. Intégrations

### Morceau en cours (tous les lecteurs)

Rien à configurer : OpenDeck lit le **panneau média de Windows** (celui qui apparaît avec les touches de volume). Ça marche avec Spotify, Deezer, les navigateurs (YouTube, SoundCloud…), VLC, l'application Musique…
La tuile « Morceau en cours » affiche la **pochette**, le titre, l'artiste et la progression ; un appui met en pause / relance.

### YouTube Music avec Pear Desktop

[Pear Desktop](https://github.com/pear-devs/pear-desktop) est un lecteur YouTube Music open source. OpenDeck le pilote via son extension **API Server**.

1. Dans Pear : **Extensions → API Server** → activer. Laisse le port **26538**.
2. Dans OpenDeck : *Réglages → YouTube Music (Pear Desktop)* → coche **Utiliser Pear Desktop** → **Enregistrer et connecter**.
3. Pear affiche une fenêtre demandant d'autoriser **OpenDeck** : clique sur **Autoriser** (une seule fois).
   Variante : dans les options de l'API Server, choisir « No authorization » évite cette étape.
4. Ajoute les touches de la catégorie **YouTube Music (Pear)**.

Quand Pear joue, la tuile « Morceau en cours » utilise ses infos (pochette comprise), et la touche **J'aime** s'allume pour les titres aimés.

### OBS Studio

1. Dans OBS (version 28 ou plus) : **Outils → Paramètres du serveur WebSocket** → *Activer le serveur WebSocket*. Note le **port** (4455) et le **mot de passe** (*Afficher les informations de connexion*).
2. Dans OpenDeck : *Réglages → OBS Studio* → coche **Connecter OpenDeck à OBS**, saisis le port et le mot de passe → **Enregistrer et connecter**. L'état passe à *Connecté · nom de la scène*.
3. Ajoute les touches de la catégorie **OBS Studio**. Pour « Changer de scène » et « Couper une source », le bouton **↻** liste les scènes et sources d'OBS.

### Discord

Discord ne peut pas être piloté directement par un autre logiciel : OpenDeck utilise ses **raccourcis clavier globaux**.

1. Dans Discord : **Paramètres → Raccourcis clavier → Ajouter un raccourci**.
2. Crée *Activer/désactiver le mode muet* avec **Ctrl + Maj + M** et *Activer/désactiver le mode sourdine* avec **Ctrl + Maj + D** (ou d'autres, à recopier dans OpenDeck).
3. Les touches « Couper mon micro » et « Mode sourdine » d'OpenDeck sont des boutons à deux états : elles changent d'apparence à chaque appui.

### Volume par application

Dans une action **Volume**, le champ *Application* accepte le nom du programme (ex. `Spotify.exe`, `Discord.exe`). Le bouton **↻** liste les applications qui jouent du son en ce moment. Laisse vide pour le volume général.

### Effets sonores (soundboard)

Action **Jouer un son** → *Parcourir…* pour choisir un fichier mp3, wav, m4a… et régler son volume. Plusieurs sons peuvent se superposer ; **Arrêter les sons** les coupe tous.
Astuce pour les streamers : pour que le son passe dans le stream ou dans Discord, il faut qu'il soit capté par OBS / le micro virtuel (ex. capture de la sortie audio du PC).

### Requêtes web (domotique, webhooks)

Action **Requête web** : méthode (GET, POST, PUT), adresse et corps. Exemple avec Home Assistant :

- Méthode : `POST`
- Adresse : `http://homeassistant.local:8123/api/webhook/lumiere_bureau`
- Corps : `{}`

### Commandes

Action **Commande PowerShell / cmd** : exécute une commande, fenêtre masquée par défaut. Exemple : `Start-Process "C:\Jeux\MonJeu.exe"`.

---

## 7. Mises à jour

- **PC** : OpenDeck vérifie les nouvelles versions toutes les 6 heures. Quand il y en a une, un bouton **⬆ Mettre à jour** apparaît en haut de l'éditeur : un clic télécharge l'installateur, l'installe en silence et relance OpenDeck. *Réglages → À propos → Vérifier les mises à jour* force la vérification.
- **Tablette** : le PC récupère aussi la nouvelle appli Android et la propose à la tablette (bouton **⬆ Mettre à jour l'appli** dans la barre du haut). Ça fonctionne même si la tablette n'a pas accès à Internet. Android demande ensuite de confirmer l'installation.

Tes réglages et tes touches sont conservés lors des mises à jour.

---

## 8. Sécurité et vie privée

- L'**éditeur** n'est accessible que depuis le PC lui-même.
- En Wi-Fi, un appareil doit être **appairé avec le code** pour déclencher une action. *Réglages → Révoquer les tablettes appairées* annule tous les appairages.
- OpenDeck ne fonctionne que sur ton **réseau local** : rien ne passe par Internet, sauf la vérification des mises à jour sur GitHub (et les pochettes de YouTube Music, téléchargées par le PC).
- Le mot de passe OBS et l'autorisation Pear restent sur le PC et ne sont jamais envoyés à la tablette.

---

## 9. Dépannage

**La tablette ne trouve pas le PC**
- Vérifie qu'OpenDeck tourne sur le PC (icône près de l'horloge).
- Tablette et PC sur le **même réseau** (pas un réseau « invité » isolé).
- Pare-feu Windows : *Paramètres → Confidentialité et sécurité → Sécurité Windows → Pare-feu → Autoriser une application* → coche **OpenDeck** pour *Privé*.
- Le réseau Wi-Fi du PC doit être déclaré comme **réseau privé** dans Windows.
- En dernier recours, saisis l'adresse affichée en haut de l'éditeur (*Wi-Fi : 192.168.x.x:8765*).

**L'USB ne marche pas**
- Le débogage USB doit être activé et autorisé pour ce PC.
- `adb` doit être installé et dans le `PATH` (tester avec `adb devices` dans un terminal : la tablette doit apparaître comme *device*).

**« Code incorrect » à l'appairage**
- Le code change à chaque redémarrage d'OpenDeck : relis celui affiché dans l'éditeur.

**OBS : « Non connecté »**
- Serveur WebSocket activé dans OBS ? Port et mot de passe identiques ? OBS 28 ou plus récent ?

**Pear : « autorisation nécessaire » ou « injoignable »**
- Extension *API Server* activée dans Pear, port 26538. Clique de nouveau sur **Enregistrer et connecter** puis sur **Autoriser** dans Pear.

**La tuile « Morceau en cours » reste vide**
- Le lecteur doit apparaître dans le panneau média de Windows (touches de volume du clavier). Certains lecteurs ne le font pas ; pour YouTube Music, utilise Pear.

**Un raccourci Discord ne fait rien**
- Le raccourci doit être déclaré dans *Discord → Raccourcis clavier*, et identique dans OpenDeck.

**Une icône s'affiche comme un carré vide sur la tablette**
- Les vieilles versions d'Android ne connaissent pas les émojis récents : choisis-en un autre, ou importe une image.

**« Smart App Control a bloqué… » (Windows 11)**
- Smart App Control est activé et bloque les applications non signées. Désactive-le dans *Sécurité Windows → Contrôle des applications et du navigateur → Paramètres de Smart App Control* (voir la section 1, et l'avertissement sur la réactivation).
- Il peut s'activer **tout seul** après une période d'évaluation : si OpenDeck fonctionnait et ne se lance plus du jour au lendemain, c'est probablement lui.

**Un antivirus bloque OpenDeck**
- OpenDeck simule des touches et lance des programmes à la demande, ce qui peut alerter certains antivirus. Ajoute une exception pour `%LOCALAPPDATA%\Programs\OpenDeck`.

**« OpenDeck tourne déjà »**
- Une seule instance peut tourner : relancer OpenDeck réaffiche simplement sa fenêtre.

---

## 10. Fichiers et emplacements

| Quoi | Où |
|---|---|
| Logiciel | `%LOCALAPPDATA%\Programs\OpenDeck` |
| Configuration (touches, pages, réglages) | `%APPDATA%\OpenDeck\config.json` |
| Ports utilisés | TCP **8765** (pupitre et éditeur), UDP **8766** (détection automatique) |
| Pupitre dans un navigateur | `http://<ip-du-pc>:8765/deck` (n'importe quel téléphone ou ordinateur du réseau) |

Pour repartir de zéro : quitte OpenDeck, supprime `config.json`, relance.

---

## 11. Pour les développeurs

- Sources : [github.com/Kidou-Software/OpenDeck](https://github.com/Kidou-Software/OpenDeck), licence MIT.
- PC : application native en Rust (Tauri 2) : serveur HTTP (axum), intégrations Windows (API WinRT et Core Audio), fenêtre WebView2 pour l'éditeur (HTML/CSS/JS), icône de notification. Un seul exe d'environ 11 Mo, installé par Inno Setup.
- Android : une appli légère (WebView), compilée sans Gradle (`android/build.sh`).
- Compiler : `sh build.sh` (voir le README pour les prérequis). Publier une version : `sh scripts/set-version.sh X.Y.Z`, compléter `CHANGELOG.md`, puis `sh scripts/release.sh`.
