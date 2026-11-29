<p align="center">
  <a href="README.md">English</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.es.md">Español</a> ·
  <b>Français</b> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

<p align="center"><sub>Ceci est une traduction ; c'est le <a href="README.md">README</a> anglais qui fait foi.</sub></p>

<img alt="rustyfiles : un gestionnaire de fichiers pour Windows et macOS qui ne se bloque jamais. Écrit en Rust. Représenté par une fenêtre rustyfiles affichant un dossier de 100,000 fichiers, ouvert en 281 ms" src="docs/readme/cover.png" width="100%">

<p align="center">
  <b>Un gestionnaire de fichiers qui n'attend jamais le disque.</b><br>
  Onglets, double volet, archives qui s'ouvrent comme des dossiers et un aperçu avec <kbd>Space</kbd>.<br>
  Écrit de zéro en Rust, pour Windows et désormais pour macOS.
</p>

<p align="center">
  <a href="https://github.com/gelenmedya/rustyfiles/releases/latest"><img alt="Dernière version" src="https://img.shields.io/github/v/release/gelenmedya/rustyfiles?label=download&labelColor=232326&color=ff6a1a"></a>
  <a href="https://github.com/gelenmedya/rustyfiles/releases"><img alt="Téléchargements" src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fgelenmedya%2Frustyfiles%2Fbadges%2Fdownloads.json"></a>
  <img alt="Windows 11, x64 et ARM64" src="https://img.shields.io/badge/Windows_11-x64_%7C_ARM64-3d3d44?labelColor=232326">
  <img alt="macOS 26 sur Apple silicon et Intel, bêta" src="https://img.shields.io/badge/macOS_26-Apple_silicon_and_Intel_(beta)-3d3d44?labelColor=232326">
  <a href="https://github.com/gelenmedya/rustyfiles/releases/latest"><img alt="Chaque version est analysée sur VirusTotal : les rapports sont liés à la fin de ses notes de version" src="https://img.shields.io/badge/VirusTotal-every_release_scanned-3d3d44?labelColor=232326"></a>
  <a href="LICENSE"><img alt="Licence MIT" src="https://img.shields.io/badge/license-MIT-3d3d44?labelColor=232326"></a>
</p>

<p align="center">
  <a href="https://github.com/gelenmedya/rustyfiles/releases/latest/download/rustyfiles-win-Setup.exe"><img alt="Télécharger pour Windows" src="https://img.shields.io/badge/Download_for_Windows-FF6A1A?style=for-the-badge&logo=windows11&logoColor=white"></a>
  <a href="https://github.com/gelenmedya/rustyfiles/releases/latest/download/rustyfiles-mac.dmg"><img alt="Télécharger pour macOS (bêta)" src="https://img.shields.io/badge/Download_for_macOS_(beta)-232326?style=for-the-badge&logo=apple&logoColor=white"></a>
  <br>
  <a href="https://rustyfiles.com"><img alt="Site web" src="https://img.shields.io/badge/rustyfiles.com-232326?style=flat-square&logo=googlechrome&logoColor=white"></a>
  <a href="https://discord.gg/K2banZ36zJ"><img alt="Rejoindre le Discord" src="https://img.shields.io/badge/Discord-5865F2?style=flat-square&logo=discord&logoColor=white"></a>
  <a href="https://www.buymeacoffee.com/ozerguzel"><img alt="Offrez-moi un café" src="https://img.shields.io/badge/Buy_me_a_coffee-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
</p>

<table>
  <tr>
    <td width="33%" valign="top">
      <b>N'attend jamais le disque</b><br>
      Le listage, les icônes, les miniatures, le menu contextuel et chaque copie s'exécutent hors du thread de la fenêtre.
      Un partage réseau lent ou un dossier de 100,000 fichiers ne peut pas la figer.
    </td>
    <td width="33%" valign="top">
      <b>Le travail de l'Explorateur, fait plus vite</b><br>
      Onglets, double volet, archives comme dossiers, un index des noms pour une recherche instantanée, renommage en masse, annulation,
      et son propre moteur de copie : 14 fois plus rapide sur les petits fichiers.
    </td>
    <td width="33%" valign="top">
      <b>Gratuit et à vous</b><br>
      Aucun compte, aucune publicité, rien n'est envoyé nulle part. Sous licence MIT, chaque ligne est à lire.
      Les mises à jour s'installent discrètement en arrière-plan.
    </td>
  </tr>
</table>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/projects-dark.png">
  <img alt="rustyfiles affichant un dossier Projects en vue détaillée, avec des onglets, une barre de chemin et des dossiers épinglés dans la barre latérale ; la fenêtre est du verre posé sur le fond d'écran du bureau" src="docs/readme/projects-light.png" width="100%">
</picture>

<sub>Windows, avec le fond expérimental HyperGlass (Paramètres › Apparence). Par défaut, c'est Mica, comme dans l'Explorateur.</sub>

## À quelle vitesse

<img alt="Un test de vitesse présenté comme une liste rustyfiles : ouvrir un dossier de 100,000 fichiers prend 281 ms dans rustyfiles et 2,318 ms dans l'Explorateur de fichiers (8 fois plus rapide) ; un dossier de 2,000 images 278 ms contre 2,177 ms (8 fois) ; copier 10,000 petits fichiers 1.8 s contre 25.6 s (14 fois) ; extraire un ZIP de 10,000 fichiers 3.6 s contre 32.4 s (9 fois)" src="docs/readme/speed.png" width="100%">

Un dossier de 100,000 fichiers s'ouvre en 281 ms (l'Explorateur de fichiers : 2.3 s). Les chiffres viennent du test de vitesse
intégré à l'application, Paramètres › Test de vitesse, pour que vous puissiez les vérifier sur votre propre PC.

<details>
<summary><b>Chaque mesure, et la manière dont elle a été prise</b></summary>

#### Ouverture d'un dossier

Temps entre le lancement de l'application et le moment où la liste du dossier ne bouge plus, dans une nouvelle fenêtre, le dossier
étant déjà dans le cache de fichiers du système. Médiane de trois essais après un essai de chauffe.

| Dossier | rustyfiles | Explorateur de fichiers | [Files](https://files.community) |
|---|--:|--:|--:|
| Dossier vide | 281 ms | 1,006 ms | 813 ms |
| 1,000 fichiers | 284 ms | 2,214 ms | 1,893 ms |
| 10,000 fichiers | 286 ms | 2,221 ms | 1,053 ms |
| 100,000 fichiers | 281 ms | 2,318 ms | 4,069 ms |
| 2,000 images (miniatures) | 278 ms | 2,177 ms | 1,075 ms |
| Mémoire après le listage de 10,000 fichiers | 39 MB | 69 MB | 204 MB |

Mesuré sur une machine (Ryzen 7 9800X3D, SSD NVMe, Windows 11) le 2026-11-16, avec rustyfiles
0.8.6 et Files 4.3. rustyfiles et l'Explorateur ont chacun démarré un nouveau processus. Files tournait déjà en arrière-plan,
donc ses temps ne sont pas ceux d'un démarrage à froid ; il remplit aussi sa liste par étapes, et le temps compte jusqu'à ce que
l'image cesse de changer. La mémoire est le working set privé, le chiffre qu'affiche le Gestionnaire des tâches. Avec « Continuer à s'exécuter en arrière-plan »
activé, une nouvelle fenêtre rustyfiles ne démarre aucun processus et a affiché un dossier listé en 93–168 ms (2026-11-06, une version antérieure).

#### Un dossier de 100,000 fichiers qui change sans cesse

Le dossier est ouvert, un fichier est sélectionné, et environ 1,000 fichiers sont renommés par seconde en arrière-plan pendant 5 secondes :

| | |
|---|--:|
| Lancement jusqu'à un dossier listé (100,001 fichiers) | 315 ms |
| La liste suit les changements | toutes les ~750 ms |
| Relecture du dossier (thread d'arrière-plan) | ~70 ms |
| Travail sur le thread de l'interface par mise à jour | 7–8 ms |
| Sélection et curseur | restent sur le fichier sélectionné |

Temps des images pendant que ce même dossier est parcouru vers le bas puis vers le haut pendant 7.7 s, la sélection (donc le volet d'aperçu)
se déplaçant toutes les demi-secondes, et environ 680 fichiers par seconde renommés en arrière-plan, sur un écran à 200 Hz :

| | Médiane | p95 | p99 | Pire |
|---|--:|--:|--:|--:|
| Coût d'une image sur le thread de l'interface | 2.1 ms | 4.6 ms | 7.9 ms | 16.8 ms |
| Temps entre deux images | 3.3 ms | 5.3 ms | 9.9 ms | 17.3 ms |

2,182 images en 7.7 s ; une seule pause plus longue qu'une image à 60 Hz. Mesurez-le vous-même avec
`RUSTYFILES_TRACE_LIVE=1` et `RUST_LOG=warn,rf_app=info`, et journalisez les images avec
`GPUI_FRAME_LOG=frames.tsv`.

#### Nouvel onglet dans une fenêtre ouverte

| Dossier | Temps jusqu'à une liste stable |
|---|--:|
| 1,000 fichiers | ~48 ms |
| 10,000 fichiers | ~46 ms |
| 100,000 fichiers | ~129 ms |

Chaque onglet supplémentaire coûte environ 3 MB de mémoire (1 onglet : ~32 MB, 25 onglets : ~103 MB).

#### Recherche par nom de fichier

rustyfiles tient un index des noms des lecteurs locaux et répond aux recherches à partir de lui. Recherche de « rapor » dans tous
les sous-dossiers d'un dossier utilisateur contenant 3.6 millions de fichiers et de dossiers, chronométrée jusqu'à ce que les
résultats à l'écran cessent de changer :

| | Temps |
|---|--:|
| rustyfiles 0.4 | **0.38 s** |
| L'Explorateur de fichiers | 1.8 s (sa plus rapide sur 4 essais ; les autres ont pris 11–32 s) |

L'index ne stocke qu'une fois chaque nom différent : un lecteur de 4.8 millions d'entrées mais de seulement 490 mille noms différents
occupe 61 MB. Un surveillant de dossiers le tient à jour tant que rustyfiles tourne ; entre deux lancements, le journal des modifications
de NTFS (lu sans droits d'administrateur) indique quels dossiers ont changé, si bien qu'un démarrage ne les liste de nouveau qu'eux :
0.2 s pour C: ici, là où un parcours prend 30 s. Les données d'application, les caches, `node_modules` et `.git` sont exclus ; une recherche
lancée à l'intérieur de l'un d'eux parcourt le disque :

| `*.dll` sous `C:\Windows` (342,492 éléments, 116,851 dossiers, cache chaud) | Temps |
|---|--:|
| rustyfiles | **7.8 s** |
| `dir /s /b` | 53 s |
| PowerShell `Get-ChildItem -Recurse` | 105 s |

Elle cherche sur six threads à priorité d'arrière-plan, pour que le reste de la machine reste réactif, et ne suit pas les jonctions,
ce qui fait qu'elle trouve 454 doublons de moins.

#### Aperçu avec Space (DirectLook)

| Fichier | Contenu prêt, à partir de l'appui sur la touche |
|---|--:|
| JPEG, 3840 × 2160 | 24–86 ms |
| Code source, avec coloration syntaxique | 23–44 ms |
| Archive 7z (contenu listé) | 19–31 ms |
| MP3 (balises, paroles) | 27–32 ms |
| Vidéo H.264, 1080p | première image en 146–185 ms |

#### Archives

Lecture de RAR avec [rarchive](https://github.com/gelenmedya/rarchive), notre propre moteur, face à l'UnRAR officiel (décodage et
vérification de chaque CRC, archives dans le cache de fichiers) :

| Archive | UnRAR | rarchive |
|---|--:|--:|
| 1.3 GB, dictionnaire de 32 MB, 195 fichiers | 2.79 s | **0.28 s** (10×) |
| 400 MB solid | 0.95 s | **0.21 s** (4.5×) |
| 400 MB, 520 fichiers | 1.03 s | **0.063 s** (16×) |

#### Copie et extraction

Nos propres moteurs contre ceux de Windows (rustyfiles 0.8.6, 2026-11-16) :

| | Windows | rustyfiles |
|---|--:|--:|
| Copie de 10,000 petits fichiers réparties dans 100 dossiers (41 MB) | 25.6 s | **1.8 s** (14×) |
| Copie d'un fichier de 1 GB | 0.61 s | 0.44 s |
| Extraction d'un ZIP de 10,000 fichiers | 32.4 s | **3.6 s** (9×) |

La copie répartit les petits fichiers sur plusieurs dossiers, car des threads qui écrivent dans un même dossier s'attendent
mutuellement ; un seul gros fichier est limité par le disque, pas par le moteur. Il gère lui-même les conflits de noms (remplacer,
ignorer ou garder les deux), peut se mettre en pause et reprendre, peut vérifier chaque copie octet par octet et peut limiter sa vitesse.
Le script de test de copie est `crates/rf-win/examples/copybench.rs`.

Tous les chiffres : une machine (Ryzen 7 9800X3D, SSD NVMe, Windows 11), novembre 2026.

</details>

## Ce qu'il fait

- **Navigation.** Onglets que vous pouvez faire glisser hors de la fenêtre, sessions enregistrées, double volet, vues Détails, grille, liste et colonnes, regroupement, volet d'aperçu, étiquettes de couleur, la Shelf, partages réseau et FTP.
- **Fichiers.** Annuler et rétablir, renommage en masse, tailles de dossiers à la demande, utilisation du disque avec une treemap, le menu contextuel complet de l'Explorateur, glisser-déposer avec toutes les autres applications.
- **Archives.** ZIP, 7z, RAR, tar et ISO s'ouvrent comme des dossiers ; ZIP, 7z et tar peuvent y être modifiés.
- **Recherche.** Un index des noms de vos lecteurs, et la recherche rapide (<kbd>Alt</kbd>+<kbd>Space</kbd>) pour les applications, fichiers, signets et pages de paramètres de Windows.
- **Windows.** En option, le gestionnaire de fichiers par défaut, y compris <kbd>Win</kbd>+<kbd>E</kbd> et les boîtes Ouvrir et Enregistrer des autres applications.
- **49 langues**, suivant celle du système.

<details>
<summary><b>Chaque fonctionnalité en détail</b></summary>

**Navigation.** Onglets que vous pouvez réordonner en les faisant glisser ou sortir dans une nouvelle fenêtre. Enregistrez les onglets d'une fenêtre, volets divisés compris, comme une session nommée et rouvrez-la plus tard. Un nouvel onglet s'ouvre sur l'accueil ou sur le dossier où vous vous trouvez (Paramètres › Général). Double volet. Vues Détails, grille, liste et colonnes (la liste peut se remplir colonne par colonne, comme dans l'Explorateur), éléments compacts comme la vue compacte de l'Explorateur, regroupement, volet d'aperçu, recherche, étiquettes de couleur, la Shelf, bibliothèques, partages réseau et FTP. Une colonne d'état Git. Tailles de dossiers à la demande : cliquez sur « Calculer la taille » ; elles sont conservées d'un redémarrage à l'autre et peuvent afficher la taille sur le disque. « Afficher l'utilisation du disque » sur un dossier ou un lecteur liste ce qui prend la place, le plus gros en premier, à côté d'une treemap sur laquelle on peut cliquer. Les dossiers virtuels comme les Bibliothèques et la Galerie s'ouvrent dans rustyfiles, et les appareils que Windows liste dans Ce PC (téléphones reliés en USB ou via Phone Link) apparaissent dans la section Appareils de la page d'accueil. Les dossiers cloud que Windows connaît (OneDrive, Proton Drive, Dropbox, MEGA et d'autres) se trouvent dans la barre latérale.

**Fichiers.** Annuler et rétablir pour les renommages, copies, déplacements, suppressions vers la Corbeille et l'aplatissement de dossiers. Renommage en masse. Dupliquer, copier ou déplacer vers l'autre volet, et coller un texte copié ou une image comme nouveau fichier. Le menu contextuel complet de l'Explorateur avec Envoyer vers, glisser-déposer avec l'Explorateur, le bureau, les navigateurs et Outlook, et des zones de dépôt sur les onglets, dossiers épinglés, dossiers et programmes. Envoyez des fichiers à vos autres ordinateurs avec [Ferry](#ferry), et téléchargez avec [HyperDownload](#hyperdownload).

**Archives.** ZIP, 7z, RAR, la famille tar et ISO s'ouvrent comme des dossiers, y compris les ZIP, 7z et RAR protégés par mot de passe. Ajout, suppression et renommage à l'intérieur de ZIP, 7z et tar. Création de ZIP, 7z et tar.zst sur chaque cœur. La lecture est assurée par [rarchive](https://github.com/gelenmedya/rarchive), notre propre moteur en Rust pur (aussi [sur crates.io](https://crates.io/crates/rarchive)) : il décode une archive WinRAR de 1.3 GB dix fois plus vite que UnRAR.

**Windows.** En option, le gestionnaire de fichiers par défaut : les dossiers, <kbd>Win</kbd>+<kbd>E</kbd>, Ce PC et la Corbeille s'ouvrent dans rustyfiles. En option aussi, les boîtes Ouvrir, Enregistrer et Sélectionner un dossier des autres applications s'ouvrent dans rustyfiles (Paramètres › Avancé), et un bouton d'épingle à cet endroit conserve un dossier de départ pour chaque application. Les images et vidéos ouvertes dans Photos ou une autre application du Store arrivent avec leur dossier, pour que Précédent et Suivant fonctionnent. Les chemins `/select,` et `shell:` de l'Explorateur fonctionnent. Mica, le mode sombre et la couleur d'accentuation du système. Quand un jeu ou un rendu sature le GPU, le dessin passe au CPU puis revient, sans scintillement.

**Commandes dans la barre d'adresse.** Comme dans l'Explorateur : appuyez sur <kbd>Ctrl</kbd>+<kbd>L</kbd>, tapez `cmd`, `powershell`, `wt` ou `code .` et appuyez sur <kbd>Enter</kbd>. Le texte est d'abord pris pour un emplacement (un chemin, un lecteur, `%VAR%`, `shell:`) ; un dossier ou un fichier de ce nom dans le dossier ouvert l'emporte toujours. Ce n'est que s'il n'existe aucun emplacement de ce type que le premier mot est cherché comme programme, comme dans la boîte Exécuter, et lancé dans le dossier ouvert. Rien n'est lancé à partir d'une complétion, et aucun droit d'administrateur n'est demandé. Un interrupteur dans Paramètres › Fichiers et dossiers › Comportements permet de le désactiver.

**Organisation.** Des règles pour un dossier : conditions sur le nom, l'extension, le type, la taille et l'âge, et une action (déplacer, déplacer dans un dossier construit à partir d'un modèle, renommer, ou la Corbeille). Une exécution manuelle affiche chaque étape dans un aperçu et ne déplace rien avant Appliquer, et une exécution peut être annulée. Rien n'est supprimé définitivement et rien n'est écrasé. Les règles qui s'exécutent d'elles-mêmes sont désactivées par défaut.

**Recherche.** La recherche rapide (<kbd>Alt</kbd>+<kbd>Space</kbd>) trouve les applications, fichiers et dossiers, les signets du navigateur et les pages de paramètres de Windows. Ce que vous ouvrez souvent passe en premier, et ce que vous avez choisi auparavant pour les mêmes lettres est la première ligne.

**Langues.** 49 langues, suivant la langue d'affichage du système (ou choisissez-en une dans Paramètres › Général). L'interface est écrite en turc et en anglais ; les autres langues sont parties des formulations de la communauté Files et sont ensuite traduites automatiquement. Les noms et textes en écriture de droite à gauche se lisent de droite à gauche (merci à @ialhabbal) ; l'interface elle-même n'est pas encore miroir. Les corrections sont les bienvenues : chaque langue est un fichier JSON dans `crates/rf-app/locales/`.

</details>

<img alt="rustyfiles affichant un dossier de fonds d'écran Windows en vue grille, l'un d'eux sélectionné et montré dans le volet d'aperçu à droite, sur le fond HyperGlass" src="docs/readme/grid.png" width="100%">

## DirectLook

Sélectionnez un fichier et appuyez sur <kbd>Space</kbd> : vidéo et audio avec leur propre lecteur, images, texte et code, le contenu des archives, et une fiche de détails pour tout le reste. Les touches fléchées permettent de parcourir le dossier pendant qu'il reste ouvert. Il s'exécute comme son propre programme : une vidéo lourde ne pèse donc jamais sur le gestionnaire de fichiers. Si vous l'activez, il fonctionne aussi dans l'Explorateur et sur le bureau (Paramètres › DirectLook).

## Ferry

Envoyez des fichiers et des dossiers à rustyfiles sur vos autres ordinateurs du même réseau, à la manière d'AirDrop : clic droit › **Envoyer avec Ferry**. Désactivé tant que vous ne l'activez pas dans Paramètres › Ferry.

<img alt="Paramètres › Ferry avec deux appareils à proximité, un PC Windows jumelé avec sa vitesse mesurée et un MacBook avec une vitesse estimée ; une notification Windows demande s'il faut accepter des fichiers du MacBook, et la barre d'état affiche un transfert à 61 pour cent" src="docs/readme/ferry.png" width="100%">

<sub>Un dessin de Paramètres › Ferry avec des appareils inventés, dans les mots et la mise en page de l'application.</sub>

<details>
<summary><b>Comment fonctionne Ferry</b></summary>

- Chiffré de bout en bout (QUIC avec TLS 1.3), directement d'un appareil à l'autre : pas de serveur, pas de compte, rien ne quitte votre réseau.
- Jumelez vos appareils comme vous jumelez un Bluetooth : les deux affichent le même code à six chiffres. Les fichiers d'un appareil jumelé peuvent arriver sans demande ; pour les autres, on vous demande d'abord, dans une notification.
- Vous choisissez qui peut voir votre ordinateur : personne, vos appareils jumelés (par défaut), ou tout le monde pendant dix minutes. Tant que Paramètres › Ferry est ouvert, tout le monde peut le voir, afin qu'un nouvel appareil puisse le trouver.
- Un transfert interrompu reprend là où il s'était arrêté, et chaque fichier est vérifié avant de prendre son nom. Les fichiers reçus sont marqués comme téléchargés, si bien que SmartScreen demande confirmation avant qu'un programme parmi eux ne s'exécute.
- Chaque appareil affiche une vitesse estimée, et **Tester le débit** la mesure dans les deux sens en quelques secondes.
- L'application macOS parle le même protocole, décrit dans [docs/nearby-protocol.md](docs/nearby-protocol.md). Le pare-feu Windows peut demander à propos de Ferry : autorisez-le pour les réseaux privés.

</details>

## HyperDownload

Le gestionnaire de téléchargement de rustyfiles, un module complémentaire : Paramètres › Modules complémentaires › HyperDownload › **Installer**. Un fichier sur plusieurs connexions à la fois, mis en pause et repris là où il s'était arrêté, torrents et liens magnet, une page Téléchargements, et des vidéos qui se lisent dans DirectLook avant d'être terminées. C'est un programme à part ([code source](https://github.com/gelenmedya/hyperdownload), MIT), téléchargé seulement quand vous cliquez sur Installer, vérifié d'abord par sa somme SHA-256, et supprimable à tout moment.

## Expérimental sous Windows : HyperGlass, le Dock et le bureau

Désactivé par défaut et encore jeune : construit et essayé sur un seul PC à deux écrans. Attendez-vous à des aspérités, et signalez ce que vous trouvez. L'Explorateur continue de tourner en arrière-plan ; rien de Windows n'est retiré ni remplacé sur le disque.

<img alt="Un bureau avec le Dock de rustyfiles en bas (trois îlots : Démarrer et recherche, les applications épinglées et ouvertes, la zone de notification et l'horloge), le panneau Démarrer du Dock ouvert à gauche avec des applications épinglées et des fichiers récents, HyperSearch au milieu avec les applications trouvées pour adobe, et le centre de contrôle à droite avec le Wi-Fi, le Bluetooth, l'Ethernet, le morceau en cours de lecture, le volume et la luminosité" src="docs/readme/shell.png" width="100%">

<sub>Démarrer, HyperSearch et le centre de contrôle, assemblés à partir de trois captures d'écran du même bureau (ils ne s'ouvrent pas tous en même temps).</sub>

<details>
<summary><b>Ce que fait chaque élément</b></summary>

- **HyperGlass** (Paramètres › Apparence) est un cinquième fond : le fond de la fenêtre est un verre qui déforme et dépoli ce qui se trouve derrière.
- **Le Dock** (Paramètres › Dock, un seul interrupteur) place trois îlots de verre en bas de chaque écran, à la place de la barre des tâches de Windows : un panneau Démarrer et une recherche qui lui sont propres, les applications ouvertes et épinglées avec des aperçus de fenêtres, les icônes de la zone de notification, un centre de contrôle et un panneau de notifications. Tant qu'il est activé, un appui sur la touche Windows ouvre le panneau Démarrer du Dock, et <kbd>Alt</kbd>+<kbd>Tab</kbd> ouvre son sélecteur. Désactivez le Dock et ceux de Windows reviennent.
- **Le bureau** dessiné par rustyfiles vient avec le Dock : votre fond d'écran et vos icônes, avec une option pour les coins arrondis.
- **La luminosité de chaque écran.** Windows n'a un curseur que pour l'écran intégré d'un ordinateur portable ; le centre de contrôle du Dock en a un pour chaque écran. Les écrans externes se règlent par DDC/CI, que presque tous les écrans de bureau des quinze dernières années parlent par DisplayPort, HDMI et DVI. Si un écran n'a pas de curseur, vérifiez que DDC/CI est activé dans son propre menu ; certaines stations d'accueil, certains commutateurs KVM et certains adaptateurs ne le transmettent pas.

</details>

## macOS (bêta)

Le même gestionnaire de fichiers, dessiné nativement avec AppKit et Liquid Glass, sur le même cœur en Rust : onglets, double volet, toutes les vues, Quick Look avec <kbd>Space</kbd>, archives comme dossiers, renommage en masse, utilisation du disque, la Shelf, étiquettes de couleur, état Git, Se connecter à un serveur, Ferry et les mêmes 49 langues. Le Dock, le bureau, HyperSearch et DirectLook restent pour l'instant sous Windows, et la version Mac de HyperDownload suivra dans sa propre version. Mac à puce Apple silicon et Intel avec macOS 26 (Tahoe). Elle se met à jour toute seule, comme l'application Windows.

## Installation

**Windows.** [Télécharger rustyfiles-win-Setup.exe](https://github.com/gelenmedya/rustyfiles/releases/latest/download/rustyfiles-win-Setup.exe)
(environ 50 MB), puis ouvrez-le. Si Windows affiche « Windows a protégé votre PC », cliquez sur **Informations complémentaires**, puis sur
**Exécuter quand même** : le programme d'installation n'est pas encore signé numériquement, et chaque version est analysée sur
[VirusTotal](https://www.virustotal.com) (les rapports sont liés à la fin de ses notes de version).
rustyfiles s'ouvre tout seul et figure dans votre menu Démarrer. Pas de mot de passe administrateur ; les mises à jour s'installent discrètement en arrière-plan.

**macOS (bêta).** [Télécharger rustyfiles-mac.dmg](https://github.com/gelenmedya/rustyfiles/releases/latest/download/rustyfiles-mac.dmg),
ouvrez-le et glissez rustyfiles dans Applications. Il est signé et notarié par Apple, il s'ouvre donc comme n'importe quelle autre app Mac.

<details>
<summary><b>Scoop, version portable, ARM64, gestionnaire de fichiers par défaut, désinstallation</b></summary>

**Avec [Scoop](https://scoop.sh) :**

```powershell
scoop bucket add rustyfiles https://github.com/gelenmedya/scoop-rustyfiles
scoop install rustyfiles/rustyfiles
```

**Portable ou ARM64 :** une archive zip portable et un programme d'installation ARM64 (`rustyfiles-win-arm64-Setup.exe`) se trouvent sur la page des [Releases](https://github.com/gelenmedya/rustyfiles/releases). Windows 11 est requis (Windows 10 n'a pas été testé). Linux est prévu.

**Dossiers et <kbd>Win</kbd>+<kbd>E</kbd> dans rustyfiles :** activez Paramètres › Avancé › Définir comme gestionnaire de fichiers par défaut. Vous pouvez le désactiver à tout moment.

**Désinstallation** comme pour toute application, depuis Paramètres Windows › Applications. Tout ce que rustyfiles a modifié revient à l'Explorateur de fichiers.

**Les boîtes Ouvrir et Enregistrer des autres applications échouent ou plantent** après que les fichiers de rustyfiles ont été supprimés sans désinstallation (un antivirus, une mise à jour cassée) ? Relancer rustyfiles règle le problème. S'il ne démarre plus, cette commande PowerShell rend à chaque application la boîte de dialogue propre à Windows :

```powershell
Remove-Item -Recurse "HKCU:\Software\Classes\CLSID\{DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7}", "HKCU:\Software\Classes\CLSID\{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}"
```

</details>

<details>
<summary><b>Compilation à partir du code source</b></summary>

Il vous faut [Rust](https://rustup.rs) 1.95 ou plus récent, et les Visual Studio Build Tools avec la charge de travail « Développement Desktop en C++ » (une dépendance, zstd, compile du code C).

```powershell
git clone https://github.com/gelenmedya/rustyfiles
cd rustyfiles
.\scripts\install.ps1            # compile, puis installe pour votre utilisateur
.\scripts\install.ps1 -Default   # en fait aussi le gestionnaire de fichiers par défaut
.\scripts\install.ps1 -Uninstall
```

`cargo run --release -p rf-app --bin rustyfiles` le lance sans l'installer. L'application macOS se trouve dans `macos/` et
`crates/rf-mac`, en dehors de l'espace de travail Windows.

</details>

**Des questions ou des idées ?** Passez dire bonjour sur [Discord](https://discord.gg/K2banZ36zJ), ou visitez
[rustyfiles.com](https://rustyfiles.com).

## Sous le capot

<details>
<summary><b>Clavier</b></summary>

| Touches | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>T</kbd> / <kbd>Ctrl</kbd>+<kbd>W</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd> | Nouvel onglet, fermer l'onglet, rouvrir l'onglet fermé |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> ou <kbd>Alt</kbd>+<kbd>D</kbd> | Barre d'adresse |
| <kbd>Ctrl</kbd>+<kbd>F</kbd> | Recherche (<kbd>Enter</kbd> cherche aussi dans les sous-dossiers) |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> ou <kbd>F1</kbd> | Palette de commandes |
| <kbd>Ctrl</kbd>+<kbd>P</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>A</kbd> | Trouver un dossier visité, trouver un onglet |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>1</kbd> … <kbd>5</kbd> | Détails, grille, colonnes, cartes, liste |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>D</kbd>, <kbd>F6</kbd> | Double volet, changer de volet |
| <kbd>Shift</kbd>+<kbd>F5</kbd> / <kbd>Shift</kbd>+<kbd>F6</kbd> | Copier, déplacer vers l'autre volet |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>D</kbd> | Dupliquer |
| <kbd>Alt</kbd>+<kbd>P</kbd>, <kbd>Ctrl</kbd>+<kbd>B</kbd> | Volet d'aperçu, barre latérale |
| <kbd>Space</kbd> | DirectLook |
| <kbd>F2</kbd> | Renommer (renommage en masse avec plusieurs éléments sélectionnés) |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd> | Annuler, rétablir |
| <kbd>Ctrl</kbd>+<kbd>H</kbd> | Afficher les éléments masqués |

Chaque raccourci se modifie dans Paramètres › Actions : cliquez sur une commande, puis appuyez sur les nouvelles touches.

</details>

<details>
<summary><b>Organisation du projet</b></summary>

| Crate | Contenu |
|---|---|
| `crates/rf-app` | L'interface Windows, et ses deux programmes : `rustyfiles` et `directlook` (`src/look/`) |
| `crates/rf-win` | Intégration Windows et shell, le moteur des opérations sur les fichiers |
| `crates/rf-core` | Le modèle commun aux deux plateformes : emplacements, historique, entrées, formats |
| `crates/rf-archive` | Opérations sur les archives : parcourir, extraire, créer, modifier |
| `crates/rf-nearby` | Ferry, partagé avec l'application macOS |
| `crates/rf-player` | Le lecteur vidéo et audio de DirectLook |
| `crates/rustdecoder` | Notre propre moteur vidéo, en cours de développement : MP4/MOV et MKV/WebM ; H.264, HEVC, VP9 et AV1 décodés sur la carte graphique via D3D11 Video, bit à bit identiques à ffmpeg / dav1d dans ses tests ; ProRes et DNxHR sur le CPU ; audio et synchronisation A/V ([conception](docs/design/rustdecoder.md)) |
| `macos/`, `crates/rf-mac` | L'application macOS (AppKit) et son pont vers le cœur Rust |

L'interface Windows est construite avec [GPUI](https://gpui.rs), le framework derrière l'éditeur Zed. Sa couche Windows est un fork qui ajoute le basculement GPU/CPU :
[gelenmedya/gpui-pre-windows](https://github.com/gelenmedya/gpui-pre-windows).

</details>

<details>
<summary><b>Variables d'environnement</b></summary>

| Variable | Effet |
|---|---|
| `RUSTYFILES_RENDERER` = `gpu`, `cpu` ou `auto` | Impose l'endroit où la fenêtre est dessinée |
| `RUSTYFILES_CONFIG_DIR` = dossier | Garde les paramètres dans un autre dossier (usage portable) |
| `RUSTYFILES_MULTI_INSTANCE=1` | Autorise plusieurs copies en même temps (tests) |
| `RUSTYFILES_FRAME_LOG=1` | Journalise les temps d'image |
| `RUSTYFILES_LOOK_TRACE=1` | Écrit les temps de DirectLook sur stderr |
| `RUSTYFILES_MUTE=1` | DirectLook joue sans son (tests) |

Les paramètres sont enregistrés dans `%APPDATA%\rustyfiles\settings.toml`, ceux de DirectLook dans `directlook.toml` à côté.

</details>

<details>
<summary><b>Comment il est fabriqué</b></summary>

rustyfiles est écrit avec des outils de programmation par IA, et ce n'est pas un secret. Une personne décide de ce qui est construit et de la manière dont cela doit se comporter, teste chaque changement sur un vrai PC (deux écrans, usage quotidien) et écarte ce qui ne tient pas la route. L'IA écrit une grande part du code ; elle ne décide pas de ce qui est livré.

Ce qui maintient cette démarche honnête :

- **Tests.** Plus de 4,000 tests automatisés tournent avant chaque changement poussé.
- **Mesures.** Les chiffres de vitesse viennent d'un test intégré à l'application (Paramètres › Test de vitesse), si bien que chacun peut les vérifier sur sa propre machine.
- **Signalements.** Les bogues viennent des personnes qui utilisent l'application. Chaque issue reçoit une réponse, la correction se fait au grand jour, et la personne qui a signalé le problème est invitée à l'essayer avant la fermeture.
- **Le code.** Tout est ici, sous licence MIT, pour être lu et jugé.

Pourquoi Rust : un gestionnaire de fichiers doit rester rapide avec 100,000 fichiers dans un dossier, et ne jamais perdre les données de quiconque. Rust offre la vitesse sans ramasse-miettes, et écarte des familles entières de plantages avant la livraison. rustyfiles est une application neuve, écrite de zéro, et non une réécriture de l'Explorateur ; elle tourne à côté de l'Explorateur et ne modifie rien de Windows sur le disque.

</details>

## Statut

rustyfiles est jeune, et son auteur l'utilise chaque jour à la place de l'Explorateur. L'application macOS est une première bêta sur le même cœur, et Linux viendra ensuite. Les signalements de bogues et les pull requests sont les bienvenus.

## Référencé sur

- [AlternativeTo](https://alternativeto.net/software/rustyfiles/about/), comme alternative à l'Explorateur de fichiers
- [Awesome GPUI](https://github.com/zed-industries/awesome-gpui#productivity), dans la section Productivity
- [Awesome Rust](https://github.com/rust-unofficial/awesome-rust#file-manager), dans la section File manager
- [Scoop](https://scoop.sh), depuis son propre bucket (voir [Installation](#installation))

## Soutiens

rustyfiles est gratuit et le restera. Ces personnes soutiennent son développement sur [GitHub Sponsors](https://github.com/sponsors/gelenmedya) et [Buy Me a Coffee](https://buymeacoffee.com/ozerguzel). Merci !

- [mul0095](https://github.com/mul0095)

## Remerciements

rustyfiles repose sur le travail d'autres personnes et a emprunté beaucoup d'idées en chemin.

[Files](https://github.com/files-community/Files) a montré à quoi peut ressembler un gestionnaire de fichiers moderne pour Windows. Son jeu de fonctionnalités nous a servi de liste de contrôle, ses paramètres et sa mise en page ont façonné les nôtres, et son approche pour remplacer l'Explorateur comme gestionnaire de fichiers par défaut a guidé la nôtre. Merci à la communauté Files.

[GPUI](https://gpui.rs), le framework d'interface de l'éditeur [Zed](https://github.com/zed-industries/zed), dessine chaque pixel de rustyfiles sous Windows sur le GPU, et rend possible une fenêtre aussi rapide. Merci à l'équipe de Zed pour l'avoir construit et partagé, et à [Longbridge](https://github.com/longbridge/gpui-kit) pour gpui-kit, les composants sur lesquels nous nous appuyons.

DirectLook reprend l'idée de Quick Look sur macOS, et [QuickLook](https://github.com/QL-Win/QuickLook) de Paddy Xu, qui l'a apporté en premier sous Windows. rarchive a appris le format RAR à partir du code source d'UnRAR d'Alexander Roshal.

Construit avec [windows-rs](https://github.com/microsoft/windows-rs), [Velopack](https://velopack.io) (installation et mises à jour), les icônes [Lucide](https://lucide.dev), [zip](https://github.com/zip-rs/zip2),
[sevenz-rust2](https://github.com/hasenbanck/sevenz-rust), [tar](https://github.com/alexcrichton/tar-rs),
[notify](https://github.com/notify-rs/notify) et bien d'autres crates. Les images utilisent
[Bricolage Grotesque](https://github.com/ateliertriay/bricolage) d'Atelier Triay,
[Instrument Sans](https://fonts.google.com/specimen/Instrument+Sans) et
[Doto](https://fonts.google.com/specimen/Doto).

## Licence

MIT, voir [LICENSE](LICENSE). Le fork de GPUI conserve la licence Apache-2.0 de Zed dans son propre dépôt.
