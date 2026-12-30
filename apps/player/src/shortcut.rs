//! Files that start one game from the desktop of the user.

use std::io;
use std::path::{Path, PathBuf};

use crate::library::{Hash, file_name};
use crate::saves::hex;

pub struct Shortcuts {
    /// Receives the shortcuts.
    pub folder: PathBuf,
    /// Cartshard itself.
    pub program: PathBuf,
}

/// The value of a key: one line, where a `\` starts an escape.
fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\")
}

impl Shortcuts {
    /// The desktop of the user, or the menu of the applications. `None` where shortcuts are not files of this kind.
    pub fn find(program: &Path, variable: impl Fn(&str) -> Option<PathBuf>) -> Option<Self> {
        if cfg!(windows) {
            return None;
        }
        let place = |name: &str| variable(name).filter(|path| path.is_absolute());
        let home = place("HOME")?;
        let config = place("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
        let list = cartshard_files::read(&config.join("user-dirs.dirs"), 1 << 16);
        let list = String::from_utf8(list.unwrap_or_default()).unwrap_or_default();
        let desktop = list.lines().find_map(|line| {
            let path = line.trim().strip_prefix("XDG_DESKTOP_DIR=\"")?;
            let path = path.strip_suffix('"')?;
            Some(match path.strip_prefix("$HOME/") {
                Some(inside) => home.join(inside),
                None => path.into(),
            })
        });
        let folder = desktop.filter(|folder| folder.is_absolute() && folder.is_dir());
        let data = || place("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        Some(Self {
            folder: folder.unwrap_or_else(|| data().join("applications")),
            program: program.to_owned(),
        })
    }

    /// Writes the shortcut of a game, and gives its file. The hash finds the game even when its file moves.
    pub fn write(&self, game: &str, hash: &Hash, icon: Option<&Path>) -> io::Result<PathBuf> {
        // The format allows neither of them in the path of a program.
        let one_line = |path: &&str| !path.contains(|c: char| c.is_control() || c == '=');
        let program = self.program.to_str().filter(one_line).ok_or_else(|| {
            let program = self.program.display();
            io::Error::other(format!("{program}: a shortcut cannot hold this path"))
        })?;
        let mut quoted = String::new();
        for c in program.chars() {
            match c {
                '"' | '`' | '$' | '\\' => quoted.extend(['\\', c]),
                '%' => quoted.push_str("%%"),
                _ => quoted.push(c),
            }
        }
        let name = game.replace(char::is_control, " ");
        let mut text = format!(
            "[Desktop Entry]\nType=Application\nName={}\nExec=\"{}\" {}\n",
            escaped(&name),
            escaped(&quoted),
            hex(hash)
        );
        if let Some(icon) = icon.and_then(Path::to_str).filter(one_line) {
            text.push_str(&format!("Icon={}\n", escaped(icon)));
        }
        text.push_str("Categories=Game;\n");
        let path = self.folder.join(format!("{}.desktop", file_name(game)));
        cartshard_files::write(&path, text.as_bytes())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::folder;

    fn shortcuts(folder: &Path, program: &str) -> Shortcuts {
        Shortcuts {
            folder: folder.to_owned(),
            program: program.into(),
        }
    }

    #[test]
    fn a_shortcut_starts_cartshard_with_the_game() {
        let folder = folder("shortcut");
        let icon = Path::new("/data/cover.png");
        let file = shortcuts(&folder, "/opt/cartshard-player")
            .write("Lantern: Run", &[0xAB; 32], Some(icon))
            .unwrap();
        assert_eq!(file, folder.join("Lantern Run.desktop"));
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(
            text,
            format!(
                "[Desktop Entry]\nType=Application\nName=Lantern: Run\nExec=\"/opt/cartshard-player\" {}\nIcon=/data/cover.png\nCategories=Game;\n",
                "ab".repeat(32)
            )
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755, "a desktop asks for a program");
        }
    }

    #[test]
    fn a_name_or_a_path_never_adds_a_line_or_a_command() {
        let folder = folder("shortcut-hostile");
        let file = shortcuts(&folder, "/a b/$(x)`\"\\100%")
            .write("One\nExec=evil \\n", &[1; 32], None)
            .unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines[2], "Name=One Exec=evil \\\\n");
        let exec = r#"Exec="/a b/\\$(x)\\`\\"\\\\100%%" "#;
        assert!(lines[3].starts_with(exec), "{}", lines[3]);
        assert_eq!(lines.len(), 5);
        for program in ["/a\nb", "/a=b"] {
            let refused = shortcuts(&folder, program).write("One", &[1; 32], None);
            assert!(refused.is_err(), "{program:?}");
        }
    }

    #[test]
    #[cfg(not(windows))]
    fn the_desktop_of_the_user_is_found() {
        let folder = folder("shortcut-desktop");
        let variable = |name: &str| match name {
            "HOME" => Some(folder.to_path_buf()),
            _ => None,
        };
        let find = || Shortcuts::find(Path::new("/p"), variable).unwrap().folder;
        let applications = folder.join(".local/share/applications");
        assert_eq!(find(), applications, "no desktop is known");
        std::fs::create_dir(folder.join(".config")).unwrap();
        let list = "# comment\nXDG_MUSIC_DIR=\"$HOME/Music\"\nXDG_DESKTOP_DIR=\"$HOME/Bureau\"\n";
        std::fs::write(folder.join(".config/user-dirs.dirs"), list).unwrap();
        assert_eq!(find(), applications, "this folder does not exist");
        std::fs::create_dir(folder.join("Bureau")).unwrap();
        assert_eq!(find(), folder.join("Bureau"));
    }
}
