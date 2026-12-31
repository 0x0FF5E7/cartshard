# Security policy

[English](#security-policy) · [Français](#en-français)

Cartshard reads files that can come from anyone: games, saves, recordings, cheats, themes, backups. It is also an emulator with a JIT
compiler: it translates the code of a game into native code while the game runs. A mistake there can harm the player, so reports are
welcome.

## Versions that receive fixes

| Version | Security fixes |
|---|---|
| Latest [release](https://github.com/0x0FF5E7/cartshard/releases/latest) (1.0.x) | Yes |
| Older releases, and copies changed by someone else | No |

Cartshard never looks for updates by itself. To be told about a new version: **Watch → Custom → Releases** on the page of the project.

## Report a problem

**Please do not open a public issue.** Use the private form:
**[Report a vulnerability](https://github.com/0x0FF5E7/cartshard/security/advisories/new)**. You need a GitHub account, and only the
maintainer can read the report.

Please give:

- the version of Cartshard, and your system;
- the steps, what you expected and what happened;
- what someone could do with it, if you know;
- the smallest file that shows the problem, if you have the right to share it.

*Settings > Program > Problem report* writes the technical facts for you. Read the text before you send it: it says which game you played
last, by its SHA-256.

**Never send a commercial game or an original BIOS**, not even in private. The SHA-256 of the file and the steps are enough to begin.

If an AI helped you find the problem, say so, and check that it really happens before you send the report.

## What happens next

One person maintains Cartshard in their free time. These are aims, not guarantees.

1. **Within 14 days:** a first answer.
2. **Then:** the maintainer tries to reproduce the problem, and tells you whether it is accepted and why.
3. **Fix:** it begins with a test that shows the problem. A new release follows.
4. **Publication:** a [security advisory](https://github.com/0x0FF5E7/cartshard/security/advisories) explains the problem after the fix is
   out. It names you if you want.

Please keep the problem private until the fix is out, or for 90 days if there is none by then. There is no reward in money.

Research in good faith is welcome: test on your own computer, with your own files, and do not touch the data of other people.

## What counts as a security problem

| Yes, report it in private | No, open an ordinary [issue](https://github.com/0x0FF5E7/cartshard/issues) |
|---|---|
| A file that makes Cartshard run code of its author on your computer | A game that looks, sounds or plays wrong |
| A game whose code reads or writes memory outside its emulated console | A slow picture, a gap in the sound, a wrong text |
| A file that makes Cartshard write, replace or read a file that it should not | A file that is refused although it is right |
| A file that crashes or blocks the program, or takes memory without a limit | A crash that needs no special file |
| A name, a folder or another private fact inside a problem report or an exported game | A warning of Windows because the program is not signed |
| A release file that was not built from the source of its tag | |

Not a problem of Cartshard: an attack that already needs control of your computer or a changed copy of the program. A problem in a library
is best reported to its authors. Tell us too if Cartshard makes it reachable.

If you are not sure, use the private form.

## How Cartshard protects you

| Rule | Where to check it |
|---|---|
| Every file that Cartshard reads itself is treated as hostile. Its size has a limit, and each count and position is checked | [File formats](https://github.com/0x0FF5E7/cartshard/wiki/File-Formats#reading-a-hostile-file) |
| Damaged files are part of the tests: each must be refused, or be harmless | [Testing](https://github.com/0x0FF5E7/cartshard/wiki/Testing#hostile-files) |
| A name inside a backup never decides where a file is written | [`backup.rs`](https://github.com/0x0FF5E7/cartshard/blob/main/apps/player/src/backup.rs) |
| `unsafe` Rust is refused in the whole project, except in the part that makes native code | [`Cargo.toml`](https://github.com/0x0FF5E7/cartshard/blob/main/Cargo.toml), [`recomp`](https://github.com/0x0FF5E7/cartshard/tree/main/common/recomp) |
| Memory that holds finished native code can be run, but no longer written | [Windows and Linux](https://github.com/0x0FF5E7/cartshard/wiki/Windows-and-Linux#what-differs) |
| Native code is never kept on the disk | [Architecture](https://github.com/0x0FF5E7/cartshard/wiki/Architecture) |
| Cartshard's own code opens no network connection: no account, no tracking, nothing sent | [Features](https://github.com/0x0FF5E7/cartshard/wiki/Features) |

## Known limits

- **RetroArch presets (`.slangp`) hold code for your graphics card.** They are read by a large library with parts in C++, and a preset can
  name other files to load. Only use presets that you trust.
- **An exported game is a program.** Never open one that comes from someone you do not trust, as with any `.exe` or `.AppImage`.
- **The checksum inside saves, recordings and exported games finds damage, not forgery.** Anyone can compute it again.
- **The programs are not signed.** `SHA256SUMS` finds a damaged download. It is on the same page as the files, so it would not reveal a
  stolen GitHub account.
- **There is no continuous fuzzing, and no outside security audit has been made.**

## Stay safe

- Download Cartshard only from its [releases](https://github.com/0x0FF5E7/cartshard/releases), then check the files:
  `sha256sum -c SHA256SUMS`.
- Keep Cartshard, your system and your graphics driver up to date.
- Do not run Cartshard as an administrator or as root. It never needs it.

## Rights holders

The same private form is open to you. Say which file of this repository is concerned, and why. The rules of the project are on the page
[Legal and Ethics](https://github.com/0x0FF5E7/cartshard/wiki/Legal-and-Ethics).

## En français

**N'ouvre pas de ticket public pour un problème de sécurité.** Utilise le formulaire privé :
**[signaler une vulnérabilité](https://github.com/0x0FF5E7/cartshard/security/advisories/new)**. Tu peux écrire en français.

- Donne la version, ton système, les étapes, et le plus petit fichier qui montre le problème, si tu as le droit de le partager.
- **N'envoie jamais un jeu du commerce ni un BIOS original**, même en privé. Le SHA-256 du fichier suffit pour commencer.
- Une première réponse est visée sous 14 jours. Garde le problème privé jusqu'à la correction, ou pendant 90 jours s'il n'y en a pas.
- Seule la dernière version publiée reçoit des corrections.
- N'utilise que des filtres RetroArch (`.slangp`) et des jeux exportés en qui tu as confiance : ils contiennent du code.
