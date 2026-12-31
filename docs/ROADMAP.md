# Roadmap

> A milestone ends when its proof exists, not on a date. The state of each feature is in the [wiki](../../../wiki/Features).

| Milestone | What you get | Proof that it is done | Status |
|---|---|---|---|
| **M0 Specification** | A clear plan | A specification, reviewed | ✅ Approved |
| **M1 JIT compiler** | The code of a Gamate game is translated while it runs | A game runs in native code, matches the interpreter and passes the 5× speed test | ✅ Done on Windows and Linux |
| **M2 Player** | You can really play | Windows app with menus, Xbox pad, keyboard and mouse, sound, first filters, save states, resume and rewind. Linux AppImage too | ✅ Done. Tested on Windows 11 with an Xbox controller |
| **M3 HD** | Better picture, better music, all filters | HD picture up to 4K, HD sound and filters work on existing games, with no change to the gameplay | ✅ Done on Windows and Linux |
| **M4 Version 1.0** | Final menus and accessibility | Finished design in English and French, public release | ✅ Finished and ready on 30 December 2026 |
| **M5 Beyond** | Other consoles | A second console runs in native code, without changing the core | ⚪ Later |

## Left for after 1.0

Version 1.0 was declared finished with these points open. None of them stops a game from being played.

- **Comparison with an outside program or a real Gamate**, for the picture and the sound. The requirement on the original sound asks for
  reference recordings, and the project has none
- **Screen readers.** The menus have names for them, but the link with the system is missing
- **Shortcuts of games on Windows**, and screenshots to the clipboard
- **Real pads on Linux.** The controller was tested on Windows 11

## M1 in detail

1. CPU decoder and reference interpreter
2. Tools to build the test games, based on `ca65`
3. Gamate memory, screen, timer and controller, without sound
4. One original mini-game, to test without any commercial ROM
5. JIT compiler: 6502 code to native code, while the game runs
6. Frame-by-frame comparison of the two modes
7. Speed measurement and decision

Step 6 is done between the two modes of Cartshard. The comparison with an outside program is still open:
see [Open Questions](../../../wiki/Open-Questions#program).

**The rule was: continue** if every frame matches and native code is at least 5× faster than the interpreter.
**Otherwise**, keep the interpreter for playing. The interface, HD picture and HD sound work the same way with it.

**Decision at M1:** native code is kept. It is 12.9× faster than the interpreter on the test game, processor only, and both give the same
state over 100,000 frames. In its start-up scene, which mostly writes to the screen, the gain is 4.7×.
These are the measures of 28 December 2026. The [performance page](../../../wiki/Performance) has the conditions and the later ones.

## Ideas for later

Nothing is written for these, and no date is promised: ARM processors, microcontrollers, and other families of consoles. What the engine
assumes today, and what a second console would change, is on the page [Adding a Console](../../../wiki/Adding-a-Console).
