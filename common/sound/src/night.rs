//! The night mode: loud sounds get softer, and quiet ones louder.

use crate::synth::{follow, slope};

/// The level that stays as it is, for the peaks.
const LEVEL: f32 = 0.1;
/// Quiet sounds are at most four times louder, 12 dB.
const MOST: f32 = 4.0;
/// Seconds that the level takes to go down after a loud sound. It is long, so that nobody hears it move.
const REST: f64 = 0.5;

pub struct Night {
    rest: f32,
    /// The highest peak heard lately, on both sides.
    peak: f32,
}

impl Night {
    pub fn new(rate: f64) -> Self {
        Self {
            rest: slope(1.0 / (2.0 * std::f64::consts::PI * REST), rate),
            peak: 0.0,
        }
    }

    pub fn change(&mut self, sound: &mut [[f32; 2]]) {
        for sample in sound {
            let now = sample[0].abs().max(sample[1].abs());
            // A loud sound acts at once, so that its first moment is never heard too loud.
            self.peak = now.max(follow(&mut self.peak, now, self.rest));
            // Differences in decibels become three times smaller.
            let third = (LEVEL / self.peak).cbrt();
            let gain = (third * third).min(MOST);
            *sample = sample.map(|value| value * gain);
        }
    }
}
