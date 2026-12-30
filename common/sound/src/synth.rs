//! From the writes of one frame to the sound of one frame.
//!
//! The order of the stages is part of the behaviour: the general volume comes last, so it changes neither the night
//! mode nor the rounding of the peaks. With every setting at its default, no stage touches the sound, which stays the
//! same to the last bit.

use cartshard_core::{ConsoleInfo, SoundWrite};

use crate::ay::Ay;
use crate::clean::Clean;
use crate::hd::Hd;
use crate::night::Night;
use crate::resample::Resampler;
use crate::room::Room;
use crate::tone::{Shelves, Tone};

/// How much of each channel goes left and right.
const SIDES: [[f32; 2]; 3] = [[1.0, 0.0], [0.0, 1.0], [0.7, 0.7]];
/// Softer: each side also hears the other one.
const CLOSER_SIDES: [[f32; 2]; 3] = [[0.85, 0.4], [0.4, 0.85], [0.7, 0.7]];
/// Three loud channels stay below the limit of the PC.
const GAIN: f32 = 0.5;

/// How the notes of the game are played. All modes play the same notes at the same moments.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SoundMode {
    /// As on the console.
    Original,
    /// The same notes, without harshness or clicks.
    Clean,
    /// The same notes, from better versions of the instruments of the game. `strength` goes from 0 to 1.
    Hd { strength: f32 },
}

/// The sound of one console, with what the player changed. The public fields can change at any time.
pub struct Synth {
    ay: Ay,
    clean: Clean,
    hd: Hd,
    room: Room,
    shelves: Shelves,
    night_mode: Night,
    resampler: Resampler,
    clocks_per_step: f64,
    clocks_per_frame: f64,
    /// Clocks of this frame already heard, when the last step went beyond the end of the previous one.
    clock: f64,
    /// The chip only gives positive levels. Their slow average is removed.
    average: [f32; 2],
    follow: f32,
    /// Three versions of the same instruments.
    pub mode: SoundMode,
    /// Above 1 the notes are shorter, below 1 longer, always with the same pitch: only the time of the writes changes.
    pub tempo: f64,
    /// Level of each channel, 0 for silence and 1 for the original.
    pub volumes: [f32; 3],
    /// Bass, treble, width and room.
    pub tone: Tone,
    /// Softens what is loud and raises what is quiet.
    pub night: bool,
    /// Of everything, from 0 to 1. It comes last.
    pub volume: f32,
    noise: f32,
}

/// Goes a part of the way to a value, and gives the new one.
pub fn follow(value: &mut f32, wanted: f32, part: f32) -> f32 {
    *value += (wanted - *value) * part;
    // Without this it gets so close to zero that the processor becomes many times slower.
    if value.abs() < 1e-20 {
        *value = 0.0;
    }
    *value
}

/// The part for `follow` that gently removes what is above a frequency. `steps` is the number of calls in a second.
pub fn slope(hertz: f64, steps: f64) -> f32 {
    (1.0 - (-2.0 * std::f64::consts::PI * hertz / steps).exp()) as f32
}

/// Round waves have higher peaks than square ones. Above 0.8, they come closer and closer to 1 without reaching it.
fn round_peak(value: f32) -> f32 {
    let above = (value.abs() - 0.8) / 0.2;
    if above <= 0.0 {
        return value;
    }
    (0.8 + 0.2 * above / (1.0 + above)).copysign(value)
}

impl Synth {
    /// For a console, and for a sound card that takes `rate` samples in a second.
    pub fn new(info: &ConsoleInfo, rate: u32) -> Self {
        let steps = f64::from(info.clock_hz) / f64::from(info.clocks_per_sound_step);
        Self {
            ay: Ay::new(),
            clean: Clean::new(steps),
            hd: Hd::new(steps),
            room: Room::new(rate.into()),
            shelves: Shelves::new(rate.into()),
            night_mode: Night::new(rate.into()),
            resampler: Resampler::new(steps, rate.into()),
            clocks_per_step: info.clocks_per_sound_step.into(),
            clocks_per_frame: info.clocks_per_frame.into(),
            clock: 0.0,
            average: [0.0; 2],
            // Removes what is below 10 Hz.
            follow: (2.0 * std::f64::consts::PI * 10.0 / steps) as f32,
            mode: SoundMode::Original,
            tempo: 1.0,
            volumes: [1.0; 3],
            tone: Tone::default(),
            night: false,
            volume: 1.0,
            noise: 0.0,
        }
    }

    /// The highest level that a noise had in the last frame, from 0 to 1. The volume of the player does not count.
    pub fn loudest_noise(&self) -> f32 {
        self.noise
    }

    /// Takes the registers of a machine whose past is unknown, such as a loaded state.
    pub fn set_registers(&mut self, registers: &[u8; 16]) {
        for (register, &value) in (0..).zip(registers) {
            self.ay.write(register, value);
        }
    }

    /// Adds the sound of one frame to `out`. `speed` above 1 makes it shorter, with a higher pitch.
    pub fn frame(&mut self, writes: &[SoundWrite], speed: f64, out: &mut Vec<[f32; 2]>) {
        let start = out.len();
        self.noise = 0.0;
        let mut writes = writes.iter().peekable();
        while self.clock < self.clocks_per_frame {
            while let Some(write) = writes.next_if(|write| f64::from(write.clock) <= self.clock) {
                self.ay.write(write.register, write.value);
            }
            self.step(speed, out);
            for channel in 0..3 {
                if self.ay.has_noise(channel) {
                    self.noise = self.noise.max(self.ay.source(channel).volume);
                }
            }
            self.clock += self.clocks_per_step * self.tempo;
        }
        self.clock -= self.clocks_per_frame;
        for write in writes {
            self.ay.write(write.register, write.value);
        }
        let sound = &mut out[start..];
        let hd = if let SoundMode::Hd { strength } = self.mode {
            for sample in &mut *sound {
                self.room.add(sample, strength, self.tone.room);
            }
            true
        } else {
            false
        };
        let Tone {
            bass,
            treble,
            width,
            ..
        } = self.tone;
        let changed = (bass, treble, width) != (0.0, 0.0, 1.0);
        if changed {
            self.shelves.change(sound, self.tone);
        }
        if hd || changed {
            for sample in &mut *sound {
                *sample = sample.map(round_peak);
            }
        }
        if self.night {
            self.night_mode.change(sound);
        }
        for sample in sound {
            *sample = sample.map(|value| value * self.volume);
        }
    }

    fn step(&mut self, speed: f64, out: &mut Vec<[f32; 2]>) {
        let alike = |levels: [f32; 3]| levels.map(|level| [level, 0.0]);
        // The level of each channel, and what the left has more than the right.
        let (levels, sides) = match self.mode {
            SoundMode::Original => (alike(self.ay.step()), SIDES),
            SoundMode::Clean => (alike(self.clean.step(&mut self.ay)), CLOSER_SIDES),
            SoundMode::Hd { strength } => (self.hd.step(&mut self.ay, strength), CLOSER_SIDES),
        };
        let mut sum = [0.0; 2];
        for (([level, more], volume), sides) in levels.iter().zip(self.volumes).zip(sides) {
            sum[0] += (level * sides[0] + more) * volume;
            sum[1] += (level * sides[1] - more) * volume;
        }
        for (value, average) in sum.iter_mut().zip(&mut self.average) {
            *value = (*value - follow(average, *value, self.follow)) * GAIN;
        }
        self.resampler.push(sum, speed, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static INFO: ConsoleInfo = ConsoleInfo {
        name: "Test",
        width: 1,
        height: 1,
        shades: 4,
        buttons: &[],
        clock_hz: 4_433_000,
        clocks_per_frame: 72_900,
        clocks_per_sound_step: 32,
    };

    fn write(clock: u32, register: u8, value: u8) -> SoundWrite {
        SoundWrite {
            clock,
            register,
            value,
        }
    }

    /// A tone of 440 Hz on one channel.
    fn tone(channel: u8) -> [SoundWrite; 3] {
        let register = 2 * channel;
        [
            write(0, 7, 0x3F & !(1 << channel)),
            write(0, register, 157),
            write(0, 8 + channel, 15),
        ]
    }

    #[test]
    fn a_minute_of_sound_has_the_length_of_a_minute_and_the_right_note() {
        let mut synth = Synth::new(&INFO, 48_000);
        let mut out = Vec::new();
        synth.frame(&tone(0), 1.0, &mut out);
        // 3649 x 72,900 / 4,433,000 = 60.007 seconds.
        for _ in 1..3649 {
            synth.frame(&[], 1.0, &mut out);
        }
        assert!((out.len() as i64 - 2_880_348).abs() < 4, "{}", out.len());
        let second = &out[48_000..96_000];
        let waves = second
            .windows(2)
            .filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0);
        // 1,108,250 / (16 x 157) = 441.2 Hz.
        assert!((440..=442).contains(&waves.count()));
        assert!(out.iter().flatten().all(|value| value.abs() <= 1.0));
    }

    #[test]
    fn a_write_is_heard_when_it_happens() {
        let mut synth = Synth::new(&INFO, 48_000);
        let mut out = Vec::new();
        let half = INFO.clocks_per_frame / 2;
        let writes = tone(1).map(|write| SoundWrite {
            clock: half,
            ..write
        });
        synth.frame(&writes, 1.0, &mut out);
        let first = out.iter().position(|value| value[1].abs() > 0.05).unwrap();
        // The filter itself delays everything by 64 steps, or 22 samples, and the first half wave can be silent.
        let expected = out.len() / 2 + 22;
        assert!(
            (expected - 3..expected + 60).contains(&first),
            "{first} {expected}"
        );
    }

    #[test]
    fn each_channel_has_its_side_and_its_volume() {
        let heard = |channel: u8, volumes: [f32; 3]| {
            let mut synth = Synth::new(&INFO, 48_000);
            synth.volumes = volumes;
            let mut out = Vec::new();
            synth.frame(&tone(channel), 1.0, &mut out);
            [0, 1].map(|side| out.iter().any(|value| value[side].abs() > 0.05))
        };
        assert_eq!(heard(0, [1.0; 3]), [true, false]);
        assert_eq!(heard(1, [1.0; 3]), [false, true]);
        assert_eq!(heard(2, [1.0; 3]), [true, true]);
        assert_eq!(heard(2, [1.0, 1.0, 0.0]), [false, false]);
    }

    #[test]
    fn silence_is_silent_whatever_the_level_left_in_the_chip() {
        let mut synth = Synth::new(&INFO, 48_000);
        let mut out = Vec::new();
        synth.set_registers(&[0, 0, 0, 0, 0, 0, 0, 0x3F, 15, 15, 15, 0, 0, 0, 0, 0]);
        for _ in 0..60 {
            synth.frame(&[], 1.0, &mut out);
        }
        assert!(
            out[40_000..]
                .iter()
                .flatten()
                .all(|value| value.abs() < 0.001)
        );
    }

    /// What is heard on both sides, after a second to settle.
    fn heard(mode: SoundMode, writes: &[SoundWrite], frames: usize) -> Vec<[f32; 2]> {
        let mut synth = Synth::new(&INFO, 48_000);
        synth.mode = mode;
        let mut out = Vec::new();
        synth.frame(writes, 1.0, &mut out);
        for _ in 1..61 + frames {
            synth.frame(&[], 1.0, &mut out);
        }
        out.split_off(48_000)
    }

    /// Loudness of one pure tone inside a sound.
    fn part(sound: &[[f32; 2]], side: usize, hz: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, sample) in sound.iter().enumerate() {
            let turn = 2.0 * std::f64::consts::PI * hz * i as f64 / 48_000.0;
            re += f64::from(sample[side]) * turn.cos();
            im += f64::from(sample[side]) * turn.sin();
        }
        2.0 * re.hypot(im) / sound.len() as f64
    }

    #[test]
    fn clean_waves_keep_their_note_and_lose_their_harshness() {
        // 1,108,250 / (16 x 157) Hz, and its odd harmonics.
        let note = 1_108_250.0 / (16.0 * 157.0);
        let [original, clean] = [SoundMode::Original, SoundMode::Clean]
            .map(|mode| heard(mode, &tone(2), 60))
            .map(|sound| [1.0, 3.0, 23.0, 33.0].map(|rank| part(&sound, 0, rank * note)));
        let kept: Vec<f64> = original.iter().zip(clean).map(|(o, c)| c / o).collect();
        assert!(kept[0] > 0.95 && kept[0] < 1.02, "the note: {kept:?}");
        assert!(kept[1] > 0.85, "its body: {kept:?}");
        assert!(kept[2] < 0.4 && kept[3] < 0.25, "10 and 15 kHz: {kept:?}");
    }

    #[test]
    fn a_volume_change_does_not_click_in_the_clean_mode() {
        // Both sources off: only the volume is heard, so the original gives a pure click.
        let jump = |mode| {
            let mut synth = Synth::new(&INFO, 48_000);
            synth.mode = mode;
            let mut out = Vec::new();
            synth.frame(&[write(0, 7, 0x3F)], 1.0, &mut out);
            synth.frame(&[write(9_000, 10, 15)], 1.0, &mut out);
            synth.frame(&[], 1.0, &mut out);
            let steps = out.windows(2).map(|pair| (pair[1][0] - pair[0][0]).abs());
            let highest = out.iter().map(|value| value[0]).fold(0.0, f32::max);
            (steps.fold(0.0, f32::max), highest)
        };
        let (original, clean) = (jump(SoundMode::Original), jump(SoundMode::Clean));
        assert!(original.0 > 0.15, "{original:?}");
        assert!(clean.0 < original.0 / 10.0, "{clean:?}");
        assert!(
            clean.1 > original.1 * 0.7,
            "the level is reached: {clean:?}"
        );
    }

    #[test]
    fn turning_off_a_closed_channel_does_not_click() {
        // Many games close the volume, then turn the tone off a moment later. At several moments of a wave of 69 Hz.
        for mode in [SoundMode::Original, SoundMode::Clean, hd(0.0), hd(1.0)] {
            for moment in [5_000, 20_000, 35_000, 50_000] {
                let play = |last: u8| {
                    let mut synth = Synth::new(&INFO, 48_000);
                    synth.mode = mode;
                    let mut out = Vec::new();
                    let note = [
                        write(0, 7, 0x3B),
                        write(0, 4, 0xE8),
                        write(0, 5, 3),
                        write(0, 10, 15),
                    ];
                    synth.frame(&note, 1.0, &mut out);
                    let end = [write(moment, 10, 0), write(moment + 300, 7, last)];
                    synth.frame(&end, 1.0, &mut out);
                    synth.frame(&[], 1.0, &mut out);
                    out
                };
                let (off, on) = (play(0x3F), play(0x3B));
                let most = off
                    .iter()
                    .zip(&on)
                    .map(|(a, b)| (a[0] - b[0]).abs())
                    .fold(0.0, f32::max);
                assert!(most < 0.002, "{mode:?} at {moment}: {most}");
            }
        }
    }

    #[test]
    fn a_note_made_by_a_fast_envelope_is_not_faded_away() {
        // Both sources off and a saw of period 4: 1,108,250 / (256 x 4) = 1082 Hz.
        let writes = [
            write(0, 7, 0x3F),
            write(0, 10, 0x10),
            write(0, 11, 4),
            write(0, 13, 8),
        ];
        let note = 1_108_250.0 / 1024.0;
        let [original, clean, hd] = [SoundMode::Original, SoundMode::Clean, hd(1.0)]
            .map(|mode| part(&heard(mode, &writes, 60), 0, note));
        assert!(original > 0.05, "{original}");
        assert!(clean > original * 0.8, "{clean} {original}");
        assert!(hd > original * 0.8, "{hd} {original}");
    }

    #[test]
    fn the_clean_mode_brings_the_sides_closer_without_mixing_them_up() {
        let sides = |mode, channel| {
            let sound = heard(mode, &tone(channel), 30);
            [0, 1].map(|side| part(&sound, side, 1_108_250.0 / (16.0 * 157.0)))
        };
        for (channel, near, far) in [(0, 0, 1), (1, 1, 0)] {
            assert!(sides(SoundMode::Original, channel)[far] < 0.001);
            let clean = sides(SoundMode::Clean, channel);
            let share = clean[far] / clean[near];
            assert!((0.3..0.7).contains(&share), "{channel}: {clean:?}");
        }
        let [left, right] = sides(SoundMode::Clean, 2);
        assert_eq!(left, right);
    }

    #[test]
    fn three_loud_channels_stay_below_the_limit_in_every_mode() {
        let writes: Vec<SoundWrite> = (0..3).flat_map(tone).chain([write(0, 7, 0x38)]).collect();
        for mode in [SoundMode::Original, SoundMode::Clean, hd(0.0), hd(1.0)] {
            let mut synth = Synth::new(&INFO, 48_000);
            synth.mode = mode;
            let mut out = Vec::new();
            for _ in 0..120 {
                synth.frame(&writes, 1.0, &mut out);
            }
            assert!(
                out.iter().flatten().all(|value| value.abs() <= 1.0),
                "{mode:?}"
            );
        }
    }

    #[test]
    fn loud_noises_and_notes_together_stay_below_the_limit_in_hd() {
        // Everything on, at full volume, with notes that move in and out of step.
        let writes = [
            write(0, 7, 0),
            write(0, 6, 31),
            write(0, 0, 200),
            write(0, 2, 151),
            write(0, 4, 101),
            write(0, 8, 15),
            write(0, 9, 15),
            write(0, 10, 15),
        ];
        for strength in [0.0, 1.0] {
            let sound = heard(hd(strength), &writes, 600);
            let peak = sound
                .iter()
                .flatten()
                .fold(0.0, |peak: f32, value| peak.max(value.abs()));
            assert!(peak <= 1.0, "{strength}: {peak}");
        }
    }

    /// Numbers just above zero make the processor many times slower, and nobody hears them.
    #[test]
    fn a_silence_after_a_note_ends_at_exactly_zero() {
        for mode in [SoundMode::Original, SoundMode::Clean, hd(0.0), hd(1.0)] {
            let mut synth = Synth::new(&INFO, 48_000);
            synth.mode = mode;
            let mut out = Vec::new();
            synth.frame(&tone(2), 1.0, &mut out);
            synth.frame(&[write(0, 10, 0)], 1.0, &mut out);
            for _ in 0..180 {
                synth.frame(&[], 1.0, &mut out);
            }
            assert!(
                out.iter().flatten().all(|value| !value.is_subnormal()),
                "{mode:?}"
            );
            assert_eq!(out.last(), Some(&[0.0; 2]), "{mode:?}");
        }
    }

    #[test]
    fn a_tempo_changes_the_length_of_the_notes_and_keeps_their_pitch() {
        for mode in [SoundMode::Original, SoundMode::Clean, hd(0.5)] {
            for tempo in [0.25, 1.0, 1.003, 2.0, 3.0, 4.0] {
                let mut synth = Synth::new(&INFO, 48_000);
                synth.mode = mode;
                synth.tempo = tempo;
                let mut out = Vec::new();
                // A note of 240 frames that stops in the middle of a frame, then as many frames of silence.
                synth.frame(&tone(2), 1.0, &mut out);
                for _ in 1..240 {
                    synth.frame(&[], 1.0, &mut out);
                }
                synth.frame(&[write(36_450, 10, 0)], 1.0, &mut out);
                for _ in 241..480 {
                    synth.frame(&[], 1.0, &mut out);
                }
                let frame = 48_000.0 * 72_900.0 / 4_433_000.0 / tempo;
                let length = 480.0 * frame;
                assert!((out.len() as f64 - length).abs() < 4.0, "{}", out.len());

                // Half a second of the note: 441.2 Hz.
                let waves = out[12_000..36_000]
                    .windows(2)
                    .filter(|pair| pair[0][0] < 0.0 && pair[1][0] >= 0.0)
                    .count();
                assert!((219..=222).contains(&waves), "{mode:?} {tempo}: {waves}");

                // The edges of the wave stop with the note.
                let last = out
                    .windows(2)
                    .rposition(|pair| (pair[1][0] - pair[0][0]).abs() > 0.02)
                    .unwrap();
                let end = 240.5 * frame + 22.0;
                assert!((last as f64 - end).abs() < 150.0, "{tempo}: {last} {end}");
            }
        }
    }

    fn hd(strength: f32) -> SoundMode {
        SoundMode::Hd { strength }
    }

    /// Loudness of a sound, and of what changes from one sample to the next, which grows with the high notes.
    fn loudness(sound: &[[f32; 2]]) -> (f32, f32) {
        let mean = |sum: f32| (sum / sound.len() as f32).sqrt();
        let changes = sound.windows(2).map(|pair| pair[1][0] - pair[0][0]);
        (
            mean(sound.iter().map(|sides| sides[0] * sides[0]).sum()),
            mean(changes.map(|change| change * change).sum()),
        )
    }

    #[test]
    fn hd_waves_are_fuller_and_less_harsh_with_the_same_loudness() {
        let note = 1_108_250.0 / (16.0 * 157.0);
        let original = heard(SoundMode::Original, &tone(2), 60);
        let mut harshness = part(&original, 0, 33.0 * note);
        for strength in [0.0, 0.5, 1.0] {
            let sound = heard(hd(strength), &tone(2), 60);
            let body = part(&sound, 0, note) / part(&original, 0, note);
            assert!((0.9..1.3).contains(&body), "{strength}: {body}");
            let ratio = loudness(&sound).0 / loudness(&original).0;
            assert!((0.8..1.2).contains(&ratio), "{strength}: {ratio}");
            let harsh = part(&sound, 0, 33.0 * note);
            assert!(harsh < harshness * 0.7, "{strength}: {harsh} {harshness}");
            harshness = harsh;
        }
    }

    #[test]
    fn the_hd_strength_widens_the_sound_without_changing_its_middle_note() {
        let width = |strength| {
            let sound = heard(hd(strength), &tone(2), 60);
            let sides = |sign: f32| sound.iter().map(move |[l, r]| [l + sign * r, 0.0]);
            let [middle, side] =
                [1.0, -1.0].map(|sign| loudness(&sides(sign).collect::<Vec<_>>()).0);
            side / middle
        };
        let [discreet, usual, rich] = [0.0, 0.5, 1.0].map(width);
        assert!(discreet > 0.02 && discreet < usual && usual < rich);
        assert!(rich < 0.5, "light: {rich}");
    }

    #[test]
    fn an_hd_note_starts_in_step_with_the_chip() {
        // A low note of 69 Hz, at several moments of its wave.
        for start in [0, 20_000, 40_000, 60_000] {
            let play = |mode| {
                let mut synth = Synth::new(&INFO, 48_000);
                synth.mode = mode;
                let mut out = Vec::new();
                // Another note was played before, and the pitch changes during the silence.
                let before = [write(0, 7, 0x3B), write(0, 4, 210), write(0, 10, 15)];
                synth.frame(&before, 1.0, &mut out);
                synth.frame(&[write(9_000, 4, 170)], 1.0, &mut out);
                synth.frame(&[write(0, 10, 0)], 1.0, &mut out);
                for _ in 0..20 {
                    synth.frame(&[], 1.0, &mut out);
                }
                let tone = [write(30_000, 4, 0xE8), write(30_000, 5, 3)];
                synth.frame(&tone, 1.0, &mut out);
                synth.frame(&[write(start, 10, 15)], 1.0, &mut out);
                for _ in 0..6 {
                    synth.frame(&[], 1.0, &mut out);
                }
                out.split_off(790 * 25)
            };
            let (original, hd) = (play(SoundMode::Original), play(hd(0.0)));
            let product: f32 = original.iter().zip(&hd).map(|(a, b)| a[0] * b[0]).sum();
            let alike = product / original.len() as f32 / loudness(&original).0 / loudness(&hd).0;
            assert!(alike > 0.8, "{start}: {alike}");
        }
    }

    #[test]
    fn an_hd_note_stays_in_step_with_the_chip_when_the_game_changes_it() {
        // To a low note of 69 Hz: from a far higher one, then after a pause of the tone alone. The volume stays open.
        for moment in [5_000, 25_000, 45_000, 65_000] {
            let higher = [write(moment, 4, 170), write(moment, 5, 3)];
            let pause = [write(0, 7, 0x3F), write(moment, 7, 0x3B)];
            for (name, change) in [("pitch", &higher), ("pause", &pause)] {
                let play = |mode| {
                    let mut synth = Synth::new(&INFO, 48_000);
                    synth.mode = mode;
                    let mut out = Vec::new();
                    let period = if name == "pitch" { [210, 0] } else { [170, 3] };
                    let before = [
                        write(0, 7, 0x3B),
                        write(0, 4, period[0]),
                        write(0, 5, period[1]),
                        write(0, 10, 15),
                    ];
                    synth.frame(&before, 1.0, &mut out);
                    synth.frame(change, 1.0, &mut out);
                    for _ in 0..12 {
                        synth.frame(&[], 1.0, &mut out);
                    }
                    // The middle of both sides, after the change.
                    out[2_400..]
                        .iter()
                        .map(|[left, right]| left + right)
                        .collect::<Vec<f32>>()
                };
                let [original, hd] = [SoundMode::Original, hd(0.0)].map(play);
                let product =
                    |a: &[f32], b: &[f32]| -> f32 { a.iter().zip(b).map(|(a, b)| a * b).sum() };
                let likeness = product(&original, &hd)
                    / (product(&original, &original) * product(&hd, &hd)).sqrt();
                assert!(likeness > 0.85, "{name} at {moment}: {likeness}");
            }
        }
    }

    #[test]
    fn hd_notes_have_the_same_loudness_on_both_sides_at_any_pitch() {
        for period in [250, 157, 120, 93, 62, 40] {
            let note = [write(0, 7, 0x3B), write(0, 4, period), write(0, 10, 15)];
            let mut synth = Synth::new(&INFO, 48_000);
            synth.mode = hd(1.0);
            let mut out = Vec::new();
            for _ in 0..12 {
                synth.frame(&note, 1.0, &mut out);
            }
            let sound = &out[out.len() - 4_800..];
            let [left, right] = [0, 1].map(|side| {
                loudness(
                    &sound
                        .iter()
                        .map(|sides| [sides[side]; 2])
                        .collect::<Vec<_>>(),
                )
                .0
            });
            assert!(
                (0.85..1.18).contains(&(left / right)),
                "{period}: {left} {right}"
            );
            let ratio = left / loudness(&heard(SoundMode::Original, &note, 12)).0;
            assert!((0.8..1.3).contains(&ratio), "{period}: {ratio}");
        }
    }

    #[test]
    fn a_very_low_hd_note_has_no_more_clicks_than_the_chip() {
        // 20 Hz: each side of the wave is heard alone.
        let note = [
            write(0, 7, 0x3B),
            write(0, 4, 0xAC),
            write(0, 5, 0x0D),
            write(0, 10, 15),
        ];
        let clicks = |mode| {
            let sound = heard(mode, &note, 60);
            [0, 1].map(|side| {
                // In blocks of 5 ms.
                let jumps: Vec<f32> = sound
                    .chunks(240)
                    .map(|block| {
                        let level = |at: usize| block[at][side];
                        (24..block.len()).fold(0.0, |most: f32, at| {
                            most.max((level(at) - level(at - 24)).abs())
                        })
                    })
                    .collect();
                let most = jumps.iter().copied().fold(0.0, f32::max);
                let loud: Vec<bool> = jumps.iter().map(|jump| *jump > 0.15 * most).collect();
                loud.windows(2).filter(|pair| !pair[0] && pair[1]).count()
            })
        };
        let original = clicks(SoundMode::Original);
        assert!(original[0] > 10, "{original:?}");
        for strength in [0.0, 0.5, 1.0] {
            assert_eq!(clicks(hd(strength)), original, "{strength}");
        }
    }

    #[test]
    fn the_hd_volume_glides_for_a_few_milliseconds() {
        // The volume of a tone of 1108 Hz goes from 15 to 9 after 60 frames.
        let mut synth = Synth::new(&INFO, 48_000);
        synth.mode = hd(0.5);
        let mut out = Vec::new();
        synth.frame(
            &[write(0, 7, 0x3B), write(0, 4, 62), write(0, 10, 15)],
            1.0,
            &mut out,
        );
        for _ in 1..60 {
            synth.frame(&[], 1.0, &mut out);
        }
        let change = out.len();
        synth.frame(&[write(0, 10, 9)], 1.0, &mut out);
        let level = |ms: usize| loudness(&out[change + ms * 48..change + ms * 48 + 48]).0;
        let (before, during, after) = (loudness(&out[change - 480..change]).0, level(1), level(12));
        // Six steps of volume divide the level by eight. The room adds a little.
        assert!(
            during < before * 0.9 && during > after * 1.5,
            "{before} {during} {after}"
        );
        assert!(after < before * 0.25, "{before} {after}");
    }

    /// The waves of the last frame of a sound that goes from one period to another, in samples.
    fn waves_after(from: u8, to: u8, delay: usize) -> Vec<f32> {
        let mut synth = Synth::new(&INFO, 48_000);
        synth.mode = hd(0.0);
        let mut out = Vec::new();
        synth.frame(
            &[write(0, 7, 0x3B), write(0, 4, from), write(0, 10, 15)],
            1.0,
            &mut out,
        );
        for _ in 1..60 {
            synth.frame(&[], 1.0, &mut out);
        }
        let change = out.len() + 22 + delay;
        synth.frame(&[write(0, 4, to)], 1.0, &mut out);
        synth.frame(&[], 1.0, &mut out);
        let rises: Vec<f32> = (change..out.len() - 1)
            .filter(|&at| out[at][0] < 0.0 && out[at + 1][0] >= 0.0)
            .map(|at| at as f32 - out[at][0] / (out[at + 1][0] - out[at][0]))
            .collect();
        rises.windows(2).map(|pair| pair[1] - pair[0]).collect()
    }

    #[test]
    fn the_hd_pitch_glides_between_close_notes_and_jumps_between_far_ones() {
        // Samples in one wave of this period.
        let wave = |period: f32| 48_000.0 * 16.0 * period / 1_108_250.0;
        // Half a semitone, as in a vibrato.
        let close = waves_after(62, 60, 0);
        assert!(close[0] > wave(60.6), "still on its way: {close:?}");
        assert!(
            (close.last().unwrap() - wave(60.0)).abs() < 0.2,
            "{close:?}"
        );
        // An octave, as in a pattern that imitates a chord. The first wave holds the change itself.
        let far = waves_after(62, 31, 48);
        for length in &far {
            assert!((length - wave(31.0)).abs() < 0.5, "{far:?}");
        }
    }

    #[test]
    fn the_hd_noise_is_softer_with_the_same_strength() {
        for period in [1, 5, 16, 31] {
            let writes = [
                write(0, 7, 0b01_1111),
                write(0, 6, period),
                write(0, 10, 15),
            ];
            let original = loudness(&heard(SoundMode::Original, &writes, 120));
            for strength in [0.0, 1.0] {
                let hd = loudness(&heard(hd(strength), &writes, 120));
                let ratio = hd.0 / original.0;
                assert!((0.7..1.4).contains(&ratio), "{period} {strength}: {ratio}");
                assert!(
                    hd.1 / hd.0 < 0.8 * original.1 / original.0,
                    "{period} {strength}"
                );
            }
        }
    }

    #[test]
    fn the_hd_room_is_light_and_ends() {
        let tail = |strength| {
            let mut synth = Synth::new(&INFO, 48_000);
            synth.mode = hd(strength);
            let mut out = Vec::new();
            synth.frame(&tone(2), 1.0, &mut out);
            for _ in 1..60 {
                synth.frame(&[], 1.0, &mut out);
            }
            let end = out.len();
            synth.frame(&[write(0, 10, 0)], 1.0, &mut out);
            for _ in 1..60 {
                synth.frame(&[], 1.0, &mut out);
            }
            let note = loudness(&out[end - 4_800..end]).0;
            [20, 500].map(|ms| loudness(&out[end + ms * 48..end + (ms + 20) * 48]).0 / note)
        };
        let ([discreet, _], [rich, late]) = (tail(0.0), tail(1.0));
        assert!(discreet > 0.001 && discreet < rich, "{discreet} {rich}");
        assert!(rich < 0.15, "{rich}");
        assert!(late < 0.003, "{late}");
    }

    #[test]
    fn hd_gives_the_same_sound_for_the_same_orders() {
        let play = || heard(hd(0.7), &tone(1), 30);
        assert!(play() == play());
    }

    /// The same writes with another tone, after a second to settle.
    fn toned(mode: SoundMode, tone: Tone, writes: &[SoundWrite]) -> Vec<[f32; 2]> {
        let mut synth = Synth::new(&INFO, 48_000);
        synth.mode = mode;
        synth.tone = tone;
        let mut out = Vec::new();
        synth.frame(writes, 1.0, &mut out);
        for _ in 1..121 {
            synth.frame(&[], 1.0, &mut out);
        }
        out.split_off(48_000)
    }

    #[test]
    fn bass_and_treble_change_their_own_part_of_the_sound() {
        // 110 Hz and 4,329 Hz on two channels.
        let writes = [
            write(0, 7, 0x3C),
            write(0, 0, 0x76),
            write(0, 1, 2),
            write(0, 8, 12),
            write(0, 2, 16),
            write(0, 9, 12),
        ];
        let [low, high] = [630.0, 16.0].map(|period| 1_108_250.0 / (16.0 * period));
        for mode in [SoundMode::Original, SoundMode::Clean, hd(0.5)] {
            // How much louder the low note is than the high one, in decibels.
            let balance = |bass, treble| {
                let tone = Tone {
                    bass,
                    treble,
                    ..Tone::default()
                };
                let sound = toned(mode, tone, &writes);
                20.0 * (part(&sound, 0, low) / part(&sound, 1, high)).log10()
            };
            let usual = balance(0.0, 0.0);
            for (bass, treble) in [(12.0, 0.0), (0.0, -12.0)] {
                let change = balance(bass, treble) - usual;
                assert!((7.0..13.0).contains(&change), "{mode:?}: {change}");
            }
            for (bass, treble) in [(-12.0, 0.0), (0.0, 12.0)] {
                let change = balance(bass, treble) - usual;
                assert!((-13.0..-7.0).contains(&change), "{mode:?}: {change}");
            }
        }
    }

    #[test]
    fn a_stronger_tone_never_goes_over_the_limit_and_stays_clear() {
        let writes: Vec<SoundWrite> = (0..3).flat_map(tone).chain([write(0, 7, 0x38)]).collect();
        for mode in [SoundMode::Original, SoundMode::Clean, hd(1.0)] {
            for (bass, treble) in [(12.0, 0.0), (0.0, 12.0), (12.0, 12.0)] {
                let tone = Tone {
                    bass,
                    treble,
                    width: 2.0,
                    room: 2.0,
                };
                let sound = toned(mode, tone, &writes);
                assert!(sound.iter().flatten().all(|value| value.abs() < 1.0));
                // A sound that is cut would lose the difference between its peaks and its loudness.
                assert!(loudness(&sound).0 < 0.6, "{mode:?}");
            }
        }
    }

    #[test]
    fn a_wide_sound_never_goes_over_the_limit_when_notes_start() {
        // The first channel, which is only on the left, and the last one together.
        let writes: Vec<SoundWrite> = [0, 2]
            .into_iter()
            .flat_map(tone)
            .chain([write(0, 7, 0x3A)])
            .collect();
        for mode in [SoundMode::Original, SoundMode::Clean, hd(1.0)] {
            let mut synth = Synth::new(&INFO, 48_000);
            synth.mode = mode;
            synth.tone.width = 2.0;
            let mut out = Vec::new();
            synth.frame(&writes, 1.0, &mut out);
            let highest = out.iter().flatten().fold(0.0, |a: f32, b| a.max(b.abs()));
            assert!((0.7..1.0).contains(&highest), "{mode:?}: {highest}");
        }
    }

    #[test]
    fn the_width_goes_from_the_same_sound_on_both_sides_to_a_wider_one() {
        for mode in [SoundMode::Original, SoundMode::Clean, hd(0.5)] {
            let difference = |width| {
                let tone = Tone {
                    width,
                    ..Tone::default()
                };
                let sound = toned(mode, tone, &self::tone(0));
                let sides = sound.iter().map(|[l, r]| [l - r, 0.0]);
                loudness(&sides.collect::<Vec<_>>()).0
            };
            let [mono, half, usual, wide] = [0.0, 0.5, 1.0, 2.0].map(difference);
            assert!(mono < 1e-6, "{mode:?}: {mono}");
            assert!(
                (half / usual - 0.5).abs() < 0.05,
                "{mode:?}: {half} {usual}"
            );
            assert!(wide > usual * 1.4, "{mode:?}: {wide} {usual}");
        }
    }

    #[test]
    fn mono_keeps_every_channel() {
        for channel in 0..3 {
            let tone = Tone {
                width: 0.0,
                ..Tone::default()
            };
            let sound = toned(SoundMode::Original, tone, &self::tone(channel));
            assert!(loudness(&sound).0 > 0.1, "channel {channel}");
        }
    }

    #[test]
    fn the_amount_of_room_goes_from_none_to_twice_the_usual() {
        // 20 ms after the end of a note.
        let tail = |mode, room| {
            let mut synth = Synth::new(&INFO, 48_000);
            synth.mode = mode;
            synth.tone.room = room;
            let mut out = Vec::new();
            synth.frame(&tone(2), 1.0, &mut out);
            for _ in 1..60 {
                synth.frame(&[], 1.0, &mut out);
            }
            let end = out.len();
            synth.frame(&[write(0, 10, 0)], 1.0, &mut out);
            for _ in 1..5 {
                synth.frame(&[], 1.0, &mut out);
            }
            // Without the slow drift that the filter of 10 Hz leaves.
            let sound = &out[end + 960..end + 1_920];
            let jumps: Vec<[f32; 2]> = sound
                .windows(2)
                .map(|pair| [pair[1][0] - pair[0][0]; 2])
                .collect();
            loudness(&jumps).0
        };
        let [none, usual, twice] = [0.0, 1.0, 2.0].map(|room| tail(hd(0.5), room));
        assert!(none < usual / 10.0, "{none} {usual}");
        assert!((1.9..2.1).contains(&(twice / usual)), "{usual} {twice}");
        assert_eq!(
            tail(SoundMode::Clean, 0.0),
            tail(SoundMode::Clean, 2.0),
            "only HD has a room"
        );
    }

    /// A note of 441 Hz at one volume of the chip, alone in the middle, with a second to settle.
    fn at_night(mode: SoundMode, level: u8, night: bool) -> Vec<[f32; 2]> {
        let mut synth = Synth::new(&INFO, 48_000);
        synth.mode = mode;
        synth.night = night;
        let mut out = Vec::new();
        let note = [write(0, 7, 0x3B), write(0, 4, 157), write(0, 10, level)];
        synth.frame(&note, 1.0, &mut out);
        for _ in 1..121 {
            synth.frame(&[], 1.0, &mut out);
        }
        out
    }

    #[test]
    fn the_night_mode_brings_loud_and_quiet_sounds_closer() {
        for mode in [SoundMode::Original, SoundMode::Clean, hd(0.5)] {
            let level = |volume, night| loudness(&at_night(mode, volume, night)[48_000..]).0;
            let [loud, quiet] = [15, 7].map(|volume| level(volume, false));
            let [soft, raised] = [15, 7].map(|volume| level(volume, true));
            assert!(soft < loud * 0.9, "{mode:?}: {loud} {soft}");
            assert!(raised > quiet * 1.5, "{mode:?}: {quiet} {raised}");
            // 24 dB become 8.
            let apart = |loud: f32, quiet: f32| 20.0 * (loud / quiet).log10();
            assert!((23.0..25.0).contains(&apart(loud, quiet)), "{mode:?}");
            let night = apart(soft, raised);
            assert!((6.0..11.0).contains(&night), "{mode:?}: {night}");
        }
    }

    #[test]
    fn a_loud_note_is_never_louder_at_first_in_the_night_mode() {
        for mode in [SoundMode::Original, SoundMode::Clean, hd(0.5)] {
            // After a long and quiet note, which is raised.
            let play = |night| {
                let mut synth = Synth::new(&INFO, 48_000);
                synth.mode = mode;
                synth.night = night;
                let mut out = Vec::new();
                let quiet = [write(0, 7, 0x3B), write(0, 4, 157), write(0, 10, 3)];
                synth.frame(&quiet, 1.0, &mut out);
                for _ in 1..180 {
                    synth.frame(&[], 1.0, &mut out);
                }
                let start = out.len();
                synth.frame(&[write(0, 10, 15)], 1.0, &mut out);
                for _ in 1..30 {
                    synth.frame(&[], 1.0, &mut out);
                }
                out.split_off(start)
            };
            let highest = |sound: &[[f32; 2]]| sound.iter().map(|v| v[0].abs()).fold(0.0, f32::max);
            let (usual, night) = (play(false), play(true));
            let (first, later) = (highest(&night[..960]), highest(&night[9_600..]));
            assert!(first < highest(&usual[..960]) * 0.9, "{mode:?}: {first}");
            assert!(first < later * 1.5, "{mode:?}: {first} {later}");
        }
    }

    #[test]
    fn the_night_mode_keeps_the_shape_of_a_low_note() {
        // 69 Hz.
        let note = [
            write(0, 7, 0x3B),
            write(0, 4, 0xE8),
            write(0, 5, 3),
            write(0, 10, 15),
        ];
        let play = |night| {
            let mut synth = Synth::new(&INFO, 48_000);
            synth.night = night;
            let mut out = Vec::new();
            synth.frame(&note, 1.0, &mut out);
            for _ in 1..121 {
                synth.frame(&[], 1.0, &mut out);
            }
            out.split_off(48_000)
        };
        let (usual, night) = (play(false), play(true));
        assert!(usual != night);
        let product: f32 = usual.iter().zip(&night).map(|(a, b)| a[0] * b[0]).sum();
        let alike = product / usual.len() as f32 / loudness(&usual).0 / loudness(&night).0;
        assert!(alike > 0.998, "{alike}");
    }

    #[test]
    fn the_volume_comes_last_and_changes_nothing_else() {
        let writes: Vec<SoundWrite> = (0..3).flat_map(tone).chain([write(0, 7, 0x38)]).collect();
        for mode in [SoundMode::Original, SoundMode::Clean, hd(1.0)] {
            for night in [false, true] {
                let play = |volume| {
                    let mut synth = Synth::new(&INFO, 48_000);
                    synth.mode = mode;
                    synth.night = night;
                    synth.volume = volume;
                    synth.tone.bass = 6.0;
                    let mut out = Vec::new();
                    for _ in 0..60 {
                        synth.frame(&writes, 1.0, &mut out);
                    }
                    out
                };
                let half: Vec<[f32; 2]> = play(1.0)
                    .iter()
                    .map(|sides| sides.map(|value| value * 0.5))
                    .collect();
                assert!(play(0.5) == half, "{mode:?}, night: {night}");
                assert!(play(0.0).iter().flatten().all(|value| *value == 0.0));
            }
        }
    }

    #[test]
    fn the_loudest_noise_of_a_frame_is_known() {
        let mut synth = Synth::new(&INFO, 48_000);
        let mut noise = |writes: &[SoundWrite]| {
            synth.frame(writes, 1.0, &mut Vec::new());
            synth.loudest_noise()
        };
        assert_eq!(noise(&[]), 0.0);
        // Channel A plays a loud note: this is not a noise.
        assert_eq!(noise(&[write(0, 7, 0b11_1110), write(0, 8, 15)]), 0.0);
        // Channel B plays a noise, loud for a moment only.
        let noisy = [write(0, 7, 0b10_1110), write(0, 9, 15), write(9_000, 9, 0)];
        assert_eq!(noise(&noisy), 1.0);
        assert_eq!(noise(&[]), 0.0);
        let quiet = noise(&[write(0, 9, 8)]);
        assert!((0.01..0.5).contains(&quiet), "{quiet}");
    }
}
