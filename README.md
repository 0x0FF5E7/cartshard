<p align="center">
  <picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/banner.png"><img src="assets/readme/banner.gif" alt="Cartshard concept art: cartridges fall behind the logo, with square pixels on the left and smooth shapes on the right" width="100%"></picture>
</p>

<h1 align="center">Cartshard</h1>

<h3 align="center">Digital restoration and playground for forgotten game consoles.</h3>

<p align="center">
  Cartshard is an <b>emulator with a JIT compiler</b>: while a game runs, it translates the game's code into x86-64 code.<br>
  We study a machine that history left behind, write down how it works,<br>
  and make its games playable on today's PCs. One console after another.
</p>

<p align="center">
  <a href="#roadmap"><img alt="Status: version 1.0 is finished and ready" src="https://img.shields.io/badge/version-1.0%20ready-5C7457?style=for-the-badge&labelColor=2F4033"></a>
  <a href="#consoles"><img alt="Consoles: one, the Gamate" src="https://img.shields.io/badge/consoles-1-5C7457?style=for-the-badge&labelColor=2F4033"></a>
  <a href="../../wiki/Windows-and-Linux"><img alt="Windows x86-64: tested on Windows 11" src="https://img.shields.io/badge/Windows%2011-tested-5C7457?style=for-the-badge&labelColor=2F4033"></a>
  <a href="../../wiki/Windows-and-Linux"><img alt="Linux x86-64: tested" src="https://img.shields.io/badge/Linux-tested-5C7457?style=for-the-badge&labelColor=2F4033"></a>
  <a href="rust-toolchain.toml"><img alt="Rust 1.100.1" src="https://img.shields.io/badge/Rust-1.100.1-7F9A76?style=for-the-badge&labelColor=2F4033"></a>
  <a href="#licence"><img alt="Licence: GPL 3.0 or later" src="https://img.shields.io/badge/licence-GPL--3.0--or--later-7F9A76?style=for-the-badge&labelColor=2F4033"></a>
</p>

<p align="center">
  <b>English</b> · <a href="README.fr.md">Français</a>
</p>

<p align="center">
  <a href="#the-mission">Mission</a> ·
  <a href="#consoles"><b>Consoles</b></a> ·
  <a href="#one-player-for-all-of-them">The player</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#build-and-play">Build</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="../../wiki"><b>Wiki</b></a> ·
  <a href="#contribute">Contribute</a> ·
  <a href="#legal-ethics-and-ai">Legal</a>
</p>

> [!IMPORTANT]
> **Version 1.0 is finished and ready.** One console works, on Windows and Linux. [Download it](https://github.com/0x0FF5E7/cartshard/releases/latest),
> or [build it](#build-and-play) yourself. Nothing has been compared with a real console by this project. The banner is concept art. In all
> the other animations, the game and the menus come from the drawing code of the program, and only the frame around them, the labels and
> the pointer were added.

<p align="center"><img src="assets/readme/divider.svg" alt="" width="100%"></p>

## What Cartshard is, and what it is not

Cartshard is an **emulator with a JIT compiler**, also called a dynamic recompiler: it translates the code of a game while the game runs,
and an interpreter runs each part until its native version is ready. It is **not a static recompiler**: it does not turn a game into a
standalone native program, and it keeps no compiled code on the disk. The wiki
[compares the three ways](../../wiki/Native-Code#what-cartshard-is-and-what-it-is-not), and says when the static one makes sense.

## The mission

Some consoles disappeared before most people heard of them. Their games survive, but few people can run them, and fewer can explain how
the machine worked. Cartshard brings four crafts together to change that:

| | |
|---|---|
| <img src="assets/readme/craft-archaeology.svg" alt="" width="44"> | **Software archaeology.** Collect what is known about a machine, name each source, and say what nobody knows |
| <img src="assets/readme/craft-reverse-engineering.svg" alt="" width="44"> | **Reverse engineering.** Turn open questions into experiments that anyone can repeat |
| <img src="assets/readme/craft-compiler.svg" alt="" width="44"> | **Compiler technology.** Translate the code of a game into x86-64 machine code while it runs, instead of interpreting each instruction |
| <img src="assets/readme/craft-preservation.svg" alt="" width="44"> | **Preservation.** Keep the behaviour of the original, and make it easy to run, to study and to explain |

<p align="center"><img src="assets/readme/divider.svg" alt="" width="100%"></p>

## Consoles

Cartshard is a collection. Every console enters it the same way: its hardware is written down, its machine is added to the emulator, and it
gets one original game that anyone may run and share. The Gamate opened the list. The next ones will join it here.

<p align="center">
  <a href="#gamate-the-first-console"><picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/console-gamate.png"><img src="assets/readme/console-gamate.gif" alt="Console 01, the Gamate: 1990, a 6502 processor, 160 by 150 pixels, four shades of green. Its example game runs on the card" width="38%"></picture></a>
  &nbsp;
  <a href="../../wiki/Adding-a-Console"><img src="assets/readme/console-next.png" alt="Console 02: an empty place, not chosen yet" width="38%"></a>
</p>

| No. | Console | Made by | Processor | Picture | Example game | State |
|---|---|---|---|---|---|---|
| **01** | [**Gamate**](#gamate-the-first-console) | Bit Corporation, 1990 | 6502 family, 2.2 MHz | 160 × 150, 4 shades | [*Lantern Run*](#lantern-run-its-example-game) | <img src="assets/readme/works.svg" alt="Works" width="24"> The model for the next ones |
| **02** | *Not chosen yet* | | | | | <img src="assets/readme/planned.svg" alt="Planned" width="24"> [What makes a good candidate](#the-next-consoles) |

### Gamate, the first console

The Gamate is a handheld by **Bit Corporation**, a Taiwanese company, released in 1990. It competed with much better known handhelds and
disappeared a few years later. [61 games](../../wiki/Gamate#identity-card) are known.

| | |
|---|---|
| **Processor** | NCR 65CX02 at 2.2 MHz. It behaves like the first 6502, despite its name |
| **Memory** | 1 KB to work with, and 16 KB for the picture |
| **Screen** | 160 × 150 pixels, four shades, 60.8 pictures per second |
| **Sound** | Three square waves, one noise and one envelope, in stereo |
| **Controls** | Eight buttons, and a cable between two consoles |
| **Cartridges** | 16 to 512 KB in the known copies |

It is a good first patient, because it does things its own way:

- **No sprites and no tiles.** The processor draws every object by hand, eight pixels at a time.
- **No pause between two pictures.** A game never gets a hidden moment to draw, so objects can flicker.
- **A lock in the cartridge.** A small chip hides the game until the console sends it the name of the company.

Every fact has its source on the [Gamate pages](../../wiki/Gamate): hardware, sound, start-up, [free BIOS](../../wiki/Gamate-BIOS-and-Boot),
[experiments](../../wiki/Gamate-Research-Log), and what is [still unknown](../../wiki/Open-Questions#gamate-hardware).

### *Lantern Run*, its example game

<p align="center">
  <picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/lantern-run.png"><img src="assets/readme/lantern-run.gif" alt="Lantern Run: the title appears, then a character with a lantern runs through the night and jumps over lamp posts and rocks, until it hits one" width="70%"></picture>
</p>

No commercial game may enter this repository. So we wrote one for the Gamate, from nothing: its code, its pictures and its letters.

- **The game.** Run through the night and jump over the rocks and the lamp posts. **Start** begins, **A** jumps. The run gets faster at 100
  and at 200 points.
- **The cartridge.** 32 KB, in [6502 assembly](consoles/gamate/asm/lantern_run.s), written for the machine that our pages describe. Nobody
  has tried it on a real Gamate yet.
- **What it teaches.** An object that is erased and drawn again would flicker on this machine. Here the character has one of the two
  layers of the picture for itself, and each new drawing is written over the old one.
- **What it proves.** The tests [play it by looking at its picture](consoles/gamate/tests/lantern_run.rs), and compare 100,000 of its
  frames in native code and in the interpreter.

Every animation of the program on this page shows this game. Try it with [one command](#build-and-play).

### The next consoles

An entry in the collection has five parts. The Gamate shows what each one looks like:

| | Every console gets | For the Gamate |
|---|---|---|
| **1** | Its hardware pages, with a source for each fact | [Twelve subjects](../../wiki/Consoles#the-topics-of-a-console), under the same names for every console |
| **2** | Its machine, in one folder behind [one interface](../../wiki/Console-Interface) | [`consoles/gamate`](consoles/gamate) |
| **3** | One original example game | *Lantern Run* |
| **4** | A free firmware, if the machine needs one | [Our BIOS](../../wiki/Gamate-BIOS-and-Boot), written without reading the original |
| **5** | A proof: native code and interpreter agree after every frame | [100,000 frames](../../wiki/Testing#both-modes-side-by-side) |

The rest is shared. Library, saves, rewind, themes and export belong to the player, not to a console. The interface has served only one
console so far, and the second one will show [where it is too narrow](../../wiki/Adding-a-Console#what-the-engine-assumes-today).

**You know a forgotten machine?** The best candidates are simple, well documented, and have no good way to be played today.
[See how a console is added](../../wiki/Adding-a-Console).

<p align="center"><img src="assets/readme/divider.svg" alt="" width="100%"></p>

## One player for all of them

<picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/modes.png"><img src="assets/readme/modes.gif" alt="The same run twice: square pixels with their grid in LCD mode on the left, finer outlines and warm colours in HD mode on the right. The line between them moves" width="100%"></picture>

**LCD**, on the left, stays close to the small screen of the console. **HD**, on the right, draws finer outlines by a fixed rule, here in
the theme Sunset. The same machine runs behind both: the game itself never changes.

<picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/themes.png"><img src="assets/readme/themes.gif" alt="One run cut into four strips that slide across the picture, in the colour themes Sunset, Neon, Ember and Ocean" width="100%"></picture>

One run, four of the [colour themes](../../wiki/Feature-Themes-and-Presets). You can also make your own from a single colour.

<table>
  <tr>
    <td width="50%"><picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/rewind.png"><img src="assets/readme/rewind.gif" alt="The game runs forwards, then goes back in time, with a time line under it" width="100%"></picture></td>
    <td width="50%"><picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/filters.png"><img src="assets/readme/filters.gif" alt="The same game with four settings of the filters, one after another" width="100%"></picture></td>
  </tr>
  <tr>
    <td><a href="../../wiki/Feature-Saves-and-Rewind"><b>Rewind.</b></a> Hold one key, and the last jump never happened.</td>
    <td><a href="../../wiki/Feature-Picture-and-Filters"><b>Filters.</b></a> 1: grid and ghosting. 2: shadow of the pixels. 3: an old television. 4: HD.</td>
  </tr>
</table>

<picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/menus.png"><img src="assets/readme/menus.gif" alt="The program: a click on a cover in the library starts the game, then the menus change the picture to HD and try three colour themes over the paused game" width="100%"></picture>

The [menus](../../wiki/User-Interface), from the library to the game and back. They are made for a mouse, a keyboard or a pad, in English and
in French.

### What works today

<img src="assets/readme/works.svg" alt="Works" width="24"> works, with automated tests · <img src="assets/readme/experimental.svg" alt="Experimental" width="24"> written, but not tried or judged in real conditions yet · <img src="assets/readme/planned.svg" alt="Planned" width="24"> planned

| | |
|---|---|
| <img src="assets/readme/works.svg" alt="Works" width="24"> | **[JIT compiler](../../wiki/Recompiler)**: native code that keeps the number of cycles of each instruction |
| <img src="assets/readme/works.svg" alt="Works" width="24"> | **[Windows and Linux](../../wiki/Windows-and-Linux)**, x86-64. Tested on Windows 11, with [the whole list of checks](../../wiki/Windows-and-Linux#to-check-on-a-real-windows-pc) |
| <img src="assets/readme/works.svg" alt="Works" width="24"> | **[Keyboard, mouse and pad](../../wiki/Feature-Controls)**. Tested with an Xbox controller on Windows 11, vibration included |
| <img src="assets/readme/works.svg" alt="Works" width="24"> | **[HD picture](../../wiki/Feature-Picture-and-Filters)**, colour themes, LCD and television filters, RetroArch presets |
| <img src="assets/readme/works.svg" alt="Works" width="24"> | **[Saves](../../wiki/Feature-Saves-and-Rewind)** in ten slots, resume, rewind, fast-forward, [replays](../../wiki/Feature-Replays), [cheats](../../wiki/Feature-Cheats) |
| <img src="assets/readme/works.svg" alt="Works" width="24"> | **[Accessibility](../../wiki/Feature-Accessibility)**: large text, contrast, one hand, softer flashes. Screen readers are not connected yet |
| <img src="assets/readme/works.svg" alt="Works" width="24"> | **[Export](../../wiki/Feature-Export)** of a game as one `.exe` or `.AppImage`, with the game and Cartshard inside, for your personal use |
| <img src="assets/readme/experimental.svg" alt="Experimental" width="24"> | Pads on Linux, [clean and HD sound](../../wiki/Feature-Sound) (same notes, checked by the program, but not compared by ear) |
| <img src="assets/readme/planned.svg" alt="Planned" width="24"> | A second console, the link with screen readers, shortcuts of games on Windows |

The [feature list](../../wiki/Features) gives the state of each one, and how it is made.

<p align="center"><img src="assets/readme/divider.svg" alt="" width="100%"></p>

## How it works

```mermaid
%%{init: {"theme": "base", "themeVariables": {"primaryColor": "#E0D7C0", "primaryTextColor": "#2F4033", "primaryBorderColor": "#2F4033", "lineColor": "#6B8765", "edgeLabelBackground": "#E9E6D3"}}}%%
flowchart LR
    G[("Your game file")] --> D["Decoder<br/>6502 instructions"]
    D --> I["Interpreter<br/><i>the reference</i>"]
    D --> R["JIT compiler<br/><i>Cranelift</i>"]
    R --> N["Native x86-64 code"]
    I --> M
    N --> M["The console<br/>memory · screen · sound · timer"]
    M --> V["Picture<br/>LCD or HD"]
    M --> S["Sound<br/>original, clean or HD"]
    I <-. "same state<br/>after every frame" .-> N
    classDef sage fill:#9DB08D,stroke:#2F4033,color:#2F4033
    classDef dark fill:#2F4033,stroke:#9DB08D,color:#F6F2E4
    classDef next fill:#E9E6D3,stroke:#5C7457,color:#2F4033,stroke-dasharray:6 5
    class M sage
    class N dark
```

1. **Decode.** The program follows the code of the game while it runs. It never needs the source code.
2. **Translate.** The JIT compiler turns each part into machine code that keeps the results *and* the number of cycles. The interpreter
   runs the part until this code is ready.
3. **Check.** A simple interpreter is the judge. In the tests, both must give exactly the same machine after every frame.
4. **Present.** Picture, sound and comfort are added around the machine, and never change it.

Only the code of the processor is translated. The screen, the sound chip and the timer are reproduced by a small runtime, as in other
emulators. A PC does not need the JIT compiler to play Gamate games at normal speed:
[the interpreter would be enough](../../wiki/Performance#so-why-native-code).

### Architecture

```mermaid
%%{init: {"theme": "base", "themeVariables": {"primaryColor": "#E0D7C0", "primaryTextColor": "#2F4033", "primaryBorderColor": "#2F4033", "lineColor": "#6B8765", "edgeLabelBackground": "#E9E6D3"}}}%%
flowchart TB
    P["<b>apps/player</b><br/>library, menus, settings, export"] --> PR["<b>common/present</b><br/>window, picture, sound device, pads"]
    P --> GA
    P -.-> NX
    C["<b>apps/cli</b><br/>test, bench, header"] --> GA["<b>consoles/gamate</b><br/>memory, screen, cartridges, BIOS"]
    NX["<b>consoles/…</b><br/>the next console"]
    PR --> SO["<b>common/sound</b><br/>AY-3-8910, clean, HD"]
    GA --> CO["<b>common/core</b><br/>Console interface, states, replays"]
    NX -.-> CO
    SO --> CO
    CO --> RE["<b>common/recomp</b><br/>6502 to x86-64"]
    RE --> CPU["<b>common/cpu65</b><br/>decoder, interpreter"]
    classDef sage fill:#9DB08D,stroke:#2F4033,color:#2F4033
    classDef dark fill:#2F4033,stroke:#9DB08D,color:#F6F2E4
    classDef next fill:#E9E6D3,stroke:#5C7457,color:#2F4033,stroke-dasharray:6 5
    class GA sage
    class NX next
```

A console is one folder behind [one interface](../../wiki/Console-Interface). The dashed box does not exist yet. The main paths are shown here,
and the [architecture page](../../wiki/Architecture) has all of them.

### Evidence, not promises

| Claim | How it was checked |
|---|---|
| The processor model is right | 1,510,000 [outside test cases](../../wiki/Testing#external-processor-tests), 10,000 for each official instruction |
| Native code is exact | 100,000 frames of the test game, same complete state as the interpreter after each one |
| Native code is faster | 11.9 times for the processor alone, 6.9 times for the whole machine, [on one small game and one PC](../../wiki/Performance) |

What these numbers do **not** prove is written next to them. The [open questions](../../wiki/Open-Questions) list what nobody knows yet.

<p align="center"><img src="assets/readme/divider.svg" alt="" width="100%"></p>

## Build and play

You need [Rust](https://rustup.rs). On Linux, you also need `pkg-config` and the ALSA headers (`libasound2-dev` on Debian and Ubuntu).

```sh
cargo run --release -p cartshard-player -- consoles/gamate/asm/built/lantern_run.bin
```

**Enter** starts a run, **Space** jumps, **Backspace** goes back in time, **Escape** opens the menu. Without a file, the program opens
your library.

```sh
cargo test             # about 420 tests, no game file needed
packaging/build.sh     # one .exe and one .AppImage, in target/packages
```

The packages need [a few more tools](../../wiki/Windows-and-Linux#packages). The [developer guide](../../wiki/Developer-Guide) says where to
start in the code.

<p align="center"><img src="assets/readme/divider.svg" alt="" width="100%"></p>

## Roadmap

| | Milestone | State |
|---|---|---|
| <img src="assets/readme/works.svg" alt="Works" width="24"> | **M0** Specification | Approved |
| <img src="assets/readme/works.svg" alt="Works" width="24"> | **M1** JIT compiler: the code of a game is translated while it runs | Done |
| <img src="assets/readme/works.svg" alt="Works" width="24"> | **M2** A real player | Done, and tested with an Xbox controller |
| <img src="assets/readme/works.svg" alt="Works" width="24"> | **M3** HD picture and sound | Done |
| <img src="assets/readme/works.svg" alt="Works" width="24"> | **M4** Version 1.0 | **Finished and ready** |
| <img src="assets/readme/planned.svg" alt="Planned" width="24"> | **M5** A second console | Next, starting with its choice |

Some points are [left for after 1.0](docs/ROADMAP.md#left-for-after-10): a comparison with a real Gamate or another emulator, screen
readers, and shortcuts of games on Windows. ARM, microcontrollers and other processors are ideas to explore later: nothing is
written for them yet. [Full roadmap](docs/ROADMAP.md) · [Changelog](CHANGELOG.md)

## The wiki

| To learn | Read |
|---|---|
| Which consoles are here, and what is known about them | [Consoles](../../wiki/Consoles), [Gamate](../../wiki/Gamate) |
| How the JIT compiler turns 6502 code into x86-64 code | [Recompiler](../../wiki/Recompiler), [Native Code](../../wiki/Native-Code) |
| How the program is made | [User Interface](../../wiki/User-Interface), [Features](../../wiki/Features) |
| What was tested, found, or never solved | [Research Index](../../wiki/Research-Index), [Open Questions](../../wiki/Open-Questions) |
| Where each fact comes from | [Bibliography](../../wiki/Bibliography), [Evidence Levels](../../wiki/Evidence-Levels) |

## Contribute

- **You know a forgotten console?** Start with [what makes a good candidate](../../wiki/Adding-a-Console#is-it-a-good-candidate).
- **You own a Gamate?** A photograph or a recording can close a [question](../../wiki/Open-Questions#gamate-hardware) that no program can.
- **You have another pad, or a pad on Linux?** The [list of checks](../../wiki/Windows-and-Linux#to-check-on-a-real-windows-pc) says what to try.
- **You write code?** Start with the [developer guide](../../wiki/Developer-Guide). A change comes with a test that failed before it.
- **You found an error in a page?** Open an issue, with a source if you have one.

Never attach a commercial game or an original BIOS, not even to explain a bug. If an AI helped you, say so, and understand what you send.

## Legal, ethics and AI

> [!WARNING]
> **No commercial game, original firmware or protected asset is in this repository, and none will be.**

- **Your files, your responsibility.** You must have the right to use any game or firmware that you give to the program. An exported game
  contains the original game: it is for your personal use, and must not be shared.
- **No rights over the work of others.** The licence covers Cartshard only. Names of consoles and companies belong to their owners, and the
  project is not affiliated with them.
- **The name and the logo.** "Cartshard" and its logo identify the official project. GPL-3.0-or-later covers the code and the images, but
  gives no right to use the name or the logo as a brand. A modified version must therefore use another name and another logo, and must
  say that it is modified. Saying "based on Cartshard" is allowed. This note uses [section 7](LICENSE#L343) of the licence, points (c)
  and (e). It applies from now on: version 1.0.0 was published without it.
- **Research, preservation, interoperability.** The project does not encourage piracy. The law on reverse engineering depends on the
  country and the purpose: this is not legal advice.
- **New tools, not taken work.** We build for machines that few people care for. We credit those who studied them first, do not copy
  their code, and do not aim to replace them.
- **A human and AI collaboration, openly.** Language models help with research, code, tests and documentation. They do not replace human
  understanding, judgement, testing or responsibility. There is no AI inside the program.
- **No warranty.** Cartshard is supplied "as is". As far as the law allows, its authors are not liable for damage to hardware, software
  problems or loss of data. Keep copies of what matters to you.

The complete text is on the page [Legal and Ethics](../../wiki/Legal-and-Ethics).

## Thanks

This work stands on the research of others, above all **Kevin Horton (Kevtris)**, whose
[measurements of the Gamate](http://blog.kevtris.org/blogfiles/Gamate%20Inside.txt) made it possible. Thanks also to the teams of
[MAME](https://github.com/mamedev/mame), [cc65](https://github.com/cc65/cc65),
[Gam8](https://github.com/RetrogamingNaBalkone/gam8-libretro), [watarakit](https://github.com/vs-sr-dev/watarakit),
[SingleStepTests](https://github.com/SingleStepTests/65x02) and [Cranelift](https://cranelift.dev), and to Morgan McGuire and Mara Gagiu
for [MMPX](https://jcgt.org/published/0010/02/04/). What each one gave is in the [bibliography](../../wiki/Bibliography).

## Licence

Copyright © 2026 The Cartshard contributors.

Cartshard is free software. You can use, study, change and share it under the terms of the
[GNU General Public License](LICENSE), version 3 or, at your option, any later version. Whoever distributes it, changed or not, must also
give its source code under this licence.

Some parts keep their own licence: the HD rule comes from MMPX ([MIT](common/present/LICENSE-MMPX)), and the fonts are
[Alfa Slab One](apps/player/fonts/LICENSE-AlfaSlabOne) and [Josefin Sans](apps/player/fonts/LICENSE-JosefinSans) (SIL Open Font License),
and [Hack](apps/player/fonts/LICENSE-Hack) (MIT and Bitstream Vera).

<p align="center">
  <picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/readme/runner.png"><img src="assets/readme/runner.gif" alt="" width="100%"></picture>
</p>
