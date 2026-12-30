//! The HD rule: dot patterns become flat shades, then each pixel becomes 2×2 pixels that follow the outlines.
//!
//! It works on shade numbers, before any colour, so themes cannot change what it draws. It uses whole numbers only, so the
//! picture is the same on every PC. Shades are counted in
//! halves here: 0 is the lightest, 6 the darkest, and the odd numbers lie between two shades.
//!
//! The rule that doubles the picture is MMPX, by Morgan McGuire and Mara Gagiu, "MMPX Style-Preserving Pixel Art
//! Magnification", 2021. It never makes a new shade. This is a translation of their code, whose licence is in
//! `common/present/LICENSE-MMPX`.

/// Pixels around the picture, equal to its edge, so that the rule can look three pixels away everywhere.
const BORDER: usize = 3;
/// The smallest square of alternating pixels that counts as a dot pattern.
const PATTERN: usize = 4;

/// The rule, with memory that it uses again for each frame.
#[derive(Default)]
pub struct Hd {
    /// The picture with its border, in half shades.
    source: Vec<u8>,
    /// The present picture without dot patterns.
    flat: Vec<u8>,
}

impl Hd {
    /// Doubles a picture of shades from 0 to 3. `out` receives half shades.
    pub fn enlarge(&mut self, shades: &[u8], width: usize, flatten: bool, out: &mut Vec<u8>) {
        out.clear();
        if width == 0 || shades.len() < width {
            return;
        }
        self.flat.clear();
        self.flat
            .extend(shades.iter().map(|&shade| (shade & 3) * 2));
        if flatten {
            flatten_patterns(shades, width, &mut self.flat);
        }
        let height = shades.len() / width;
        self.source.clear();
        for y in 0..height + 2 * BORDER {
            let line = y.saturating_sub(BORDER).min(height - 1);
            let line = &self.flat[line * width..][..width];
            self.source.extend([line[0]; BORDER]);
            self.source.extend_from_slice(line);
            self.source.extend([line[width - 1]; BORDER]);
        }
        let stride = width + 2 * BORDER;
        out.resize(shades.len() / width * width * 4, 0);
        for (y, lines) in out.chunks_exact_mut(4 * width).enumerate() {
            let (upper, lower) = lines.split_at_mut(2 * width);
            let start = (y + BORDER) * stride + BORDER;
            let upper = upper.as_chunks_mut::<2>().0;
            let lower = lower.as_chunks_mut::<2>().0;
            for (x, (upper, lower)) in upper.iter_mut().zip(lower).enumerate() {
                let [j, k, l, m] = double(&self.source, start + x, stride);
                *upper = [j, k];
                *lower = [l, m];
            }
        }
    }
}

/// Replaces each pixel of a checkerboard of two shades by the shade between them.
fn flatten_patterns(shades: &[u8], width: usize, flat: &mut [u8]) {
    let height = shades.len() / width;
    if width < PATTERN || height < PATTERN {
        return;
    }
    let shade = |x: usize, y: usize| shades[y * width + x] & 3;
    // How many pixels in a row, up to this one, end a 2×2 square of alternating shades.
    let mut across = vec![0; width];
    // How many lines in a column have such a run long enough for the pattern.
    let mut down = vec![0; width];
    for y in 1..height {
        across[0] = 0;
        for x in 1..width {
            let [a, b] = [shade(x - 1, y - 1), shade(x, y - 1)];
            let alternates = a != b && a == shade(x, y) && b == shade(x - 1, y);
            across[x] = if alternates { across[x - 1] + 1 } else { 0 };
            down[x] = if across[x] >= PATTERN - 1 {
                down[x] + 1
            } else {
                0
            };
            if down[x] >= PATTERN - 1 {
                // The sum of two shades is their middle, in halves.
                for line in y + 1 - PATTERN..=y {
                    flat[line * width + x + 1 - PATTERN..=line * width + x].fill(a + b);
                }
            }
        }
    }
}

/// The four pixels of one pixel: upper left, upper right, lower left, lower right.
///
/// ```text
///         P
///       A B C         J K
///     Q D E F R       L M
///       G H I
///         S
/// ```
#[allow(clippy::many_single_char_names, clippy::similar_names)]
fn double(source: &[u8], at: usize, stride: usize) -> [u8; 4] {
    let up = |lines: usize| at - lines * stride;
    let down = |lines: usize| at + lines * stride;
    let [a, b, c] = [source[up(1) - 1], source[up(1)], source[up(1) + 1]];
    let [d, e, f] = [source[at - 1], source[at], source[at + 1]];
    let [g, h, i] = [source[down(1) - 1], source[down(1)], source[down(1) + 1]];
    if [a, b, c, d, f, g, h, i] == [e; 8] {
        return [e; 4];
    }
    let [p, q, r, s] = [
        source[up(2)],
        source[at - 2],
        source[at + 2],
        source[down(2)],
    ];
    let [mut j, mut k, mut l, mut m] = [e; 4];

    // Edges with a slope of one. The original compares lights: a darker pixel has a higher number here.
    let corner =
        |side: u8, other: u8, outer: [u8; 2], diagonal: u8, near: [u8; 2], far: [u8; 2]| {
            side == other
                && !outer.contains(&side)
                && (e <= side || e == diagonal)
                && (e == diagonal || near.contains(&e))
                && (e > side || diagonal != side || far != [e; 2])
        };
    if corner(d, b, [h, f], a, [c, g], [p, q]) {
        j = d;
    }
    if corner(b, f, [d, h], c, [a, i], [p, r]) {
        k = b;
    }
    if corner(h, d, [f, b], g, [a, i], [s, q]) {
        l = h;
    }
    if corner(f, h, [b, d], i, [c, g], [r, s]) {
        m = f;
    }

    // Where lines meet.
    if e != f && [c, i, d, q] == [e; 4] && [b, h] == [f; 2] && f != source[at + 3] {
        (k, m) = (f, f);
    }
    if e != d && [a, g, f, r] == [e; 4] && [b, h] == [d; 2] && d != source[at - 3] {
        (j, l) = (d, d);
    }
    if e != h && [g, i, b, p] == [e; 4] && [d, f] == [h; 2] && h != source[down(3)] {
        (l, m) = (h, h);
    }
    if e != b && [a, c, h, s] == [e; 4] && [d, f] == [b; 2] && b != source[up(3)] {
        (j, k) = (b, b);
    }
    if b > e && [g, h, i, s] == [e; 4] && ![a, d, c, f].contains(&e) {
        (j, k) = (b, b);
    }
    if h > e && [a, b, c, p] == [e; 4] && ![d, g, i, f].contains(&e) {
        (l, m) = (h, h);
    }
    if f > e && [a, d, g, q] == [e; 4] && ![b, c, i, h].contains(&e) {
        (k, m) = (f, f);
    }
    if d > e && [c, f, i, r] == [e; 4] && ![b, a, g, h].contains(&e) {
        (j, l) = (d, d);
    }

    // Edges with a slope of two.
    if h != b {
        if ![a, e, c].contains(&h) {
            if [g, f, r] == [h; 3] && ![d, source[up(1) + 2]].contains(&h) {
                l = m;
            }
            if [i, d, q] == [h; 3] && ![f, source[up(1) - 2]].contains(&h) {
                m = l;
            }
        }
        if ![i, g, e].contains(&b) {
            if [a, f, r] == [b; 3] && ![d, source[down(1) + 2]].contains(&b) {
                j = k;
            }
            if [c, d, q] == [b; 3] && ![f, source[down(1) - 2]].contains(&b) {
                k = j;
            }
        }
    }
    if f != d {
        if ![i, e, c].contains(&d) {
            if [a, h, s] == [d; 3] && ![b, source[down(2) + 1]].contains(&d) {
                j = l;
            }
            if [g, b, p] == [d; 3] && ![h, source[up(2) + 1]].contains(&d) {
                l = j;
            }
        }
        if ![e, a, g].contains(&f) {
            if [c, h, s] == [f; 3] && ![b, source[down(2) - 1]].contains(&f) {
                k = m;
            }
            if [i, b, p] == [f; 3] && ![h, source[up(2) - 1]].contains(&f) {
                m = k;
            }
        }
    }
    [j, k, l, m]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads a drawing: one digit per pixel.
    fn read(drawing: &[&str]) -> (Vec<u8>, usize) {
        let pixels = drawing.iter().flat_map(|line| line.bytes());
        (pixels.map(|digit| digit - b'0').collect(), drawing[0].len())
    }

    fn enlarge(drawing: &[&str], flatten: bool) -> Vec<String> {
        let (shades, width) = read(drawing);
        let mut out = Vec::new();
        Hd::default().enlarge(&shades, width, flatten, &mut out);
        assert_eq!(out.len(), shades.len() * 4);
        out.chunks(width * 2)
            .map(|line| line.iter().map(|half| char::from(b'0' + half)).collect())
            .collect()
    }

    fn random(state: &mut u32) -> u32 {
        *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *state >> 16
    }

    #[test]
    fn a_flat_picture_and_straight_edges_do_not_change() {
        assert_eq!(enlarge(&["22", "22"], true), ["4444"; 4]);
        let out = enlarge(&["00033", "00033", "00033"], true);
        assert_eq!(out, ["0000006666"; 6]);
    }

    #[test]
    fn a_single_pixel_stays_a_square() {
        let out = enlarge(&["00000", "00000", "00300", "00000", "00000"], true);
        let mut expected = ["0000000000"; 10];
        expected[4] = "0000660000";
        expected[5] = "0000660000";
        assert_eq!(out, expected);
    }

    #[test]
    fn a_diagonal_edge_gets_finer_steps() {
        let out = enlarge(&["30000", "33000", "33300", "33330", "33333"], true);
        // Without the rule, each step is two pixels wide and two high.
        assert_eq!(
            out[2..8],
            [
                "6666000000",
                "6666600000",
                "6666660000",
                "6666666000",
                "6666666600",
                "6666666660"
            ]
        );
    }

    #[test]
    fn a_shallow_edge_gets_finer_steps() {
        let out = enlarge(
            &["00000000", "33000000", "33330000", "33333300", "33333333"],
            true,
        );
        assert_eq!(
            out[2..8],
            [
                "6666000000000000",
                "6666660000000000",
                "6666666600000000",
                "6666666666000000",
                "6666666666660000",
                "6666666666666600",
            ]
        );
    }

    #[test]
    fn a_dot_pattern_becomes_the_shade_between() {
        let out = enlarge(&["0101", "1010", "0101", "1010"], true);
        assert_eq!(out, ["11111111"; 8]);
        // Shades that are not neighbours: 0 and 3 give one and a half.
        let out = enlarge(&["0303", "3030", "0303", "3030"], true);
        assert_eq!(out, ["33333333"; 8]);
        assert_ne!(
            enlarge(&["0101", "1010", "0101", "1010"], false),
            ["11111111"; 8],
            "it can be turned off"
        );
    }

    #[test]
    fn only_the_pattern_itself_becomes_flat() {
        // A pattern in the middle of a drawing: its neighbours keep their shade.
        let (shades, width) = read(&[
            "22222222", "22010122", "22101022", "22010122", "22101022", "22222222",
        ]);
        let mut flat: Vec<u8> = shades.iter().map(|shade| shade * 2).collect();
        flatten_patterns(&shades, width, &mut flat);
        let (expected, _) = read(&[
            "44444444", "44111144", "44111144", "44111144", "44111144", "44444444",
        ]);
        assert_eq!(flat, expected);
    }

    #[test]
    fn a_small_group_of_dots_is_a_drawing_and_stays() {
        for drawing in [
            &["01010", "10100", "01010", "00000"][..],
            &["0101", "1010", "0101"],
            &["010", "101", "010", "101"],
        ] {
            let (shades, width) = read(drawing);
            let halves: Vec<u8> = shades.iter().map(|shade| shade * 2).collect();
            let mut flat = halves.clone();
            flatten_patterns(&shades, width, &mut flat);
            assert_eq!(flat, halves, "{drawing:?}");
        }
    }

    #[test]
    fn every_new_pixel_has_the_shade_of_its_pixel_or_of_a_direct_neighbour() {
        let mut state = 5;
        for width in [1, 2, 7, 40] {
            let shades: Vec<u8> = (0..width * 30)
                .map(|_| (random(&mut state) % 3) as u8)
                .collect();
            let mut out = Vec::new();
            Hd::default().enlarge(&shades, width, false, &mut out);
            for (i, &half) in out.iter().enumerate() {
                let (x, y) = (i % (2 * width) / 2, i / (2 * width) / 2);
                let near = |x: usize, y: usize| shades[y.min(29) * width + x.min(width - 1)] * 2;
                let allowed = [
                    near(x, y),
                    near(x + 1, y),
                    near(x.saturating_sub(1), y),
                    near(x, y + 1),
                    near(x, y.saturating_sub(1)),
                ];
                assert!(allowed.contains(&half), "{x} {y}");
            }
        }
    }

    #[test]
    fn a_picture_without_pixels_or_with_wrong_numbers_is_harmless() {
        let mut out = vec![1];
        Hd::default().enlarge(&[], 0, true, &mut out);
        assert!(out.is_empty());
        Hd::default().enlarge(&[1, 2], 5, true, &mut out);
        assert!(out.is_empty());
        Hd::default().enlarge(&[255; 25], 5, true, &mut out);
        assert_eq!(out, [6; 100]);
    }
}
