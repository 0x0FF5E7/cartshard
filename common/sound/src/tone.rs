//! What the user changes in the finished sound: bass, treble and width.

use crate::synth::{follow, slope};

/// Hz. The bass is complete below it.
const BASS: f64 = 200.0;
/// Hz. The treble is complete above it.
const TREBLE: f64 = 4_000.0;

/// The settings. The default changes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    /// Decibels. 0 changes nothing.
    pub bass: f32,
    /// The same for the high notes.
    pub treble: f32,
    /// 0 for the same sound on both sides, 1 for the width of the sound mode.
    pub width: f32,
    /// Only heard in the HD mode. 0 for none, 1 for the room that its strength gives.
    pub room: f32,
}

impl Default for Tone {
    fn default() -> Self {
        Self {
            bass: 0.0,
            treble: 0.0,
            width: 1.0,
            room: 1.0,
        }
    }
}

/// What the slopes of the bass and the treble remember, for both sides.
pub struct Shelves {
    rate: f64,
    bass: [f32; 2],
    treble: [f32; 2],
}

impl Shelves {
    pub fn new(rate: f64) -> Self {
        Self {
            rate,
            bass: [0.0; 2],
            treble: [0.0; 2],
        }
    }

    pub fn change(&mut self, sound: &mut [[f32; 2]], tone: Tone) {
        let [bass, treble] = [tone.bass, tone.treble].map(|level| 10_f32.powf(level / 20.0));
        // A part that is lowered uses the opposite curve of the same part raised, so both are as wide.
        let low = slope(BASS / f64::from(bass.min(1.0)), self.rate);
        let high = slope(TREBLE * f64::from(treble.min(1.0)), self.rate);
        // Raising one part lowers the others instead, because a loud game has no room left.
        let all = bass.max(treble).max(1.0).recip();
        for sample in sound {
            for (side, value) in sample.iter_mut().enumerate() {
                let bottom = follow(&mut self.bass[side], *value, low);
                let top = *value - follow(&mut self.treble[side], *value, high);
                *value = (*value + (bass - 1.0) * bottom + (treble - 1.0) * top) * all;
            }
            let [left, right] = *sample;
            let (middle, side) = ((left + right) / 2.0, (left - right) / 2.0 * tone.width);
            *sample = [middle + side, middle - side];
        }
    }
}
