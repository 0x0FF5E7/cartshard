//! The cheats of one game, and their `.cscheat` file.
//!
//! A cheat keeps one or two bytes of the memory of the console at a value: `cartshard_core::keep` writes them before each frame. It
//! can only reach that memory. A file names the game by its hash, and is refused for any other: an address means nothing there.

use std::io;
use std::path::{Path, PathBuf};

use cartshard_files::toml::{self, Table, Value};

use crate::library::Hash;
use crate::saves::hex;

/// Far more than the cheats of one game need.
const LARGEST: u64 = 1 << 20;
const LONGEST_NAME: usize = 100;

/// Keeps one or two bytes of memory at a value.
#[derive(Clone, Debug, PartialEq)]
pub struct Cheat {
    pub name: String,
    pub address: u16,
    pub value: u16,
    /// In bytes: 1 or 2.
    pub size: usize,
    /// It comes from the file of someone else.
    pub imported: bool,
    /// Never written: a cheat is off each time the game opens.
    pub on: bool,
    /// It was turned on since the game was opened.
    pub tried: bool,
}

/// Why a file was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    OtherGame,
    /// Damaged, or in the format of another program.
    NotCheats,
}

/// The cheats of the game being played.
pub struct Cheats {
    path: PathBuf,
    game: Hash,
    /// The file exists but cannot be understood: it is not replaced.
    damaged: bool,
    pub list: Vec<Cheat>,
}

impl Cheat {
    /// What it writes: each address with its byte.
    pub fn bytes(&self) -> Vec<(u16, u8)> {
        let bytes = self.value.to_le_bytes();
        (self.address..).zip(bytes).take(self.size).collect()
    }

    fn read(table: &Table, ram: usize) -> Option<Self> {
        let known = ["name", "address", "value", "size", "imported"];
        if !table.values.iter().all(|(key, _)| known.contains(&&**key)) {
            return None;
        }
        let whole = |key| table.get(key).and_then(Value::whole);
        let name = table.get("name")?.text()?.trim();
        let clean = !name.is_empty() && !name.contains(char::is_control);
        let size = match table.get("size") {
            None => 1,
            Some(_) => whole("size").filter(|size| (1..=2).contains(size))? as usize,
        };
        let address = u16::try_from(whole("address")?).ok()?;
        let value = u16::try_from(whole("value")?).ok()?;
        let fits = usize::from(address) + size <= ram && (size == 2 || value <= 0xFF);
        (clean && name.chars().count() <= LONGEST_NAME && fits).then(|| Self {
            name: name.into(),
            address,
            value,
            size,
            imported: table.get("imported") == Some(&Value::Bool(true)),
            on: false,
            tried: false,
        })
    }

    fn table(&self) -> Table {
        let mut table = Table::new(&["cheat"]);
        table.item = true;
        table.values = vec![
            ("name".into(), Value::Text(self.name.clone())),
            ("address".into(), Value::Whole(self.address.into())),
            ("value".into(), Value::Whole(self.value.into())),
        ];
        if self.size == 2 {
            table.values.push(("size".into(), Value::Whole(2)));
        }
        if self.imported {
            table.values.push(("imported".into(), Value::Bool(true)));
        }
        table
    }
}

/// Reads cheats for this game only. One wrong value refuses the whole file.
fn read(text: &str, game: &Hash, ram: usize) -> Result<Vec<Cheat>, Refused> {
    let tables = toml::read(text).map_err(|_| Refused::NotCheats)?;
    let [first, head, cheats @ ..] = &tables[..] else {
        return Err(Refused::NotCheats);
    };
    let hash = head.get("hash").and_then(Value::text);
    let hash = hash.and_then(|hash| hash.strip_prefix("sha256:"));
    let hash = hash.filter(|hash| hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()));
    let alone = first.values.is_empty() && head.values.len() == 1;
    let (Some(hash), true, true, false) = (hash, alone, head.is(&["game"]), head.item) else {
        return Err(Refused::NotCheats);
    };
    if !hash.eq_ignore_ascii_case(&hex(game)) {
        return Err(Refused::OtherGame);
    }
    cheats
        .iter()
        .map(|table| {
            let cheat = table.item && table.is(&["cheat"]);
            cheat.then(|| Cheat::read(table, ram)).flatten()
        })
        .collect::<Option<_>>()
        .ok_or(Refused::NotCheats)
}

fn write(path: &Path, game: &Hash, cheats: &[Cheat]) -> io::Result<()> {
    let mut head = Table::new(&["game"]);
    let hash = format!("sha256:{}", hex(game));
    head.values = vec![("hash".into(), Value::Text(hash))];
    let mut tables = vec![head];
    tables.extend(cheats.iter().map(Cheat::table));
    cartshard_files::write(path, toml::write(&tables).as_bytes())
}

/// Writes cheats for someone else.
pub fn export(path: &Path, game: &Hash, cheats: &[Cheat]) -> io::Result<()> {
    let mut cheats = cheats.to_vec();
    for cheat in &mut cheats {
        cheat.imported = false;
    }
    write(path, game, &cheats)
}

/// The cheats of a file from someone else. Nothing is kept yet.
pub fn import(path: &Path, game: &Hash, ram: usize) -> Result<Vec<Cheat>, Refused> {
    let bytes = cartshard_files::read(path, LARGEST).map_err(|_| Refused::NotCheats)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| Refused::NotCheats)?;
    let mut cheats = read(text, game, ram)?;
    for cheat in &mut cheats {
        cheat.imported = true;
    }
    Ok(cheats)
}

impl Cheats {
    /// Without a file, or with a damaged one, the list is empty.
    pub fn open(data: &Path, game: &Hash, ram: usize) -> Self {
        let path = data.join("cheats").join(format!("{}.cscheat", hex(game)));
        let list = match cartshard_files::read(&path, LARGEST) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Some(Vec::new()),
            bytes => bytes
                .ok()
                .and_then(|bytes| read(std::str::from_utf8(&bytes).ok()?, game, ram).ok()),
        };
        Self {
            path,
            game: *game,
            damaged: list.is_none(),
            list: list.unwrap_or_default(),
        }
    }

    pub fn save(&self) -> io::Result<()> {
        if self.damaged {
            let path = self.path.display();
            return Err(io::Error::other(format!("{path}: not a file of cheats")));
        }
        write(&self.path, &self.game, &self.list)
    }

    /// Adds cheats after the others. One that does the same as another is left out.
    pub fn add(&mut self, cheats: Vec<Cheat>) {
        for mut cheat in cheats {
            let same = |other: &Cheat| other.bytes() == cheat.bytes();
            if self.list.iter().any(same) {
                continue;
            }
            // The number must not make the name too long to be read again.
            let short: String = cheat.name.chars().take(LONGEST_NAME - 8).collect();
            let free = std::iter::once(cheat.name.clone())
                .chain((2..).map(|number| format!("{short} {number}")))
                .find(|name| self.list.iter().all(|other| other.name != *name));
            cheat.name = free.unwrap_or_default();
            self.list.push(cheat);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::folder;

    const GAME: Hash = [0xAB; 32];
    const RAM: usize = 1024;

    fn cheat(name: &str, address: u16, value: u16, size: usize) -> Cheat {
        Cheat {
            name: name.into(),
            address,
            value,
            size,
            imported: false,
            on: false,
            tried: false,
        }
    }

    fn file(rest: &str) -> String {
        format!("[game]\nhash = \"sha256:{}\"\n{rest}", hex(&GAME))
    }

    const ONE: &str = "[[cheat]]\nname = \"Lives\"\naddress = 0x0123\nvalue = 3\n";

    #[test]
    fn the_file_of_the_specification_is_read() {
        let cheats = read(&file(ONE), &GAME, RAM).unwrap();
        assert_eq!(cheats, [cheat("Lives", 0x123, 3, 1)]);
        let two = ONE.replace("value = 3", "value = 0x1234\nsize = 2");
        let cheats = read(&file(&two), &GAME, RAM).unwrap();
        assert_eq!(cheats, [cheat("Lives", 0x123, 0x1234, 2)]);
        assert_eq!(cheats[0].bytes(), [(0x123, 0x34), (0x124, 0x12)]);
    }

    #[test]
    fn other_games_and_other_formats_are_refused() {
        assert_eq!(read(&file(ONE), &[1; 32], RAM), Err(Refused::OtherGame));
        for wrong in [
            String::new(),
            ONE.into(),
            "0123:03".into(),
            "cheats = 1\ncheat0_code = \"0123:03\"".into(),
            file("").replace("sha256:", "md5:"),
            file("").replace("ab\"", "a\""),
            file("[theme]\nname = \"x\"\n"),
            file(&ONE.replace("[[cheat]]", "[cheat]")),
            file(&ONE.replace("name = \"Lives\"\n", "")),
            file(&ONE.replace("Lives", " ")),
            file(&ONE.replace("Lives", &"x".repeat(101))),
            file(&ONE.replace("Lives", "a\\u0007b")),
            file(&ONE.replace("0x0123", "0x0400")),
            file(&ONE.replace("0x0123", "-1")),
            file(&ONE.replace("value = 3", "value = 256")),
            file(&ONE.replace("value = 3", "value = -1")),
            file(&ONE.replace("value = 3", "value = 3\nsize = 3")),
            file(&ONE.replace("value = 3", "value = 3\nunknown = 3")),
            file(&ONE.replace("0x0123", "0x03FF\nsize = 2")),
        ] {
            assert_eq!(read(&wrong, &GAME, RAM), Err(Refused::NotCheats), "{wrong}");
        }
    }

    #[test]
    fn a_changed_file_never_crashes() {
        let good = file(ONE);
        for place in 0..good.len() {
            for byte in *b" \"[9\n=" {
                let mut bytes = good.clone().into_bytes();
                bytes[place] = byte;
                let _ = read(&String::from_utf8(bytes).unwrap(), &GAME, RAM);
            }
            let _ = read(&good[..place], &GAME, RAM);
        }
    }

    #[test]
    fn cheats_come_back_turned_off() {
        let folder = folder("cheats");
        let mut cheats = Cheats::open(&folder, &GAME, RAM);
        assert!(cheats.list.is_empty());
        cheats.list.push(Cheat {
            on: true,
            tried: true,
            ..cheat("Lives \"3\"", 0x10, 0x0999, 2)
        });
        cheats.save().unwrap();
        let again = Cheats::open(&folder, &GAME, RAM);
        assert_eq!(again.list, [cheat("Lives \"3\"", 0x10, 0x0999, 2)]);
    }

    #[test]
    fn a_damaged_file_is_kept() {
        let folder = folder("cheats-damaged");
        let mut cheats = Cheats::open(&folder, &GAME, RAM);
        cheats.list.push(cheat("Lives", 0x10, 3, 1));
        cheats.save().unwrap();
        std::fs::write(&cheats.path, "my own notes").unwrap();
        let mut again = Cheats::open(&folder, &GAME, RAM);
        assert!(again.list.is_empty());
        again.list.push(cheat("Time", 0x20, 9, 1));
        assert!(again.save().is_err());
        assert_eq!(std::fs::read(&again.path).unwrap(), b"my own notes");
    }

    #[test]
    fn a_long_name_with_a_number_can_be_read_again() {
        let folder = folder("cheats-long");
        let mut cheats = Cheats::open(&folder, &GAME, RAM);
        let name = "é".repeat(LONGEST_NAME);
        cheats.add(vec![cheat(&name, 1, 1, 1), cheat(&name, 2, 1, 1)]);
        cheats.save().unwrap();
        assert_eq!(Cheats::open(&folder, &GAME, RAM).list, cheats.list);
        assert_eq!(cheats.list.len(), 2);
    }

    #[test]
    fn imported_cheats_are_marked_and_replace_nothing() {
        let folder = folder("cheats-import");
        let mut cheats = Cheats::open(&folder, &GAME, RAM);
        cheats.list = vec![cheat("Lives", 0x10, 3, 1), cheat("Time", 0x20, 9, 1)];
        cheats.list[0].on = true;
        let shared = folder.join("shared.cscheat");
        let theirs = [
            cheat("Lives", 0x10, 5, 1),
            cheat("Clock", 0x20, 9, 1),
            cheat("Speed", 0x30, 1, 1),
        ];
        export(&shared, &GAME, &theirs).unwrap();
        let text = std::fs::read_to_string(&shared).unwrap();
        assert!(!text.contains("imported"));

        let found = import(&shared, &GAME, RAM).unwrap();
        assert!(found.iter().all(|cheat| cheat.imported && !cheat.on));
        cheats.add(found);
        let names: Vec<_> = cheats.list.iter().map(|cheat| &*cheat.name).collect();
        assert_eq!(names, ["Lives", "Time", "Lives 2", "Speed"]);
        assert_eq!((cheats.list[0].value, cheats.list[0].on), (3, true));
        assert_eq!((cheats.list[2].value, cheats.list[2].imported), (5, true));
        cheats.save().unwrap();
        assert!(Cheats::open(&folder, &GAME, RAM).list[2].imported);
    }
}
