<p align="center">
  <picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/banner.png"><img src="assets/readme/banner.gif" alt="Illustration de Cartshard : des cartouches tombent derrière le logo, avec des pixels carrés à gauche et des formes lisses à droite" width="100%"></picture>
</p>

<h1 align="center">Cartshard</h1>

<h3 align="center">Restauration numérique et terrain de jeu pour les consoles oubliées.</h3>

<p align="center">
  Cartshard est un <b>émulateur avec un compilateur JIT</b> : pendant qu'un jeu tourne, il traduit son code en code x86-64.<br>
  Nous étudions une machine que l'histoire a laissée de côté, nous écrivons comment elle marche,<br>
  et nous rendons ses jeux jouables sur les PC d'aujourd'hui. Une console après l'autre.
</p>

<p align="center">
  <a href="#feuille-de-route"><img alt="État : la version 1.0 est terminée et prête" src="https://img.shields.io/badge/version-1.0%20pr%C3%AAte-5C7457?style=for-the-badge&labelColor=2F4033"></a>
  <a href="#consoles"><img alt="Consoles : une, la Gamate" src="https://img.shields.io/badge/consoles-1-5C7457?style=for-the-badge&labelColor=2F4033"></a>
  <a href="../../wiki/Windows-and-Linux-fr"><img alt="Windows x86-64 : testé sous Windows 11" src="https://img.shields.io/badge/Windows%2011-test%C3%A9-5C7457?style=for-the-badge&labelColor=2F4033"></a>
  <a href="../../wiki/Windows-and-Linux-fr"><img alt="Linux x86-64 : testé" src="https://img.shields.io/badge/Linux-test%C3%A9-5C7457?style=for-the-badge&labelColor=2F4033"></a>
  <a href="rust-toolchain.toml"><img alt="Rust 1.100.1" src="https://img.shields.io/badge/Rust-1.100.1-7F9A76?style=for-the-badge&labelColor=2F4033"></a>
  <a href="#licence"><img alt="Licence : GPL 3.0 ou ultérieure" src="https://img.shields.io/badge/licence-GPL--3.0%20ou%20ult%C3%A9rieure-7F9A76?style=for-the-badge&labelColor=2F4033"></a>
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Français</b>
</p>

<p align="center">
  <a href="#la-mission">Mission</a> ·
  <a href="#consoles"><b>Consoles</b></a> ·
  <a href="#un-seul-lecteur-pour-toutes">Le lecteur</a> ·
  <a href="#comment-ça-marche">Fonctionnement</a> ·
  <a href="#construire-et-jouer">Construire</a> ·
  <a href="#feuille-de-route">Feuille de route</a> ·
  <a href="../../wiki/Home-fr"><b>Wiki</b></a> ·
  <a href="#contribuer">Contribuer</a> ·
  <a href="#droit-éthique-et-ia">Droit</a>
</p>

> [!IMPORTANT]
> **La version 1.0 est terminée et prête.** Une console fonctionne, sous Windows et Linux. Tu peux la
> [télécharger](https://github.com/0x0FF5E7/cartshard/releases/latest) ou la [construire](#construire-et-jouer) toi-même. Le projet n'a rien comparé avec une vraie console. La
> bannière est une illustration. Dans toutes les autres animations, le jeu et les menus viennent du code de dessin du programme : seuls le
> cadre, les étiquettes et le pointeur ont été ajoutés.

<p align="center"><img src="assets/readme/divider.svg" alt="" width="100%"></p>

## Ce que Cartshard est, et ce qu'il n'est pas

Cartshard est un **émulateur avec un compilateur JIT**, aussi appelé recompilateur dynamique : il traduit le code d'un jeu pendant que le
jeu tourne, et un interpréteur exécute chaque partie jusqu'à ce que sa version native soit prête. Ce n'est **pas un recompilateur
statique** : il ne change pas un jeu en programme natif autonome, et il ne garde aucun code compilé sur le disque. Le wiki
[compare les trois méthodes](../../wiki/Native-Code-fr#ce-que-cartshard-est-et-ce-quil-nest-pas), et dit quand la méthode statique a du sens.

## La mission

Certaines consoles ont disparu avant que le grand public n'en entende parler. Leurs jeux existent encore, mais peu de gens peuvent les
lancer, et moins encore savent expliquer comment la machine marchait. Cartshard réunit quatre métiers pour changer cela :

| | |
|---|---|
| <img src="assets/readme/craft-archaeology.svg" alt="" width="44"> | **Archéologie du logiciel.** Rassembler ce qu'on sait d'une machine, nommer chaque source, et dire ce que personne ne sait |
| <img src="assets/readme/craft-reverse-engineering.svg" alt="" width="44"> | **Rétro-ingénierie.** Transformer les questions ouvertes en expériences que chacun peut refaire |
| <img src="assets/readme/craft-compiler.svg" alt="" width="44"> | **Compilation.** Traduire le code d'un jeu en code machine x86-64 pendant qu'il tourne, au lieu d'interpréter chaque instruction |
| <img src="assets/readme/craft-preservation.svg" alt="" width="44"> | **Préservation.** Garder le comportement d'origine, et le rendre facile à lancer, à étudier et à expliquer |

<p align="center"><img src="assets/readme/divider.svg" alt="" width="100%"></p>

## Consoles

Cartshard est une collection. Chaque console y entre de la même façon : son matériel est décrit, sa machine est ajoutée à l'émulateur, et
elle reçoit un jeu original que chacun peut lancer et partager. La Gamate a ouvert la liste. Les suivantes la rejoindront ici.

<p align="center">
  <a href="#la-gamate-la-première-console"><picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/console-gamate.png"><img src="assets/readme/console-gamate.gif" alt="Console 01, la Gamate : 1990, un processeur 6502, 160 pixels sur 150, quatre nuances de vert. Son jeu d'exemple tourne sur la carte" width="38%"></picture></a>
  &nbsp;
  <a href="../../wiki/Adding-a-Console-fr"><img src="assets/readme/console-next.png" alt="Console 02 : une place vide, pas encore choisie" width="38%"></a>
</p>

| N° | Console | Fabriquée par | Processeur | Image | Jeu d'exemple | État |
|---|---|---|---|---|---|---|
| **01** | [**Gamate**](#la-gamate-la-première-console) | Bit Corporation, 1990 | Famille 6502, 2,2 MHz | 160 × 150, 4 nuances | [*Lantern Run*](#lantern-run-son-jeu-dexemple) | <img src="assets/readme/works.svg" alt="Marche" width="24"> Modèle pour les suivantes |
| **02** | *Pas encore choisie* | | | | | <img src="assets/readme/planned.svg" alt="Prévu" width="24"> [Ce qui fait une bonne candidate](#les-prochaines-consoles) |

### La Gamate, la première console

La Gamate est une console portable de **Bit Corporation**, une entreprise taïwanaise, sortie en 1990. Elle affrontait des portables bien
plus connues et a disparu quelques années plus tard. On lui connaît [61 jeux](../../wiki/Gamate-fr#carte-didentité).

| | |
|---|---|
| **Processeur** | NCR 65CX02 à 2,2 MHz. Il se comporte comme le premier 6502, malgré son nom |
| **Mémoire** | 1 Ko pour travailler, et 16 Ko pour l'image |
| **Écran** | 160 × 150 pixels, quatre nuances, 60,8 images par seconde |
| **Son** | Trois ondes carrées, un bruit et une enveloppe, en stéréo |
| **Commandes** | Huit boutons, et un câble entre deux consoles |
| **Cartouches** | De 16 à 512 Ko dans les copies connues |

C'est une bonne première patiente, parce qu'elle fait tout à sa façon :

- **Ni sprites, ni tuiles.** Le processeur dessine chaque objet à la main, huit pixels à la fois.
- **Aucune pause entre deux images.** Un jeu n'a jamais de moment caché pour dessiner, donc les objets peuvent clignoter.
- **Un verrou dans la cartouche.** Une petite puce cache le jeu jusqu'à ce que la console lui envoie le nom de l'entreprise.

Chaque fait a sa source sur les [pages de la Gamate](../../wiki/Gamate-fr) : matériel, son, démarrage,
[BIOS libre](../../wiki/Gamate-BIOS-and-Boot-fr), [expériences](../../wiki/Gamate-Research-Log-fr), et ce qui reste
[inconnu](../../wiki/Open-Questions-fr#matériel-de-la-gamate).

### *Lantern Run*, son jeu d'exemple

<p align="center">
  <picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/lantern-run.png"><img src="assets/readme/lantern-run.gif" alt="Lantern Run : le titre apparaît, puis un personnage avec une lanterne court dans la nuit et saute par-dessus des lampadaires et des rochers, jusqu'à en toucher un" width="70%"></picture>
</p>

Aucun jeu commercial ne peut entrer dans ce dépôt. Nous en avons donc écrit un pour la Gamate, à partir de rien : son code, ses images et
ses lettres.

- **Le jeu.** Cours dans la nuit et saute par-dessus les rochers et les lampadaires. **Start** commence, **A** saute. La course accélère à
  100 et à 200 points.
- **La cartouche.** 32 Ko, en [assembleur 6502](consoles/gamate/asm/lantern_run.s), écrite pour la machine que nos pages décrivent.
  Personne ne l'a encore essayée sur une vraie Gamate.
- **Ce qu'il nous apprend.** Sur cette machine, un objet effacé puis redessiné clignoterait. Ici, le personnage a pour lui seul une des deux
  couches de l'image, et chaque nouveau dessin s'écrit par-dessus l'ancien.
- **Ce qu'il prouve.** Les tests [y jouent en regardant son image](consoles/gamate/tests/lantern_run.rs), et comparent 100 000 de ses
  images entre le code natif et l'interpréteur.

Toutes les animations du programme sur cette page montrent ce jeu. Essaie-le avec [une seule commande](#construire-et-jouer).

### Les prochaines consoles

Une entrée de la collection a cinq parties. La Gamate montre à quoi ressemble chacune :

| | Chaque console reçoit | Pour la Gamate |
|---|---|---|
| **1** | Ses pages sur le matériel, avec une source pour chaque fait | [Douze sujets](../../wiki/Consoles-fr#les-sujets-dune-console), sous les mêmes noms pour chaque console |
| **2** | Sa machine, dans un dossier derrière [une interface](../../wiki/Console-Interface-fr) | [`consoles/gamate`](consoles/gamate) |
| **3** | Un jeu d'exemple original | *Lantern Run* |
| **4** | Un BIOS libre, si la machine en a besoin | [Notre BIOS](../../wiki/Gamate-BIOS-and-Boot-fr), écrit sans lire l'original |
| **5** | Une preuve : le code natif et l'interpréteur sont d'accord après chaque image | [100 000 images](../../wiki/Testing-fr#les-deux-modes-côte-à-côte) |

Le reste est commun. Bibliothèque, sauvegardes, rembobinage, thèmes et export appartiennent au lecteur, pas à une console. L'interface n'a
servi qu'à une console jusqu'ici, et la deuxième montrera
[où elle est trop étroite](../../wiki/Adding-a-Console-fr#ce-que-le-moteur-suppose-aujourdhui).

**Tu connais une machine oubliée ?** Les meilleures candidates sont simples, bien documentées, et n'ont aucun bon moyen d'être jouées
aujourd'hui. [Voir comment une console est ajoutée](../../wiki/Adding-a-Console-fr).

<p align="center"><img src="assets/readme/divider.svg" alt="" width="100%"></p>

## Un seul lecteur pour toutes

<picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/modes.png"><img src="assets/readme/modes.gif" alt="La même course deux fois : des pixels carrés avec leur grille en mode LCD à gauche, des contours plus fins et des couleurs chaudes en mode HD à droite. La limite entre les deux se déplace" width="100%"></picture>

**LCD**, à gauche, reste proche du petit écran de la console. **HD**, à droite, dessine des contours plus fins avec une règle fixe, ici
dans le thème Sunset. La même machine tourne derrière les deux : le jeu lui-même ne change jamais.

<picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/themes.png"><img src="assets/readme/themes.gif" alt="Une course coupée en quatre bandes qui glissent sur l'image, dans les thèmes de couleurs Sunset, Neon, Ember et Ocean" width="100%"></picture>

Une course, quatre des [thèmes de couleurs](../../wiki/Feature-Themes-and-Presets-fr). Tu peux aussi créer le tien à partir d'une seule couleur.

<table>
  <tr>
    <td width="50%"><picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/rewind.png"><img src="assets/readme/rewind.gif" alt="Le jeu avance, puis remonte le temps, avec une ligne de temps en dessous" width="100%"></picture></td>
    <td width="50%"><picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/filters.png"><img src="assets/readme/filters.gif" alt="Le même jeu avec quatre réglages des filtres, l'un après l'autre" width="100%"></picture></td>
  </tr>
  <tr>
    <td><a href="../../wiki/Feature-Saves-and-Rewind-fr"><b>Rembobinage.</b></a> Garde une touche enfoncée, et le dernier saut n'a jamais eu lieu.</td>
    <td><a href="../../wiki/Feature-Picture-and-Filters-fr"><b>Filtres.</b></a> 1 : grille et rémanence. 2 : ombre des pixels. 3 : une vieille télévision. 4 : HD.</td>
  </tr>
</table>

<picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/menus.fr.png"><img src="assets/readme/menus.fr.gif" alt="Le programme : un clic sur une jaquette de la bibliothèque lance le jeu, puis les menus passent l'image en HD et essaient trois thèmes de couleurs sur le jeu en pause" width="100%"></picture>

Les [menus](../../wiki/User-Interface-fr), de la bibliothèque au jeu et retour. Ils sont faits pour une souris, un clavier ou une manette, en
français et en anglais.

### Ce qui marche aujourd'hui

<img src="assets/readme/works.svg" alt="Marche" width="24"> marche, avec des tests automatiques · <img src="assets/readme/experimental.svg" alt="Expérimental" width="24"> écrit, mais pas encore essayé ou jugé en conditions réelles · <img src="assets/readme/planned.svg" alt="Prévu" width="24"> prévu

| | |
|---|---|
| <img src="assets/readme/works.svg" alt="Marche" width="24"> | **[Compilateur JIT](../../wiki/Recompiler-fr)** : du code natif qui garde le nombre de cycles de chaque instruction |
| <img src="assets/readme/works.svg" alt="Marche" width="24"> | **[Windows et Linux](../../wiki/Windows-and-Linux-fr)**, x86-64. Testé sous Windows 11, avec [toute la liste de vérifications](../../wiki/Windows-and-Linux-fr#à-vérifier-sur-un-vrai-pc-windows) |
| <img src="assets/readme/works.svg" alt="Marche" width="24"> | **[Clavier, souris et manette](../../wiki/Feature-Controls-fr)**. Testés avec une manette Xbox sous Windows 11, vibrations comprises |
| <img src="assets/readme/works.svg" alt="Marche" width="24"> | **[Image HD](../../wiki/Feature-Picture-and-Filters-fr)**, thèmes de couleurs, filtres LCD et télévision, filtres RetroArch |
| <img src="assets/readme/works.svg" alt="Marche" width="24"> | **[Sauvegardes](../../wiki/Feature-Saves-and-Rewind-fr)** sur dix emplacements, reprise, rembobinage, avance rapide, [enregistrements](../../wiki/Feature-Replays-fr), [codes de triche](../../wiki/Feature-Cheats-fr) |
| <img src="assets/readme/works.svg" alt="Marche" width="24"> | **[Accessibilité](../../wiki/Feature-Accessibility-fr)** : grand texte, contraste, jeu à une main, éclairs adoucis. Les lecteurs d'écran ne sont pas encore reliés |
| <img src="assets/readme/works.svg" alt="Marche" width="24"> | **[Export](../../wiki/Feature-Export-fr)** d'un jeu en un seul `.exe` ou `.AppImage`, avec le jeu et Cartshard à l'intérieur, pour ton usage personnel |
| <img src="assets/readme/experimental.svg" alt="Expérimental" width="24"> | Manettes sous Linux, [son propre et son HD](../../wiki/Feature-Sound-fr) (mêmes notes, vérifiées par le programme, mais pas comparées à l'oreille) |
| <img src="assets/readme/planned.svg" alt="Prévu" width="24"> | Une deuxième console, le lien avec les lecteurs d'écran, les raccourcis des jeux sous Windows |

La [liste des fonctions](../../wiki/Features-fr) donne l'état de chacune, et explique comment elle est faite.

<p align="center"><img src="assets/readme/divider.svg" alt="" width="100%"></p>

## Comment ça marche

```mermaid
%%{init: {"theme": "base", "themeVariables": {"primaryColor": "#E0D7C0", "primaryTextColor": "#2F4033", "primaryBorderColor": "#2F4033", "lineColor": "#6B8765", "edgeLabelBackground": "#E9E6D3"}}}%%
flowchart LR
    G[("Ton fichier de jeu")] --> D["Décodeur<br/>instructions 6502"]
    D --> I["Interpréteur<br/><i>la référence</i>"]
    D --> R["Compilateur JIT<br/><i>Cranelift</i>"]
    R --> N["Code natif x86-64"]
    I --> M
    N --> M["La console<br/>mémoire · écran · son · minuterie"]
    M --> V["Image<br/>LCD ou HD"]
    M --> S["Son<br/>original, propre ou HD"]
    I <-. "même état<br/>après chaque image" .-> N
    classDef sage fill:#9DB08D,stroke:#2F4033,color:#2F4033
    classDef dark fill:#2F4033,stroke:#9DB08D,color:#F6F2E4
    classDef next fill:#E9E6D3,stroke:#5C7457,color:#2F4033,stroke-dasharray:6 5
    class M sage
    class N dark
```

1. **Décoder.** Le programme suit le code du jeu pendant qu'il tourne. Il n'a jamais besoin du code source.
2. **Traduire.** Le compilateur JIT change chaque partie en code machine qui garde les résultats *et* le nombre de cycles. L'interpréteur
   exécute la partie jusqu'à ce que ce code soit prêt.
3. **Vérifier.** Un interpréteur simple sert de juge. Dans les tests, les deux doivent donner exactement la même machine après chaque
   image.
4. **Présenter.** L'image, le son et le confort s'ajoutent autour de la machine, et ne la changent jamais.

Seul le code du processeur est traduit. L'écran, la puce sonore et la minuterie sont reproduits par un petit programme, comme dans les
autres émulateurs. Un PC n'a pas besoin du compilateur JIT pour jouer aux jeux Gamate à vitesse normale :
[l'interpréteur suffirait](../../wiki/Performance-fr#alors-pourquoi-du-code-natif-).

### Architecture

```mermaid
%%{init: {"theme": "base", "themeVariables": {"primaryColor": "#E0D7C0", "primaryTextColor": "#2F4033", "primaryBorderColor": "#2F4033", "lineColor": "#6B8765", "edgeLabelBackground": "#E9E6D3"}}}%%
flowchart TB
    P["<b>apps/player</b><br/>bibliothèque, menus, réglages, export"] --> PR["<b>common/present</b><br/>fenêtre, image, sortie du son, manettes"]
    P --> GA
    P -.-> NX
    C["<b>apps/cli</b><br/>test, bench, header"] --> GA["<b>consoles/gamate</b><br/>mémoire, écran, cartouches, BIOS"]
    NX["<b>consoles/…</b><br/>la prochaine console"]
    PR --> SO["<b>common/sound</b><br/>AY-3-8910, propre, HD"]
    GA --> CO["<b>common/core</b><br/>interface Console, états, enregistrements"]
    NX -.-> CO
    SO --> CO
    CO --> RE["<b>common/recomp</b><br/>du 6502 au x86-64"]
    RE --> CPU["<b>common/cpu65</b><br/>décodeur, interpréteur"]
    classDef sage fill:#9DB08D,stroke:#2F4033,color:#2F4033
    classDef dark fill:#2F4033,stroke:#9DB08D,color:#F6F2E4
    classDef next fill:#E9E6D3,stroke:#5C7457,color:#2F4033,stroke-dasharray:6 5
    class GA sage
    class NX next
```

Une console est un dossier derrière [une interface](../../wiki/Console-Interface-fr). La boîte en pointillés n'existe pas encore. Seuls les
chemins principaux sont dessinés, et la [page sur l'architecture](../../wiki/Architecture-fr) les montre tous.

### Des preuves, pas des promesses

| Affirmation | Comment elle a été vérifiée |
|---|---|
| Le modèle du processeur est juste | 1 510 000 [cas de test extérieurs](../../wiki/Testing-fr#tests-externes-du-processeur), 10 000 pour chaque instruction officielle |
| Le code natif est exact | 100 000 images du jeu de test, avec le même état complet que l'interpréteur après chacune |
| Le code natif est plus rapide | 11,9 fois pour le processeur seul, 6,9 fois pour toute la machine, [sur un petit jeu et un PC](../../wiki/Performance-fr) |

Ce que ces nombres ne prouvent **pas** est écrit à côté d'eux. Les [questions ouvertes](../../wiki/Open-Questions-fr) disent ce que personne
ne sait encore.

<p align="center"><img src="assets/readme/divider.svg" alt="" width="100%"></p>

## Construire et jouer

Il faut [Rust](https://rustup.rs). Sous Linux, il faut aussi `pkg-config` et les en-têtes d'ALSA (`libasound2-dev` sous Debian et
Ubuntu).

```sh
cargo run --release -p cartshard-player -- consoles/gamate/asm/built/lantern_run.bin
```

**Entrée** commence une partie, **Espace** saute, **Retour arrière** remonte le temps, **Échap** ouvre le menu. Sans fichier, le programme
ouvre ta bibliothèque.

```sh
cargo test             # environ 420 tests, sans aucun fichier de jeu
packaging/build.sh     # un .exe et un .AppImage, dans target/packages
```

Les paquets demandent [quelques outils de plus](../../wiki/Windows-and-Linux-fr#paquets). Le
[guide du développeur](../../wiki/Developer-Guide-fr) dit par où commencer dans le code.

<p align="center"><img src="assets/readme/divider.svg" alt="" width="100%"></p>

## Feuille de route

| | Étape | État |
|---|---|---|
| <img src="assets/readme/works.svg" alt="Marche" width="24"> | **M0** Spécification | Approuvée |
| <img src="assets/readme/works.svg" alt="Marche" width="24"> | **M1** Compilateur JIT : le code d'un jeu est traduit pendant qu'il tourne | Terminée |
| <img src="assets/readme/works.svg" alt="Marche" width="24"> | **M2** Un vrai lecteur | Terminée, et testée avec une manette Xbox |
| <img src="assets/readme/works.svg" alt="Marche" width="24"> | **M3** Image et son HD | Terminée |
| <img src="assets/readme/works.svg" alt="Marche" width="24"> | **M4** Version 1.0 | **Terminée et prête** |
| <img src="assets/readme/planned.svg" alt="Prévu" width="24"> | **M5** Une deuxième console | La suite, à commencer par son choix |

Certains points sont [laissés pour après la 1.0](docs/ROADMAP.md#left-for-after-10) (en anglais) : une comparaison avec une vraie Gamate
ou un autre émulateur, les lecteurs d'écran, et les raccourcis des jeux sous Windows. L'ARM, les microcontrôleurs et d'autres processeurs sont des idées à explorer
plus tard : rien n'est encore écrit pour eux. [Feuille de route complète](docs/ROADMAP.md) · [Journal des changements](CHANGELOG.md) (en
anglais)

## Le wiki

| Pour apprendre | Lire |
|---|---|
| Quelles consoles sont ici, et ce qu'on sait d'elles | [Consoles](../../wiki/Consoles-fr), [Gamate](../../wiki/Gamate-fr) |
| Comment le compilateur JIT change le code 6502 en code x86-64 | [Recompilateur](../../wiki/Recompiler-fr), [Code natif](../../wiki/Native-Code-fr) |
| Comment le programme est fait | [Interface](../../wiki/User-Interface-fr), [Fonctions](../../wiki/Features-fr) |
| Ce qui a été testé, trouvé, ou jamais résolu | [Index des recherches](../../wiki/Research-Index-fr), [Questions ouvertes](../../wiki/Open-Questions-fr) |
| D'où vient chaque fait | [Bibliographie](../../wiki/Bibliography-fr), [Degrés de preuve](../../wiki/Evidence-Levels-fr) |

## Contribuer

- **Tu connais une console oubliée ?** Commence par [ce qui fait une bonne candidate](../../wiki/Adding-a-Console-fr#est-ce-une-bonne-candidate-).
- **Tu as une Gamate ?** Une photo ou un enregistrement peut répondre à une [question](../../wiki/Open-Questions-fr#matériel-de-la-gamate)
  qu'aucun programme ne peut résoudre.
- **Tu as une autre manette, ou une manette sous Linux ?** La
  [liste de vérifications](../../wiki/Windows-and-Linux-fr#à-vérifier-sur-un-vrai-pc-windows) dit quoi essayer.
- **Tu écris du code ?** Commence par le [guide du développeur](../../wiki/Developer-Guide-fr). Un changement vient avec un test qui échouait
  avant lui.
- **Tu as trouvé une erreur dans une page ?** Ouvre un ticket, avec une source si tu en as une.

Ne joins jamais un jeu commercial ni un BIOS d'origine, même pour expliquer un bug. Si une IA t'a aidé, dis-le, et comprends ce que tu
envoies.

## Droit, éthique et IA

> [!WARNING]
> **Aucun jeu commercial, BIOS d'origine ou contenu protégé n'est dans ce dépôt, et il n'y en aura jamais.**

- **Tes fichiers, ta responsabilité.** Tu dois avoir le droit d'utiliser chaque jeu ou BIOS que tu donnes au programme. Un jeu exporté
  contient le jeu d'origine : il sert à ton usage personnel, et ne doit pas être partagé.
- **Aucun droit sur le travail des autres.** La licence ne couvre que Cartshard. Les noms de consoles et d'entreprises appartiennent à
  leurs propriétaires, et le projet n'est pas affilié avec eux.
- **Le nom et le logo.** « Cartshard » et son logo désignent le projet officiel. La GPL-3.0-or-later couvre le code et les images, mais ne
  donne aucun droit d'utiliser le nom ou le logo comme marque. Une version modifiée doit donc porter un autre nom et un autre logo, et
  doit dire qu'elle est modifiée. Dire « basé sur Cartshard » est permis. Cette note s'appuie sur la [section 7](LICENSE#L343) de la
  licence, points (c) et (e). Elle s'applique à partir de maintenant : la version 1.0.0 a été publiée sans elle.
- **Recherche, préservation, interopérabilité.** Le projet n'encourage pas le piratage. Le droit de la rétro-ingénierie dépend du pays et
  du but : ceci n'est pas un avis juridique.
- **De nouveaux outils, pas le travail des autres.** Nous construisons pour des machines dont peu de gens s'occupent. Nous citons ceux qui
  les ont étudiées avant nous, nous ne copions pas leur code, et nous ne cherchons pas à les remplacer.
- **Une collaboration entre un humain et l'IA, au grand jour.** Des modèles de langage aident pour la recherche, le code, les tests et la
  documentation. Ils ne remplacent ni la compréhension, ni le jugement, ni les tests, ni la responsabilité d'un humain. Il n'y a pas d'IA
  dans le programme.
- **Aucune garantie.** Cartshard est fourni « en l'état ». Dans la mesure où la loi le permet, ses auteurs ne répondent pas des dommages
  au matériel, des problèmes logiciels ni des pertes de données. Garde des copies de ce qui compte pour toi.

Le texte complet est sur la page [Droit et éthique](../../wiki/Legal-and-Ethics-fr).

## Remerciements

Ce travail repose sur les recherches des autres, avant tout celles de **Kevin Horton (Kevtris)**, dont les
[mesures de la Gamate](http://blog.kevtris.org/blogfiles/Gamate%20Inside.txt) l'ont rendu possible. Merci aussi aux équipes de
[MAME](https://github.com/mamedev/mame), [cc65](https://github.com/cc65/cc65),
[Gam8](https://github.com/RetrogamingNaBalkone/gam8-libretro), [watarakit](https://github.com/vs-sr-dev/watarakit),
[SingleStepTests](https://github.com/SingleStepTests/65x02) et [Cranelift](https://cranelift.dev), ainsi qu'à Morgan McGuire et Mara
Gagiu pour [MMPX](https://jcgt.org/published/0010/02/04/). L'apport de chacun est dans la [bibliographie](../../wiki/Bibliography-fr).

## Licence

Copyright © 2026 The Cartshard contributors.

Cartshard est un logiciel libre. Tu peux l'utiliser, l'étudier, le modifier et le partager selon les termes de la
[licence publique générale GNU](LICENSE) (texte officiel en anglais), version 3 ou, à ton choix, toute version ultérieure. Qui le
distribue, modifié ou non, doit aussi donner son code source sous cette licence.

Certaines parties gardent leur propre licence : la règle HD vient de MMPX ([MIT](common/present/LICENSE-MMPX)), et les polices sont
[Alfa Slab One](apps/player/fonts/LICENSE-AlfaSlabOne) et [Josefin Sans](apps/player/fonts/LICENSE-JosefinSans) (SIL Open Font License),
ainsi que [Hack](apps/player/fonts/LICENSE-Hack) (MIT et Bitstream Vera).

<p align="center">
  <picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/runner.png"><img src="assets/readme/runner.gif" alt="" width="100%"></picture>
</p>
