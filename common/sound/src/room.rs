//! A small and discreet room, after the HD instruments.
//!
//! Four delays send their sound to each other. The sum that they exchange keeps its strength, so only `part` makes the
//! sound die, and it always does.

use crate::synth::{follow, slope};

/// Seconds between two walls. None is a multiple of another, so that no note comes out louder.
const WALLS: [f64; 4] = [0.0113, 0.0149, 0.0191, 0.0237];
/// Seconds before the sound is a thousand times weaker.
const LENGTH: f64 = 0.3;
/// Hz. The walls take the high notes first.
const DULL: f64 = 3_000.0;

pub struct Room {
    walls: [Wall; 4],
    dull: f32,
}

struct Wall {
    past: Vec<f32>,
    at: usize,
    /// What it gives back.
    part: f32,
    sound: f32,
}

impl Room {
    pub fn new(rate: f64) -> Self {
        Self {
            walls: WALLS.map(|seconds| Wall {
                past: vec![0.0; (seconds * rate) as usize],
                at: 0,
                part: 10_f64.powf(-3.0 * seconds / LENGTH) as f32,
                sound: 0.0,
            }),
            dull: slope(DULL, rate),
        }
    }

    /// Adds the room to one sample. With an `amount` of 1, the strength decides alone.
    pub fn add(&mut self, sample: &mut [f32; 2], strength: f32, amount: f32) {
        let heard = self.walls.each_mut().map(|wall| {
            let back = wall.past[wall.at] * wall.part;
            follow(&mut wall.sound, back, self.dull)
        });
        // Each wall sends the sound to the three others.
        let all = heard.iter().sum::<f32>() / 2.0;
        for ((at, wall), heard) in self.walls.iter_mut().enumerate().zip(heard) {
            wall.past[wall.at] = sample[at % 2] + heard - all;
            wall.at = (wall.at + 1) % wall.past.len();
        }
        let loud = (0.02 + 0.04 * strength) * amount;
        sample[0] += (heard[0] + heard[2]) * loud;
        sample[1] += (heard[1] + heard[3]) * loud;
    }
}
