# Changelog

This file follows [Keep a Changelog](https://keepachangelog.com). Versions follow [Semantic Versioning](https://semver.org).

## Unreleased

### Documentation
- The README, the wiki, the roadmap and the security policy now say clearly what Cartshard is: an emulator with a JIT compiler. Some
  sentences said that it turns games into native programs, which describes a static recompiler. The program did not change. The wiki
  compares an interpreter, a JIT compiler and static recompilation, and says when the last one makes sense

### Licence
- Note about the name and the logo, from section 7 of the GPL, points (c) and (e): a modified version must use another name and another logo,
  and must say that it is modified. It is in the README, on the wiki, and next to the images in `assets/NOTICE`. Version 1.0.0 was published
  without this note. The code, the images, MMPX and the fonts keep the same licences

## 1.0.0: finished on 30 December 2026

### Added
- 6502 decoder and reference interpreter, checked against 1,510,000 external instruction tests
- Gamate machine: memory map, cartridges with banks, screen, timer and controller
- Open BIOS with all the routines that the 58 games tried use. On 22,000 calls made by these games, its picture is always the one of an original BIOS
- Lantern Run, an original test game in 6502 assembly
- Start-up check of the cartridge and 4-in-1 cartridges. With an original BIOS, all 58 games tried start and play the same in both modes
- Sound: a model of the AY-3-8910, converted to the rate of the PC
- Native code for x86-64, identical to the interpreter over 100,000 frames of the test game. The player makes it on another thread, so a game does not freeze when it reaches new code
- `cartshard`: replays, measures and cartridge headers
- `cartshard-player`: plain menus in English and French, usable with a keyboard, a mouse or a pad
- Library: folders, files, ZIP and drag and drop, recognition by content, search, filters, sorting and a sheet for each game
- Ten save slots with picture, date and lock, automatic saves, resume, undo, and rewind
- Fast-forward, slow motion, frame by frame, automatic pause, quick restart, and no start-up screen to wait for
- Keys, mouse and pads can be assigned, for all games or for one. Turbo, combined buttons and hotkeys
- Colour themes with an editor, pixel grid, ghosting, picture settings, full screen, two picture sizes, smooth motion and screenshots
- Volume of each channel, and sound in the background
- Settings for all games or for one game, with a reset. Portable mode, and files that a crash cannot destroy
- `packaging/build.sh` makes one `.exe` and one `.AppImage`, with nothing to install, and the licences of everything inside them
- A game can be exported as a `.exe` or a `.AppImage` that opens it alone, with its sheet, theme, settings and controls
- Cheats: a search finds where a game keeps a number, then keeps it at a value. `.cscheat` files for sharing, refused for any other game
- Clean sound: the same notes at the same time, with rounded waves, a gentle filter, short fades against clicks and a softer stereo. Settings > Sound > Sound mode
- HD sound: the game's own instruments with fuller waves, softer noise, volumes and close pitches that glide, a wider stereo and a small room. One strength setting. Settings > Sound > Sound mode
- Tone: bass, treble, stereo width down to mono, and the amount of room in HD. Settings > Sound
- Night mode: loud sounds get softer and quiet ones louder. Settings > Sound
- Two profiles, LCD and HD: one choice sets the picture mode and the sound mode, for all games or for one. At the top of Settings
- A theme can be made from one colour, from a list of codes, or from a `.hex` or `.gpl` palette. Settings > Picture > Colour theme
- Filters: shadow of the pixels, steady picture when objects blink, and the lines, glow and curve of a television. Settings > Filters
- Another theme for the bottom of the picture, reached by a gradient, and for the status bar of the games that have one
- My presets: a look with its themes and filters is kept under a name, applied to one game or to all, and shared as a file. Settings > Filters
- Picture and bezel in the game sheet, from PNG files. The bezel surrounds the game, and a simple one is built in. An exported game keeps both, and uses the picture as its icon
- Collections: your own lists of games. A game joins them from its sheet, and the library shows one list or all games
- Page of a game: play time, compatibility, saves that load with one click, screenshots, and a button to go back to the general settings
- Check the files: games found in several files, and files that are lost, changed or damaged. Nothing is deleted
- Shortcut of a game on the desktop, from its sheet (Linux)
- Pads on Linux, plugged in at any time. Not tested yet on Linux with a real pad
- The assignments show the names of the pad in use (Xbox, PlayStation or Nintendo) and what the keyboard really prints on its keys
- Pictures shown in advance (run-ahead), from 1 to 4, to hide the delay of a game. Off by default. Settings > Controls
- Vibration of the pad on loud noises (Windows). Off by default
- Replays: record a session, then watch it again exactly, cheats included. Pause menu > Replays
- The saves can go to a folder that you choose, such as one that you already synchronise. Settings > Program
- Clearer motion: dark pictures between the others, on a screen at 120, 180 or 240 Hz. Off by default, and turned on only after a warning about flashes. Not tested yet on a real screen
- The measured time of each stage above the game, for those who want to know. Settings > Program
- Final look of the menus, in the style of an old console: beige by default or dark green, thick outlines, large titles and icons. The library is a grid of covers, the pause menu leaves the game visible, and three short sounds can be turned off
- A bar at the bottom of the menus shows the buttons of the pad or the keyboard in use. With a pad, X makes the selected game a favourite and Y opens its sheet
- First launch in three short steps: language, games, and the LCD or HD profile
- Problem report: versions, settings, errors and the hash of the last game in a text file, to read before it is shared. Settings > Program
- Backup: the saves, the sheets, the themes, the recordings and the settings in one ZIP file, restored in one click. Settings > Program
- Menus with a text up to twice as large, a high contrast, and no animation. Settings > Accessibility
- Play with one hand: ready-made layouts for the left or the right one, on the keyboard and on the pads
- Press once: any button, turbo, the rewind or the fast-forward can stay on until the next press, instead of being held
- Softer flashes: when the light of the whole picture jumps, the new picture appears slowly. Off by default. Settings > Accessibility
- Notes for each game, from the pause menu or from its page. They stay on this PC when the game is exported
- Reminder of the commands on the right of the game, for 12 seconds when it starts and during a pause: buttons, pause, fast-forward, slow motion, rewind, save, load and others, for the keyboard or the pad in use
- An application can be made while a game is added: *Also make an application*, with its format and its folder. One game at a time, and another file is never replaced
- Clearer menus: larger text that grows with the window, the settings as a list on the left, an explanation of the selected option, and no name or button on a second line
- Icon of the program, for its window and for the `.exe`
- The window opens maximised
- RetroArch filters: any `.slangp` preset, for all games or for one. Settings > Filters. In a build made with `--features retroarch`, as the packages are
- HD picture: dot patterns become flat shades, then the MMPX rule doubles the detail to 320×300. Settings > Picture > Picture mode
- Every instruction runs in native code, with the same exact timing: 100 % on the 58 games tried. The interpreter only helps while new code
  is being made, and the share of native code is never rounded up
- Fast-forward and slow motion keep the pitch of the sound
- A README and a wiki in English and French, with the same pages for every console

### Known limits
- Never compared with a real Gamate or another emulator
- No link with screen readers, and no shortcuts of games on Windows
- Tested with an Xbox controller on Windows 11. Pads on Linux were never tried with a real one

### Licence
- GPL-3.0-or-later. The HD rule (MMPX) and the fonts keep their own licences
