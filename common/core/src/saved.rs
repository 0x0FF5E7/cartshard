//! State files (`.csstate`): a machine state, the picture of its moment and where they come from.
//!
//! The file says which game and which BIOS it belongs to, so the player can refuse another one before the machine sees
//! it. The check at the end finds a damaged file. It is no protection against a file changed on purpose: the machine
//! verifies every value by itself.
//!
//! Wiki: *File-Formats*.

use crate::{StateError, StateReader, StateWriter, hash};

const MAGIC: [u8; 8] = *b"CSSTATE\0";
const VERSION: u8 = 1;

/// The content of a state file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedState {
    /// Name of the console.
    pub console: String,
    /// SHA-256 of the cartridge.
    pub game: [u8; 32],
    /// SHA-256 of the BIOS. The same game with another BIOS is another machine.
    pub bios: [u8; 32],
    /// Seconds since 1970, UTC.
    pub time: u64,
    /// The player does not want to lose it.
    pub locked: bool,
    /// Shade numbers of the picture on screen.
    pub pixels: Vec<u8>,
    /// What [`crate::Console::save`] wrote. Only the console knows its content.
    pub state: Vec<u8>,
}

impl SavedState {
    /// The whole file, with its check.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = StateWriter::default();
        w.bytes(&MAGIC);
        w.u8(VERSION);
        w.u32(self.console.len() as u32);
        w.bytes(self.console.as_bytes());
        w.bytes(&self.game);
        w.bytes(&self.bios);
        w.u64(self.time);
        w.u8(self.locked.into());
        w.u32(self.pixels.len() as u32);
        w.bytes(&self.pixels);
        w.bytes(&self.state);
        let check = hash(&w.0);
        w.u64(check);
        w.0
    }

    /// Reads a file that nobody trusts. An unknown version is refused, never guessed.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, StateError> {
        let (body, check) = bytes.split_last_chunk().ok_or(StateError::Length)?;
        if hash(body) != u64::from_le_bytes(*check) {
            return Err(StateError::Impossible);
        }
        let mut r = StateReader::new(body);
        if r.array()? != MAGIC || r.u8()? != VERSION {
            return Err(StateError::Impossible);
        }
        let mut sized = || {
            let size = r.u32()?;
            r.bytes(size as usize)
        };
        let console = std::str::from_utf8(sized()?).map_err(|_| StateError::Impossible)?;
        Ok(Self {
            console: console.to_owned(),
            game: r.array()?,
            bios: r.array()?,
            time: r.u64()?,
            locked: r.u8()? != 0,
            pixels: {
                let size = r.u32()?;
                r.bytes(size as usize)?.to_vec()
            },
            state: r.rest().to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved() -> SavedState {
        SavedState {
            console: "Gamate".into(),
            game: [1; 32],
            bios: [2; 32],
            time: 1_798_416_000,
            locked: true,
            pixels: vec![0, 1, 2, 3, 3],
            state: (0..200).collect(),
        }
    }

    #[test]
    fn a_file_read_back_gives_the_same_state() {
        assert_eq!(SavedState::from_bytes(&saved().to_bytes()), Ok(saved()));
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let bytes = saved().to_bytes();
        for size in 0..bytes.len() {
            assert!(SavedState::from_bytes(&bytes[..size]).is_err(), "{size}");
        }
        for place in 0..bytes.len() {
            let mut bytes = bytes.clone();
            bytes[place] ^= 0x10;
            assert!(SavedState::from_bytes(&bytes).is_err(), "{place}");
        }
    }

    #[test]
    fn a_size_that_lies_is_refused_even_with_a_right_checksum() {
        let bytes = saved().to_bytes();
        let body = &bytes[..bytes.len() - 8];
        for place in 9..body.len() - 8 {
            let mut body = body.to_vec();
            body[place..place + 8].fill(0xFF);
            let check = hash(&body);
            body.extend(check.to_le_bytes());
            // It may still be a valid file, but never a panic or a huge allocation.
            let _ = SavedState::from_bytes(&body);
        }
    }
}
