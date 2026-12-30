//! The state files of one game: `states/<SHA-256 of the cartridge>/<slot>.csstate`.

use std::io;
use std::path::{Path, PathBuf};

use cartshard_core::SavedState;

pub const USER_SLOTS: u8 = 10;
pub const AUTO_SLOTS: u8 = 3;
/// Far more than a state needs, and little enough for a damaged file.
const LARGEST: u64 = 16 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// From 0 to 9, chosen by the player.
    User(u8),
    /// Written at regular intervals.
    Auto(u8),
    /// Written when the game is left.
    Resume,
    /// Written before a cheat is tried: a wrong value can block a game.
    BeforeCheat,
}

impl Slot {
    /// In the order of the menus.
    pub fn all() -> impl Iterator<Item = Self> {
        let user = (0..USER_SLOTS).map(Self::User);
        let auto = (0..AUTO_SLOTS).map(Self::Auto);
        user.chain(auto).chain([Self::Resume, Self::BeforeCheat])
    }
}

pub struct Saves {
    folder: PathBuf,
}

/// Names a game by the hash of its content.
pub fn hex(hash: &[u8]) -> String {
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Copies the states that the other folder does not have, and gives their number.
pub fn copy(from: &Path, to: &Path) -> io::Result<usize> {
    let (from, to) = (from.join("states"), to.join("states"));
    let entries = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut count = 0;
    for game in entries(&from) {
        for file in entries(&game.path()) {
            let new = to.join(game.file_name()).join(file.file_name());
            let is_state = file.path().extension().is_some_and(|end| end == "csstate");
            if is_state && !new.exists() {
                cartshard_files::write(&new, &cartshard_files::read(&file.path(), LARGEST)?)?;
                count += 1;
            }
        }
    }
    Ok(count)
}

impl Saves {
    pub fn new(data: &Path, game: &[u8; 32]) -> Self {
        Self {
            folder: data.join("states").join(hex(game)),
        }
    }

    fn path(&self, slot: Slot) -> PathBuf {
        self.folder.join(match slot {
            Slot::User(number) => format!("slot-{number}.csstate"),
            Slot::Auto(number) => format!("auto-{number}.csstate"),
            Slot::Resume => "resume.csstate".into(),
            Slot::BeforeCheat => "before-cheat.csstate".into(),
        })
    }

    /// `None` when the slot is empty.
    pub fn read(&self, slot: Slot) -> io::Result<Option<SavedState>> {
        let path = self.path(slot);
        let bytes = match cartshard_files::read(&path, LARGEST) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            bytes => bytes?,
        };
        SavedState::from_bytes(&bytes)
            .map(Some)
            .map_err(|error| io::Error::other(format!("{}: {error}", path.display())))
    }

    pub fn write(&self, slot: Slot, saved: &SavedState) -> io::Result<()> {
        cartshard_files::write(&self.path(slot), &saved.to_bytes())
    }

    /// The automatic slot to write next: a free or damaged one, or the oldest.
    pub fn next_auto(&self) -> Slot {
        (0..AUTO_SLOTS)
            .map(Slot::Auto)
            .min_by_key(|&slot| self.read(slot).ok().flatten().map(|saved| saved.time))
            .unwrap_or(Slot::Auto(0))
    }
}
