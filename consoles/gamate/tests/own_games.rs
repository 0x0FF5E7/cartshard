//! Runs the games in your own folder in both modes. They are never part of the repository.
//!
//! `CARTSHARD_GAMES=<folder> CARTSHARD_BIOS=<file> cargo test --release -p cartshard-gamate --test own_games
//! -- --ignored --nocapture`. Without `CARTSHARD_BIOS`, the open BIOS is used. Pictures go to `CARTSHARD_PICTURES`.

use std::path::{Path, PathBuf};

use cartshard_core::{Buttons, Console, FrameOutput, Media, StateWriter, percent};
use cartshard_gamate::{Gamate, OPEN_BIOS};

const FRAMES: u32 = 7_200;

fn folder(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

/// Passes the menus with Start and A, then moves around. The same for every game.
fn input(frame: u32) -> Buttons {
    const PRESSES: [u8; 12] = [
        0x40, 0x10, 0x08, 0x18, 0x01, 0x20, 0x04, 0x14, 0x02, 0x10, 0x40, 0x28,
    ];
    if frame < 400 || frame % 40 >= 12 {
        return Buttons(0);
    }
    Buttons(PRESSES[(frame / 40) as usize % PRESSES.len()])
}

fn state(machine: &Gamate) -> Vec<u8> {
    let mut writer = StateWriter::default();
    machine.save(&mut writer);
    writer.0
}

fn save_picture(folder: &Path, game: &str, frame: u32, pixels: &[u8]) {
    let mut file = b"P5 160 150 255\n".to_vec();
    file.extend(pixels.iter().map(|shade| 255 - shade * 85));
    std::fs::write(folder.join(format!("{game}-{frame:05}.pgm")), file).unwrap();
}

#[test]
#[ignore = "needs your own games in the folder CARTSHARD_GAMES"]
fn every_game_runs_the_same_in_both_modes() {
    let bios = folder("CARTSHARD_BIOS").map(|path| std::fs::read(path).unwrap());
    let pictures = folder("CARTSHARD_PICTURES");
    let games = folder("CARTSHARD_GAMES").expect("CARTSHARD_GAMES is not set");
    let mut games: Vec<_> = std::fs::read_dir(games)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    games.sort();
    let mut problems = Vec::new();
    for path in &games {
        let name = path.file_stem().unwrap().to_string_lossy();
        let cartridge = std::fs::read(path).unwrap();
        let media = Media {
            cartridge: &cartridge,
            bios: bios.as_deref().unwrap_or(OPEN_BIOS),
        };
        let mut machines = [Gamate::new(), Gamate::new()];
        machines[1].set_native(false);
        for machine in &mut machines {
            machine.load(&media).unwrap();
        }
        let mut outs = [FrameOutput::default(), FrameOutput::default()];
        let mut result = String::from("ok");
        for frame in 0..FRAMES {
            for (machine, out) in machines.iter_mut().zip(&mut outs) {
                machine.run_frame(input(frame), out);
            }
            if let Some(folder) = &pictures
                && frame % 600 == 599
            {
                save_picture(folder, &name, frame + 1, &outs[0].pixels);
            }
            if outs[0] != outs[1] || (frame % 60 == 0 && state(&machines[0]) != state(&machines[1]))
            {
                result = format!("the two modes differ at frame {frame}");
            } else if let Some(fault) = outs[0].fault {
                result = format!("frame {frame}: {fault}");
            } else {
                continue;
            }
            problems.push(format!("{name}: {result}"));
            break;
        }
        // This machine waits for the compiler, so it has no reason to interpret anything.
        let instructions = machines[0].instructions();
        if instructions.native != instructions.total {
            problems.push(format!("{name}: not all native, {instructions:?}"));
        }
        println!(
            "{name}: {result}, {} % native, unknown bank write {:04X?}",
            percent(instructions.native_share()),
            machines[0].unknown_bank_write()
        );
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
