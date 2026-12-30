//! Window, picture, sound output and controls. The program behind them is an [`App`].
//!
//! This crate owns everything that belongs to the PC: the window (`winit`), the graphics card (`wgpu`), the sound device
//! (`cpal`), the pads and the clock. The program behind it owns the game and the choices of the player. At every turn, the
//! window asks for a [`View`], which says how things must look and sound, and calls [`App::frame`] when a frame of the machine
//! is due. A frame has no access to anything of this crate, so nothing here can change what a game does.
//!
//! The menus are drawn by `egui`, above the picture, in the same window.
//!
//! Wiki: *Video-Pipeline*, *Sound-Pipeline*, *User-Interface*, *Windows-and-Linux*.

mod calm;
mod chime;
mod controls;
mod enlarger;
mod hd;
#[cfg(not(windows))]
mod joystick;
mod menus;
mod pace;
mod pads;
mod picture;
#[cfg_attr(not(feature = "retroarch"), path = "no_retroarch.rs")]
mod retroarch;
mod screen;
mod speaker;
mod stages;
mod window;

pub use cartshard_sound::{SoundMode, Tone};
pub use chime::Chime;
pub use controls::{Input, Mouse, Pad, UnknownInput};
pub use egui;
pub use enlarger::Image;
pub use pace::Speed;
pub use pads::PadChange;
pub use picture::{Bar, Look, Mode, Shades, place};
pub use stages::Time;
pub use window::{App, Heard, Sound, View, run};

/// `false` in a program built without the RetroArch presets.
pub const RETROARCH: bool = cfg!(feature = "retroarch");
