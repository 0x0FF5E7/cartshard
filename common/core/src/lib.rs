//! What every console offers to the rest of the program.
//!
//! This crate is the boundary between a machine and everything around it. A console implements [`Console`] and
//! describes itself with a [`ConsoleKind`]. Saves, rewind, replays, the search for cheats and the player are then
//! written once, for all consoles.
//!
//! Three rules hold everywhere, because replays, run-ahead and the comparison of native code depend on them:
//!
//! - **A machine is deterministic.** The same state and the same buttons give the same frame. A machine never reads the
//!   clock, a random source, the disk or the network.
//! - **A frame holds shades, not colours.** What the player chooses for the picture can therefore never change a game.
//! - **Files are hostile.** Everything read from a file is checked, and gives a typed error instead of a panic.
//!
//! Wiki: *Architecture*, *Console-Interface*, *States-and-Replays*.

mod replay;
mod rewind;
mod saved;
mod search;
mod sha256;
mod state;

pub use cartshard_recomp as recomp;
pub use replay::{Replay, ReplayError};
pub use rewind::Rewind;
pub use saved::SavedState;
pub use search::{Change, Format, Search};
pub use sha256::sha256;
pub use state::{StateError, StateReader, StateWriter};

/// Fixed facts about a console. All of them are whole numbers, so that two PCs never round differently.
#[derive(Debug, PartialEq, Eq)]
pub struct ConsoleInfo {
    /// Name shown to the player, and written in each state file.
    pub name: &'static str,
    /// Pixels in a line of the picture.
    pub width: usize,
    /// Lines in a picture.
    pub height: usize,
    /// How many different values a pixel can have. 0 is the lightest.
    pub shades: u8,
    /// Names of the buttons. The position is the bit in [`Buttons`].
    pub buttons: &'static [&'static str],
    /// The frame rate is `clock_hz / clocks_per_frame`.
    pub clock_hz: u32,
    /// Every frame has exactly this many.
    pub clocks_per_frame: u32,
    /// The sound chip advances once in this many clocks.
    pub clocks_per_sound_step: u32,
}

/// What a program needs to offer a console. Adding one to the list of the player is enough.
///
/// The fields are plain functions and data rather than a trait, so a list of consoles can be a constant.
#[derive(Clone, Copy)]
pub struct ConsoleKind {
    /// Facts about the console, known before a machine exists.
    pub info: &'static ConsoleInfo,
    /// Makes a machine without a cartridge, ready for a player.
    pub new: fn() -> Box<dyn Console>,
    /// Used when the player gives no other BIOS. It is written for this project, never copied.
    pub open_bios: &'static [u8],
    /// Largest size in bytes. A larger file is refused before it is read.
    pub largest_cartridge: usize,
    /// `true` when this content is a cartridge of this console. The name of the file is never used: only its bytes say
    /// what a file is.
    pub recognises: fn(&[u8]) -> bool,
}

/// The files given to a console. They are not trusted.
#[derive(Clone, Copy, Debug)]
pub struct Media<'a> {
    /// The whole file, header included.
    pub cartridge: &'a [u8],
    /// The BIOS of the player, or [`ConsoleKind::open_bios`].
    pub bios: &'a [u8],
}

/// Why a machine refuses its files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// No cartridge of this console has this size in bytes.
    CartridgeSize(usize),
    /// No BIOS of this console has this size in bytes.
    BiosSize(usize),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CartridgeSize(size) => write!(f, "a cartridge cannot have {size} bytes"),
            Self::BiosSize(size) => write!(f, "a BIOS cannot have {size} bytes"),
        }
    }
}

impl std::error::Error for LoadError {}

/// Pressed buttons, one bit each, in the order of [`ConsoleInfo::buttons`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons(pub u8);

/// The machine cannot go on: the program reached an opcode whose effect is unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault {
    /// Address of the opcode.
    pub pc: u16,
    /// The byte found there.
    pub opcode: u8,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "stopped at {:04X}: the effect of opcode {:02X} is unknown",
            self.pc, self.opcode
        )
    }
}

/// A write to the sound chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundWrite {
    /// Clocks since the start of the frame.
    pub clock: u32,
    /// Number of the register in the chip.
    pub register: u8,
    /// The byte written to it.
    pub value: u8,
}

/// What one frame produced. The same value is reused from frame to frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameOutput {
    /// Shade numbers, line by line, never colours.
    pub pixels: Vec<u8>,
    /// Lines at the top that the game keeps fixed while the rest moves, such as a score. 0 without them.
    pub bar: usize,
    /// In the order of time.
    pub sound: Vec<SoundWrite>,
    /// Why the machine stopped during this frame. `None` when all went well.
    pub fault: Option<Fault>,
}

/// One machine: its processor, its memory and everything that a game can reach.
///
/// The caller owns the time. It calls [`Console::run_frame`] once for each picture, and may do it faster or slower than
/// the real console: the machine does not know. Between two calls, the caller may read and write the state freely.
///
/// `Send` keeps a machine free to move to another thread. The player runs it on the thread of its window today.
pub trait Console: Send {
    /// The same facts for the whole life of the machine, with or without a cartridge.
    fn info(&self) -> &'static ConsoleInfo;
    /// Puts a cartridge in and resets. On error, the machine keeps what it had. The bytes are copied: `media` can go.
    fn load(&mut self, media: &Media) -> Result<(), LoadError>;
    /// Turns the machine off and on again, with the same cartridge.
    fn reset(&mut self);
    /// Runs until the end of a frame and fills `out`. The buttons are read once, before the first instruction.
    ///
    /// An instruction is never cut: the last one can end a little after the frame, and the next frame is shorter by as
    /// much. After a [`Fault`], the frame is still complete, and each new call stops at the same place.
    fn run_frame(&mut self, input: Buttons, out: &mut FrameOutput);
    /// Goes at once to the moment when the console gives control to the game.
    fn skip_start_up(&mut self);
    /// Writes everything that the next frames depend on, and nothing else: no setting, no native code, no picture.
    fn save(&self, w: &mut StateWriter);
    /// On error, the machine keeps its previous state.
    fn restore(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError>;
    /// The memory where a game keeps its numbers. Used between two frames only.
    fn ram(&mut self) -> &mut [u8];
    /// The sound registers as they are now, for a player that did not hear the past.
    fn sound_registers(&self) -> [u8; 16];
    /// Part of the instructions that ran in native code since the game was loaded, from 0 to 1.
    fn native_share(&self) -> f64;
    /// The same machine, to look at it without an effect.
    fn debug(&mut self) -> &mut dyn DebugTarget;
}

/// Writes the values that cheats keep, with their addresses. Always between two frames, so a replay stays exact.
pub fn keep(console: &mut dyn Console, values: &[(u16, u8)]) {
    let ram = console.ram();
    for &(address, value) in values {
        if let Some(byte) = ram.get_mut(usize::from(address)) {
            *byte = value;
        }
    }
}

/// Text of a share from 0 to 1, in percent with two decimals. Never rounded up: only a full share gives `100`.
pub fn percent(share: f64) -> String {
    if share >= 1.0 {
        return String::from("100");
    }
    // Just below 1, the product itself is rounded up.
    let hundredths = (share.max(0.0) * 10_000.0).floor().min(9_999.0);
    format!("{:.2}", hundredths / 100.0)
}

/// Looks at a machine without changing it.
pub trait DebugTarget {
    /// What the processor would read, without the effect of a real read. Some addresses change the machine when a game
    /// reads them, such as the data port of the screen.
    fn peek(&self, addr: u16) -> u8;
    /// Name and value of each register, in the order to show them.
    fn registers(&self) -> Vec<(&'static str, u16)>;
}

/// FNV-1a, 64 bits. It recognises files and frames, but does not protect against someone who wants a collision.
pub fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn hash_matches_the_published_values() {
        assert_eq!(super::hash(b""), 0xCBF2_9CE4_8422_2325);
        assert_eq!(super::hash(b"a"), 0xAF63_DC4C_8601_EC8C);
        assert_eq!(super::hash(b"foobar"), 0x8594_4171_F739_67E8);
    }

    #[test]
    fn a_share_is_never_rounded_up() {
        for (native, total, text) in [
            (0, 1, "0.00"),
            (1, 2, "50.00"),
            (99_949, 100_000, "99.94"),
            (99_996, 100_000, "99.99"),
            (5_350_220_038, 5_350_220_039, "99.99"),
            (u64::MAX >> 12, (u64::MAX >> 12) + 1, "99.99"),
            (5_350_220_039, 5_350_220_039, "100"),
        ] {
            assert_eq!(super::percent(native as f64 / total as f64), text);
        }
    }
}
