//! Backups: the saves, the game sheets, the cheats, the themes, the presets, the recordings and the settings, in one ZIP file.
//! A game, a BIOS or a screenshot is never inside.
//!
//! A backup can come from someone else, so its names decide nothing: only a name that Cartshard gives itself is accepted, and one
//! strange name refuses the whole file.

use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};

use cartshard_files::zip;

use crate::library::read_hash;

/// The settings, and the mark of a backup.
pub const SETTINGS: &str = "settings.toml";
/// The saves have a folder for each game, and can be somewhere else than the other data.
const STATES: &str = "states";
/// The other folders, with the only endings that their files can have.
const FOLDERS: [(&str, &[&str]); 5] = [
    ("games", &["toml", "png"]),
    ("cheats", &["cscheat"]),
    ("themes", &["toml"]),
    ("presets", &["toml"]),
    ("replays", &["csreplay"]),
];

/// Bytes of a file, and of a backup. All of it is in memory at once.
const LARGEST_FILE: u64 = 32 << 20;
const LARGEST: u64 = 512 << 20;

type Files = Vec<(String, Vec<u8>)>;

/// Everything worth a backup. `settings` is the text of the settings.
pub fn collect(data: &Path, saves: &Path, settings: &str) -> Result<Files, Box<dyn Error>> {
    let mut files = vec![(SETTINGS.to_owned(), settings.as_bytes().to_vec())];
    let mut size = 0;
    let mut add = |folder: &Path, name: &str| -> io::Result<()> {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        for entry in entries {
            let name = format!("{name}/{}", entry.file_name().to_string_lossy());
            if entry.path().is_file() && is_known(&name) {
                let bytes = cartshard_files::read(&entry.path(), LARGEST_FILE)?;
                size += bytes.len() as u64;
                if size > LARGEST {
                    return Err(io::ErrorKind::FileTooLarge.into());
                }
                files.push((name, bytes));
            }
        }
        Ok(())
    };
    for (folder, _) in FOLDERS {
        add(&data.join(folder), folder)?;
    }
    let games = std::fs::read_dir(saves.join(STATES));
    for game in games.into_iter().flatten().flatten() {
        let name = format!("{STATES}/{}", game.file_name().to_string_lossy());
        add(&game.path(), &name)?;
    }
    files.sort();
    Ok(files)
}

/// The files of a backup. One strange name or one damaged file is enough to refuse it, with `None`.
pub fn read(path: &Path) -> io::Result<Option<Files>> {
    let zip = cartshard_files::read(path, LARGEST + (1 << 20))?;
    let read = || {
        let entries = zip::entries(&zip).ok()?;
        let size: u64 = entries.iter().map(|entry| entry.size as u64).sum();
        let good = entries
            .iter()
            .all(|entry| is_known(&entry.name) && entry.size as u64 <= LARGEST_FILE);
        if !good || size > LARGEST || !entries.iter().any(|entry| entry.name == SETTINGS) {
            return None;
        }
        let files = entries
            .iter()
            .map(|entry| Some((entry.name.clone(), zip::read(&zip, entry).ok()?)));
        files.collect()
    };
    Ok(read())
}

/// Where a file of a backup goes. The settings have no place: they are read, not copied.
pub fn place(name: &str, data: &Path, saves: &Path) -> Option<PathBuf> {
    let root = if name.starts_with(STATES) {
        saves
    } else {
        data
    };
    (is_known(name) && name != SETTINGS).then(|| root.join(name))
}

/// Only the names that Cartshard gives itself. Anything else could leave the folder, or be a program.
fn is_known(name: &str) -> bool {
    let parts: Vec<_> = name.split('/').collect();
    match parts[..] {
        [file] => file == SETTINGS,
        [folder, file] => FOLDERS
            .iter()
            .any(|(known, ends)| *known == folder && is_file(file, ends)),
        [folder, game, file] => {
            folder == STATES && read_hash(game).is_some() && is_file(file, &["csstate"])
        }
        _ => false,
    }
}

fn is_file(name: &str, ends: &[&str]) -> bool {
    // Windows gives these names to its devices, whatever the ending.
    const DEVICES: [&str; 8] = ["con", "prn", "aux", "nul", "com", "lpt", "conin", "conout"];
    let Some((stem, end)) = name.rsplit_once('.') else {
        return false;
    };
    let plain = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_');
    let device = stem.trim_end().trim_end_matches(|c: char| c.is_numeric());
    ends.contains(&end)
        && stem.starts_with(char::is_alphanumeric)
        && stem.chars().all(plain)
        && stem.len() <= 200
        && !DEVICES.contains(&device.to_lowercase().as_str())
}
