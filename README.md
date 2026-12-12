# Vrac

Une seule fenêtre, légère, pour lancer ses jeux **Steam** (et, sous Windows, **Epic Games, Roblox et Minecraft**), plus ce qu'on ajoute à la main. Pour **Windows, Linux et macOS**.

*Vrac s'appelait « Lanceur » jusqu'à la version 0.10. Il reprend tout seul les réglages, les pochettes et la clé de l'ancienne version.*

Vrac ne remplace pas Steam ni Epic : il lit leurs fichiers locaux pour dresser la liste, puis leur demande de lancer le jeu, comme le ferait un raccourci.

![Le dernier jeu lancé en grand avec son image Steam, les onglets en pilules, les avatars des amis, puis les jeux installés triés par temps de jeu (bibliothèque de démonstration)](docs/jeux.jpg)

## Télécharger

| Système | Fichier | Taille |
|---|---|---|
| Windows 10 / 11 | [Vrac-windows.zip](https://github.com/Pierre-Dunand-Chatellet/Vrac/releases/latest/download/Vrac-windows.zip) | 3 Mo |
| Linux (x86_64) | [Vrac-linux-x86_64.tar.gz](https://github.com/Pierre-Dunand-Chatellet/Vrac/releases/latest/download/Vrac-linux-x86_64.tar.gz) | 5 Mo |
| macOS 11 ou plus (Apple Silicon et Intel) | [Vrac-macos.zip](https://github.com/Pierre-Dunand-Chatellet/Vrac/releases/latest/download/Vrac-macos.zip) | 9 Mo |

Rien à installer : on extrait et on lance. Il faut Steam sur l'ordinateur, lancé au moins une fois.

- **Windows** : l'exécutable n'est pas signé, Windows peut afficher « Windows a protégé votre ordinateur » : « Informations complémentaires », puis « Exécuter quand même ».
- **Linux** : `./Vrac`, ou `./installer.sh` pour l'ajouter au menu des applications (pour ton compte seulement). `zenity` ou `kdialog` pour « Changer la pochette » et « Ajouter un jeu ».
- **macOS** : l'application n'est pas signée par Apple : clic droit sur Vrac, « Ouvrir », puis « Ouvrir » (une seule fois).

Les LISEZMOI du zip et de l'archive expliquent le reste. Page de présentation : <https://dunandchatellet.fr/vrac/>

## Ce qu'il fait

- Le dernier jeu lancé occupe le haut de la fenêtre : sa grande image et son logo Steam, son temps de jeu, sa taille, un bouton Jouer et un bouton Favori.
- Une barre d'icônes à gauche : Jeux, Profil, Rescanner, Réglages.
- Onglets par provenance, en pilules : Steam, Epic, Autres, Tout. Tous les jeux Steam du compte sont dans le même onglet.
- Jeux installés et à installer dans deux blocs ; un clic sur un jeu non installé lance son installation.
- Temps de jeu et dernier lancement lus dans les données de Steam ; tri par temps de jeu, par récents ou de A à Z ; filtres Tous, Installés, Favoris, Masqués.
- Amis Steam : leurs avatars en haut à droite, la liste complète au clic ; un clic sur un ami ouvre la discussion dans Steam. Avec une clé d'API Steam facultative : qui est en ligne et à quoi il joue.
- Clic droit : ouvrir le dossier, page du magasin, changer la pochette, masquer, désinstaller.
- Clavier : taper pour chercher, flèches et Entrée pour lancer, Échap pour effacer, F5 pour rescanner.
- Profil : heures totales, jeux les plus joués, derniers lancés.
- Réglages : comportement au lancement d'un jeu, couleur (12 au choix, ou n'importe laquelle avec la roue), taille des pochettes, effets visuels (fond transparent et animations, un seul interrupteur pour tout couper), jeux ajoutés à la main, clé d'API, diagnostic.
- Se réduit ou se ferme au lancement d'un jeu, au choix ; retient la taille de la fenêtre.
- Sous Windows, pas de barre de titre du système : les boutons réduire, agrandir et fermer sont dans la barre du haut de l'appli, qu'on glisse pour déplacer la fenêtre (double-clic : agrandir).
- Fond de fenêtre transparent : flouté sous Windows 11 (effet « Acrylique » du système, qui suit les « Effets de transparence » de Windows), simplement translucide sous Windows 10, macOS et Linux. Le grand bandeau se fond dans ce fond. Réglages > Transparence : un curseur, d'« opaque » à « transparent ». Réglages > Effets visuels > Désactivés : fond opaque et plus aucune animation.
- Animations douces (0,1 à 0,26 s, ralenti en fin de mouvement) : la pilule blanche glisse d'un onglet à l'autre, les pochettes se soulèvent au survol, les images apparaissent en fondu, le grand bandeau se replie quand un filtre le cache, le panneau des amis et les messages glissent légèrement, la flèche Rescanner fait au moins un tour complet à chaque recherche (clic, F5, retour dans la fenêtre) et ralentit quand c'est fini. À part elle, rien n'est animé au clavier. Réglages > Animations : Douces par défaut, Réduites (fondus seulement, rien ne bouge), Aucune, ou « Comme le système » (Windows : Effets d'animation ; macOS : Réduire les animations ; Linux : réglage Animations de GNOME), suivi en direct si on le change pendant que l'appli est ouverte.

  ![Les onglets, le survol des pochettes et le bandeau qui se replie avec le filtre « Installés » (bibliothèque de démonstration, filmée sous Windows par la CI : le fond y est gris uni, faute de carte graphique pour le flou)](docs/animations.gif)

  Visites complètes filmées par la CI, mode Douces : [Windows 11](docs/windows-animations.mp4) et [macOS](docs/macos-animations.mp4) (52 s chacune, sur des machines sans carte graphique : moins fluide que sur un vrai PC, et sous Windows le flou Acrylique y est remplacé par le gris uni que Windows met quand il ne peut pas flouter).

- Lisible par les lecteurs d'écran (Narrateur, NVDA, VoiceOver, Orca) : chaque bouton, onglet et pochette a un nom.
- Même programme, même code sur les trois systèmes : seul `src/plat.rs` change d'un système à l'autre.

![Le menu du clic droit](docs/menu.jpg)

![Le panneau des amis Steam](docs/amis.jpg)

![L'onglet Profil : chiffres, jeux les plus joués en tubes, derniers lancés](docs/profil.jpg)

## Comment ça marche

- **Rust** avec [eframe / egui](https://github.com/emilk/egui) (OpenGL). Un seul fichier source, `src/main.rs`. Police : Schibsted Grotesk (licence SIL OFL, dans `assets/fonts`). L'exécutable pèse 7 Mo et ne dépend que de Windows.
- **Steam** : la liste complète vient du cache local (`appcache/appinfo.vdf` et `packageinfo.vdf`), les jeux installés des manifestes `appmanifest_*.acf`, le temps de jeu de `userdata/<compte>/config/localconfig.vdf`. Le compte est celui marqué `MostRecent` dans `config/loginusers.vdf`. Aucun compte à saisir. Aucune clé d'API nécessaire : la clé ne sert qu'au statut des amis, si on le veut.
- **Amis Steam** : bloc `"friends"` de `localconfig.vdf` (nom et avatar de chaque personne), sans le compte en cours. Steam y garde aussi des gens croisés récemment : sans clé, la liste peut en contenir. Avatars téléchargés depuis `avatars.steamstatic.com` et mis en cache comme les pochettes. Avec une clé d'API Web Steam saisie dans les Réglages : la vraie liste d'amis, et qui est en ligne ou en jeu, via `api.steampowered.com` une fois par minute. La clé est gardée dans le Gestionnaire d'identification de Windows (« Vrac/steam-api-key »), le trousseau de macOS ou, sous Linux, le trousseau du bureau via `secret-tool` ; si aucun n'est disponible, en clair dans `state.json` (les Réglages le disent). Une clé déjà présente dans `state.json` y est déplacée au premier lancement. Un clic sur un ami ouvre `steam://friends/message/<id>`.
- **Epic** : manifestes et cache du catalogue du lanceur Epic (`%ProgramData%\Epic\EpicGamesLauncher\Data`). La liste « à installer » vient de ce cache : elle peut contenir des jeux qu'on ne possède pas. Epic ne garde pas le temps de jeu sur le PC. Le même cache donne la pochette, l'image large et le logo (`DieselGameBoxTall`, `DieselStoreFrontWide`, `DieselGameBoxLogo`).
- **Pochettes et grande image** : cache de Steam (`appcache/librarycache/<appid>/`, dont `library_hero.jpg` et `logo.png`), puis serveurs d'images de Steam et d'Epic (`curl.exe`), puis le dossier du jeu ; gardées dans `%LOCALAPPDATA%\Vrac\covers`. Pour Epic, la grande image et le logo viennent du catalogue Epic ; s'ils manquent, et pour les jeux ajoutés à la main, la grande image est la pochette floutée, avec le nom du jeu écrit en grand.
- **Réglages** : `%APPDATA%\Vrac\state.json`.
- Variable d'environnement `VRAC_STEAM` pour imposer le dossier de Steam (installation hors norme, essais), et `VRAC_API` pour remplacer l'adresse de l'API Steam (essais).

## Compiler

Le fichier `.github/workflows/compiler.yml` compile pour les trois systèmes, lance les tests, ouvre l'application sur un écran virtuel avec un faux Steam et fabrique les archives. Sous Windows, il fait aussi une visite guidée de l'appli (`ci/capture_windows.ps1`, OpenGL logiciel de Mesa), en garde des captures et une vidéo, et vérifie qu'une clé laissée dans `state.json` passe dans le Gestionnaire d'identification.


Il faut la chaîne Rust (cible `x86_64-pc-windows-gnu` ou `-msvc`) :

```
cargo build --release
cargo test --release
cargo test --release -- --ignored --nocapture   # essai sur le vrai PC : dépend de l'installation Steam/Epic
```

## Limites

- Epic Games, Roblox et Minecraft : trouvés tout seuls sous Windows seulement (Roblox et Minecraft aussi sous macOS s'ils sont dans Applications, non vérifié). Epic n'a pas de lanceur pour Linux.
- Les versions Linux et macOS ont été compilées et ouvertes sur des machines virtuelles de GitHub (faux dossier Steam, `ci/faux_steam.py`), jamais avec un vrai Steam sous Linux ni sur un vrai Mac.
- Windows : essayé jusqu'ici sur un seul PC. Si Steam change le format de son cache, un bandeau le dit et seuls les jeux installés sont listés.
- GOG, EA, Ubisoft Connect et Battle.net ne sont pas détectés : « Ajouter un jeu… » dans les Réglages.

## À propos

Application **codée avec l'IA** (Claude) : je ne programme pas en Rust. Le besoin, les couleurs, le choix de la maquette et les essais sur ma propre bibliothèque sont de moi. Voir [Pierre Dunand-Chatellet](https://dunandchatellet.fr/).

Les pochettes appartiennent à leurs éditeurs ; Steam et Epic Games sont des marques de leurs propriétaires. Aucune licence n'est donnée pour l'instant.
