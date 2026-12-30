//! Where the program keeps its files.

use std::path::{Path, PathBuf};

/// `%APPDATA%` and `%LOCALAPPDATA%` on Windows, the XDG folders on Linux.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders {
    /// Settings of the program.
    pub settings: PathBuf,
    /// States, games, themes and pictures.
    pub data: PathBuf,
}

impl Folders {
    /// The folders of the user, or the one of the program when it holds a file `portable.txt`.
    pub fn find(program: &Path, variable: impl Fn(&str) -> Option<PathBuf>) -> Self {
        if let Some(folder) = program.parent()
            && folder.join("portable.txt").exists()
        {
            return Self {
                settings: folder.join("data"),
                data: folder.join("data"),
            };
        }
        // An empty or relative variable counts as missing.
        let place = |name: &str| variable(name).filter(|path| path.is_absolute());
        let (settings, data) = if cfg!(windows) {
            let place = |name| place(name).map(|path| path.join("Cartshard"));
            (place("APPDATA"), place("LOCALAPPDATA"))
        } else {
            let place = |name, usual: &str| {
                place(name)
                    .or_else(|| place("HOME").map(|home| home.join(usual)))
                    .map(|path| path.join("cartshard"))
            };
            (
                place("XDG_CONFIG_HOME", ".config"),
                place("XDG_DATA_HOME", ".local/share"),
            )
        };
        let here = || PathBuf::from("cartshard-data");
        Self {
            settings: settings.unwrap_or_else(here),
            data: data.unwrap_or_else(here),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::folder;

    #[test]
    fn a_portable_program_keeps_everything_next_to_itself() {
        let folder = folder("portable");
        let program = folder.join("cartshard-player");
        let usual = Folders::find(&program, |_| Some(PathBuf::from("/user")));
        assert!(usual.data.starts_with("/user"), "{usual:?}");
        std::fs::write(folder.join("portable.txt"), "").unwrap();
        let portable = Folders::find(&program, |_| Some(PathBuf::from("/user")));
        assert!(portable.data.starts_with(&*folder) && portable.settings.starts_with(&*folder));
    }

    #[test]
    #[cfg(not(windows))]
    fn the_folders_of_the_system_are_used() {
        let program = Path::new("/none/program");
        let home = |name: &str| (name == "HOME").then(|| PathBuf::from("/home/me"));
        assert_eq!(
            Folders::find(program, home),
            Folders {
                settings: "/home/me/.config/cartshard".into(),
                data: "/home/me/.local/share/cartshard".into(),
            }
        );
        let xdg = |name: &str| Some(PathBuf::from("/x").join(name));
        assert_eq!(
            Folders::find(program, xdg).data,
            Path::new("/x/XDG_DATA_HOME/cartshard")
        );
    }
}
