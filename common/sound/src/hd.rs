//! The HD mode: the instruments that the game makes with the chip, without the limits of the chip. Each order still acts
//! at its own moment, and the chip still decides when a note, a noise or an envelope changes.
//!
//! No instrument and no recording is added. The numbers below were chosen by calculation and measurement, and nobody has
//! compared them by ear yet: they are choices, not facts about the console.

use crate::ay::Ay;
use crate::synth::{follow, slope};

/// Hz. A gentle slope over the whole sound.
const SOFT: f64 = 8_000.0;
/// Seconds that a volume takes to cover two thirds of a change.
const GLIDE: f64 = 0.0015;
/// The same for the pitch, between two close notes.
const BEND: f64 = 0.004;
/// Two notes are close when they are one semitone apart or less.
const CLOSE: f32 = 1.06;
/// Hz. Above it, a tone is not heard as a note.
const HIGHEST: f64 = 18_000.0;
/// Hz. Below it, each edge of a wave is heard alone. The second wave would add its own, so the note stays in the middle.
const LOWEST_WIDE: f32 = 40.0;

pub struct Hd {
    steps: f64,
    strength: f32,
    soft: f32,
    glide: f32,
    bend: f32,
    noise: Noise,
    voices: [Voice; 3],
}

/// The bits of the chip, joined by curves.
#[derive(Default)]
struct Noise {
    period: u8,
    part: f32,
    /// Gives back the strength that the curves remove.
    gain: f32,
    curves: [f32; 2],
}

#[derive(Clone, Copy, Default)]
struct Voice {
    /// Position in the wave, from 0 to 1.
    position: f32,
    /// Waves in one step.
    pitch: f32,
    /// Hardness of the edges, and the gain that keeps the loudness of a square wave. Both belong to `shaped`.
    hardness: f32,
    gain: f32,
    shaped: f32,
    volume: f32,
    /// Middle of the wave, which is removed. The chip only gives positive levels.
    middle: f32,
    wave: [f32; 2],
    sound: [f32; 2],
}

impl Hd {
    /// `steps` is the number of steps of the chip in a second.
    pub fn new(steps: f64) -> Self {
        Self {
            steps,
            strength: 0.0,
            soft: slope(SOFT, steps),
            glide: (1.0 / (GLIDE * steps)) as f32,
            bend: (1.0 / (BEND * steps)) as f32,
            noise: Noise::default(),
            voices: Default::default(),
        }
    }

    /// Advances the chip by one step. For each channel: its sound, and what the left has more than the right.
    ///
    /// Both have the same waves, a quarter of a turn apart. The two sides are then different, and yet equally loud.
    pub fn step(&mut self, ay: &mut Ay, strength: f32) -> [[f32; 2]; 3] {
        ay.advance();
        if strength != self.strength {
            self.strength = strength;
            // Everything that depends on it is computed again.
            self.noise.period = 0;
            for voice in &mut self.voices {
                voice.shaped = 0.0;
            }
        }
        let noise = self.noise.step(ay, strength);
        std::array::from_fn(|at| {
            let source = ay.source(at);
            let voice = &mut self.voices[at];
            // A source that is off leaves the channel open.
            let (mut levels, mut middle, mut heard) = ([1.0; 2], 1.0, false);
            let mut width = 0.1 + 0.2 * strength;
            let mut multiply = |waves: [f32; 2]| {
                middle *= 0.5;
                for (level, wave) in levels.iter_mut().zip(waves) {
                    *level *= 0.5 + 0.5 * wave;
                }
            };
            if let Some(period) = ay.tone_period(at) {
                let pitch = 0.5 / f32::from(period);
                if f64::from(pitch) * self.steps < HIGHEST {
                    heard = true;
                    // In step with the chip: at once when nothing is heard, or gently when the game changes a note.
                    let late = ay.tone_position(at) - voice.position;
                    let part = if voice.sounds() { self.bend } else { 1.0 };
                    voice.position += (late - late.round()) * part;
                    multiply(voice.waves(pitch, self.bend, strength, self.steps));
                    // The whole width comes back one octave higher.
                    let hertz = pitch * self.steps as f32;
                    width *= (hertz / LOWEST_WIDE - 1.0).clamp(0.0, 1.0);
                } else {
                    multiply([0.0; 2]);
                }
            }
            if ay.has_noise(at) {
                heard = true;
                multiply(noise);
            }
            // Without a wave, only the volume is heard, on both sides.
            if !heard {
                levels[1] = 0.0;
                middle = 0.0;
            }
            // With a closed volume, nothing that the wave does is heard. It must not be heard in the glide either.
            if source.volume > 0.0 {
                let middle = follow(&mut voice.middle, middle, self.glide);
                voice.wave = [levels[0] - middle, (levels[1] - middle) * width];
            }
            // A fast envelope is a note of its own, so a glide never lasts longer than one of its steps.
            let glide = self.glide.max(1.0 / source.volume_steps);
            let volume = follow(&mut voice.volume, source.volume, glide);
            [0, 1].map(|side| follow(&mut voice.sound[side], voice.wave[side] * volume, self.soft))
        })
    }
}

impl Noise {
    fn step(&mut self, ay: &Ay, strength: f32) -> [f32; 2] {
        let (bits, period) = ay.noise();
        if period != self.period {
            self.period = period;
            // Length of the curve, compared with the time between two bits, which is two steps for each unit.
            let length = 0.3 + 0.7 * strength;
            self.part = 1.0 - (-0.5 / (length * f32::from(period))).exp();
            self.gain = (1.0 - length * (1.0 - (-1.0 / length).exp()))
                .sqrt()
                .recip();
        }
        std::array::from_fn(|at| {
            let wanted = if bits[at] { 1.0 } else { -1.0 };
            follow(&mut self.curves[at], wanted, self.part) * self.gain
        })
    }
}

impl Voice {
    fn sounds(&self) -> bool {
        self.volume > 0.001
    }

    /// Advances the wave by one step. Gives it now and a quarter of a turn later, from -1 to 1 or a little more. The mean
    /// of the square is 1.
    fn waves(&mut self, wanted: f32, bend: f32, strength: f32, steps: f64) -> [f32; 2] {
        let ratio = wanted / self.pitch;
        // A new note starts with its own pitch.
        if self.sounds() && (1.0 / CLOSE..=CLOSE).contains(&ratio) && (ratio - 1.0).abs() > 1e-5 {
            self.pitch += (wanted - self.pitch) * bend;
        } else {
            self.pitch = wanted;
        }
        if self.pitch != self.shaped {
            self.shaped = self.pitch;
            let hertz = self.pitch * steps as f32;
            // The edges last the same time at any pitch, within what keeps a note full.
            self.hardness = ((4_000.0 - 2_500.0 * strength) / hertz).clamp(1.2, 8.0);
            let hard = self.hardness * self.hardness;
            self.gain = (1.0 - (1.0 + hard).sqrt().recip()).sqrt().recip();
        }
        self.position += self.pitch;
        self.position -= self.position.floor();
        [0.0, 0.25].map(|later| {
            // Two parabolas, very close to a sine.
            let turn = 2.0 * (self.position + later).fract() - 1.0;
            let curve = 4.0 * turn * (1.0 - turn.abs()) * self.hardness;
            self.gain * curve / (1.0 + curve * curve).sqrt()
        })
    }
}
