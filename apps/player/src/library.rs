//! The games of the user: where they are, and what is known about them.
//!
//! A game is the SHA-256 of its content, never the name of its file. So it keeps its sheet, its saves and its settings when the
//! file moves or changes its name, and two copies are one game. The files of the user are only read: Cartshard never moves,
//! changes or deletes them.

use std::io;
use std::path::{Path, PathBuf};

use cartshard_core::{ConsoleKind, sha256};
use cartshard_files::png::{self, Picture};
use cartshard_files::toml::{self, Table, Value};
use cartshard_files::zip;

use crate::bindings::Layouts;
use crate::saves::hex;
use crate::settings::Layer;

/// SHA-256 of a cartridge.
pub type Hash = [u8; 32];

/// What the user wrote about a game, and how it was played.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub year: String,
    pub genre: String,
    pub favourite: bool,
    /// In seconds.
    pub played: u64,
    /// Start of the last session, in seconds since 1970. 0 when it was never played.
    pub last: u64,
    pub status: Status,
    /// The names of the lists of the user that hold this game.
    pub collections: Vec<String>,
    pub notes: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Unknown,
    /// Played for a while without a problem.
    Works,
    /// The machine met something that it does not know.
    Stops,
}

/// Everything kept for one game, in one file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameFile {
    pub sheet: Sheet,
    pub settings: Layer,
    pub controls: Layouts,
}

/// A file, or a file inside a ZIP.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub path: PathBuf,
    pub inside: Option<String>,
}

impl Place {
    pub fn text(&self) -> String {
        let path = self.path.display();
        match &self.inside {
            Some(inside) => format!("{path} : {inside}"),
            None => path.to_string(),
        }
    }
}

/// What a look at every file of the library found.
#[derive(Debug, Default)]
pub struct Report {
    /// Games with several good files.
    pub copies: Vec<(String, Vec<String>)>,
    pub lost: Vec<Lost>,
}

/// A file that no longer holds its game.
#[derive(Debug)]
pub struct Lost {
    pub game: String,
    pub place: String,
    pub trouble: Trouble,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Missing,
    /// It holds something else now.
    Changed,
    Damaged,
}

pub struct Game {
    pub hash: Hash,
    /// In the list of the consoles.
    pub console: usize,
    pub places: Vec<Place>,
    pub sheet: Sheet,
}

/// The two pictures of a game sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    Picture,
    /// Drawn around the picture of the game.
    Bezel,
}

impl Art {
    pub const ALL: [Self; 2] = [Self::Picture, Self::Bezel];

    pub fn path(self, data: &Path, hash: &Hash) -> PathBuf {
        let end = match self {
            Self::Picture => "picture",
            Self::Bezel => "bezel",
        };
        data.join("games").join(format!("{}-{end}.png", hex(hash)))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Favourites,
    Recent,
    Unplayed,
    Works,
    Stops,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Name,
    LastPlayed,
    PlayTime,
}

pub struct Library {
    data: PathBuf,
    consoles: &'static [ConsoleKind],
    pub games: Vec<Game>,
    /// The only game, when it comes with the program, and the pictures of its sheet.
    included: Option<(Vec<u8>, [Vec<u8>; 2])>,
}

/// What an addition found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Added {
    /// Games that were not in the library.
    pub new: usize,
    /// Every game found, the known ones too.
    pub found: Vec<Hash>,
    /// Files that could not be read.
    pub damaged: Vec<String>,
}

/// A ZIP larger than this is not a set of games for these consoles.
const LARGEST_ZIP: u64 = 256 << 20;
/// The file of a picture.
const LARGEST_ART: u64 = 16 << 20;
/// Folders inside folders.
const DEEPEST: u8 = 8;

/// A cartridge of a ZIP.
fn read_inside(bytes: &[u8], inside: &str, largest: usize) -> io::Result<Vec<u8>> {
    let entries = zip::entries(bytes).map_err(io::Error::other)?;
    let entry = entries
        .iter()
        .find(|entry| entry.name == inside && entry.size <= largest)
        .ok_or(io::ErrorKind::NotFound)?;
    zip::read(bytes, entry).map_err(io::Error::other)
}

/// The name of a game from the name of its file.
fn clean_name(file: &str) -> String {
    let file = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let end = stem.find(['(', '[']).unwrap_or(stem.len());
    let name = stem[..end].replace('_', " ");
    let name = name.trim();
    if name.is_empty() { stem } else { name }.to_owned()
}

/// The name of a game, without the characters that a system refuses in a file name.
pub fn file_name(game: &str) -> String {
    let name: String = game
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() { "Game".into() } else { name }
}

pub fn read_hash(text: &str) -> Option<Hash> {
    let mut hash = [0; 32];
    if text.len() != 64 || !text.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    for (i, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(hash)
}

const STATUS: [(Status, &str); 2] = [(Status::Works, "works"), (Status::Stops, "stops")];

impl Sheet {
    pub fn read(table: &Table) -> Self {
        let text = |key| {
            let text = table.get(key).and_then(Value::text);
            text.unwrap_or_default().to_owned()
        };
        let whole = |key| {
            let value = table.get(key).and_then(Value::whole);
            value.map_or(0, |value| value.max(0) as u64)
        };
        let status = text("status");
        Self {
            name: text("name"),
            year: text("year"),
            genre: text("genre"),
            favourite: table.get("favourite") == Some(&Value::Bool(true)),
            played: whole("played"),
            last: whole("last"),
            status: STATUS
                .iter()
                .find(|(_, name)| *name == status)
                .map_or(Status::Unknown, |(status, _)| *status),
            notes: text("notes"),
            collections: table
                .get("collections")
                .map(|names| names.list().iter().filter_map(Value::text))
                .into_iter()
                .flatten()
                .map(str::to_owned)
                .collect(),
        }
    }

    pub fn table(&self) -> Table {
        let mut table = Table::new(&["game"]);
        for (key, text) in [
            ("name", &self.name),
            ("year", &self.year),
            ("genre", &self.genre),
        ] {
            table.values.push((key.into(), Value::Text(text.clone())));
        }
        for (key, value) in [("played", self.played), ("last", self.last)] {
            table.values.push((key.into(), Value::Whole(value as i64)));
        }
        table
            .values
            .push(("favourite".into(), Value::Bool(self.favourite)));
        if let Some((_, name)) = STATUS.iter().find(|(status, _)| *status == self.status) {
            table
                .values
                .push(("status".into(), Value::Text((*name).into())));
        }
        if !self.notes.is_empty() {
            table
                .values
                .push(("notes".into(), Value::Text(self.notes.clone())));
        }
        if !self.collections.is_empty() {
            let names = self.collections.iter().cloned().map(Value::Text);
            table
                .values
                .push(("collections".into(), Value::List(names.collect())));
        }
        table
    }
}

/// Reads a settings file. A missing or damaged one counts as empty.
pub fn read_tables(path: &Path) -> Vec<Table> {
    cartshard_files::read(path, 16 << 20)
        .ok()
        .and_then(|bytes| toml::read(std::str::from_utf8(&bytes).ok()?).ok())
        .unwrap_or_default()
}

impl GameFile {
    fn path(data: &Path, hash: &Hash) -> PathBuf {
        data.join("games").join(format!("{}.toml", hex(hash)))
    }

    pub fn read(data: &Path, hash: &Hash) -> Self {
        let tables = read_tables(&Self::path(data, hash));
        Self {
            sheet: tables
                .iter()
                .find(|table| table.is(&["game"]))
                .map(Sheet::read)
                .unwrap_or_default(),
            settings: Layer::from_tables(&tables),
            controls: Layouts::from_tables(&tables),
        }
    }

    pub fn write(&self, data: &Path, hash: &Hash) -> io::Result<()> {
        let mut tables = vec![self.sheet.table(), self.settings.table()];
        tables.extend(self.controls.tables());
        cartshard_files::write(&Self::path(data, hash), toml::write(&tables).as_bytes())
    }
}

impl Library {
    pub fn open(data: &Path, consoles: &'static [ConsoleKind]) -> Self {
        let mut library = Self {
            data: data.to_owned(),
            consoles,
            games: Vec::new(),
            included: None,
        };
        for table in read_tables(&data.join("library.toml")) {
            let text = |key| table.get(key).and_then(Value::text);
            let console = consoles
                .iter()
                .position(|console| text("console") == Some(console.info.name));
            if let (Some(hash), Some(console), Some(path)) =
                (text("hash").and_then(read_hash), console, text("path"))
            {
                let place = Place {
                    path: path.into(),
                    inside: text("inside").map(str::to_owned),
                };
                library.insert(hash, console, place, "");
            }
        }
        library
    }

    /// Only the game that comes with the program. `None` when no console recognises it.
    pub fn alone(
        data: &Path,
        consoles: &'static [ConsoleKind],
        cartridge: Vec<u8>,
        sheet: Sheet,
        art: [Vec<u8>; 2],
    ) -> Option<Self> {
        let hash = sha256(&cartridge);
        let known = GameFile::read(data, &hash).sheet;
        let game = Game {
            hash,
            console: consoles
                .iter()
                .position(|console| (console.recognises)(&cartridge))?,
            places: Vec::new(),
            sheet: if known.name.is_empty() { sheet } else { known },
        };
        Some(Self {
            data: data.to_owned(),
            consoles,
            games: vec![game],
            included: Some((cartridge, art)),
        })
    }

    /// Paths that are not text are not kept: the settings files cannot hold them.
    pub fn save(&self) -> io::Result<()> {
        let mut tables = Vec::new();
        for game in &self.games {
            for place in &game.places {
                let Some(path) = place.path.to_str() else {
                    continue;
                };
                let mut table = Table::new(&["file"]);
                table.item = true;
                let console = self.consoles[game.console].info.name;
                for (key, text) in [
                    ("hash", &*hex(&game.hash)),
                    ("console", console),
                    ("path", path),
                ] {
                    table.values.push((key.into(), Value::Text(text.into())));
                }
                if let Some(inside) = &place.inside {
                    table
                        .values
                        .push(("inside".into(), Value::Text(inside.clone())));
                }
                tables.push(table);
            }
        }
        cartshard_files::write(
            &self.data.join("library.toml"),
            toml::write(&tables).as_bytes(),
        )
    }

    pub fn find(&self, hash: &Hash) -> Option<&Game> {
        self.games.iter().find(|game| game.hash == *hash)
    }

    /// Adds a file, a ZIP, or everything in a folder.
    pub fn add(&mut self, path: &Path) -> Added {
        let mut added = Added::default();
        // A relative path would be lost at the next start.
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        self.search(&path, 0, &mut added);
        added
    }

    fn search(&mut self, path: &Path, depth: u8, added: &mut Added) {
        if path.is_dir() {
            let Ok(entries) = std::fs::read_dir(path) else {
                added.damaged.push(path.display().to_string());
                return;
            };
            let mut paths: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
            paths.sort();
            for path in paths {
                if depth < DEEPEST {
                    self.search(&path, depth + 1, added);
                }
            }
            return;
        }
        let largest = self.largest_cartridge();
        let is_zip = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"));
        let limit = if is_zip { LARGEST_ZIP } else { largest as u64 };
        let bytes = match cartshard_files::read(path, limit) {
            Ok(bytes) => bytes,
            // Too large to be a game: another kind of file.
            Err(error) if error.kind() == io::ErrorKind::FileTooLarge => return,
            Err(_) => {
                added.damaged.push(path.display().to_string());
                return;
            }
        };
        let place = |inside: Option<String>| Place {
            path: path.to_owned(),
            inside,
        };
        if !is_zip {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            self.recognise(&bytes, place(None), &name, added);
            return;
        }
        let Ok(entries) = zip::entries(&bytes) else {
            added.damaged.push(path.display().to_string());
            return;
        };
        for entry in entries.iter().filter(|entry| entry.size <= largest) {
            match zip::read(&bytes, entry) {
                Ok(content) => {
                    self.recognise(
                        &content,
                        place(Some(entry.name.clone())),
                        &entry.name,
                        added,
                    );
                }
                Err(_) => added.damaged.push(place(Some(entry.name.clone())).text()),
            }
        }
    }

    fn largest_cartridge(&self) -> usize {
        let sizes = self
            .consoles
            .iter()
            .map(|console| console.largest_cartridge);
        sizes.max().unwrap_or(0)
    }

    fn recognise(&mut self, bytes: &[u8], place: Place, file: &str, added: &mut Added) {
        let console = self
            .consoles
            .iter()
            .position(|console| (console.recognises)(bytes));
        if let Some(console) = console {
            let hash = sha256(bytes);
            added.new += usize::from(self.insert(hash, console, place, file));
            if !added.found.contains(&hash) {
                added.found.push(hash);
            }
        }
    }

    /// `true` when the game is new.
    fn insert(&mut self, hash: Hash, console: usize, place: Place, file: &str) -> bool {
        if let Some(game) = self.games.iter_mut().find(|game| game.hash == hash) {
            if !game.places.contains(&place) {
                game.places.push(place);
            }
            return false;
        }
        let mut sheet = GameFile::read(&self.data, &hash).sheet;
        if sheet.name.is_empty() {
            let known = place.inside.clone().unwrap_or_else(|| {
                let name = place.path.file_name().unwrap_or_default();
                name.to_string_lossy().into_owned()
            });
            sheet.name = clean_name(if file.is_empty() { &known } else { file });
        }
        self.games.push(Game {
            hash,
            console,
            places: vec![place],
            sheet,
        });
        true
    }

    /// The content of a game, from the first of its files that still holds it.
    pub fn read(&self, hash: &Hash) -> io::Result<Vec<u8>> {
        let game = self
            .find(hash)
            .ok_or_else(|| io::Error::other("this game is not in the library"))?;
        if let Some((cartridge, _)) = &self.included {
            return Ok(cartridge.clone());
        }
        let mut problem = io::Error::other("this game has no file");
        for place in &game.places {
            match self.read_place(place) {
                Ok(bytes) if sha256(&bytes) == *hash => return Ok(bytes),
                Ok(_) => {
                    let text = format!(
                        "{}: this file holds something else now",
                        place.path.display()
                    );
                    problem = io::Error::other(text);
                }
                Err(error) => problem = error,
            }
        }
        Err(problem)
    }

    fn read_place(&self, place: &Place) -> io::Result<Vec<u8>> {
        let largest = self.largest_cartridge();
        let Some(inside) = &place.inside else {
            return cartshard_files::read(&place.path, largest as u64);
        };
        let zip = cartshard_files::read(&place.path, LARGEST_ZIP)?;
        read_inside(&zip, inside, largest).map_err(|error| {
            io::Error::other(format!("{}: {inside}: {error}", place.path.display()))
        })
    }

    /// Reads every file again: which games have copies, and which files are lost.
    pub fn check(&self) -> Report {
        let mut report = Report::default();
        // Games of the same ZIP follow each other, so it is read once.
        let mut last: Option<(&Path, io::Result<Vec<u8>>)> = None;
        let mut good: Vec<Vec<String>> = vec![Vec::new(); self.games.len()];
        let mut places: Vec<(&Place, usize)> = (0..)
            .zip(&self.games)
            .flat_map(|(number, game)| game.places.iter().map(move |place| (place, number)))
            .collect();
        places.sort_by_key(|(place, _)| &place.path);
        for (place, number) in places {
            let content = match &place.inside {
                None => self.read_place(place),
                Some(inside) => {
                    if last.as_ref().is_none_or(|(path, _)| *path != place.path) {
                        let zip = cartshard_files::read(&place.path, LARGEST_ZIP);
                        last = Some((&place.path, zip));
                    }
                    match &last {
                        Some((_, Ok(zip))) => read_inside(zip, inside, self.largest_cartridge()),
                        Some((_, Err(error))) => Err(error.kind().into()),
                        None => continue,
                    }
                }
            };
            let game = &self.games[number];
            let trouble = match content {
                Ok(bytes) if sha256(&bytes) == game.hash => {
                    good[number].push(place.text());
                    continue;
                }
                Ok(_) => Trouble::Changed,
                Err(error) if error.kind() == io::ErrorKind::NotFound => Trouble::Missing,
                Err(_) => Trouble::Damaged,
            };
            report.lost.push(Lost {
                game: game.sheet.name.clone(),
                place: place.text(),
                trouble,
            });
        }
        for (game, places) in self.games.iter().zip(good) {
            if places.len() > 1 {
                report.copies.push((game.sheet.name.clone(), places));
            }
        }
        report
    }

    /// The file of a picture of the sheet. Empty without one.
    pub fn art_file(&self, hash: &Hash, art: Art) -> Vec<u8> {
        if let Some((_, art_files)) = &self.included {
            return art_files[art as usize].clone();
        }
        cartshard_files::read(&art.path(&self.data, hash), LARGEST_ART).unwrap_or_default()
    }

    pub fn art(&self, hash: &Hash, art: Art) -> Option<Picture> {
        png::read(&self.art_file(hash, art)).ok()
    }

    /// Copies a picture to the sheet, so the file of the user can move. `None` removes it.
    pub fn set_art(&self, hash: &Hash, art: Art, file: Option<&Path>) -> io::Result<()> {
        let path = art.path(&self.data, hash);
        let Some(file) = file else {
            return match std::fs::remove_file(path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            };
        };
        let bytes = cartshard_files::read(file, LARGEST_ART)?;
        png::read(&bytes).map_err(io::Error::other)?;
        cartshard_files::write(&path, &bytes)
    }

    /// Changes what is kept for a game, and writes it.
    pub fn change(&mut self, hash: &Hash, change: impl FnOnce(&mut GameFile)) -> io::Result<()> {
        let mut file = GameFile::read(&self.data, hash);
        if let Some(game) = self.find(hash) {
            file.sheet = game.sheet.clone();
        }
        change(&mut file);
        file.write(&self.data, hash)?;
        if let Some(game) = self.games.iter_mut().find(|game| game.hash == *hash) {
            game.sheet = file.sheet;
        }
        Ok(())
    }

    /// How many choices this game has of its own, controls included.
    pub fn own_settings(&self, hash: &Hash) -> usize {
        let file = GameFile::read(&self.data, hash);
        let settings = &file.settings;
        let controls = file.controls.devices.len() + usize::from(file.controls.once.is_some());
        settings.options.len() + settings.themes.len() + controls
    }

    /// The collections that hold at least one game.
    pub fn collections(&self) -> Vec<String> {
        let games = self.games.iter();
        let mut names: Vec<String> = games
            .flat_map(|game| game.sheet.collections.iter().cloned())
            .collect();
        names.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
        names.dedup();
        names
    }

    /// Puts a game in a collection, or takes it out. An empty name changes nothing.
    pub fn collect(&mut self, hash: &Hash, name: &str, inside: bool) -> io::Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Ok(());
        }
        self.change(hash, |file| {
            file.sheet.collections.retain(|other| other != name);
            if inside {
                file.sheet.collections.push(name.to_owned());
            }
        })
    }

    /// Takes a game out of the list. Its file, its saves and its sheet stay.
    pub fn remove(&mut self, hash: &Hash) {
        self.games.retain(|game| game.hash != *hash);
    }

    /// The games to show. `text` is searched in the name, the genre and the year.
    pub fn list(
        &self,
        text: &str,
        filter: Filter,
        collection: Option<&str>,
        order: Order,
    ) -> Vec<&Game> {
        let text = text.trim().to_lowercase();
        let mut games: Vec<&Game> = self
            .games
            .iter()
            .filter(|game| {
                let sheet = &game.sheet;
                let found = [&sheet.name, &sheet.genre, &sheet.year]
                    .iter()
                    .any(|field| field.to_lowercase().contains(&text));
                let inside = |name: &str| sheet.collections.iter().any(|other| other == name);
                found
                    && collection.is_none_or(inside)
                    && match filter {
                        Filter::All => true,
                        Filter::Favourites => sheet.favourite,
                        Filter::Recent => sheet.last > 0,
                        Filter::Unplayed => sheet.last == 0,
                        Filter::Works => sheet.status == Status::Works,
                        Filter::Stops => sheet.status == Status::Stops,
                    }
            })
            .collect();
        games.sort_by_cached_key(|game| game.sheet.name.to_lowercase());
        match order {
            Order::Name => {}
            Order::LastPlayed => games.sort_by_key(|game| std::cmp::Reverse(game.sheet.last)),
            Order::PlayTime => games.sort_by_key(|game| std::cmp::Reverse(game.sheet.played)),
        }
        games
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, folder};
    use cartshard_gamate::{CONSOLE, LANTERN_RUN};

    fn library(folder: &Path) -> Library {
        Library::open(&folder.join("data"), &[CONSOLE])
    }

    /// A folder with a game, a copy of it, another game and other files.
    fn games(name: &str) -> Folder {
        let folder = folder(name);
        let games = folder.join("games");
        std::fs::create_dir_all(games.join("more")).unwrap();
        std::fs::write(games.join("Lantern_Run (World) [!].bin"), LANTERN_RUN).unwrap();
        std::fs::write(games.join("copy.bin"), LANTERN_RUN).unwrap();
        let mut other = LANTERN_RUN.to_vec();
        other[0x7FFF] ^= 1;
        std::fs::write(games.join("more/Other game.gam"), other).unwrap();
        std::fs::write(games.join("notes.txt"), "text").unwrap();
        std::fs::write(games.join("broken.zip"), "PK").unwrap();
        folder
    }

    #[test]
    fn a_folder_is_searched_and_each_game_appears_once() {
        let folder = games("library");
        let mut library = library(&folder);
        let added = library.add(&folder.join("games"));
        assert_eq!(added.new, 2);
        let broken = folder.join("games/broken.zip").display().to_string();
        assert_eq!(added.damaged, [broken]);
        let names: Vec<_> = library
            .games
            .iter()
            .map(|g| g.sheet.name.as_str())
            .collect();
        assert!(names.contains(&"Other game"), "{names:?}");
        assert_eq!(library.find(&sha256(LANTERN_RUN)).unwrap().places.len(), 2);

        // Again, after a new start.
        library.save().unwrap();
        let mut library = self::library(&folder);
        assert_eq!(library.games.len(), 2);
        assert_eq!(library.add(&folder.join("games")).new, 0);
        assert_eq!(library.find(&sha256(LANTERN_RUN)).unwrap().places.len(), 2);
    }

    #[test]
    fn a_renamed_file_is_the_same_game() {
        let folder = games("renamed");
        let mut library = library(&folder);
        let file = folder.join("games/copy.bin");
        library.add(&file);
        library
            .change(&sha256(LANTERN_RUN), |file| {
                file.sheet.name = "My game".into()
            })
            .unwrap();
        let renamed = folder.join("games/else.bin");
        std::fs::rename(&file, &renamed).unwrap();
        assert!(
            library.read(&sha256(LANTERN_RUN)).is_err(),
            "the file is no longer there"
        );
        let added = library.add(&renamed);
        assert_eq!(
            added,
            Added {
                new: 0,
                found: vec![sha256(LANTERN_RUN)],
                damaged: Vec::new()
            }
        );
        assert_eq!(library.games[0].sheet.name, "My game");
        assert_eq!(library.read(&sha256(LANTERN_RUN)).unwrap(), LANTERN_RUN);
    }

    #[test]
    fn copies_and_lost_files_are_reported_and_never_deleted() {
        let folder = games("report");
        let mut library = library(&folder);
        library.add(&folder.join("games"));
        let report = library.check();
        let [(name, copies)] = &report.copies[..] else {
            panic!("{report:?}");
        };
        assert_eq!((name.as_str(), copies.len()), ("Lantern Run", 2));
        assert!(report.lost.is_empty(), "{report:?}");

        let copy = folder.join("games/copy.bin");
        std::fs::write(&copy, vec![0; 0x8000]).unwrap();
        std::fs::remove_file(folder.join("games/more/Other game.gam")).unwrap();
        let report = library.check();
        let troubles: Vec<_> = report
            .lost
            .iter()
            .map(|lost| (lost.game.as_str(), lost.trouble))
            .collect();
        assert_eq!(
            troubles,
            [
                ("Lantern Run", Trouble::Changed),
                ("Other game", Trouble::Missing)
            ]
        );
        assert!(report.copies.is_empty(), "only one good file is left");
        assert_eq!(library.games.len(), 2);
        assert!(copy.exists());
    }

    #[test]
    fn a_game_whose_file_changed_is_not_started() {
        let folder = games("changed");
        let mut library = library(&folder);
        let file = folder.join("games/copy.bin");
        library.add(&file);
        std::fs::write(&file, vec![0; 0x8000]).unwrap();
        assert!(library.read(&sha256(LANTERN_RUN)).is_err());
    }

    #[test]
    fn names_are_cleaned() {
        for (file, name) in [
            ("Lantern_Run (World) [!].bin", "Lantern Run"),
            ("a.b.bin", "a.b"),
            ("(1990).bin", "(1990)"),
            ("Folder/In zip (EU).bin", "In zip"),
        ] {
            assert_eq!(clean_name(file), name);
        }
    }

    #[test]
    fn games_are_searched_filtered_and_sorted() {
        let folder = folder("search");
        let mut library = library(&folder);
        let game = |n: u8, name: &str, genre: &str, played, last, favourite| Game {
            hash: [n; 32],
            console: 0,
            places: Vec::new(),
            sheet: Sheet {
                name: name.into(),
                genre: genre.into(),
                year: format!("199{n}"),
                played,
                last,
                favourite,
                ..Sheet::default()
            },
        };
        library.games = vec![
            game(1, "éclair", "Action", 50, 100, false),
            game(2, "Brick", "Puzzle", 90, 50, true),
            game(3, "arrow", "action", 0, 0, false),
        ];
        let list = |text: &str, filter, order| -> Vec<u8> {
            library
                .list(text, filter, None, order)
                .iter()
                .map(|game| game.hash[0])
                .collect()
        };
        assert_eq!(list("", Filter::All, Order::Name), [3, 2, 1]);
        assert_eq!(list("", Filter::All, Order::LastPlayed), [1, 2, 3]);
        assert_eq!(list("", Filter::All, Order::PlayTime), [2, 1, 3]);
        assert_eq!(list("ACTION", Filter::All, Order::Name), [3, 1]);
        assert_eq!(list("1992", Filter::All, Order::Name), [2]);
        assert_eq!(list("", Filter::Favourites, Order::Name), [2]);
        assert_eq!(list("", Filter::Unplayed, Order::Name), [3]);
        assert_eq!(list("", Filter::Recent, Order::Name), [2, 1]);
    }

    #[test]
    fn a_collection_exists_while_a_game_is_in_it() {
        let folder = games("collections");
        let mut library = library(&folder);
        library.add(&folder.join("games"));
        let hash = sha256(LANTERN_RUN);
        let other = library.games.iter().find(|game| game.hash != hash);
        let other = other.unwrap().hash;
        assert!(library.collections().is_empty());

        library.collect(&hash, " puzzles ", true).unwrap();
        library.collect(&hash, "Best", true).unwrap();
        library.collect(&hash, "Best", true).unwrap();
        library.collect(&other, "Best", true).unwrap();
        library.collect(&other, "  ", true).unwrap();
        assert_eq!(library.collections(), ["Best", "puzzles"]);
        let count =
            |library: &Library, name| library.list("", Filter::All, Some(name), Order::Name).len();
        assert_eq!(
            (count(&library, "Best"), count(&library, "puzzles")),
            (2, 1)
        );

        library.save().unwrap();
        let mut library = self::library(&folder);
        assert_eq!(library.collections(), ["Best", "puzzles"], "kept");
        library.collect(&hash, "puzzles", false).unwrap();
        assert_eq!(library.collections(), ["Best"]);
    }

    #[test]
    fn everything_about_a_game_is_kept_in_its_file() {
        let folder = folder("game-file");
        let mut file = GameFile {
            sheet: Sheet {
                name: "A \"name\"".into(),
                year: "1991".into(),
                genre: "Puzzle".into(),
                favourite: true,
                played: 3600,
                last: 1_798_416_000,
                status: Status::Works,
                notes: "Door: \"1984\"\nThen left".into(),
                collections: vec!["To \"finish\"".into(), "Été".into()],
            },
            ..GameFile::default()
        };
        file.settings.set(crate::settings::Opt::Grid, 0);
        file.controls
            .devices
            .insert("Pad 1".into(), Default::default());
        file.write(&folder, &[9; 32]).unwrap();
        assert_eq!(GameFile::read(&folder, &[9; 32]), file);
        assert_eq!(GameFile::read(&folder, &[8; 32]), GameFile::default());
    }

    #[test]
    fn a_picture_is_copied_shown_and_removed() {
        let folder = folder("art");
        let mut library = Library::open(&folder, &[CONSOLE]);
        std::fs::write(folder.join("game.bin"), LANTERN_RUN).unwrap();
        let hash = library.add(&folder.join("game.bin")).found[0];
        assert_eq!(library.art(&hash, Art::Picture), None);

        let file = folder.join("cover.png");
        std::fs::write(
            &file,
            cartshard_files::png::write(2, 1, &[9, 8, 7, 0, 6, 5, 4, 0]),
        )
        .unwrap();
        library.set_art(&hash, Art::Picture, Some(&file)).unwrap();
        std::fs::remove_file(&file).unwrap();
        let library_again = Library::open(&folder, &[CONSOLE]);
        let shown = library_again.art(&hash, Art::Picture).unwrap();
        assert_eq!(
            (shown.width, shown.pixels),
            (2, vec![9, 8, 7, 255, 6, 5, 4, 255])
        );
        assert_eq!(
            library.art(&hash, Art::Bezel),
            None,
            "each has its own file"
        );

        std::fs::write(&file, b"not a picture").unwrap();
        assert!(library.set_art(&hash, Art::Picture, Some(&file)).is_err());
        assert!(
            library.art(&hash, Art::Picture).is_some(),
            "the old one stays"
        );
        library.set_art(&hash, Art::Picture, None).unwrap();
        assert_eq!(library.art(&hash, Art::Picture), None);
    }
}
