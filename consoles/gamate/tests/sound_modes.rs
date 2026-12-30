//! The clean and HD sound modes play the same notes at the same time as the original one.
//!
//! With the games in your own folder, which are never part of the repository: `CARTSHARD_GAMES=$PWD/roms
//! cargo test --release -p cartshard-gamate --test sound_modes -- --ignored --nocapture`.

use cartshard_core::{Buttons, Console, FrameOutput, Media, SoundWrite};
use cartshard_gamate::{Gamate, OPEN_BIOS};
use cartshard_sound::{SoundMode, Synth};

const RATE: u32 = 48_000;
/// 11 ms, shorter than a frame, so that a game that changes its notes at every frame is compared too.
const WINDOW: usize = 512;
/// 2.7 ms, to compare the starts and the ends.
const BLOCK: usize = 128;
/// The filters delay the clean sound by a few samples. Ten are 0.2 ms.
const LATEST: usize = 10;
/// Half the loudness of the lowest volume of the chip.
const AUDIBLE: f32 = 0.001;
/// What the room of the HD mode still gives back of a louder note that has just ended.
const ROOM: f32 = 0.3;

type Song = Vec<Vec<SoundWrite>>;

/// One channel alone, on the side where it is the loudest.
fn play(song: &Song, mode: SoundMode, channel: usize) -> Vec<f32> {
    let mut synth = Synth::new(Gamate::new().info(), RATE);
    synth.mode = mode;
    synth.volumes = [0.0; 3];
    synth.volumes[channel] = 1.0;
    let mut out = Vec::new();
    for writes in song {
        synth.frame(writes, 1.0, &mut out);
    }
    out.iter().map(|sides| sides[channel % 2]).collect()
}

fn loudness(sound: &[f32]) -> f32 {
    (sound.iter().map(|value| value * value).sum::<f32>() / sound.len() as f32).sqrt()
}

/// 1 when both have the same shape, whatever their volume. Near 0 for another note or another moment.
fn likeness(a: &[f32], b: &[f32]) -> f32 {
    let product: f32 = a.iter().zip(b).map(|(a, b)| a * b).sum();
    product / (a.len() as f32 * loudness(a) * loudness(b))
}

/// Loudness of each block of a window without its slow drift: the 10 Hz filter leaves one after each note, which nobody
/// hears. The drift is the middle value of the blocks, because one of them can hold a click or the end of a note.
fn without_drift(sound: &[f32]) -> [f32; WINDOW / BLOCK] {
    // A tone near 17 kHz is not a note either. Three samples together remove it.
    let sound: Vec<f32> = (0..sound.len())
        .map(|at| {
            let near = &sound[at.saturating_sub(1)..(at + 2).min(sound.len())];
            near.iter().sum::<f32>() / near.len() as f32
        })
        .collect();
    let slope = (-2.0 * std::f32::consts::PI * 10.0 / RATE as f32).exp();
    let drift: Vec<f32> = (0..sound.len()).map(|at| slope.powi(at as i32)).collect();
    let product = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    let mut parts: Vec<f32> = sound
        .chunks(BLOCK)
        .zip(drift.chunks(BLOCK))
        .map(|(sound, drift)| product(sound, drift) / product(drift, drift))
        .collect();
    parts.sort_by(f32::total_cmp);
    // Closest to zero, so that no drift is removed from a silence before a note.
    let part = if parts[1].abs() < parts[2].abs() {
        parts[1]
    } else {
        parts[2]
    };
    let rest: Vec<f32> = sound
        .iter()
        .zip(&drift)
        .map(|(a, b)| a - part * b)
        .collect();
    std::array::from_fn(|block| loudness(&rest[block * BLOCK..(block + 1) * BLOCK]))
}

/// When a channel changes.
struct Change {
    /// The sample where it is heard.
    at: usize,
    /// Of the tone. 0 without one, with a noise, or when the volume makes a second note.
    hertz: f64,
}

/// Many games write the same values again and again: these are not changes.
fn changes(song: &Song, channel: usize) -> Vec<Change> {
    let info = Gamate::new().info();
    let mut registers = [0; 16];
    let mut changes = Vec::new();
    for (frame, writes) in song.iter().enumerate() {
        for write in writes {
            let register = usize::from(write.register % 16);
            let old = std::mem::replace(&mut registers[register], write.value);
            let shared = matches!(register, 6 | 7 | 11 | 12);
            let own = register / 2 == channel || register == 8 + channel;
            // Any write to 13 starts the envelope again.
            if register == 13 || (shared || own) && old != write.value {
                let clocks =
                    frame as u64 * u64::from(info.clocks_per_frame) + u64::from(write.clock);
                let [low, high] = [2 * channel, 2 * channel + 1].map(|at| registers[at]);
                let period = u16::from_le_bytes([low, high & 15]).max(1);
                // An envelope that repeats more than twenty times in a second is a note too.
                let repeats = matches!(registers[13] & 15, 8 | 10 | 12 | 14)
                    && u16::from_le_bytes([registers[11], registers[12]]) < 217;
                let second_note = registers[8 + channel] & 16 != 0 && repeats;
                let tone_alone = registers[7] >> channel & 9 == 8 && !second_note;
                changes.push(Change {
                    at: (clocks * u64::from(RATE) / u64::from(info.clock_hz)) as usize,
                    hertz: f64::from(tone_alone) * 1_108_250.0 / (16.0 * f64::from(period)),
                });
            }
        }
    }
    changes
}

#[derive(Debug)]
struct Comparison {
    /// Parts of the sound that were compared.
    notes: usize,
    /// Those with another note.
    different: usize,
    /// Moments where only one of the two plays. Something shorter than 8 ms is a click, not a note: games often start the
    /// envelope again just before they close the volume.
    alone: usize,
}

/// A difference counts when it lasts 5 ms, two blocks in a row. The fades of the clean mode take 1 ms.
fn lasting(differences: &[bool]) -> usize {
    differences
        .windows(2)
        .filter(|pair| pair[0] && pair[1])
        .count()
}

/// Moments where `a` plays and `b` does not. `rest` is the part of a note that can remain in `a` after its end.
fn alone(a: &[f32], b: &[f32], rest: f32) -> usize {
    let mut loudest = 0.0_f32;
    let alone: Vec<bool> = (0..a.len() - WINDOW)
        .step_by(BLOCK)
        .map(|at| {
            let [a, b] = [a, b].map(|sound| without_drift(&sound[at..at + WINDOW]));
            let level = |blocks: &[f32]| loudness(blocks);
            let total = level(&a);
            // What remains of a louder note, for about half a second, is the room and not a note.
            loudest = (loudest * 0.99).max(total);
            let quietest = (2.0 * AUDIBLE).max(0.2 * total).max(rest * loudest);
            a.iter().all(|&block| block > quietest) && level(&b) < 0.2 * total
        })
        .collect();
    lasting(&alone)
}

/// The clean mode keeps the shape of the waves, so any window between two changes must look the same at once.
fn compare(song: &Song, channel: usize, original: &[f32], other: &[f32]) -> Comparison {
    assert_eq!(original.len(), other.len());
    let changes = changes(song, channel);
    let (mut next, mut notes) = (0, 0);
    let different: Vec<bool> = (0..original.len() - WINDOW - LATEST)
        .step_by(BLOCK)
        .map(|at| {
            // A change is heard for 3 ms, with the fade and the filters.
            while next < changes.len() && changes[next].at + 150 < at {
                next += 1;
            }
            let reference = &original[at..at + WINDOW];
            let steady = changes
                .get(next)
                .is_none_or(|change| change.at > at + WINDOW);
            // The drift that remains after a note is not one.
            if !steady || loudness(&without_drift(reference)) <= 2.0 * AUDIBLE {
                return false;
            }
            notes += 1;
            // The filters remove more than half of the brightest noise, which leaves 0.46.
            !(0..=LATEST)
                .any(|late| likeness(reference, &other[at + late..at + late + WINDOW]) > 0.4)
        })
        .collect();
    Comparison {
        notes,
        different: lasting(&different),
        alone: alone(original, other, 0.15) + alone(other, original, 0.15),
    }
}

/// Strength of a pure tone in a sound, and its place in the wave, in turns.
fn pure(sound: &[f32], start: usize, hertz: f64) -> (f64, f64) {
    let (mut re, mut im) = (0.0, 0.0);
    for (at, &value) in (start..).zip(sound) {
        let turn = std::f64::consts::TAU * (hertz * at as f64 / f64::from(RATE)).fract();
        re += f64::from(value) * turn.cos();
        im -= f64::from(value) * turn.sin();
    }
    (
        2.0 * re.hypot(im) / sound.len() as f64,
        im.atan2(re) / std::f64::consts::TAU,
    )
}

/// The HD mode makes its own waves. Two notes with the same pitch keep the same distance from the first half of the note
/// to the second one.
fn compare_pitch(song: &Song, channel: usize, original: &[f32], other: &[f32]) -> Comparison {
    assert_eq!(original.len(), other.len());
    let changes = changes(song, channel);
    let (mut notes, mut different) = (0, 0);
    for (at, change) in changes.iter().enumerate() {
        // Close notes are joined during the first 12 ms.
        let start = change.at + 576;
        let next = changes.get(at + 1).map_or(original.len(), |next| next.at);
        // A pitch that a game uses for a note, for at least 25 ms and three waves in each half.
        if !(30.0..8000.0).contains(&change.hertz) {
            continue;
        }
        let shortest = 1200.max((6.0 * f64::from(RATE) / change.hertz) as usize);
        let end = next.min(original.len()).min(start + shortest.max(4800));
        if end < start + shortest {
            continue;
        }
        let measure = |length: usize| {
            [start, start + length / 2].map(|from| {
                let range = from..from + length / 2;
                let (a, b) = (
                    pure(&original[range.clone()], from, change.hertz),
                    pure(&other[range], from, change.hertz),
                );
                (a.0, b.0 / a.0, b.1 - a.1)
            })
        };
        // Under the room of a louder note that has just ended, nothing can be measured.
        let before = loudness(&original[start.saturating_sub(4800)..start]);
        // A much weaker half is mostly the room of a louder one, so a note that fades is measured at its beginning.
        let mut length = end - start;
        let mut halves = measure(length);
        while halves[1].0 < 0.25 * halves[0].0 && length >= 2 * shortest {
            length /= 2;
            halves = measure(length);
        }
        let [first, second] = halves;
        if first.0.min(second.0)
            < (0.25 * first.0.max(second.0))
                .max(f64::from(ROOM * before))
                .max(0.004)
        {
            continue;
        }
        notes += 1;
        let drift = second.2 - first.2;
        let same_pitch = (drift - drift.round()).abs() < 0.08;
        // About one step of volume, because the glide follows an envelope a little later. The room holds the end of a note
        // that fades.
        let same_level = (0.65..1.5).contains(&first.1) && second.1 > 0.65;
        different += usize::from(!same_pitch || !same_level);
    }
    Comparison {
        notes,
        different,
        alone: alone(original, other, 0.15) + alone(other, original, ROOM),
    }
}

/// An original tune for the three channels, with a noise, an envelope and rests. `late` moves every write.
fn tune(pitch: u16, late: u32) -> Song {
    let frame = |number: usize| {
        let mut writes = Vec::new();
        let mut write = |register, value| {
            writes.push(SoundWrite {
                clock: 5_000 + late,
                register,
                value,
            });
        };
        if number == 0 {
            // Tones on channels 0 and 1, noise on channel 2.
            write(7, 0b01_1100);
            write(6, 9);
            write(11, 0x00);
            write(12, 0x02);
        }
        if number.is_multiple_of(12) {
            let period = [240, 214, 190, 160, 143, 120, 95, 60][number / 12 % 8] + pitch;
            write(0, period.to_le_bytes()[0]);
            write(1, period.to_le_bytes()[1]);
            write(8, 13);
            write(2, (2 * period).to_le_bytes()[0]);
            write(3, (2 * period).to_le_bytes()[1]);
            // The envelope goes down once.
            write(9, 0x10);
            write(13, 0);
        }
        match number % 12 {
            4 => write(8, 9),
            8 => write(8, 0),
            _ => {}
        }
        match number % 24 {
            6 => write(10, 12),
            9 => write(10, 0),
            _ => {}
        }
        writes
    };
    (0..240).map(frame).collect()
}

#[test]
fn the_clean_mode_plays_the_same_notes_at_the_same_time() {
    let song = tune(0, 0);
    for channel in 0..3 {
        let original = play(&song, SoundMode::Original, channel);
        let clean = play(&song, SoundMode::Clean, channel);
        assert!(original != clean, "channel {channel} is not changed at all");
        let result = compare(&song, channel, &original, &clean);
        assert!(result.notes > 100, "channel {channel}: {result:?}");
        assert_eq!((result.different, result.alone), (0, 0), "{channel}");
    }
}

#[test]
fn the_hd_mode_plays_the_same_notes_at_the_same_time() {
    let song = tune(0, 0);
    for strength in [0.0, 1.0] {
        for channel in 0..3 {
            let original = play(&song, SoundMode::Original, channel);
            let hd = play(&song, SoundMode::Hd { strength }, channel);
            assert!(original != hd, "channel {channel} is not changed at all");
            let result = compare_pitch(&song, channel, &original, &hd);
            // Channel 2 only plays noise.
            assert!(result.notes >= [40, 15, 0][channel], "{result:?}");
            assert_eq!((result.different, result.alone), (0, 0), "{channel}");
        }
    }
}

/// Without this, the tests above could accept anything.
#[test]
fn the_comparisons_notice_another_note_and_another_moment() {
    let song = tune(0, 0);
    let original = play(&song, SoundMode::Original, 0);
    // Three units of a period of 240 are a fifth of a semitone. 40,000 clocks are 9 ms.
    let [pitch, moment] =
        [tune(3, 0), tune(0, 40_000)].map(|other| play(&other, SoundMode::Original, 0));
    let result = compare(&song, 0, &original, &pitch);
    assert!(result.different * 4 > result.notes, "{result:?}");
    let result = compare_pitch(&song, 0, &original, &pitch);
    assert!(result.different * 4 > result.notes, "{result:?}");
    let result = compare(&song, 0, &original, &moment);
    assert!(result.different * 4 > result.notes, "{result:?}");
    assert!(result.alone > 10, "{result:?}");
}

/// Passes the menus, then moves around. The same for every game.
fn input(frame: u32) -> Buttons {
    const PRESSES: [u8; 8] = [0x40, 0x10, 0x08, 0x18, 0x01, 0x20, 0x04, 0x14];
    if frame < 400 || frame % 40 >= 12 {
        return Buttons(0);
    }
    Buttons(PRESSES[(frame / 40) as usize % PRESSES.len()])
}

#[test]
#[ignore = "needs your own games in the folder CARTSHARD_GAMES"]
fn every_game_keeps_its_notes_in_every_mode() {
    let games = std::env::var_os("CARTSHARD_GAMES").expect("CARTSHARD_GAMES is not set");
    let mut games: Vec<_> = std::fs::read_dir(games)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    games.sort();
    let mut problems = Vec::new();
    for path in &games {
        let name = path.file_stem().unwrap().to_string_lossy();
        let mut machine = Gamate::new();
        let cartridge = std::fs::read(path).unwrap();
        machine
            .load(&Media {
                cartridge: &cartridge,
                bios: OPEN_BIOS,
            })
            .unwrap();
        let mut out = FrameOutput::default();
        let song: Song = (0..3_600)
            .map(|frame| {
                machine.run_frame(input(frame), &mut out);
                out.sound.clone()
            })
            .collect();
        let hd = SoundMode::Hd { strength: 1.0 };
        let results = [0, 1, 2].map(|channel| {
            let [original, clean, hd] =
                [SoundMode::Original, SoundMode::Clean, hd].map(|mode| play(&song, mode, channel));
            [
                compare(&song, channel, &original, &clean),
                compare_pitch(&song, channel, &original, &hd),
            ]
        });
        println!("{name}: {results:?}");
        if results.iter().flatten().all(|result| result.notes == 0) {
            problems.push(format!("{name}: no sound"));
        }
        if results
            .iter()
            .flatten()
            .any(|result| result.different + result.alone > 0)
        {
            problems.push(format!("{name}: {results:?}"));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
