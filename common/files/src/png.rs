//! Reads and writes PNG images.
//!
//! It reads every kind of colour and depth of the standard, but not interlaced pictures, and none with a side above 4,096 pixels.
//! 16 bits become 8, and only pictures with a palette can have clear pixels without an opacity of their own. It
//! writes 24-bit colour only.

use std::iter::repeat_n;

use crate::crc32;
use crate::inflate::inflate;

const MARK: &[u8; 8] = b"\x89PNG\r\n\x1A\n";
/// The longest side of a picture that is read.
const LARGEST: usize = 4096;

/// A picture of four bytes per pixel: red, green, blue and opacity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// In pixels.
    pub width: usize,
    /// In pixels.
    pub height: usize,
    /// `width * height * 4` bytes, line after line.
    pub pixels: Vec<u8>,
}

impl Picture {
    /// The same picture with no side longer than `side`. Each pixel is the average of those that it covers.
    pub fn within(self, side: usize) -> Self {
        let longest = self.width.max(self.height);
        if longest <= side || side == 0 {
            return self;
        }
        let small = |length: usize| (length * side / longest).max(1);
        let (width, height) = (small(self.width), small(self.height));
        let mut pixels = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            let rows = y * self.height / height..(y + 1) * self.height / height;
            for x in 0..width {
                let columns = x * self.width / width..(x + 1) * self.width / width;
                // A clear pixel has no colour of its own.
                let (mut sum, mut opacity, mut count) = ([0; 3], 0, 0);
                for row in rows.clone() {
                    let line = row * self.width;
                    let covered = (line + columns.start) * 4..(line + columns.end) * 4;
                    for pixel in self.pixels.get(covered).unwrap_or(&[]).as_chunks::<4>().0 {
                        let [colour @ .., own] = pixel.map(u64::from);
                        for (sum, colour) in sum.iter_mut().zip(colour) {
                            *sum += colour * own;
                        }
                        opacity += own;
                        count += 1;
                    }
                }
                pixels.extend(sum.map(|sum| (sum / opacity.max(1)) as u8));
                pixels.push((opacity / count.max(1)) as u8);
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }
}

/// Why a picture was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrongPicture(&'static str);

impl std::fmt::Display for WrongPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "this picture cannot be used: {}", self.0)
    }
}

impl std::error::Error for WrongPicture {}

const DAMAGED: WrongPicture = WrongPicture("the file is damaged");

/// Reads any usual PNG. The checks of its parts are not verified: a damaged picture is only an ugly one.
pub fn read(file: &[u8]) -> Result<Picture, WrongPicture> {
    let mut rest = file
        .strip_prefix(MARK)
        .ok_or(WrongPicture("it is not a PNG file"))?;
    let (mut header, mut palette, mut clear): (&[u8], &[u8], &[u8]) = (&[], &[], &[]);
    let mut data = Vec::new();
    while let Some((start, after)) = rest.split_at_checked(8) {
        let size = u32::from_be_bytes([start[0], start[1], start[2], start[3]]) as usize;
        let content = after.get(..size).ok_or(DAMAGED)?;
        match &start[4..] {
            b"IHDR" => header = content,
            b"PLTE" => palette = content,
            b"tRNS" => clear = content,
            b"IDAT" => data.extend_from_slice(content),
            b"IEND" => break,
            _ => {}
        }
        rest = after.get(size.saturating_add(4)..).unwrap_or_default();
    }
    let &[
        w0,
        w1,
        w2,
        w3,
        h0,
        h1,
        h2,
        h3,
        depth,
        kind,
        _,
        _,
        interlaced,
    ] = header
    else {
        return Err(DAMAGED);
    };
    let width = u32::from_be_bytes([w0, w1, w2, w3]) as usize;
    let height = u32::from_be_bytes([h0, h1, h2, h3]) as usize;
    if width == 0 || height == 0 {
        return Err(DAMAGED);
    }
    if width > LARGEST || height > LARGEST {
        return Err(WrongPicture("it is larger than 4096 pixels"));
    }
    if interlaced != 0 {
        return Err(WrongPicture("it is interlaced"));
    }
    let channels = match kind {
        0 | 3 => 1,
        4 => 2,
        2 => 3,
        6 => 4,
        _ => return Err(DAMAGED),
    };
    if !matches!(
        (depth, kind),
        (8, _) | (1 | 2 | 4, 0 | 3) | (16, 0 | 2 | 4 | 6)
    ) {
        return Err(DAMAGED);
    }
    let bits = channels * usize::from(depth);
    let line = (width * bits).div_ceil(8);
    // Two bytes come first: the header of the zlib format.
    let packed = data.get(2..).ok_or(DAMAGED)?;
    let lines = inflate(packed, height * (line + 1)).map_err(|_| DAMAGED)?;
    let lines = unfilter(&lines, line, height, bits.div_ceil(8))?;

    let mut pixels = Vec::with_capacity(width * height * 4);
    for line in lines.chunks_exact(line) {
        for x in 0..width {
            // The first byte of a sample is enough for 16 bits.
            let sample = |channel: usize| {
                let at = (x * channels + channel) * usize::from(depth);
                let byte = line[at / 8];
                if depth >= 8 {
                    return byte;
                }
                byte >> (8 - usize::from(depth) - at % 8) & ((1 << depth) - 1)
            };
            match kind {
                3 => {
                    let place = usize::from(sample(0));
                    let colour = palette.get(place * 3..place * 3 + 3).ok_or(DAMAGED)?;
                    pixels.extend_from_slice(colour);
                    pixels.push(clear.get(place).copied().unwrap_or(0xFF));
                }
                0 | 4 => {
                    let grey = if depth < 8 {
                        (u16::from(sample(0)) * 255 / ((1 << depth) - 1)) as u8
                    } else {
                        sample(0)
                    };
                    pixels.extend(repeat_n(grey, 3));
                    pixels.push(if kind == 4 { sample(1) } else { 0xFF });
                }
                _ => {
                    pixels.extend([sample(0), sample(1), sample(2)]);
                    pixels.push(if kind == 6 { sample(3) } else { 0xFF });
                }
            }
        }
    }
    Ok(Picture {
        width,
        height,
        pixels,
    })
}

/// Undoes the filter of each line. `step` is the number of bytes between two neighbours.
fn unfilter(
    lines: &[u8],
    line: usize,
    height: usize,
    step: usize,
) -> Result<Vec<u8>, WrongPicture> {
    if lines.len() != height * (line + 1) {
        return Err(DAMAGED);
    }
    let mut out: Vec<u8> = Vec::with_capacity(height * line);
    let mut above = vec![0; line];
    for filtered in lines.chunks_exact(line + 1) {
        let start = out.len();
        for (x, &byte) in filtered[1..].iter().enumerate() {
            let left = if x < step { 0 } else { out[start + x - step] };
            let corner = if x < step { 0 } else { above[x - step] };
            let up = above[x];
            let guess = match filtered[0] {
                0 => 0,
                1 => left,
                2 => up,
                3 => left.midpoint(up),
                4 => paeth(left, up, corner),
                _ => return Err(DAMAGED),
            };
            out.push(byte.wrapping_add(guess));
        }
        above.copy_from_slice(&out[start..]);
    }
    Ok(out)
}

/// The neighbour that is the closest to `left + up - corner`.
fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let [a, b, c] = [left, up, corner].map(i16::from);
    let guess = a + b - c;
    let [far_a, far_b, far_c] = [a, b, c].map(|value| (guess - value).abs());
    if far_a <= far_b && far_a <= far_c {
        left
    } else if far_b <= far_c {
        up
    } else {
        corner
    }
}

/// Gives the bytes of a PNG file. `pixels` has four bytes per pixel. The opacity is not kept.
pub fn write(width: usize, height: usize, pixels: &[u8]) -> Vec<u8> {
    let mut header = Vec::new();
    header.extend((width as u32).to_be_bytes());
    header.extend((height as u32).to_be_bytes());
    // Eight bits for each of the three colours.
    header.extend([8, 2, 0, 0, 0]);

    let mut lines = Vec::with_capacity(height * (1 + width * 3));
    let mut above = vec![0; width * 4];
    for line in pixels.chunks_exact(width * 4) {
        // Each line is its difference from the one above. In an enlarged picture, most are only zeros.
        lines.push(2);
        for (i, (now, above)) in line.iter().zip(&above).enumerate() {
            if i % 4 != 3 {
                lines.push(now.wrapping_sub(*above));
            }
        }
        above.copy_from_slice(line);
    }

    let mut png = MARK.to_vec();
    chunk(&mut png, b"IHDR", &header);
    chunk(&mut png, b"IDAT", &compress(&lines));
    chunk(&mut png, b"IEND", &[]);
    png
}

fn chunk(png: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    png.extend((data.len() as u32).to_be_bytes());
    let start = png.len();
    png.extend(name);
    png.extend(data);
    let check = crc32(&png[start..]);
    png.extend(check.to_be_bytes());
}

/// Bits, from the lowest of each byte.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    waiting: u32,
    count: u32,
}

impl Bits {
    fn number(&mut self, value: u32, bits: u32) {
        self.waiting |= value << self.count;
        self.count += bits;
        while self.count >= 8 {
            self.out.push(self.waiting as u8);
            self.waiting >>= 8;
            self.count -= 8;
        }
    }

    /// Codes are written from their highest bit.
    fn code(&mut self, value: u32, bits: u32) {
        self.number(value.reverse_bits() >> (32 - bits), bits);
    }

    fn letter(&mut self, letter: u32) {
        match letter {
            0..144 => self.code(0x30 + letter, 8),
            144..256 => self.code(0x190 + letter - 144, 9),
            256..280 => self.code(letter - 256, 7),
            _ => self.code(0xC0 + letter - 280, 8),
        }
    }
}

/// A simple form of compression: the fixed codes, and only repetitions of the last three bytes, which are one pixel.
fn compress(data: &[u8]) -> Vec<u8> {
    let mut bits = Bits::default();
    // The header of the zlib format, then one last block with the fixed codes.
    bits.number(0x0178, 16);
    bits.number(1, 1);
    bits.number(1, 2);
    let mut at = 0;
    while at < data.len() {
        let same = |i: &usize| at >= 3 && data.get(at + i) == data.get(at + i - 3);
        let size = (0..258.min(data.len() - at)).take_while(same).count();
        if size < 3 {
            bits.letter(data[at].into());
            at += 1;
            continue;
        }
        at += size;
        match size as u32 {
            258 => bits.letter(285),
            size @ ..11 => bits.letter(257 + size - 3),
            size => {
                let extra = (size - 3).ilog2() - 2;
                let first = (size - 3) >> extra;
                bits.letter(257 + extra * 4 + first);
                bits.number(size - 3 - (first << extra), extra);
            }
        }
        // Three bytes back.
        bits.code(2, 5);
    }
    bits.letter(256);
    bits.number(0, 7);
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    let mut out = bits.out;
    out.extend((b << 16 | a).to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn random(seed: &mut u32) -> u8 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        (*seed >> 8) as u8
    }

    /// A file with this header and these lines, each with its filter first.
    fn file(
        width: u32,
        height: u32,
        depth: u8,
        colours: u8,
        more: &[(&[u8; 4], &[u8])],
        lines: &[u8],
    ) -> Vec<u8> {
        let mut header = [width.to_be_bytes(), height.to_be_bytes()].concat();
        header.extend([depth, colours, 0, 0, 0]);
        let mut png = MARK.to_vec();
        chunk(&mut png, b"IHDR", &header);
        for (name, data) in more {
            chunk(&mut png, name, data);
        }
        chunk(&mut png, b"IDAT", &compress(lines));
        chunk(&mut png, b"IEND", &[]);
        png
    }

    #[test]
    fn a_written_picture_is_read_back() {
        let mut seed = 7;
        let mut pixels: Vec<u8> = (0..31 * 17 * 4).map(|_| random(&mut seed)).collect();
        pixels
            .iter_mut()
            .skip(3)
            .step_by(4)
            .for_each(|alpha| *alpha = 255);
        let picture = read(&write(31, 17, &pixels)).unwrap();
        assert_eq!((picture.width, picture.height), (31, 17));
        assert!(picture.pixels == pixels);
    }

    #[test]
    fn every_filter_is_undone() {
        let mut seed = 99;
        let (width, height, size) = (13, 10, 4);
        let pixels: Vec<u8> = (0..width * height * size)
            .map(|_| random(&mut seed))
            .collect();
        let mut lines = Vec::new();
        for y in 0..height {
            let filter = (y % 5) as u8;
            lines.push(filter);
            for x in 0..width * size {
                let at = |x: Option<usize>, y: Option<usize>| match (x, y) {
                    (Some(x), Some(y)) => i32::from(pixels[y * width * size + x]),
                    _ => 0,
                };
                let (left, up) = (x.checked_sub(size), y.checked_sub(1));
                let (a, b, c) = (at(left, Some(y)), at(Some(x), up), at(left, up));
                let guess = match filter {
                    0 => 0,
                    1 => a,
                    2 => b,
                    3 => (a + b) / 2,
                    _ => {
                        let p = a + b - c;
                        let [pa, pb, pc] = [a, b, c].map(|value| (p - value).abs());
                        if pa <= pb && pa <= pc {
                            a
                        } else if pb <= pc {
                            b
                        } else {
                            c
                        }
                    }
                };
                lines.push((at(Some(x), Some(y)) - guess) as u8);
            }
        }
        let picture = read(&file(13, 10, 8, 6, &[], &lines)).unwrap();
        assert!(picture.pixels == pixels);
    }

    #[test]
    fn every_usual_kind_of_colour_is_read() {
        let one = |depth, colours, more: &[(&[u8; 4], &[u8])], line: &[u8]| {
            read(&file(2, 1, depth, colours, more, line))
                .unwrap()
                .pixels
        };
        assert_eq!(
            one(8, 0, &[], &[0, 10, 200]),
            [10, 10, 10, 255, 200, 200, 200, 255]
        );
        assert_eq!(
            one(1, 0, &[], &[0, 0b0100_0000]),
            [0, 0, 0, 255, 255, 255, 255, 255]
        );
        assert_eq!(
            one(8, 4, &[], &[0, 10, 20, 30, 40]),
            [10, 10, 10, 20, 30, 30, 30, 40]
        );
        assert_eq!(
            one(16, 2, &[], &[0, 1, 9, 2, 9, 3, 9, 4, 9, 5, 9, 6, 9]),
            [1, 2, 3, 255, 4, 5, 6, 255]
        );
        let palette: (&[u8; 4], &[u8]) = (b"PLTE", &[1, 2, 3, 4, 5, 6, 7, 8, 9]);
        let alpha: (&[u8; 4], &[u8]) = (b"tRNS", &[255, 0]);
        assert_eq!(
            one(2, 3, &[palette, alpha], &[0, 0b0110_0000]),
            [4, 5, 6, 0, 7, 8, 9, 255]
        );
    }

    #[test]
    fn a_wrong_file_is_refused_and_never_crashes() {
        let good = file(2, 1, 8, 3, &[(b"PLTE", &[1, 2, 3])], &[0, 0, 0]);
        assert!(read(&good).is_ok());
        for (name, wrong) in [
            ("empty", Vec::new()),
            (
                "colour out of the palette",
                file(2, 1, 8, 3, &[(b"PLTE", &[1, 2, 3])], &[0, 0, 1]),
            ),
            ("no palette", file(2, 1, 8, 3, &[], &[0, 0, 0])),
            ("no size", file(0, 1, 8, 0, &[], &[0])),
            ("too large", file(60_000, 60_000, 8, 0, &[], &[0])),
            ("missing line", file(2, 2, 8, 0, &[], &[0, 0, 0])),
            ("unknown filter", file(2, 1, 8, 0, &[], &[9, 0, 0])),
            ("unknown depth", file(2, 1, 3, 0, &[], &[0, 0, 0])),
        ] {
            assert!(read(&wrong).is_err(), "{name}");
        }
        let mut seed = 5;
        for _ in 0..20_000 {
            let mut damaged = good.clone();
            for _ in 0..=random(&mut seed) % 4 {
                let at = usize::from(random(&mut seed)) % damaged.len();
                damaged[at] = random(&mut seed);
            }
            damaged.truncate(usize::from(random(&mut seed)).max(20));
            let _ = read(&damaged);
        }
    }
}
