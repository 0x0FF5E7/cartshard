//! Reads data compressed with DEFLATE (RFC 1951), the method of ZIP and PNG.
//!
//! It reads one bit at a time. A table would be faster, but games and pictures are small, and short code is easier to trust with
//! hostile files.

/// The data does not follow the format, or gives more than was allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Damaged;

impl std::fmt::Display for Damaged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the compressed data is damaged or too large")
    }
}

impl std::error::Error for Damaged {}

/// Bits, from the lowest of each byte.
struct Bits<'a> {
    data: &'a [u8],
    /// In bits.
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Result<usize, Damaged> {
        let byte = self.data.get(self.at / 8).ok_or(Damaged)?;
        let bit = byte >> (self.at % 8) & 1;
        self.at += 1;
        Ok(bit.into())
    }

    fn number(&mut self, bits: u8) -> Result<usize, Damaged> {
        (0..bits).try_fold(0, |number, place| Ok(number | self.bit()? << place))
    }
}

/// The codes of an alphabet, described only by their lengths.
struct Codes {
    /// How many codes have each length.
    counts: [usize; 16],
    /// In the order of their codes.
    symbols: Vec<usize>,
}

impl Codes {
    fn new(lengths: &[u8]) -> Self {
        let mut counts = [0; 16];
        let mut symbols = Vec::with_capacity(lengths.len());
        for size in 1..=15u8 {
            let same = lengths
                .iter()
                .enumerate()
                .filter(|&(_, &other)| other == size);
            let before = symbols.len();
            symbols.extend(same.map(|(symbol, _)| symbol));
            counts[usize::from(size)] = symbols.len() - before;
        }
        Self { counts, symbols }
    }

    fn read(&self, bits: &mut Bits<'_>) -> Result<usize, Damaged> {
        // `first` is the first code of this length, and `index` its place among the symbols.
        let (mut code, mut first, mut index) = (0usize, 0usize, 0usize);
        for count in &self.counts[1..] {
            code |= bits.bit()?;
            if let Some(place) = code.checked_sub(first)
                && place < *count
            {
                return self.symbols.get(index + place).copied().ok_or(Damaged);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(Damaged)
    }
}

/// Gives the original data, unless it is larger than `largest`.
pub fn inflate(data: &[u8], largest: usize) -> Result<Vec<u8>, Damaged> {
    let mut bits = Bits { data, at: 0 };
    let mut out = Vec::new();
    loop {
        let last = bits.bit()? == 1;
        match bits.number(2)? {
            0 => stored(&mut bits, &mut out, largest)?,
            1 => {
                let mut lengths = [8; 288];
                lengths[144..256].fill(9);
                lengths[256..280].fill(7);
                let codes = [Codes::new(&lengths), Codes::new(&[5; 30])];
                compressed(&mut bits, &codes, &mut out, largest)?;
            }
            2 => {
                let codes = described(&mut bits)?;
                compressed(&mut bits, &codes, &mut out, largest)?;
            }
            _ => return Err(Damaged),
        }
        if last {
            return Ok(out);
        }
    }
}

fn stored(bits: &mut Bits<'_>, out: &mut Vec<u8>, largest: usize) -> Result<(), Damaged> {
    bits.at = bits.at.next_multiple_of(8);
    let size = bits.number(16)?;
    if bits.number(16)? != size ^ 0xFFFF {
        return Err(Damaged);
    }
    let start = bits.at / 8;
    let bytes = bits.data.get(start..start + size).ok_or(Damaged)?;
    if out.len() + size > largest {
        return Err(Damaged);
    }
    out.extend_from_slice(bytes);
    bits.at += size * 8;
    Ok(())
}

/// The codes of a block, which are themselves compressed.
fn described(bits: &mut Bits<'_>) -> Result<[Codes; 2], Damaged> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let letters = bits.number(5)? + 257;
    let distances = bits.number(5)? + 1;
    let count = bits.number(4)? + 4;
    let mut lengths = [0; 19];
    for &place in &ORDER[..count] {
        lengths[place] = bits.number(3)? as u8;
    }
    let codes = Codes::new(&lengths);
    let mut lengths: Vec<u8> = Vec::with_capacity(320);
    while lengths.len() < letters + distances {
        let (value, times) = match codes.read(bits)? {
            16 => (*lengths.last().ok_or(Damaged)?, bits.number(2)? + 3),
            17 => (0, bits.number(3)? + 3),
            18 => (0, bits.number(7)? + 11),
            size => (size as u8, 1),
        };
        lengths.extend(std::iter::repeat_n(value, times));
    }
    if lengths.len() > letters + distances {
        return Err(Damaged);
    }
    let (letters, distances) = lengths.split_at(letters);
    Ok([Codes::new(letters), Codes::new(distances)])
}

fn compressed(
    bits: &mut Bits<'_>,
    [letters, distances]: &[Codes; 2],
    out: &mut Vec<u8>,
    largest: usize,
) -> Result<(), Damaged> {
    loop {
        let symbol = letters.read(bits)?;
        match symbol {
            0..256 => out.push(symbol as u8),
            256 => return Ok(()),
            257..=285 => {
                let size = match symbol - 257 {
                    28 => 258,
                    short @ 0..8 => short + 3,
                    long => {
                        let extra = long / 4 - 1;
                        ((4 + long % 4) << extra) + 3 + bits.number(extra as u8)?
                    }
                };
                let distance = match distances.read(bits)? {
                    short @ 0..4 => short + 1,
                    long @ 4..30 => {
                        let extra = long / 2 - 1;
                        ((2 + long % 2) << extra) + 1 + bits.number(extra as u8)?
                    }
                    _ => return Err(Damaged),
                };
                let start = out.len().checked_sub(distance).ok_or(Damaged)?;
                if out.len() + size > largest {
                    return Err(Damaged);
                }
                // The copy can include bytes that it has just written.
                for place in start..start + size {
                    out.push(out[place]);
                }
            }
            _ => return Err(Damaged),
        }
        if out.len() > largest {
            return Err(Damaged);
        }
    }
}
