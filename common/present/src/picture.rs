//! From shade numbers to colours, and where the picture goes.
//!
//! The machine gives a number from 0, the lightest, to 3 for each pixel, and never a colour. This is what makes themes free: a
//! change of colours needs no new frame, and cannot reach the game.
//!
//! This part runs on the processor. Its result has 160x150 pixels, or 320x300 in the HD mode, whatever the size of the window.

use crate::hd::Hd;

/// The two ways to show a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The pixels of the console.
    Lcd,
    /// Twice the detail, with a pixel-art rule.
    Hd {
        /// Dot patterns become the shade that they imitate.
        flat_shades: bool,
    },
}

/// The colours of a theme, from the lightest shade to the darkest.
pub type Shades = [[u8; 3]; 4];

/// The lines at the top that a game keeps fixed, with their own colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    /// Their number, in lines of the console.
    pub lines: usize,
    /// Their colours.
    pub theme: Shades,
}

/// Everything that changes the look of the picture. No value here can reach the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The pixels of the console, or twice the detail.
    pub mode: Mode,
    /// The four colours.
    pub theme: Shades,
    /// The colours change gently from `theme` at the top to these at the bottom.
    pub bottom: Option<Shades>,
    /// Other colours for the fixed lines at the top.
    pub bar: Option<Bar>,
    /// A pixel that alternates between two shades gets the one in between.
    pub flicker: bool,
    /// How long a pixel takes to change, like on an old LCD. This one and the next ones go from 0 to 1, where 0 is off.
    pub ghosting: f32,
    /// Light lines between the pixels.
    pub grid: f32,
    /// Under the dark pixels, like on a screen that reflects light.
    pub shadow: f32,
    /// The dark lines of a television, its glow and its curve.
    pub lines: f32,
    /// Light around the bright parts.
    pub glow: f32,
    /// Bends the picture outwards.
    pub curve: f32,
    /// This one and the next ones go from -1 to 1, where 0 changes nothing. The shader applies them in this order.
    pub brightness: f32,
    /// Around a middle grey, which stays the same.
    pub contrast: f32,
    /// -1 gives greys.
    pub saturation: f32,
    /// Lightens the middle shades more than the others.
    pub gamma: f32,
    /// More red and less blue.
    pub warmth: f32,
}

impl Look {
    /// The same look without what a RetroArch preset does itself: grid, shadow and television.
    pub fn without_filters(&self) -> Self {
        Self {
            grid: 0.0,
            shadow: 0.0,
            lines: 0.0,
            glow: 0.0,
            curve: 0.0,
            ..*self
        }
    }

    /// Greys, with every filter off.
    pub const PLAIN: Self = Self {
        mode: Mode::Lcd,
        theme: [[255; 3], [170; 3], [85; 3], [0; 3]],
        bottom: None,
        bar: None,
        flicker: false,
        ghosting: 0.0,
        grid: 0.0,
        shadow: 0.0,
        lines: 0.0,
        glow: 0.0,
        curve: 0.0,
        brightness: 0.0,
        contrast: 0.0,
        saturation: 0.0,
        gamma: 0.0,
        warmth: 0.0,
    };

    /// The colours of a line, in a picture of `height` lines that is `scale` times as high as the one of the console.
    pub fn theme_at(&self, line: usize, height: usize, scale: usize) -> Shades {
        if let Some(bar) = self.bar
            && line < bar.lines * scale
        {
            return bar.theme;
        }
        let Some(bottom) = self.bottom else {
            return self.theme;
        };
        let part = line as f32 / height.saturating_sub(1).max(1) as f32;
        std::array::from_fn(|shade| {
            let [from, to] = [self.theme[shade], bottom[shade]];
            std::array::from_fn(|channel| mix(from[channel], to[channel], part))
        })
    }

    /// How many times wider and higher the picture is than the one of the console.
    pub fn scale(&self) -> u32 {
        match self.mode {
            Mode::Lcd => 1,
            Mode::Hd { .. } => 2,
        }
    }
}

/// Colours the frames. It remembers the shades on the screen, because pixels fade slowly.
#[derive(Default)]
pub struct Painter {
    hd: Hd,
    halves: Vec<u8>,
    /// The present picture, in quarters of a shade.
    quarters: Vec<u8>,
    shown: Vec<f32>,
    /// The last three frames of the machine, the newest first.
    past: [Vec<u8>; 3],
}

/// The part of the old shade that stays after a frame, at full strength.
const SLOWEST: f32 = 0.85;
/// From the lightest shade to the darkest, in quarters of a shade.
const QUARTERS: usize = 13;

impl Painter {
    /// Notes a frame of the machine, to find what blinks. The screen does not always show every frame.
    pub fn remember(&mut self, shades: &[u8]) {
        self.past.rotate_right(1);
        self.past[0].clear();
        self.past[0].extend_from_slice(shades);
    }

    /// Fills `quarters` with a frame, enlarged in the HD mode.
    fn enlarge(&mut self, shades: &[u8], width: usize, mode: Mode) {
        self.quarters.clear();
        if let Mode::Hd { flat_shades } = mode {
            self.hd
                .enlarge(shades, width, flat_shades, &mut self.halves);
            self.quarters
                .extend(self.halves.iter().map(|&half| half * 2));
        } else {
            self.quarters
                .extend(shades.iter().map(|&shade| (shade & 3) * 4));
        }
    }

    /// Gives the shade in between to each pixel that alternates.
    fn steady(&mut self, shades: &[u8], width: usize, look: &Look) {
        let past = std::mem::take(&mut self.past);
        let [now, before, older] = &past;
        let blinks = |place: usize| now[place] == older[place] && now[place] != before[place];
        if now == shades
            && before.len() == now.len()
            && older.len() == now.len()
            && (0..now.len()).any(blinks)
        {
            let present = std::mem::take(&mut self.quarters);
            self.enlarge(before, width, look.mode);
            let scale = look.scale() as usize;
            for (place, (mixed, present)) in self.quarters.iter_mut().zip(present).enumerate() {
                let (x, y) = (place % (width * scale), place / (width * scale));
                *mixed = if blinks(y / scale * width + x / scale) {
                    mixed.midpoint(present)
                } else {
                    present
                };
            }
        }
        self.past = past;
    }

    /// Adds a frame. `steps` is 0 to colour the same frame again, after a change of theme. Returns how many times
    /// wider and higher than `shades` the picture is.
    pub fn paint(
        &mut self,
        shades: &[u8],
        width: usize,
        look: &Look,
        steps: u32,
        out: &mut Vec<u8>,
    ) -> u32 {
        self.enlarge(shades, width, look.mode);
        if look.flicker {
            self.steady(shades, width, look);
        } else {
            self.past = Default::default();
        }
        out.clear();
        let scale = look.scale() as usize;
        let line = width * scale;
        let height = self.quarters.len() / line.max(1);
        let themes = (0..height).map(|y| look.theme_at(y, height, scale));
        if look.ghosting == 0.0 {
            // Much faster than a mix for each pixel, which counts for the large picture of the HD mode.
            for (theme, line) in themes.zip(self.quarters.chunks(line.max(1))) {
                let colours: [_; QUARTERS] =
                    std::array::from_fn(|quarter| colour(&theme, shade(quarter as u8)));
                out.extend(
                    line.iter()
                        .flat_map(|&quarter| colours[usize::from(quarter)]),
                );
            }
            // Nothing stays from this frame if the ghosting is turned on.
            self.shown.clear();
            return look.scale();
        }
        if self.shown.len() != self.quarters.len() {
            self.shown = self
                .quarters
                .iter()
                .map(|&quarter| shade(quarter))
                .collect();
        }
        let kept = (look.ghosting * SLOWEST).powi(steps as i32);
        let lines = self.quarters.chunks(line.max(1));
        for ((theme, line), shown) in themes.zip(lines).zip(self.shown.chunks_mut(line.max(1))) {
            for (&quarter, shown) in line.iter().zip(shown) {
                let shade = shade(quarter);
                *shown = shade + (*shown - shade) * kept;
                // Without this, the last trace of a shade would stay for a long time.
                if (*shown - shade).abs() < 0.05 {
                    *shown = shade;
                }
                out.extend(colour(&theme, *shown));
            }
        }
        look.scale()
    }
}

fn shade(quarter: u8) -> f32 {
    f32::from(quarter) / 4.0
}

fn mix(from: u8, to: u8, part: f32) -> u8 {
    let [from, to] = [from, to].map(f32::from);
    (from + (to - from) * part).round() as u8
}

/// The colour of a shade from 0 to 3, or in between.
fn colour(theme: &Shades, shade: f32) -> [u8; 4] {
    let light = shade as usize & 3;
    let [from, to] = [theme[light], theme[(light + 1).min(3)]];
    let part = shade - light as f32;
    let [r, g, b] = std::array::from_fn(|channel| mix(from[channel], to[channel], part));
    [r, g, b, 0xFF]
}

/// A rectangle of the window, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The picture in the middle of the window, as large as possible. With `exact`, every pixel has the same size: the
/// enlargement is a whole number, unless the window is smaller than the picture.
pub fn place(window: (u32, u32), picture: (u32, u32), exact: bool) -> Area {
    let scale = (window.0 / picture.0).min(window.1 / picture.1);
    let (width, height) = if exact && scale > 0 {
        (picture.0 * scale, picture.1 * scale)
    } else if window.0 * picture.1 < window.1 * picture.0 {
        (window.0, window.0 * picture.1 / picture.0)
    } else {
        (window.1 * picture.0 / picture.1, window.1)
    };
    Area {
        x: (window.0 - width) / 2,
        y: (window.1 - height) / 2,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURE: (u32, u32) = (160, 150);
    const PLAIN: Look = Look {
        theme: [
            [250, 240, 230],
            [180, 150, 160],
            [90, 80, 100],
            [10, 20, 30],
        ],
        ..Look::PLAIN
    };

    #[test]
    fn every_pixel_has_the_same_size_and_the_picture_is_centred() {
        // Scales that the requirements name: 1080, 1440 and 2160 lines.
        for (window, scale) in [
            ((1920, 1080), 7),
            ((2560, 1440), 9),
            ((3840, 2160), 14),
            ((641, 600), 4),
            (PICTURE, 1),
        ] {
            let area = place(window, PICTURE, true);
            assert_eq!((area.width, area.height), (160 * scale, 150 * scale));
            assert_eq!(
                (area.x, area.y),
                ((window.0 - area.width) / 2, (window.1 - area.height) / 2)
            );
        }
    }

    #[test]
    fn full_height_uses_every_line_and_keeps_the_shape() {
        let area = place((1920, 1080), PICTURE, false);
        assert_eq!(
            (area.x, area.y, area.width, area.height),
            (384, 0, 1152, 1080)
        );
        // A narrow window: every column.
        let area = place((800, 1080), PICTURE, false);
        assert_eq!(
            (area.x, area.y, area.width, area.height),
            (0, 165, 800, 750)
        );
    }

    #[test]
    fn a_very_small_window_still_shows_everything() {
        for exact in [true, false] {
            let area = place((80, 1000), PICTURE, exact);
            assert_eq!((area.width, area.height), (80, 75));
            assert_eq!(place((0, 0), PICTURE, exact).width, 0);
            assert_eq!(place((1, 1), PICTURE, exact).height, 0);
        }
    }

    #[test]
    fn shades_become_the_colours_of_the_theme() {
        let mut out = vec![1, 2, 3];
        Painter::default().paint(&[0, 1, 2, 3], 4, &PLAIN, 1, &mut out);
        assert_eq!(
            out,
            [
                250, 240, 230, 255, 180, 150, 160, 255, 90, 80, 100, 255, 10, 20, 30, 255
            ]
        );
    }

    #[test]
    fn with_ghosting_a_pixel_reaches_its_new_colour_slowly() {
        let look = Look {
            ghosting: 1.0,
            ..PLAIN
        };
        let mut painter = Painter::default();
        let mut out = Vec::new();
        painter.paint(&[0], 1, &look, 1, &mut out);
        assert_eq!(out[0], 250, "the first frame has no past");
        let mut last = 250;
        for _ in 0..5 {
            painter.paint(&[3], 1, &look, 1, &mut out);
            assert!(out[0] < last && out[0] > 10, "{}", out[0]);
            last = out[0];
        }
        painter.paint(&[3], 1, &look, 0, &mut out);
        assert_eq!(out[0], last, "the same frame does not fade again");
        painter.paint(&[3], 1, &look, 100, &mut out);
        assert_eq!(out, [10, 20, 30, 255]);
    }

    #[test]
    fn without_ghosting_nothing_stays() {
        let mut painter = Painter::default();
        let mut out = Vec::new();
        painter.paint(&[0], 1, &PLAIN, 1, &mut out);
        painter.paint(&[3], 1, &PLAIN, 1, &mut out);
        assert_eq!(out, [10, 20, 30, 255]);
        // Another theme on the same frame.
        let other = Look {
            theme: [[1, 2, 3]; 4],
            ..PLAIN
        };
        painter.paint(&[3], 1, &other, 0, &mut out);
        assert_eq!(out, [1, 2, 3, 255]);
    }

    const HD: Look = Look {
        mode: Mode::Hd { flat_shades: true },
        ..PLAIN
    };

    #[test]
    fn hd_doubles_the_picture_and_the_lcd_mode_does_not() {
        let mut painter = Painter::default();
        let mut out = Vec::new();
        let shades = [0, 3, 0, 3, 0, 0];
        assert_eq!(painter.paint(&shades, 3, &PLAIN, 1, &mut out), 1);
        assert_eq!(out.len(), 6 * 4);
        assert_eq!(painter.paint(&shades, 3, &HD, 0, &mut out), 2);
        assert_eq!(out.len(), 12 * 2 * 4);
    }

    #[test]
    fn a_dot_pattern_gets_the_colour_between_its_two_shades_only_in_hd() {
        let dots: Vec<u8> = (0..16).map(|i| (i + i / 4) % 2).collect();
        let mut painter = Painter::default();
        let mut out = Vec::new();
        painter.paint(&dots, 4, &HD, 1, &mut out);
        assert_eq!(out, [215, 195, 195, 255].repeat(64));
        for mode in [Mode::Lcd, Mode::Hd { flat_shades: false }] {
            painter.paint(&dots, 4, &Look { mode, ..PLAIN }, 1, &mut out);
            assert_eq!(out[..4], [250, 240, 230, 255]);
        }
    }

    /// The first pixel of each line.
    fn lines(out: &[u8], width: usize) -> Vec<u8> {
        out.chunks(width * 4).map(|line| line[0]).collect()
    }

    #[test]
    fn a_gradient_goes_from_one_theme_to_the_other_from_top_to_bottom() {
        let look = Look {
            theme: [[200; 3], [150; 3], [100; 3], [50; 3]],
            bottom: Some([[100; 3], [50; 3], [40; 3], [10; 3]]),
            ..PLAIN
        };
        let mut out = Vec::new();
        Painter::default().paint(&[0; 5 * 2], 2, &look, 1, &mut out);
        assert_eq!(lines(&out, 2), [200, 175, 150, 125, 100]);
        // Ghosting and HD follow the same lines.
        let ghosting = Look {
            ghosting: 0.5,
            ..look
        };
        Painter::default().paint(&[0; 5 * 2], 2, &ghosting, 1, &mut out);
        assert_eq!(lines(&out, 2), [200, 175, 150, 125, 100]);
        let hd = Look {
            mode: Mode::Hd { flat_shades: true },
            ..look
        };
        Painter::default().paint(&[0; 5 * 2], 2, &hd, 1, &mut out);
        let lines = lines(&out, 4);
        assert_eq!((lines.len(), lines[0], lines[9]), (10, 200, 100));
        assert!(lines.is_sorted_by(|a, b| a >= b), "{lines:?}");
    }

    #[test]
    fn the_status_bar_has_its_own_theme_in_both_modes() {
        let look = Look {
            theme: [[200; 3]; 4],
            bottom: Some([[100; 3]; 4]),
            bar: Some(Bar {
                lines: 2,
                theme: [[7; 3]; 4],
            }),
            ..PLAIN
        };
        let mut out = Vec::new();
        Painter::default().paint(&[0; 5], 1, &look, 1, &mut out);
        assert_eq!(lines(&out, 1), [7, 7, 150, 125, 100]);
        let hd = Look {
            mode: Mode::Hd { flat_shades: false },
            ..look
        };
        Painter::default().paint(&[0; 5], 1, &hd, 1, &mut out);
        assert_eq!(lines(&out, 2)[..5], [7, 7, 7, 7, lines(&out, 2)[4]]);
        assert!(lines(&out, 2)[4] > 100);
    }

    #[test]
    fn a_blinking_pixel_becomes_steady_and_the_others_stay_sharp() {
        for mode in [Mode::Lcd, Mode::Hd { flat_shades: false }] {
            let look = Look {
                flicker: true,
                mode,
                theme: [[240; 3], [160; 3], [80; 3], [0; 3]],
                ..PLAIN
            };
            let mut painter = Painter::default();
            // The first pixel blinks, the second is steady, the last one changes once.
            let frames = [[3, 1, 0], [0, 1, 0], [3, 1, 0], [0, 1, 3], [3, 1, 3]];
            let mut out = Vec::new();
            let mut seen = Vec::new();
            for frame in frames {
                let wide: Vec<u8> = frame.iter().flat_map(|&shade| [shade; 4]).collect();
                painter.remember(&wide);
                let scale = painter.paint(&wide, 12, &look, 1, &mut out) as usize;
                seen.push([1, 5, 9].map(|x| out[x * scale * 4]));
            }
            assert_eq!(
                seen,
                [
                    [0, 160, 240],
                    [240, 160, 240],
                    [120, 160, 240],
                    [120, 160, 0],
                    [120, 160, 0]
                ],
                "{mode:?}"
            );
            // Without the filter, nothing is mixed.
            let sharp = Look {
                flicker: false,
                ..look
            };
            painter.paint(&[3; 12], 12, &sharp, 1, &mut out);
            assert_eq!(out[0], 0);
        }
    }

    #[test]
    fn a_blink_is_seen_even_when_the_screen_skips_a_frame() {
        let look = Look {
            flicker: true,
            theme: [[240; 3], [160; 3], [80; 3], [0; 3]],
            ..PLAIN
        };
        let mut painter = Painter::default();
        for shade in [3, 0, 3, 0] {
            painter.remember(&[shade]);
        }
        let mut out = Vec::new();
        painter.paint(&[0], 1, &look, 4, &mut out);
        assert_eq!(out[0], 120);
    }
}
