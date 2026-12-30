use std::path::PathBuf;
use std::process::{Command, Output};

use cartshard_core::{Buttons, Console, FrameOutput, Media, Replay};
use cartshard_gamate::{Gamate, LANTERN_RUN, OPEN_BIOS};

fn file(name: &str, bytes: &[u8]) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn cartshard(command: &str, files: &[&PathBuf]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cartshard"))
        .arg(command)
        .args(files)
        .output()
        .unwrap()
}

#[test]
fn a_recorded_game_is_checked_without_a_display() {
    let mut gamate = Gamate::new();
    gamate
        .load(&Media {
            cartridge: LANTERN_RUN,
            bios: OPEN_BIOS,
        })
        .unwrap();
    let mut replay = Replay::start(&gamate);
    let mut out = FrameOutput::default();
    for frame in 0..100 {
        let input = Buttons(if (30..34).contains(&frame) { 1 << 6 } else { 0 });
        gamate.run_frame(input, &mut out);
        replay.push(input, &out);
    }
    let game = file("game.bin", LANTERN_RUN);
    let good = file("good.csreplay", &replay.to_bytes());
    let result = cartshard("test", &[&game, &good]);
    assert!(result.status.success(), "{result:?}");
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(
        text.contains("100 frames") && text.contains("% of the instructions in native code"),
        "{text}"
    );

    replay.inputs.fill(0);
    let changed = file("changed.csreplay", &replay.to_bytes());
    let result = cartshard("test", &[&game, &changed]);
    assert!(!result.status.success());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("different")
    );

    let bios = file("bios.bin", OPEN_BIOS);
    let result = cartshard("test", &[&game, &good, &PathBuf::from("--bios"), &bios]);
    assert!(result.status.success(), "{result:?}");
    let result = cartshard("test", &[&bios, &good]);
    assert!(!result.status.success(), "a BIOS is not a cartridge");
}
