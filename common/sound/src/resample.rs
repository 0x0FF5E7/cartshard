//! Changes the rate of a sound without adding notes that were not in it.
//!
//! A square wave has harmonics far above what a sound card can play. Taking one value out of three would fold them back
//! as wrong notes. Each output is therefore a sum of 128 inputs, weighted by a filter that stops them first.

use std::f64::consts::PI;

/// Inputs in each sum. The filter delays the sound by half of them.
const TAPS: usize = 128;
/// The rates are not multiples of each other: an output falls between two inputs, at one of this many places.
const PHASES: usize = 256;

/// From the rate of the chip to the lower one of the PC.
pub struct Resampler {
    /// Input samples for each output sample.
    ratio: f64,
    /// One filter for each position between two input samples.
    filters: Vec<[f32; TAPS]>,
    /// The last inputs, twice in a row, so that they are always available in order.
    history: [[f32; 2]; 2 * TAPS],
    at: usize,
    /// Input samples to wait before the next output.
    wait: f64,
}

impl Resampler {
    /// Computes the filters for these two rates, in Hz.
    pub fn new(from: f64, to: f64) -> Self {
        // Everything above half the new rate would come back as a wrong note.
        let cutoff = 0.44 * to / from;
        let filters = (0..=PHASES)
            .map(|phase| {
                let centre = (TAPS / 2) as f64 - phase as f64 / PHASES as f64;
                let taps: [f64; TAPS] = std::array::from_fn(|tap| {
                    let x = tap as f64 - centre;
                    let wave = if x == 0.0 {
                        2.0 * cutoff
                    } else {
                        (2.0 * PI * cutoff * x).sin() / (PI * x)
                    };
                    let turn = PI * (x / (TAPS / 2) as f64);
                    // Blackman window.
                    wave * (0.42 + 0.5 * turn.cos() + 0.08 * (2.0 * turn).cos())
                });
                let sum: f64 = taps.iter().sum();
                taps.map(|tap| (tap / sum) as f32)
            })
            .collect();
        Self {
            ratio: from / to,
            filters,
            history: [[0.0; 2]; 2 * TAPS],
            at: 0,
            wait: 0.0,
        }
    }

    /// Adds one input. `speed` above 1 gives fewer outputs.
    pub fn push(&mut self, input: [f32; 2], speed: f64, out: &mut Vec<[f32; 2]>) {
        self.history[self.at] = input;
        self.history[self.at + TAPS] = input;
        self.at = (self.at + 1) % TAPS;
        while self.wait < 1.0 {
            let filter = &self.filters[PHASES - (self.wait * PHASES as f64) as usize];
            let inputs = &self.history[self.at..self.at + TAPS];
            let mut sum = [0.0; 2];
            for (input, tap) in inputs.iter().zip(filter) {
                sum[0] += input[0] * tap;
                sum[1] += input[1] * tap;
            }
            out.push(sum);
            self.wait += self.ratio * speed;
        }
        self.wait -= 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: f64 = 138_531.25;

    /// Loudness of a pure tone after the conversion, once the filter is full.
    fn loudness(hz: f64, to: f64) -> f64 {
        let mut resampler = Resampler::new(FROM, to);
        let mut out = Vec::new();
        for i in 0..50_000 {
            let value = (2.0 * PI * hz * f64::from(i) / FROM).sin() as f32;
            resampler.push([value, -value], 1.0, &mut out);
        }
        assert!(out.iter().all(|[left, right]| *left == -*right));
        let out = &out[200..];
        let power: f64 = out.iter().map(|[left, _]| f64::from(*left).powi(2)).sum();
        (2.0 * power / out.len() as f64).sqrt()
    }

    #[test]
    fn what_can_be_heard_passes_and_what_would_come_back_wrong_does_not() {
        for to in [44_100.0, 48_000.0, 96_000.0] {
            for hz in [20.0, 440.0, 10_000.0, 16_000.0] {
                let loudness = loudness(hz, to);
                assert!((0.97..1.03).contains(&loudness), "{to} {hz}: {loudness}");
            }
            let loudness = loudness(to * 0.6, to);
            assert!(loudness < 0.001, "{to}: {loudness}");
        }
    }

    #[test]
    fn the_number_of_outputs_follows_the_rate_and_the_speed() {
        for (speed, expected) in [(1.0, 48_000.0), (1.005, 47_761.2), (0.995, 48_241.2)] {
            let mut resampler = Resampler::new(FROM, 48_000.0);
            let mut out = Vec::new();
            for _ in 0..FROM as usize {
                resampler.push([0.0; 2], speed, &mut out);
            }
            assert!((out.len() as f64 - expected).abs() < 2.0, "{}", out.len());
        }
    }
}
