//! The short sounds of the menus. They are calculated here: there is no sound file.

/// What just happened in the menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chime {
    /// Another entry is selected.
    Move,
    /// An entry was chosen.
    Choose,
    /// The page before this one is shown again.
    Back,
}

/// Loudest value, for a volume of 1. A sound card takes 1 at most.
const PEAK: f32 = 0.12;

impl Chime {
    /// Its notes, in hertz, and how long each one lasts, in milliseconds.
    fn notes(self) -> (&'static [f32], u32) {
        match self {
            Self::Move => (&[660.0], 24),
            Self::Choose => (&[660.0, 880.0], 36),
            Self::Back => (&[880.0, 587.0], 36),
        }
    }

    /// The same sound on both sides. Each note starts and ends at zero, so nothing clicks.
    pub fn samples(self, rate: u32, volume: f32) -> Vec<[f32; 2]> {
        let (notes, length) = self.notes();
        let count = rate * length / 1000;
        let note = |&pitch: &f32| {
            (0..count).map(move |place| {
                let (part, time) = (place as f32 / count as f32, place as f32 / rate as f32);
                // Up in the first tenth, then down.
                let shape = (part * 10.0).min(1.0) * (1.0 - part).powi(2);
                let wave = (time * pitch * std::f32::consts::TAU).sin();
                [wave * shape * PEAK * volume; 2]
            })
        };
        notes.iter().flat_map(note).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sounds_are_short_soft_and_without_a_click() {
        for chime in [Chime::Move, Chime::Choose, Chime::Back] {
            for rate in [44_100, 48_000, 192_000] {
                let samples = chime.samples(rate, 1.0);
                assert!(samples.len() < rate as usize / 10, "under 0.1 s");
                let loudest = samples.iter().map(|[left, _]| left.abs());
                let loudest = loudest.fold(0.0, f32::max);
                assert!((0.05..=PEAK).contains(&loudest), "{chime:?}: {loudest}");
                assert_eq!(samples[0], [0.0; 2]);
                assert!(samples.last().unwrap()[0].abs() < 0.001);
                let steps = samples
                    .windows(2)
                    .map(|pair| (pair[1][0] - pair[0][0]).abs());
                assert!(steps.fold(0.0, f32::max) < 0.02, "{chime:?} at {rate}");
            }
        }
        let quiet = Chime::Back.samples(48_000, 0.0);
        assert!(quiet.iter().all(|sample| *sample == [0.0; 2]));
    }
}
