//! The report that a player can share when something is wrong: versions, settings, hashes and errors, in plain text and in English.
//! No game, no save, no name of a file of the player, except what an error says.

use std::path::Path;

use cartshard_core::sha256;

use crate::library::GameFile;
use crate::program::Program;
use crate::saves::hex;
use crate::settings::Layer;

/// Errors that are remembered. The first ones often explain the others.
pub const MOST: usize = 50;

pub fn write(p: &Program) -> String {
    let mut text = format!(
        "Cartshard {} on {} {}\nCard: {}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        p.card,
    );
    let general = &p.settings.general;
    let mut line = |label: &str, value: &str| text.push_str(&format!("{label}: {value}\n"));
    line("BIOS", &bios(general.bios.as_deref()));
    let last = p.library.games.iter().max_by_key(|game| game.sheet.last);
    let game = match &p.playing {
        Some(playing) => Some((playing.hash, playing.console, p.settings.game.clone())),
        None => last.filter(|game| game.sheet.last > 0).map(|game| {
            let file = GameFile::read(&p.folders.data, &game.hash);
            (game.hash, game.console, file.settings)
        }),
    };
    let mut layers = vec![("all games", general.clone())];
    if let Some((hash, console, settings)) = game {
        line("Console", p.consoles[console].info.name);
        line("Last game", &format!("sha256:{}", hex(&hash)));
        layers.push(("this game", settings));
    }
    for (name, layer) in layers {
        let table = cartshard_files::toml::write(&[without_places(layer).table()]);
        let table = table.replace("[settings]", &format!("Settings for {name}:"));
        text.push_str(&format!("\n{}\n", table.trim_end()));
    }
    text.push_str("\nErrors since the start:\n");
    for error in &p.errors {
        text.push_str(&format!("- {error}\n"));
    }
    if p.errors.is_empty() {
        text.push_str("none\n");
    }
    // The name of the user is often in the name of their folder.
    match std::env::home_dir().filter(|home| home.parent().is_some()) {
        Some(home) => text.replace(&home.display().to_string(), "~"),
        None => text,
    }
}

fn bios(own: Option<&str>) -> String {
    match own.map(|path| cartshard_files::read(Path::new(path), 1 << 20)) {
        None => "open BIOS of Cartshard".into(),
        Some(Ok(bytes)) => format!("sha256:{}", hex(&sha256(&bytes))),
        Some(Err(_)) => "a file that cannot be read".into(),
    }
}

/// The same choices, without the folders of the player.
fn without_places(layer: Layer) -> Layer {
    let file = |path: String| {
        let name = Path::new(&path).file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    Layer {
        bios: layer.bios.map(|_| "chosen".into()),
        saves: layer.saves.map(|_| "chosen".into()),
        exports: layer.exports.map(|_| "chosen".into()),
        retroarch: layer.retroarch.map(file),
        ..layer
    }
}
