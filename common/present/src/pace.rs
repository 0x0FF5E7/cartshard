//! When the next machine frames are due.
//!
//! The Gamate shows 60.81 frames in a second, and most screens show 60. Following the screen would slow the game down by 1.3 %;
//! ignoring it drops one frame from time to time. [`smooth_speed`] is the way between them: it moves the speed of the game by
//! 0.5 % at most, which removes the difference on some screens and makes it smaller on the others.

use std::time::Duration;

use cartshard_core::ConsoleInfo;

/// How fast the game runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Speed {
    /// 1 is the speed of the real console.
    Times(f64),
    /// As many frames as the PC can compute.
    Fastest,
}

/// The largest change of speed, in both directions. Nobody hears it.
const UNHEARD: f64 = 0.005;
/// Further than this, a slightly different speed would not help.
const TOO_FAR: f64 = 0.02;

/// The speed that gives each picture of the game the same time on a screen of this rate, or comes close to it.
pub fn smooth_speed(info: &ConsoleInfo, screen: f64) -> f64 {
    let game = f64::from(info.clock_hz) / f64::from(info.clocks_per_frame);
    let times = (screen / game).round().max(1.0);
    let change = screen / times / game - 1.0;
    // A rate that is not a number is not close either.
    if change.abs() <= TOO_FAR {
        1.0 + change.clamp(-UNHEARD, UNHEARD)
    } else {
        1.0
    }
}

/// Clearer motion: one picture out of this many is dark. `None` on a screen where the dark ones would be too slow, or would come
/// at uneven moments, which is seen as a change of brightness.
pub fn dark_every(info: &ConsoleInfo, screen: f64) -> Option<u32> {
    let game = f64::from(info.clock_hz) / f64::from(info.clocks_per_frame);
    let times = (screen / game).round();
    let close = (screen / times / game - 1.0).abs() <= TOO_FAR;
    (times >= 2.0 && close).then_some(times as u32)
}

/// Counts the frames against a clock that starts at 0. It never reads the time itself, which makes it easy to test.
pub struct Pace {
    /// Length of a frame at the normal speed.
    frame: Duration,
    speed: f64,
    /// When the next frame is due.
    next: Duration,
}

/// Up to this many frames are caught up. A longer delay, such as a moved window, is forgotten.
const LATE: u32 = 4;

impl Pace {
    pub fn new(info: &ConsoleInfo) -> Self {
        let frame = f64::from(info.clocks_per_frame) / f64::from(info.clock_hz);
        let frame = Duration::from_secs_f64(frame);
        Self {
            frame,
            speed: 1.0,
            next: frame,
        }
    }

    fn step(&self) -> Duration {
        self.frame.div_f64(self.speed)
    }

    /// The next frame comes sooner when the game becomes faster: a slow frame is not waited for.
    pub fn set_speed(&mut self, speed: f64, now: Duration) {
        if speed != self.speed {
            self.speed = speed;
            self.next = self.next.min(now + self.step());
        }
    }

    /// Frames to run now.
    pub fn due(&mut self, now: Duration) -> u32 {
        let step = self.step();
        let mut frames = 0;
        while self.next <= now {
            // At four times the speed, a normal turn already has four frames.
            if f64::from(frames) >= f64::from(LATE) * self.speed.max(1.0) {
                self.next = now + step;
                return 1;
            }
            self.next += step;
            frames += 1;
        }
        frames
    }

    /// When to wake up for the next frame.
    pub fn next(&self) -> Duration {
        self.next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFO: ConsoleInfo = ConsoleInfo {
        name: "",
        width: 1,
        height: 1,
        shades: 4,
        buttons: &[],
        clock_hz: 4_433_000,
        clocks_per_frame: 72_900,
        clocks_per_sound_step: 1,
    };

    fn frames_per_minute(speed: f64) -> u32 {
        let mut pace = Pace::new(&INFO);
        pace.set_speed(speed, Duration::ZERO);
        // A screen at 144 Hz.
        (1..=60 * 144)
            .map(|i| pace.due(Duration::from_secs(i) / 144))
            .sum()
    }

    #[test]
    fn dark_pictures_need_a_screen_that_is_a_multiple_of_the_game() {
        for (screen, every) in [
            (120.0, Some(2)),
            (119.88, Some(2)),
            (121.6, Some(2)),
            (180.0, Some(3)),
            (240.0, Some(4)),
            // They would come at uneven moments.
            (144.0, None),
            (165.0, None),
            (100.0, None),
            // Too slow: this flashes in the eyes.
            (60.0, None),
            (75.0, None),
            (0.0, None),
            (f64::NAN, None),
        ] {
            assert_eq!(dark_every(&INFO, screen), every, "{screen} Hz");
        }
    }

    #[test]
    fn a_minute_has_the_frames_of_the_real_console() {
        assert!(frames_per_minute(1.0).abs_diff(60 * 4_433_000 / 72_900) <= 1);
    }

    #[test]
    fn the_speed_changes_the_number_of_frames() {
        assert!(frames_per_minute(4.0).abs_diff(4 * 60 * 4_433_000 / 72_900) <= 4);
        assert!(frames_per_minute(0.25).abs_diff(15 * 4_433_000 / 72_900) <= 1);
    }

    #[test]
    fn waking_at_the_announced_time_gives_exactly_one_frame() {
        let mut pace = Pace::new(&INFO);
        for _ in 0..10_000 {
            let next = pace.next();
            assert_eq!(pace.due(next - Duration::from_nanos(1)), 0);
            assert_eq!(pace.due(next), 1);
        }
    }

    #[test]
    fn a_long_pause_is_not_played_at_full_speed() {
        let mut pace = Pace::new(&INFO);
        assert_eq!(pace.due(Duration::from_secs(10)), 1);
        assert_eq!(pace.due(Duration::from_millis(10_017)), 1);
    }

    #[test]
    fn the_speed_follows_a_screen_that_is_close() {
        let rate = 4_433_000.0 / 72_900.0;
        let speed = |hertz: f64| smooth_speed(&INFO, hertz);
        // One picture of the game for one or two of the screen, exactly.
        assert!((speed(61.0) * rate - 61.0).abs() < 1e-9);
        assert!((speed(121.6) * rate - 60.8).abs() < 1e-9);
        // 60 Hz is 1.3 % away: as close as nobody can hear, and a picture is dropped less often.
        assert_eq!(speed(60.0), 0.995);
        assert_eq!(speed(120.0), 0.995);
        // Nothing to gain on these ones.
        for hertz in [50.0, 75.0, 144.0, 0.0, f64::NAN] {
            assert_eq!(speed(hertz), 1.0, "{hertz}");
        }
    }

    #[test]
    fn a_new_speed_starts_now() {
        let mut pace = Pace::new(&INFO);
        pace.set_speed(0.25, Duration::ZERO);
        pace.due(Duration::from_millis(1));
        pace.set_speed(4.0, Duration::from_millis(2));
        assert!(pace.next() <= Duration::from_millis(7));
    }
}
