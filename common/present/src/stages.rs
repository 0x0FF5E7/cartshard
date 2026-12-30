//! How long each stage of the program takes, for the player who wants to know.

use std::time::Duration;

/// In the order of a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Reading the pads.
    Input,
    /// A frame of the machine, with its sound.
    Machine,
    /// Calculating the picture and the menus.
    Drawing,
    /// Waiting for the screen and giving it the picture.
    Display,
}

/// Of one stage, since the last measure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Time {
    /// Of all the times that it ran.
    pub average: Duration,
    /// The one that can be seen as a jump, even when the average is good.
    pub longest: Duration,
}

/// Long enough to be read.
const EVERY: Duration = Duration::from_millis(500);

/// Adds up the times until someone asks.
#[derive(Default)]
pub struct Stages {
    sums: [Duration; 4],
    counts: [u32; 4],
    longest: [Duration; 4],
    since: Duration,
}

impl Stages {
    /// This stage ran once, for this long.
    pub fn add(&mut self, stage: Stage, time: Duration) {
        let place = stage as usize;
        self.sums[place] += time;
        self.counts[place] += 1;
        self.longest[place] = self.longest[place].max(time);
    }

    /// The times of each stage, twice a second.
    pub fn take(&mut self, now: Duration) -> Option<[Time; 4]> {
        if now.saturating_sub(self.since) < EVERY {
            return None;
        }
        let last = std::mem::replace(
            self,
            Self {
                since: now,
                ..Self::default()
            },
        );
        Some(std::array::from_fn(|place| Time {
            average: last.sums[place] / last.counts[place].max(1),
            longest: last.longest[place],
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_stage_has_its_average_and_its_longest_time() {
        let ms = Duration::from_millis;
        let mut stages = Stages::default();
        for time in [1, 2, 6] {
            stages.add(Stage::Machine, ms(time));
        }
        stages.add(Stage::Display, ms(16));
        assert_eq!(stages.take(ms(499)), None);
        let times = stages.take(ms(500)).unwrap();
        let time = |average, longest| Time {
            average: ms(average),
            longest: ms(longest),
        };
        let none = Time::default();
        assert_eq!(times, [none, time(3, 6), none, time(16, 16)]);

        // The next measure starts again from nothing.
        assert_eq!(stages.take(ms(900)), None);
        assert_eq!(stages.take(ms(1000)), Some([none; 4]));
    }
}
