# Journal des versions

## 1.2.1

- Éditeur : le glisser-déposer remarche (actions de la bibliothèque vers les touches, déplacement des touches).
- Raccourcis clavier : touches envoyées avec leur code physique et tenues un instant, pour que Discord et les jeux
  les reconnaissent.
- Discord : l'aide de l'éditeur explique comment régler les raccourcis globaux (micro, sourdine) pour qu'ils marchent
  même quand Discord n'est pas au premier plan.

## 1.2.0

- **Application PC réécrite en Rust (Tauri 2)** : un seul exe de 11 Mo au lieu d'un dossier Python de 55 Mo,
  démarrage instantané, moins de mémoire. Mêmes fonctions, même éditeur, la tablette n'a rien à changer.
- L'adresse Wi-Fi affichée ignore les cartes réseau virtuelles (VirtualBox, Hyper-V…).
- L'infobulle de l'icône près de l'horloge signale une mise à jour disponible.
- **Depuis la 1.1.0 :** télécharge et lance `OpenDeck-Setup.exe` une fois à la main (le bouton de mise à jour de la 1.1.0
  ne relance pas l'installation). Les mises à jour suivantes se feront toutes seules.

## 1.1.0

Grosse mise à jour : OpenDeck devient une vraie application Windows, avec des intégrations façon Stream Deck.

**À télécharger :** `OpenDeck-Setup.exe` (PC, installateur) et `OpenDeck.apk` (tablette). Guide complet en PDF : `OpenDeck-Guide.pdf`.

PC
- Vraie application Windows : fenêtre dédiée, icône dans la zone de notification (fermer la fenêtre laisse OpenDeck actif pour la tablette), lancement au démarrage de Windows.
- Installateur, sans droits administrateur ; les mises à jour suivantes s'installent toutes seules.
- Éditeur repensé : bibliothèque d'actions à glisser sur les touches, styles (dégradé, image de fond, couleur du texte), boutons à deux états, actions enchaînées, capture des raccourcis clavier.
- Intégrations :
  - morceau en cours avec la pochette (Spotify, navigateurs, VLC… tout lecteur du panneau média de Windows) ;
  - YouTube Music avec **Pear Desktop** (lecture, j'aime, aléatoire, volume…) ;
  - **OBS Studio** (stream, enregistrement, scènes, sources, replay, caméra virtuelle) ;
  - **Discord** (micro, sourdine), volume par application, effets sonores, webhooks.
- Les touches s'allument selon l'état réel : en direct, enregistrement, scène active, son coupé, lecture en cours, titre aimé.

Tablette
- Animation de démarrage (la même que sur le PC).
- Changement de page en glissant le doigt, indicateur de page discret.
- Animations quand une touche est ajoutée, supprimée ou modifiée.

Documentation
- Guide complet : installation, connexion, éditeur, intégrations, dépannage. Avertissement **Smart App Control** pour Windows 11.

## 1.0.0

Première version.

- Serveur Windows : actions (multimédia, raccourcis, texte, programmes, sites, commandes, système), infos du PC en direct.
- Éditeur web : pages, grille, boutons, icônes émoji ou image, couleurs, apparence, import/export.
- Appli Android (7.0+) : détection automatique du PC en USB (adb), par appel Wi-Fi ou par analyse du réseau local ;
  le PC est reconnu par son identifiant (IP dynamique gérée), reconnexion automatique, choix si plusieurs PC ; appairage par code.
- Mises à jour intégrées depuis GitHub Releases, pour le PC et la tablette.
