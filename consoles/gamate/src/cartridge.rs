//! Read-only memory: the cartridge followed by the BIOS, and how both appear to the processor.
//!
//! All the bytes are in one list that never changes. A bank change only moves the start of a window in it, which native
//! code follows with one addition.
//!
//! Wiki: *Gamate-Cartridges*.

use cartshard_core::{LoadError, Media, hash};

/// Size of a bank.
pub const BANK: usize = 0x4000;
const BIOS: usize = 0x1000;
/// Largest known cartridge, 512 KB.
pub const LARGEST: usize = 0x80000;
/// Written at the start of each game.
const HEADER: &[u8] = b"COPYRIGHT BIT CORPORATION";
/// The processor sees its memory as eight windows of this size.
pub const WINDOW: usize = 0x2000;

/// All the read-only memory of a console.
pub struct Image {
    /// The cartridge, then the BIOS twice, as the processor sees it.
    pub bytes: Vec<u8>,
    pub layout: Layout,
    /// Of all the bytes. A state of another cartridge or BIOS is refused with it.
    pub hash: u64,
}

/// What the banks of a cartridge can do.
#[derive(Clone, Copy)]
pub struct Layout {
    /// Banks that can be chosen at `A000`. Zero for a plain cartridge.
    pub banks: usize,
    /// Several games in one cartridge: the bank at `6000` can be chosen too.
    pub several_games: bool,
    /// Start of the BIOS in the bytes.
    bios: usize,
}

/// The size of a cartridge, then its fixed text, or the three jumps of an original program.
pub fn recognises(cartridge: &[u8]) -> bool {
    const JMP: u8 = 0x4C;
    let size = cartridge.len();
    let text = cartridge
        .get(5..)
        .is_some_and(|text| text.starts_with(HEADER));
    let jumps = [0x20, 0x23, 0x26].map(|entry| cartridge.get(entry) == Some(&JMP));
    size.is_multiple_of(BANK) && size <= LARGEST && (text || jumps == [true; 3])
}

impl Image {
    /// All bytes are an unofficial opcode, so a console without a cartridge stops at once.
    pub fn empty() -> Self {
        Self {
            bytes: vec![0x02; 2 * BANK + 2 * BIOS],
            layout: Layout {
                banks: 0,
                several_games: false,
                bios: 2 * BANK,
            },
            hash: 0,
        }
    }

    /// Accepts the sizes of the known cartridges. The content is not checked: the open BIOS starts any of them.
    ///
    /// Nothing in a file says that it holds several games. The header of a game repeated every 32 KB does.
    pub fn new(media: &Media) -> Result<Self, LoadError> {
        let size = media.cartridge.len();
        let plain = size == BANK || size == 2 * BANK;
        let banked =
            size > 2 * BANK && size.is_multiple_of(BANK) && size != 3 * BANK && size <= LARGEST;
        if !plain && !banked {
            return Err(LoadError::CartridgeSize(size));
        }
        if media.bios.len() != BIOS {
            return Err(LoadError::BiosSize(media.bios.len()));
        }
        let games = media.cartridge.chunks(2 * BANK);
        let several_games = games.skip(1).any(|game| game[5..].starts_with(HEADER));
        let mut bytes = media.cartridge.to_vec();
        // Nothing answers above a small cartridge: each address gives its upper byte.
        bytes.extend((0x6000 + size..0x6000 + 2 * BANK).map(|addr| (addr >> 8) as u8));
        let bios = bytes.len();
        bytes.extend_from_slice(media.bios);
        bytes.extend_from_slice(media.bios);
        let hash = hash(&bytes);
        Ok(Self {
            bytes,
            layout: Layout {
                banks: if banked { size / BANK } else { 0 },
                several_games,
                bios,
            },
            hash,
        })
    }
}

impl Layout {
    /// Start of each window in `bytes`. The first three windows are not read-only memory and are not used.
    pub fn windows(&self, lower: u8, upper: u8) -> [u32; 8] {
        // What a cartridge does with a bank number beyond its end is unknown. The number wraps.
        let start = |bank: u8| usize::from(bank).checked_rem(self.banks).unwrap_or(0) * BANK;
        let lower = if self.several_games { start(lower) } else { 0 };
        let upper = if self.banks == 0 { BANK } else { start(upper) };
        let bios = self.bios;
        [0, 0, 0, lower, lower + WINDOW, upper, upper + WINDOW, bios].map(|start| start as u32)
    }

    /// Windows from `6000` that change together have the same number. Zero never changes.
    pub fn groups(&self) -> [u8; 5] {
        if self.banks == 0 {
            [0; 5]
        } else if self.several_games {
            [2, 2, 1, 1, 0]
        } else {
            [0, 0, 1, 1, 0]
        }
    }
}
