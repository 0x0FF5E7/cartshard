//! Going back in time.

use cartshard_core::{Buttons, Console, FrameOutput, Media, Rewind, StateWriter};
use cartshard_gamate::{Gamate, LANTERN_RUN, OPEN_BIOS};

const PLENTY: usize = 64 << 20;

fn machine() -> Gamate {
    let mut gamate = Gamate::new();
    gamate
        .load(&Media {
            cartridge: LANTERN_RUN,
            bios: OPEN_BIOS,
        })
        .unwrap();
    gamate.skip_start_up();
    gamate
}

fn state(gamate: &Gamate) -> Vec<u8> {
    let mut w = StateWriter::default();
    gamate.save(&mut w);
    w.0
}

/// Waits for the title screen, presses Start, then jumps from time to time.
fn input(frame: usize) -> Buttons {
    Buttons(match frame {
        0..30 => 0,
        30..34 => 1 << 6,
        _ if frame % 50 < 8 => 1 << 4,
        _ => 0,
    })
}

/// Plays, and returns the picture and the state after each frame.
fn play(gamate: &mut Gamate, rewind: &mut Rewind, frames: usize) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut out = FrameOutput::default();
    (0..frames)
        .map(|frame| {
            rewind.run_frame(gamate, input(frame), &mut out);
            (out.pixels.clone(), state(gamate))
        })
        .collect()
}

#[test]
fn each_step_back_shows_the_frame_that_was_played() {
    let mut gamate = machine();
    let mut rewind = Rewind::new(10_000, PLENTY);
    let played = play(&mut gamate, &mut rewind, 600);
    let mut out = FrameOutput::default();
    for (frame, (pixels, after)) in played.iter().enumerate().rev().skip(1) {
        assert!(rewind.back(&mut gamate, &mut out), "frame {frame}");
        assert!(out.pixels == *pixels, "picture of frame {frame}");
        assert!(state(&gamate) == *after, "state after frame {frame}");
    }
    // The oldest frame stays.
    assert!(!rewind.back(&mut gamate, &mut out));
    assert!(state(&gamate) == played[0].1);
}

#[test]
fn the_game_goes_on_from_the_moment_that_was_reached() {
    let mut gamate = machine();
    let mut rewind = Rewind::new(10_000, PLENTY);
    let played = play(&mut gamate, &mut rewind, 300);
    let mut out = FrameOutput::default();
    for _ in 0..100 {
        assert!(rewind.back(&mut gamate, &mut out));
    }
    for (frame, (_, after)) in played.iter().enumerate().skip(200) {
        rewind.run_frame(&mut gamate, input(frame), &mut out);
        assert!(state(&gamate) == *after, "frame {frame}");
    }
    assert!(rewind.back(&mut gamate, &mut out));
    assert!(state(&gamate) == played[298].1);
}

#[test]
fn the_oldest_frames_are_forgotten_first() {
    let steps = |frames, bytes| {
        let mut gamate = machine();
        let mut rewind = Rewind::new(frames, bytes);
        play(&mut gamate, &mut rewind, 600);
        assert!(rewind.bytes() <= bytes, "{}", rewind.bytes());
        let mut out = FrameOutput::default();
        (0..)
            .take_while(|_| rewind.back(&mut gamate, &mut out))
            .count()
    };
    assert_eq!(steps(120, PLENTY), 119);
    let few = steps(10_000, 60_000);
    assert!((1..599).contains(&few), "{few}");
}

#[test]
fn a_minute_of_play_takes_little_memory() {
    let mut gamate = machine();
    let mut rewind = Rewind::new(10_000, PLENTY);
    play(&mut gamate, &mut rewind, 3_649);
    println!("{} bytes", rewind.bytes());
    assert!(rewind.bytes() < 8 << 20, "{}", rewind.bytes());
}
