//! The player. Without a file, it opens the library.
//!
//! How the modules depend on each other, from the outside to the inside:
//!
//! - `main` finds the folders and the game of an exported application, then gives [`program::Program`] to `cartshard_present::run`.
//! - `program` is the state of the application: the only place that changes the game, the settings and the files.
//! - `menus` draws the pages from this state and calls it back. `widgets`, `style`, `icons`, `focus` and `bezel` draw.
//! - `session` is one game being played: machine, rewind, saves, undo, recordings, frames ahead.
//! - `settings`, `bindings`, `themes`, `presets`, `cheats`, `library`, `saves` and `names` each own one kind of file.
//! - `export`, `backup`, `shortcut` and `problem` make files for somewhere else.
//!
//! Nothing here knows a console by name, except [`CONSOLES`].
//!
//! Wiki: *User-Interface*, *Features*.

// Without this, Windows also opens a console.
#![windows_subsystem = "windows"]

mod backup;
mod bezel;
mod bindings;
mod cheats;
mod export;
mod focus;
mod folders;
mod icons;
mod library;
mod menus;
mod names;
mod presets;
mod problem;
mod program;
mod saves;
mod session;
mod settings;
mod shortcut;
mod style;
#[cfg(test)]
mod testing;
mod texts;
mod themes;
mod widgets;

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;

use cartshard_core::ConsoleKind;

use folders::Folders;
use program::Program;
use shortcut::Shortcuts;

/// Every console that Cartshard plays. This is the line to change for a new one. See the wiki page *Adding-a-Console*.
const CONSOLES: &[ConsoleKind] = &[cartshard_gamate::CONSOLE];

const HELP: &str = "\
Usage: cartshard-player [game or folder]

A game starts at once. A folder is added to the library.
A shortcut gives the hash of a game instead.";

fn main() -> ExitCode {
    let file = match std::env::args_os().nth(1) {
        Some(arg) if arg.to_string_lossy().starts_with('-') => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        arg => arg.map(PathBuf::from),
    };
    match open(file) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cartshard: {error}");
            ExitCode::FAILURE
        }
    }
}

fn open(file: Option<PathBuf>) -> Result<(), Box<dyn Error>> {
    let variable = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let own = export::own_file(&std::env::current_exe()?, variable);
    let folders = Folders::find(&own, variable);
    // An exported game carries its cartridge at the end of its own file.
    let mut program = match export::read(&own)? {
        Some(included) => Program::open_included(folders, CONSOLES, included)?,
        None => Program::open(folders, CONSOLES),
    };
    program.shortcuts = Shortcuts::find(&own, variable);
    program.menu.package = Some(own).filter(|own| export::kind(own).is_some());
    if let Some(file) = file {
        program.launch(file);
    }
    cartshard_present::run(&mut program)
}
