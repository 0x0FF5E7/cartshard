//! Turns what a game sends to its sound chip into sound for the PC. The machine never sees any of this.
//!
//! A frame of the machine gives a list of writes, each with its time. The way from there to the PC:
//!
//! 1. `ay`: a model of the chip, one step for eight of its clocks.
//! 2. The sound mode, at the rate of the chip: the levels as they are, `clean`, or `hd`.
//! 3. The level of each channel, its side, and the removal of the constant part.
//! 4. `resample`: from the rate of the chip to the one of the PC.
//! 5. At the rate of the PC: `room` in the HD mode, then `tone`, `night`, and the general volume.
//!
//! Every mode follows the same model, so a note starts, changes and stops at the same moment in all of them. A game
//! cannot read what it plays: nothing chosen here can change it.
//!
//! Wiki: *Sound-Pipeline*, *Gamate-Audio*.

mod ay;
mod clean;
mod hd;
mod night;
mod resample;
mod room;
mod synth;
mod tone;

pub use synth::{SoundMode, Synth};
pub use tone::Tone;
