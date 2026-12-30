use cartshard_core::{Buttons, Console, FrameOutput, Media, Replay, ReplayError, StateError, hash};
use cartshard_gamate::{Gamate, LANTERN_RUN, OPEN_BIOS};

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

/// A short run: Start, then a jump.
fn recorded() -> Replay {
    let mut gamate = machine();
    let mut out = FrameOutput::default();
    for _ in 0..20 {
        gamate.run_frame(Buttons(0), &mut out);
    }
    let mut replay = Replay::start(&gamate);
    for frame in 0..200 {
        let input = Buttons(if frame < 5 {
            1 << 6
        } else {
            u8::from(frame / 8 % 8 == 1) << 4
        });
        gamate.run_frame(input, &mut out);
        replay.push(input, &out);
    }
    replay
}

#[test]
fn a_replay_read_back_from_its_file_gives_the_same_frames() {
    let replay = recorded();
    let read = Replay::from_bytes(&replay.to_bytes()).unwrap();
    assert_eq!(read, replay);
    // The machine may be in any condition before.
    let mut gamate = machine();
    gamate.run_frame(Buttons(0xFF), &mut FrameOutput::default());
    assert_eq!(read.check(&mut gamate), Ok(200));
}

/// Memory that the game changes at each frame, kept by a cheat during a part of the run.
const KEPT: &[(u16, u8)] = &[(0x10, 3), (0x11, 0), (0x12, 7)];

fn with_a_cheat() -> Replay {
    let mut gamate = machine();
    let mut out = FrameOutput::default();
    let mut replay = Replay::start(&gamate);
    for frame in 0..200 {
        let input = Buttons(u8::from(frame < 5) << 6);
        let kept = if (50..120).contains(&frame) {
            KEPT
        } else {
            &[]
        };
        cartshard_core::keep(&mut gamate, kept);
        gamate.run_frame(input, &mut out);
        replay.keep(kept);
        replay.push(input, &out);
    }
    replay
}

#[test]
fn the_values_that_a_cheat_kept_are_in_the_replay() {
    let replay = Replay::from_bytes(&with_a_cheat().to_bytes()).unwrap();
    assert_eq!(replay, with_a_cheat());
    assert!(replay.has_kept() && !recorded().has_kept());
    assert_eq!(replay.check(&mut machine()), Ok(200));
    // Without them, the machine does not come to the same condition.
    let end = |keep: bool| {
        let mut gamate = machine();
        let mut out = FrameOutput::default();
        replay.rewind(&mut gamate).unwrap();
        for frame in 0..120 {
            if keep {
                cartshard_core::keep(&mut gamate, replay.kept(frame));
            }
            gamate.run_frame(Buttons(replay.inputs[frame]), &mut out);
        }
        let mut state = cartshard_core::StateWriter::default();
        gamate.save(&mut state);
        state.0
    };
    assert!(end(true) != end(false));
}

#[test]
fn a_recording_that_went_back_in_time_goes_on_from_there() {
    let mut replay = with_a_cheat();
    replay.cut(60);
    assert_eq!(replay.inputs.len(), 60);
    assert_eq!(replay.check(&mut machine()), Ok(60));
    replay.cut(30);
    assert!(!replay.has_kept(), "the cheat came later");
}

#[test]
fn a_file_of_the_first_version_is_still_read() {
    let file = include_bytes!("../asm/built/lantern_run.csreplay");
    assert_eq!(file[8], 1);
    let replay = Replay::from_bytes(file).unwrap();
    assert!(!replay.has_kept());
    let again = replay.to_bytes();
    assert_eq!(again[8], 2);
    assert_eq!(Replay::from_bytes(&again), Ok(replay));
}

#[test]
fn the_first_different_frame_is_reported() {
    let mut replay = recorded();
    // The game reads the buttons 45 times per second, so it can miss a change of one frame.
    for input in &mut replay.inputs[60..64] {
        *input ^= 1 << 4;
    }
    match replay.check(&mut machine()) {
        Err(ReplayError::Different { frame }) => assert!((60..70).contains(&frame), "{frame}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_replay_of_another_game_is_refused() {
    let mut other = LANTERN_RUN.to_vec();
    other[0x7FFF] ^= 1;
    let mut gamate = Gamate::new();
    gamate
        .load(&Media {
            cartridge: &other,
            bios: OPEN_BIOS,
        })
        .unwrap();
    assert_eq!(
        recorded().check(&mut gamate),
        Err(ReplayError::State(StateError::OtherMachine))
    );
}

#[test]
fn a_damaged_file_is_refused_or_harmless() {
    let bytes = with_a_cheat().to_bytes();
    // Every damaged file gets a good checksum, so that the rest of the parser is tried too.
    let repaired = |mut bytes: Vec<u8>| {
        if let Some((body, check)) = bytes.split_last_chunk_mut() {
            *check = hash(body).to_le_bytes();
        }
        bytes
    };
    assert_eq!(repaired(bytes.clone()), bytes);
    for length in (0..bytes.len()).step_by(97) {
        let cut = bytes[..length].to_vec();
        assert_eq!(Replay::from_bytes(&cut), Err(ReplayError::Format));
        if let Ok(replay) = Replay::from_bytes(&repaired(cut)) {
            assert!(replay.inputs.len() < 200);
        }
    }
    let mut long = bytes.clone();
    long.push(0);
    assert_eq!(
        Replay::from_bytes(&repaired(long)),
        Err(ReplayError::Format)
    );
    // A number of changes that lies, with a good checksum.
    let size = u64::from_le_bytes(bytes[9..17].try_into().unwrap()) as usize;
    let mut lying = bytes.clone();
    lying[17 + size..][..4].copy_from_slice(&[0xFF; 4]);
    assert_eq!(
        Replay::from_bytes(&repaired(lying)),
        Err(ReplayError::Format)
    );
    let mut gamate = machine();
    let mut seed = 0x2545_F491u32;
    let mut accepted = 0;
    for _ in 0..300 {
        let mut damaged = bytes.clone();
        for _ in 0..3 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let at = seed as usize >> 16;
            // Half of the changes hit the start of the file, which holds the sizes and the registers.
            let range = if seed & 0x100 == 0 { damaged.len() } else { 64 };
            damaged[at % range] = (seed >> 9) as u8;
        }
        if let Ok(replay) = Replay::from_bytes(&repaired(damaged)) {
            accepted += 1;
            let _ = replay.check(&mut gamate);
        }
    }
    assert!(accepted > 50, "only {accepted} files went past the parser");
}
