//! The clean mode: the same chip at the same moment, without its hard edges.
//!
//! It only smooths what the chip gives. The shape of the waves stays, which the test `sound_modes` of the Gamate uses to
//! compare them with the original.

use crate::ay::Ay;
use crate::synth::{follow, slope};

/// Hz. Below it a wave is nearly untouched, above it the edges become round.
const ROUND: f64 = 8_000.0;
/// Hz, over the whole sound. Two gentle slopes in a row remove the harshness and keep the notes.
const SOFT: f64 = 8_000.0;
/// Seconds that a volume takes to cover two thirds of a change.
const FADE: f64 = 0.001;

pub struct Clean {
    round: f32,
    soft: f32,
    fade: f32,
    channels: [Channel; 3],
}

#[derive(Clone, Copy, Default)]
struct Channel {
    wave: f32,
    volume: f32,
    sound: f32,
}

impl Clean {
    /// `steps` is the number of steps of the chip in a second.
    pub fn new(steps: f64) -> Self {
        Self {
            round: slope(ROUND, steps),
            soft: slope(SOFT, steps),
            fade: (1.0 / (FADE * steps)) as f32,
            channels: Default::default(),
        }
    }

    /// Advances the chip by one step and gives the level of each channel, from 0 to 1.
    pub fn step(&mut self, ay: &mut Ay) -> [f32; 3] {
        ay.advance();
        std::array::from_fn(|at| {
            let source = ay.source(at);
            let channel = &mut self.channels[at];
            // With a closed volume, nothing that the wave does is heard. It must not be heard in the fade either.
            if source.volume > 0.0 {
                let wave = f32::from(u8::from(source.open));
                follow(&mut channel.wave, wave, self.round);
            }
            // A fast envelope is a note of its own, so a fade never lasts longer than one of its steps.
            let fade = self.fade.max(1.0 / source.volume_steps);
            let volume = follow(&mut channel.volume, source.volume, fade);
            follow(&mut channel.sound, channel.wave * volume, self.soft)
        })
    }
}
