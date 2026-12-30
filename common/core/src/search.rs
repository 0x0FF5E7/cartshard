//! Finds where a game keeps a number, by comparing its memory at several moments.
//!
//! The memory of the console is small enough to keep every place as a candidate at the start, in every format. Each
//! answer of the player removes those that do not fit. Nothing is guessed, and no list of known cheats exists.
//!
//! Wiki: *Feature-Cheats*.

/// How a number is stored. Two bytes are stored lowest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Format {
    /// One byte, from 0 to 255.
    Byte,
    /// Two bytes, from 0 to 65,535.
    Word,
    /// Two decimal digits in one byte (BCD).
    Decimal,
    /// Four decimal digits in two bytes.
    DecimalWord,
}

/// What happened to the number since the last answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Smaller than before.
    Lower,
    /// Larger than before.
    Higher,
    /// Equal to before.
    Same,
    /// Different, without knowing how.
    Changed,
    /// The number is this one now.
    Exactly(u16),
}

/// The places that still fit all answers.
pub struct Search {
    /// The memory at the last answer.
    before: Vec<u8>,
    /// In the order of the addresses, then of the formats.
    left: Vec<(u16, Format)>,
}

impl Format {
    const ALL: [Self; 4] = [Self::Byte, Self::Word, Self::Decimal, Self::DecimalWord];

    /// Bytes used in memory.
    pub fn size(self) -> usize {
        match self {
            Self::Byte | Self::Decimal => 1,
            Self::Word | Self::DecimalWord => 2,
        }
    }

    /// The number at this place. `None` when its digits are not decimal, or outside the memory.
    pub fn read(self, ram: &[u8], at: u16) -> Option<u16> {
        let bytes = ram.get(usize::from(at)..)?.get(..self.size())?;
        let stored = bytes
            .iter()
            .rev()
            .fold(0, |number, &byte| number << 8 | u16::from(byte));
        match self {
            Self::Byte | Self::Word => Some(stored),
            Self::Decimal | Self::DecimalWord => (0..4).rev().try_fold(0, |number, place| {
                let digit = stored >> (4 * place) & 0xF;
                (digit < 10).then_some(number * 10 + digit)
            }),
        }
    }

    /// The bytes that hold this number, as one value. `None` when it is too large.
    pub fn store(self, number: u16) -> Option<u16> {
        match self {
            Self::Byte => (number <= 0xFF).then_some(number),
            Self::Word => Some(number),
            Self::Decimal | Self::DecimalWord => {
                let most = if self == Self::Decimal { 99 } else { 9_999 };
                let digit = |place| (number / 10u16.pow(place) % 10) << (4 * place);
                (number <= most).then(|| (0..4).map(digit).sum())
            }
        }
    }
}

impl Search {
    /// Every place can hold the number.
    pub fn new(ram: &[u8]) -> Self {
        let all = (0..=u16::MAX).take(ram.len());
        Self {
            before: ram.to_vec(),
            left: all
                .flat_map(|at| Format::ALL.map(|format| (at, format)))
                .filter(|&(at, format)| format.read(ram, at).is_some())
                .collect(),
        }
    }

    /// Removes the places where something else happened.
    pub fn keep(&mut self, ram: &[u8], change: Change) {
        self.left.retain(|&(at, format)| {
            let (Some(old), Some(new)) = (format.read(&self.before, at), format.read(ram, at))
            else {
                return false;
            };
            match change {
                Change::Lower => new < old,
                Change::Higher => new > old,
                Change::Same => new == old,
                Change::Changed => new != old,
                Change::Exactly(number) => new == number,
            }
        });
        self.before = ram.to_vec();
    }

    /// The places left. Only the simplest format of each address is given.
    pub fn places(&self) -> impl Iterator<Item = (u16, Format)> {
        self.left
            .chunk_by(|a, b| a.0 == b.0)
            .map(|formats| formats[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(search: &Search) -> Vec<(u16, Format)> {
        search.places().collect()
    }

    #[test]
    fn each_answer_removes_places() {
        let mut search = Search::new(&[5, 5, 5, 5, 9]);
        assert_eq!(places(&search).len(), 5);
        search.keep(&[4, 6, 5, 4, 9], Change::Lower);
        search.keep(&[4, 6, 5, 3, 9], Change::Same);
        assert_eq!(places(&search)[0], (0, Format::Byte));
        assert!(places(&search).iter().all(|&(at, _)| at != 2 && at != 4));
        search.keep(&[7, 6, 5, 3, 9], Change::Higher);
        search.keep(&[8, 6, 5, 3, 9], Change::Changed);
        assert_eq!(places(&search), [(0, Format::Byte)]);
    }

    #[test]
    fn a_number_is_found_in_each_format() {
        let mut ram = [0xFF; 12];
        ram[1] = 45;
        ram[3] = 0x45;
        ram[5..7].copy_from_slice(&1234u16.to_le_bytes());
        ram[8..10].copy_from_slice(&0x1234u16.to_le_bytes());
        let find = |number| {
            let mut search = Search::new(&ram);
            search.keep(&ram, Change::Exactly(number));
            places(&search)
        };
        assert_eq!(find(45), [(1, Format::Byte), (3, Format::Decimal)]);
        assert_eq!(find(1234), [(5, Format::Word), (8, Format::DecimalWord)]);
    }

    #[test]
    fn a_number_of_two_bytes_follows_its_carry() {
        let mut search = Search::new(&[0x00, 0x01]);
        search.keep(&[0xFF, 0x00], Change::Lower);
        assert!(places(&search).contains(&(0, Format::Word)));
        assert!(!places(&search).contains(&(0, Format::Byte)));
    }

    #[test]
    fn numbers_are_read_and_stored() {
        for (format, number, stored) in [
            (Format::Byte, 255, 255),
            (Format::Word, 65_535, 65_535),
            (Format::Decimal, 42, 0x42),
            (Format::DecimalWord, 9_071, 0x9071),
        ] {
            assert_eq!(format.store(number), Some(stored));
            assert_eq!(format.read(&stored.to_le_bytes(), 0), Some(number));
        }
        assert_eq!(Format::Byte.store(256), None);
        assert_eq!(Format::Decimal.store(100), None);
        assert_eq!(Format::DecimalWord.store(10_000), None);
        assert_eq!(Format::Decimal.read(&[0x4A], 0), None);
        assert_eq!(Format::Word.read(&[1], 0), None, "outside the memory");
    }
}
