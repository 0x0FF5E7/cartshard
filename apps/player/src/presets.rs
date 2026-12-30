//! Presets: the look of the picture under a name, for one game, for all, or for someone else.
//!
//! A preset holds every option of the look, even those at their default: it must look the same for someone with other settings.

use std::io;
use std::path::{Path, PathBuf};

use cartshard_files::toml::{self, Table, Value};

use crate::settings::{Layer, Opt, Part, Settings};
use crate::themes::{MORE_THEMES, Theme, Themes};

/// A preset has no data of a game, and nothing that belongs to the PC.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    /// Every option of the look, and the names of the themes.
    pub settings: Layer,
    /// The colours of these themes.
    themes: Vec<Theme>,
}

impl Preset {
    fn new(name: &str, settings: &Settings, themes: &Themes) -> Self {
        let mut layer = Layer::default();
        for &opt in Opt::ALL.iter().filter(|opt| opt.is_look()) {
            layer.set(opt, settings.get(opt));
        }
        let mut used = Vec::new();
        for part in Part::ALL {
            let theme = settings.theme(part).and_then(|name| themes.known(name));
            let name = theme.as_ref().map(|theme| theme.name.clone());
            layer.themes.insert(part, name.unwrap_or_default());
            used.extend(theme);
        }
        Self {
            name: name.into(),
            settings: layer,
            themes: used,
        }
    }

    fn read(text: &str) -> Option<Self> {
        let tables = toml::read(text).ok()?;
        let table = tables.iter().find(|table| table.is(&["preset"]))?;
        let name = table.get("name")?.text()?.trim().to_owned();
        let mut settings = Layer::from_tables(&tables);
        settings.options.retain(|opt, _| opt.is_look());
        settings.bios = None;
        let themes = tables.iter().filter(|table| table.is(&[MORE_THEMES]));
        (!name.is_empty()).then_some(Self {
            name,
            settings,
            themes: themes.filter_map(Theme::from_table).collect(),
        })
    }

    fn write(&self) -> String {
        let mut table = Table::new(&["preset"]);
        let name = Value::Text(self.name.clone());
        table.values.push(("name".into(), name));
        let mut tables = vec![table, self.settings.table()];
        tables.extend(self.themes.iter().map(|theme| Table {
            path: vec![MORE_THEMES.into()],
            item: true,
            ..theme.table()
        }));
        toml::write(&tables)
    }

    /// Gives this look to one level of the settings. Its themes are added to those of the user when they are new.
    pub fn apply(&self, layer: &mut Layer, themes: &mut Themes) -> io::Result<()> {
        for &opt in Opt::ALL.iter().filter(|opt| opt.is_look()) {
            let value = self.settings.options.get(&opt);
            layer.set(opt, value.copied().unwrap_or(opt.spec().default));
        }
        for part in Part::ALL {
            let name = self.settings.themes.get(&part).cloned().unwrap_or_default();
            let theme = self.themes.iter().find(|theme| theme.name == name);
            let name = theme.map_or(Ok(name), |theme| themes.adopt(theme))?;
            layer.themes.insert(part, name);
        }
        Ok(())
    }
}

/// The presets of the user, one file each.
pub struct Presets {
    folder: PathBuf,
    pub list: Vec<Preset>,
}

fn read(path: &Path) -> Option<Preset> {
    let bytes = cartshard_files::read(path, 1 << 16).ok()?;
    Preset::read(std::str::from_utf8(&bytes).ok()?)
}

impl Presets {
    pub fn open(data: &Path) -> Self {
        let folder = data.join("presets");
        let files = std::fs::read_dir(&folder).into_iter().flatten().flatten();
        let mut list: Vec<_> = files.filter_map(|file| read(&file.path())).collect();
        list.sort_by(|a, b| a.name.cmp(&b.name));
        list.dedup_by(|a, b| a.name == b.name);
        Self { folder, list }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Keeps the present look. Replaces the preset with the same name.
    pub fn save(&mut self, name: &str, settings: &Settings, themes: &Themes) -> io::Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(io::Error::other("a preset needs a name"));
        }
        self.keep(Preset::new(name, settings, themes))
    }

    fn keep(&mut self, preset: Preset) -> io::Result<()> {
        let path = crate::themes::path(&self.folder, &preset.name);
        cartshard_files::write(&path, preset.write().as_bytes())?;
        self.list.retain(|other| other.name != preset.name);
        self.list.push(preset);
        self.list.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(())
    }

    /// Adds a preset from a file, and gives its name here.
    pub fn import(&mut self, file: &Path) -> io::Result<String> {
        let wrong = || io::Error::other(format!("{}: not a preset", file.display()));
        let mut preset = read(file).ok_or_else(wrong)?;
        let first = preset.name.clone();
        let mut number = 2;
        while self.list.iter().any(|other| other.name == preset.name) {
            preset.name = format!("{first} {number}");
            number += 1;
        }
        let name = preset.name.clone();
        self.keep(preset)?;
        Ok(name)
    }

    pub fn delete(&mut self, name: &str) -> io::Result<()> {
        // Its file can have any name, when the user put it there.
        for file in std::fs::read_dir(&self.folder)?.flatten() {
            if read(&file.path()).is_some_and(|preset| preset.name == name) {
                std::fs::remove_file(file.path())?;
            }
        }
        self.list.retain(|preset| preset.name != name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::folder;

    fn sunset() -> Settings {
        let mut settings = Settings::default();
        settings.general.set(Opt::PictureMode, 1);
        settings.general.set(Opt::Shadow, 40);
        settings.game.set(Opt::Glow, 25);
        settings.general.set(Opt::Volume, 10);
        settings.general.set(Opt::FullScreen, 1);
        settings.general.themes.insert(Part::Picture, "Mine".into());
        settings.general.themes.insert(Part::Bar, "Ocean".into());
        settings
    }

    fn themes(folder: &Path) -> Themes {
        let mut themes = Themes::open(folder);
        let colours = [[250; 3], [170; 3], [90; 3], [10; 3]];
        let mine = Theme {
            name: "Mine".into(),
            colours,
        };
        themes.save(None, mine).unwrap();
        themes
    }

    #[test]
    fn a_preset_gives_the_same_look_to_another_player() {
        let (one, two) = (folder("preset-1"), folder("preset-2"));
        let mut presets = Presets::open(&one);
        presets.save("Evening", &sunset(), &themes(&one)).unwrap();
        let file = std::fs::read_dir(one.join("presets"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();

        let mut presets = Presets::open(&two);
        assert_eq!(presets.import(&file).unwrap(), "Evening");
        let presets = Presets::open(&two);
        let mut other_themes = Themes::open(&two);
        let mut settings = Settings::default();
        // These were not in the preset, so they go back to their usual value.
        settings.general.set(Opt::Grid, 100);
        settings.general.themes.insert(Part::Bottom, "Neon".into());
        settings.general.set(Opt::Volume, 60);
        presets.list[0]
            .apply(&mut settings.general, &mut other_themes)
            .unwrap();
        for (opt, value) in [
            (Opt::PictureMode, 1),
            (Opt::Shadow, 40),
            (Opt::Glow, 25),
            (Opt::Grid, 30),
        ] {
            assert_eq!(settings.get(opt), value, "{opt:?}");
        }
        assert_eq!(settings.theme(Part::Picture), Some("Mine"));
        assert_eq!(settings.theme(Part::Bar), Some("Ocean"));
        assert_eq!(settings.theme(Part::Bottom), None);
        assert_eq!(other_themes.find("Mine").colours[0], [250; 3]);
        // Sound, window and theme names of the PC are nobody else's business.
        assert_eq!(
            (settings.get(Opt::Volume), settings.get(Opt::FullScreen)),
            (60, 0)
        );
    }

    #[test]
    fn a_theme_with_the_same_name_and_other_colours_is_not_replaced() {
        let folder = folder("preset-theme");
        let mut presets = Presets::open(&folder);
        presets
            .save("Evening", &sunset(), &themes(&folder))
            .unwrap();
        let mut others = Themes::open(&folder.join("other"));
        let mine = Theme {
            name: "Mine".into(),
            colours: [[200; 3], [150; 3], [90; 3], [0; 3]],
        };
        others.save(None, mine.clone()).unwrap();
        let mut layer = Layer::default();
        presets.list[0].apply(&mut layer, &mut others).unwrap();
        assert_eq!(others.find("Mine"), mine);
        assert_eq!(layer.themes[&Part::Picture], "Mine 2");
        // Again: the copy is used, not copied.
        presets.list[0].apply(&mut layer, &mut others).unwrap();
        assert_eq!(layer.themes[&Part::Picture], "Mine 2");
    }

    #[test]
    fn presets_are_kept_replaced_and_deleted_by_name() {
        let folder = folder("presets");
        let themes = themes(&folder);
        let mut presets = Presets::open(&folder);
        assert!(presets.save("  ", &sunset(), &themes).is_err());
        presets.save("B", &sunset(), &themes).unwrap();
        presets.save("A", &Settings::default(), &themes).unwrap();
        presets.save("B", &Settings::default(), &themes).unwrap();
        let names = |presets: &Presets| {
            presets
                .list
                .iter()
                .map(|preset| preset.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&Presets::open(&folder)), ["A", "B"]);
        assert_eq!(
            Presets::open(&folder).list[1].settings.options[&Opt::Shadow],
            0
        );
        presets.delete("A").unwrap();
        assert_eq!(names(&Presets::open(&folder)), ["B"]);
    }

    #[test]
    fn a_file_that_is_not_a_preset_is_refused() {
        let folder = folder("not-presets");
        let mut presets = Presets::open(&folder);
        for (name, text) in [
            ("a", ""),
            ("b", "[theme]\nname = \"x\"\n"),
            ("c", "[preset]\nname = \"\"\n"),
            ("d", "[preset"),
        ] {
            std::fs::write(folder.join(name), text).unwrap();
            assert!(presets.import(&folder.join(name)).is_err(), "{text}");
        }
        assert!(presets.list.is_empty());
    }
}
