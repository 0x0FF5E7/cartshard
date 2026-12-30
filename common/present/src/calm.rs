//! Softens the flashes of the whole picture, for the players that they disturb.
//!
//! A flash is a pair of opposite changes. The guidelines for web content (WCAG 2.2, three flashes) count one when each change is
//! at least a tenth of the light of a white screen, and allow three in a second. So the light of the picture never changes by more
//! than a tenth in a sixth of a second, which is half of such a flash.

/// Part of the light of a white screen, in a second.
const FASTEST: f32 = 0.6;
/// The longest time between two pictures that counts. A pause does not allow a jump.
const LONGEST: f32 = 0.05;
/// Steps of light from black to white, on the way back to the values of a picture.
const STEPS: usize = 4096;

/// Remembers the last picture, to compare the next one with it.
pub struct Calm {
    /// The light of each value of a picture, from 0 to 1.
    light: [f32; 256],
    value: Vec<u8>,
    /// The picture on the screen.
    shown: Vec<u8>,
    /// Its mean light.
    last: f32,
}

impl Default for Calm {
    fn default() -> Self {
        let light = |value: f32| {
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        let value = |light: f32| {
            let value = if light <= 0.003_130_8 {
                light * 12.92
            } else {
                1.055 * light.powf(1.0 / 2.4) - 0.055
            };
            (value * 255.0).round() as u8
        };
        Self {
            light: std::array::from_fn(|i| light(i as f32 / 255.0)),
            value: (0..=STEPS)
                .map(|i| value(i as f32 / STEPS as f32))
                .collect(),
            shown: Vec::new(),
            last: 0.0,
        }
    }
}

impl Calm {
    /// The mean light of a picture of four bytes per pixel, from 0 to 1.
    fn mean(&self, picture: &[u8]) -> f32 {
        let mut sums = [0.0; 3];
        for pixel in picture.as_chunks::<4>().0 {
            for (sum, &value) in sums.iter_mut().zip(pixel) {
                *sum += f64::from(self.light[usize::from(value)]);
            }
        }
        let [r, g, b] = sums;
        let pixels = (picture.len() / 4).max(1) as f64;
        ((r * 0.2126 + g * 0.7152 + b * 0.0722) / pixels) as f32
    }

    /// Changes a picture that would come too suddenly: it appears slowly in the one on the screen. `seconds` is the time since
    /// that one.
    pub fn soften(&mut self, picture: &mut [u8], seconds: f32) {
        let mut mean = self.mean(picture);
        let change = (mean - self.last).abs();
        let allowed = FASTEST * seconds.min(LONGEST);
        if self.shown.len() == picture.len() && change > allowed {
            let part = allowed / change;
            for (new, &old) in picture.iter_mut().zip(&self.shown) {
                let [from, to] = [old, *new].map(|value| self.light[usize::from(value)]);
                let light = from + (to - from) * part;
                *new = self.value[(light * STEPS as f32).round() as usize];
            }
            mean = self.mean(picture);
        }
        self.last = mean;
        self.shown.clear();
        self.shown.extend_from_slice(picture);
    }

    /// Nothing is on the screen, or nothing that counts.
    pub fn forget(&mut self) {
        self.shown.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn grey(value: u8) -> Vec<u8> {
        [value, value, value, 255].repeat(64)
    }

    /// The mean light of what is shown for each picture.
    fn lights(calm: &mut Calm, pictures: &[Vec<u8>], seconds: f32) -> Vec<f32> {
        let show = |picture: &Vec<u8>| {
            let mut out = picture.clone();
            calm.soften(&mut out, seconds);
            calm.mean(&out)
        };
        pictures.iter().map(show).collect()
    }

    #[test]
    fn flashes_stay_below_the_limit_at_any_rate() {
        for (rate, held) in [(60, 1), (60, 4), (60, 9), (240, 3), (30, 1)] {
            let pictures: Vec<_> = (0..rate * 3)
                .map(|i| grey(if i / held % 2 == 0 { 20 } else { 255 }))
                .collect();
            let seconds = 1.0 / rate as f32;
            let lights = lights(&mut Calm::default(), &pictures, seconds);
            for part in lights.windows(rate / 6 + 1) {
                let (low, high) = part
                    .iter()
                    .fold((1.0, 0.0), |(low, high): (f32, f32), &light| {
                        (low.min(light), high.max(light))
                    });
                assert!(high - low < 0.11, "{rate} {held}: {low} to {high}");
            }
        }
    }

    #[test]
    fn half_of_the_picture_that_flashes_is_softened_too() {
        let half = |value: u8| [grey(100), grey(value)].concat();
        let pictures: Vec<_> = (0..60).map(|i| half([0, 255][i % 2])).collect();
        let lights = lights(&mut Calm::default(), &pictures, FRAME);
        let changes = lights.windows(2).map(|pair| (pair[0] - pair[1]).abs());
        assert!(changes.fold(0.0, f32::max) < 0.012);
    }

    #[test]
    fn a_new_scene_arrives_after_a_moment_and_then_it_is_exact() {
        for (from, to) in [(0, 255), (255, 0), (30, 200)] {
            let mut calm = Calm::default();
            calm.soften(&mut grey(from), FRAME);
            let mut out = Vec::new();
            for _ in 0..110 {
                out = grey(to);
                calm.soften(&mut out, FRAME);
            }
            assert_eq!(out, grey(to), "{from} to {to}");
        }
    }

    #[test]
    fn a_picture_that_only_moves_is_never_touched() {
        let mut calm = Calm::default();
        for place in 0..60 {
            let mut picture = grey(200);
            picture[place * 4..place * 4 + 3].fill(0);
            let mut out = picture.clone();
            calm.soften(&mut out, FRAME);
            assert_eq!(out, picture);
        }
        // Another size: nothing on the screen to compare it with.
        let mut out = grey(0)[..32].to_vec();
        calm.soften(&mut out, FRAME);
        assert_eq!(out, grey(0)[..32]);
    }

    #[test]
    fn a_long_pause_does_not_allow_a_jump() {
        let mut calm = Calm::default();
        let lights = lights(&mut calm, &[grey(0), grey(255)], 10.0);
        assert!(lights[1] < 0.05, "{lights:?}");
    }
}
