//! A game as an application: a package of Cartshard with the game added at its end.
//!
//! ```text
//! package | sheet (TOML) | cartridge | picture | bezel | 4 lengths | check | mark
//!           `------------- the parts, in this order ----' 4 x u32     u64     8 bytes
//! ```
//!
//! An `.exe` and an AppImage both still start with bytes after their end, so no tool of the system is needed, and one can be made
//! on the other system. The program looks for the mark at the end of its own file. The check (FNV-1a) finds damage, not a forgery.
//!
//! Wiki: *Feature-Export*, *File-Formats*.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use cartshard_core::hash;
use cartshard_files::toml::{self, Table};

use crate::bindings::Layouts;
use crate::library::{Sheet, file_name};
use crate::settings::Layer;
use crate::themes::{MORE_THEMES, Theme};

const MARK: [u8; 8] = *b"CSGAME\0\x02";
/// Sheet, cartridge, and the two pictures of the sheet.
const PARTS: usize = 4;
/// The lengths, the check and the mark.
const END: usize = 4 * PARTS + 8 + 8;
/// More than any sheet, cartridge and pictures.
const LARGEST: u64 = 64 << 20;
const LARGEST_PACKAGE: u64 = 512 << 20;

/// The game of an exported application.
#[derive(Clone, Debug, PartialEq)]
pub struct Included {
    pub sheet: Sheet,
    /// The options in use, for all games and for this one together.
    pub settings: Layer,
    pub theme: Theme,
    /// Those of the other parts of the picture.
    pub more_themes: Vec<Theme>,
    pub controls: Layouts,
    pub cartridge: Vec<u8>,
    /// The files of the two pictures of the sheet. Empty without them.
    pub art: [Vec<u8>; 2],
}

/// The two kinds of packages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Exe,
    AppImage,
}

impl Kind {
    /// Reads the first bytes of a file. A plain Linux program is not a package.
    fn of(package: &[u8]) -> Option<Self> {
        if package.starts_with(b"MZ") {
            Some(Self::Exe)
        } else if package.starts_with(b"\x7FELF")
            && package
                .get(8..)
                .is_some_and(|mark| mark.starts_with(b"AI\x02"))
        {
            Some(Self::AppImage)
        } else {
            None
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Exe => "exe",
            Self::AppImage => "AppImage",
        }
    }
}

/// The file that the user sees: the AppImage, or the program itself.
pub fn own_file(program: &Path, variable: impl Fn(&str) -> Option<PathBuf>) -> PathBuf {
    match (variable("APPIMAGE"), variable("APPDIR")) {
        // Another AppImage can have started this program, and left its own names.
        (Some(image), Some(folder)) if program.starts_with(&folder) => image,
        _ => program.to_owned(),
    }
}

/// The kind of a file that can receive a game. `None` for any other file.
pub fn kind(path: &Path) -> Option<Kind> {
    let mut start = [0; 16];
    let read = File::open(path).and_then(|mut file| file.read_exact(&mut start));
    read.ok().and_then(|()| Kind::of(&start))
}

fn damaged() -> io::Error {
    io::Error::other("the game in this application is damaged")
}

/// Where the game starts in a file of this size, from the last bytes of the file. `None` without a game.
fn start(end: &[u8; END], size: u64) -> io::Result<Option<(u64, [usize; PARTS])>> {
    let (rest, mark) = end.split_at(END - MARK.len());
    if mark != MARK {
        return Ok(None);
    }
    let lengths: [u64; PARTS] = std::array::from_fn(|part| {
        let bytes = rest[part * 4..part * 4 + 4].try_into().unwrap_or_default();
        u64::from(u32::from_le_bytes(bytes))
    });
    let added: u64 = lengths.iter().sum();
    let start = size.checked_sub(added + END as u64);
    match start {
        Some(start) if added <= LARGEST => Ok(Some((start, lengths.map(|length| length as usize)))),
        _ => Err(damaged()),
    }
}

/// The game added to a file. Only the end of the file is read.
pub fn read(path: &Path) -> io::Result<Option<Included>> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let Some(last) = size.checked_sub(END as u64) else {
        return Ok(None);
    };
    let mut end = [0; END];
    file.seek(SeekFrom::Start(last))?;
    file.read_exact(&mut end)?;
    let Some((start, lengths)) = start(&end, size)? else {
        return Ok(None);
    };
    file.seek(SeekFrom::Start(start))?;
    let mut added = Vec::new();
    file.take(size - start).read_to_end(&mut added)?;
    let body = added
        .len()
        .checked_sub(MARK.len() + 8)
        .ok_or_else(damaged)?;
    let (body, check) = added.split_at(body);
    if check[..8] != hash(body).to_le_bytes() {
        return Err(damaged());
    }
    let mut rest = body;
    let mut parts = [&body[..0]; PARTS];
    for (part, length) in parts.iter_mut().zip(lengths) {
        (*part, rest) = rest.split_at_checked(length).ok_or_else(damaged)?;
    }
    let [text, cartridge, picture, bezel] = parts;
    let text = std::str::from_utf8(text).map_err(|_| damaged())?;
    let tables = toml::read(text).map_err(io::Error::other)?;
    let game = tables.iter().find(|table| table.is(&["game"]));
    let more = tables.iter().filter(|table| table.is(&[MORE_THEMES]));
    Ok(Some(Included {
        more_themes: more.filter_map(Theme::from_table).collect(),
        sheet: game.map(Sheet::read).ok_or_else(damaged)?,
        settings: Layer::from_tables(&tables),
        theme: Theme::from_tables(&tables).ok_or_else(damaged)?,
        controls: Layouts::from_tables(&tables),
        cartridge: cartridge.to_vec(),
        art: [picture.to_vec(), bezel.to_vec()],
    }))
}

/// Copies a package with a game at its end, and gives the new file.
pub fn export(package: &Path, game: &Included, folder: &Path) -> io::Result<PathBuf> {
    let mut bytes = cartshard_files::read(package, LARGEST_PACKAGE)?;
    let kind = Kind::of(&bytes).ok_or_else(|| {
        io::Error::other(format!("{}: not a package of Cartshard", package.display()))
    })?;
    // An exported game can be the package: its own game goes away.
    if let Some(end) = bytes.last_chunk::<END>()
        && let Some((start, _)) = start(end, bytes.len() as u64)?
    {
        bytes.truncate(start as usize);
    }
    // What the user did, and where files are on this PC, is not for the copy.
    let sheet = Sheet {
        played: 0,
        last: 0,
        favourite: false,
        collections: Vec::new(),
        notes: String::new(),
        ..game.sheet.clone()
    };
    let settings = Layer {
        bios: None,
        saves: None,
        exports: None,
        retroarch: None,
        ..game.settings.clone()
    };
    let mut tables = vec![sheet.table(), settings.table(), game.theme.table()];
    tables.extend(game.more_themes.iter().map(|theme| Table {
        path: vec![MORE_THEMES.into()],
        item: true,
        ..theme.table()
    }));
    tables.extend(game.controls.tables());
    let text = toml::write(&tables);
    let from = bytes.len();
    let [picture, bezel] = &game.art;
    let parts: [&[u8]; PARTS] = [text.as_bytes(), &game.cartridge, picture, bezel];
    for part in parts {
        bytes.extend(part);
    }
    for part in parts {
        bytes.extend((part.len() as u32).to_le_bytes());
    }
    let check = hash(&bytes[from..]);
    bytes.extend(check.to_le_bytes());
    bytes.extend(MARK);
    let name = format!("{}.{}", file_name(&game.sheet.name), kind.extension());
    let path = folder.join(name);
    // The folder can be one of the user, with a file of the same name. Only another application of a game is replaced.
    if path.exists() && !matches!(read(&path), Ok(Some(_))) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    cartshard_files::write(&path, &bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{Action, KEYBOARD, Layout};
    use crate::settings::{Opt, Part};
    use crate::testing::folder;

    fn included() -> Included {
        let mut settings = Layer::default();
        settings.set(Opt::Grid, 45);
        settings.themes.insert(Part::Picture, "Mine".into());
        let layout = Layout::from([("KeyJ".parse().unwrap(), vec![Action::Button("A".into())])]);
        let mut controls = Layouts::default();
        controls.devices.insert(KEYBOARD.into(), layout);
        Included {
            sheet: Sheet {
                name: "A game: 2".into(),
                year: "1991".into(),
                ..Sheet::default()
            },
            settings,
            theme: Theme {
                name: "Mine".into(),
                colours: [[250; 3], [170; 3], [90; 3], [10; 3]],
            },
            more_themes: vec![Theme {
                name: "Low".into(),
                colours: [[240; 3], [160; 3], [80; 3], [0; 3]],
            }],
            controls,
            cartridge: (0..0x8000).map(|i| (i % 253) as u8).collect(),
            art: [b"a picture".to_vec(), Vec::new()],
        }
    }

    const EXE: &[u8] = b"MZ and the rest of a program";
    const APPIMAGE: &[u8] = b"\x7FELF\x02\x01\x01\0AI\x02 and the rest";

    #[test]
    fn a_package_with_a_game_gives_it_back() {
        let folder = folder("export");
        for (package, name) in [(EXE, "A game 2.exe"), (APPIMAGE, "A game 2.AppImage")] {
            let source = folder.join("package");
            std::fs::write(&source, package).unwrap();
            assert_eq!(read(&source).unwrap(), None, "a package without a game");
            let file = export(&source, &included(), &folder.join("out")).unwrap();
            assert_eq!(file.file_name().unwrap(), name);
            assert!(std::fs::read(&file).unwrap().starts_with(package));
            assert_eq!(read(&file).unwrap(), Some(included()));
        }
    }

    #[test]
    #[cfg(unix)]
    fn an_exported_file_can_be_started() {
        use std::os::unix::fs::PermissionsExt;
        let folder = folder("export-mode");
        std::fs::write(folder.join("package"), APPIMAGE).unwrap();
        let file = export(&folder.join("package"), &included(), &folder).unwrap();
        assert_eq!(
            std::fs::metadata(file).unwrap().permissions().mode() & 0o111,
            0o111
        );
    }

    #[test]
    fn an_exported_game_used_as_a_package_is_replaced() {
        let folder = folder("export-twice");
        std::fs::write(folder.join("package"), EXE).unwrap();
        let first = export(&folder.join("package"), &included(), &folder).unwrap();
        let mut other = included();
        other.sheet.name = "Other".into();
        other.cartridge.truncate(0x4000);
        let second = export(&first, &other, &folder).unwrap();
        assert_eq!(read(&second).unwrap(), Some(other.clone()));
        let direct = export(&folder.join("package"), &other, &folder.join("direct")).unwrap();
        assert_eq!(
            std::fs::read(second).unwrap(),
            std::fs::read(direct).unwrap()
        );
    }

    #[test]
    fn only_a_package_can_receive_a_game() {
        let folder = folder("export-wrong");
        // A plain Linux program is not a package: it would not start on another PC.
        for wrong in [&b""[..], b"text", b"\x7FELF\x02\x01\x01\0\0\0\0 program"] {
            std::fs::write(folder.join("package"), wrong).unwrap();
            assert!(export(&folder.join("package"), &included(), &folder).is_err());
        }
    }

    #[test]
    fn personal_facts_stay_on_the_pc() {
        let folder = folder("export-private");
        std::fs::write(folder.join("package"), EXE).unwrap();
        let mut game = included();
        game.sheet.played = 9_999;
        game.sheet.last = 1_798_416_000;
        game.sheet.favourite = true;
        game.sheet.notes = "for someone".into();
        game.settings.bios = Some("/home/someone/bios.bin".into());
        game.settings.saves = Some("/home/someone/saves".into());
        game.settings.exports = Some("/home/someone/games".into());
        game.settings.retroarch = Some("/home/someone/soft.slangp".into());
        let file = export(&folder.join("package"), &game, &folder).unwrap();
        assert_eq!(read(&file).unwrap(), Some(included()));
        let bytes = std::fs::read(&file).unwrap();
        assert!(!bytes.windows(7).any(|part| part == b"someone"));
    }

    #[test]
    fn a_damaged_game_is_refused_and_never_crashes() {
        let folder = folder("export-damaged");
        std::fs::write(folder.join("package"), EXE).unwrap();
        let mut game = included();
        game.cartridge.truncate(64);
        let file = export(&folder.join("package"), &game, &folder).unwrap();
        let good = std::fs::read(&file).unwrap();
        for place in EXE.len()..good.len() {
            let mut bytes = good.clone();
            bytes[place] ^= 0x41;
            std::fs::write(&file, &bytes).unwrap();
            assert!(!matches!(read(&file), Ok(Some(_))), "{place}");
        }
        // Lengths that lie, with a right mark.
        let mut bytes = good.clone();
        let end = bytes.len();
        bytes[end - END..end - 16].fill(0xFF);
        std::fs::write(&file, &bytes).unwrap();
        assert!(read(&file).is_err());
        std::fs::write(&file, MARK).unwrap();
        assert!(!matches!(read(&file), Ok(Some(_))));
    }

    #[test]
    fn an_appimage_is_found_behind_its_program() {
        let vars = |name: &str| {
            Some(PathBuf::from(match name {
                "APPIMAGE" => "/home/me/Cartshard.AppImage",
                "APPDIR" => "/tmp/.mount_x",
                _ => return None,
            }))
        };
        let own = |program: &str| own_file(Path::new(program), vars);
        assert_eq!(
            own("/tmp/.mount_x/usr/bin/player"),
            Path::new("/home/me/Cartshard.AppImage")
        );
        // Started from another AppImage, such as a terminal.
        assert_eq!(own("/usr/bin/player"), Path::new("/usr/bin/player"));
        assert_eq!(own_file(Path::new("/a"), |_| None), Path::new("/a"));
    }
}
