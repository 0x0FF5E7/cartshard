//! Decoder and reference interpreter for the NMOS 6502.
//!
//! Only the official instructions exist here. An unofficial opcode is reported to the caller, never guessed: what the
//! processor of a given console does with it is a question for that console.
//!
//! This interpreter is the reference of the whole project. Native code is right when it gives the same result, so
//! nothing here may change to make native code pass. The decoder is shared: both modes read the same table of cycles,
//! and a wrong entry would be wrong in both. This is why the table is checked against tests made elsewhere
//! (`tests/instructions.rs`).
//!
//! Wiki: *CPU-NMOS-6502*, *Testing*.

mod decode;
mod interpreter;

pub use decode::{Instruction, Mode, Op, decode, disassemble};
pub use interpreter::{Cpu, Step, UnofficialOpcode, flag};

/// Everything the processor can reach. A read may change the machine, as on real hardware.
///
/// The interpreter calls it in the order of the real accesses. An instruction that touches a hardware register twice on
/// the console does it twice here.
pub trait Bus {
    /// The byte at an address, with the effect of the read.
    fn read(&mut self, addr: u16) -> u8;
    /// Writes a byte. A write to read-only memory is not an error: it can choose a bank.
    fn write(&mut self, addr: u16, value: u8);
}
