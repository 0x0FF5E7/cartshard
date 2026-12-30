//! Every option, with its three levels: the default, the choice for all games, the choice for one game.
//!
//! The table `options!` is the only list. The menus, the files and the presets all come from it: a new option needs one line here,
//! its texts in both languages, and the code that reads it. A file keeps only what was chosen, so a new default reaches everyone
//! who did not choose.

use std::collections::BTreeMap;

use cartshard_files::toml::{Table, Value};

/// Where an option is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Game,
    Picture,
    Filters,
    Sound,
    Controls,
    Access,
    Program,
}

/// The values that an option can have. They are all kept as an `i32`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 0 or 1.
    Switch,
    Number {
        min: i32,
        max: i32,
        step: i32,
        unit: &'static str,
    },
    /// The value is the place in the list. Files keep the name.
    Choice(&'static [&'static str]),
}

/// Everything about an option, except its value.
pub struct Spec {
    /// Also the name of the text in the languages.
    pub id: &'static str,
    pub page: Page,
    pub kind: Kind,
    pub default: i32,
}

macro_rules! options {
    ($($name:ident $id:literal $page:ident $kind:expr, $default:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Opt { $($name),* }

        impl Opt {
            pub const ALL: &[Self] = &[$(Self::$name),*];

            pub fn spec(self) -> Spec {
                match self {
                    $(Self::$name => Spec {
                        id: $id,
                        page: Page::$page,
                        kind: $kind,
                        default: $default,
                    },)*
                }
            }
        }
    };
}

const fn number(min: i32, max: i32, step: i32, unit: &'static str) -> Kind {
    Kind::Number {
        min,
        max,
        step,
        unit,
    }
}

options! {
    Resume "resume" Game Kind::Choice(&["ask", "always", "never"]), 0;
    SkipStartUp "skip-start-up" Game Kind::Switch, 1;
    AutoPause "auto-pause" Game Kind::Switch, 1;
    AutoSave "auto-save" Game number(0, 30, 1, "min"), 5;
    RewindLength "rewind-length" Game number(0, 600, 30, "s"), 60;
    FastSpeed "fast-speed" Game Kind::Choice(&["2x", "3x", "4x", "fastest"]), 0;
    SlowSpeed "slow-speed" Game number(25, 90, 5, "%"), 50;

    PictureMode "picture-mode" Picture Kind::Choice(&["lcd", "hd"]), 0;
    FullScreen "full-screen" Picture Kind::Switch, 0;
    Monitor "monitor" Picture number(0, 8, 1, ""), 0;
    PictureSize "picture-size" Picture Kind::Choice(&["exact", "full"]), 0;
    Bezel "bezel" Picture Kind::Choice(&["sheet", "simple", "none"]), 0;
    WaitForScreen "wait-for-screen" Picture Kind::Switch, 1;
    Smooth "smooth" Picture Kind::Switch, 1;
    Dark "dark" Picture Kind::Switch, 0;
    Brightness "brightness" Picture number(-100, 100, 5, "%"), 0;
    Contrast "contrast" Picture number(-100, 100, 5, "%"), 0;
    Saturation "saturation" Picture number(-100, 100, 5, "%"), 0;
    Gamma "gamma" Picture number(-100, 100, 5, "%"), 0;
    Warmth "warmth" Picture number(-100, 100, 5, "%"), 0;

    FlatShades "flat-shades" Filters Kind::Switch, 1;
    Grid "grid" Filters number(0, 100, 5, "%"), 30;
    GridHd "grid-hd" Filters number(0, 100, 5, "%"), 0;
    Ghosting "ghosting" Filters number(0, 100, 5, "%"), 30;
    GhostingHd "ghosting-hd" Filters number(0, 100, 5, "%"), 0;
    Shadow "shadow" Filters number(0, 100, 5, "%"), 0;
    Flicker "flicker" Filters Kind::Switch, 0;
    Scanlines "scanlines" Filters number(0, 100, 5, "%"), 0;
    Glow "glow" Filters number(0, 100, 5, "%"), 0;
    Curve "curve" Filters number(0, 100, 5, "%"), 0;

    SoundMode "sound-mode" Sound Kind::Choice(&["original", "clean", "hd"]), 0;
    HdStrength "hd-strength" Sound number(0, 100, 5, "%"), 50;
    Room "room" Sound number(0, 200, 10, "%"), 100;
    Bass "bass" Sound number(-12, 12, 1, "dB"), 0;
    Treble "treble" Sound number(-12, 12, 1, "dB"), 0;
    Width "width" Sound number(0, 200, 10, "%"), 100;
    Night "night" Sound Kind::Switch, 0;
    Volume "volume" Sound number(0, 100, 5, "%"), 80;
    Mute "mute" Sound Kind::Switch, 0;
    MenuSounds "menu-sounds" Sound Kind::Switch, 1;
    ChannelA "channel-a" Sound number(0, 100, 5, "%"), 100;
    ChannelB "channel-b" Sound number(0, 100, 5, "%"), 100;
    ChannelC "channel-c" Sound number(0, 100, 5, "%"), 100;
    Background "background" Sound Kind::Choice(&["continue", "lower", "stop"]), 1;

    TurboSpeed "turbo-speed" Controls number(2, 30, 1, "/s"), 12;
    DeadZone "dead-zone" Controls number(5, 90, 5, "%"), 30;
    Vibration "vibration" Controls number(0, 100, 5, "%"), 0;
    RunAhead "run-ahead" Controls number(0, 4, 1, ""), 0;
    Opposites "opposites" Controls Kind::Switch, 0;

    MenuColours "menu-colours" Access Kind::Choice(&["dark", "light"]), 1;
    TextSize "text-size" Access number(100, 200, 10, "%"), 100;
    HighContrast "high-contrast" Access Kind::Switch, 0;
    LessMotion "less-motion" Access Kind::Switch, 0;
    Flashes "flashes" Access Kind::Switch, 0;

    Times "times" Program Kind::Switch, 0;
    Language "language" Program Kind::Choice(&["en", "fr"]), 0;
}

/// The picture mode and the sound mode that go together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Lcd,
    Hd,
}

impl Profile {
    /// Each option that it sets, with its value.
    pub fn modes(self) -> [(Opt, i32); 2] {
        match self {
            Self::Lcd => [(Opt::PictureMode, 0), (Opt::SoundMode, 0)],
            Self::Hd => [(Opt::PictureMode, 1), (Opt::SoundMode, 2)],
        }
    }
}

impl Opt {
    /// `false` for what this system cannot do: on Linux, pads are read without access to their motors.
    pub fn works_here(self) -> bool {
        self != Self::Vibration || cfg!(windows)
    }

    /// Part of the look of the picture, and not of the window or the PC.
    pub fn is_look(self) -> bool {
        let settings = [
            Self::PictureMode,
            Self::Brightness,
            Self::Contrast,
            Self::Saturation,
            Self::Gamma,
            Self::Warmth,
        ];
        self.spec().page == Page::Filters || settings.contains(&self)
    }
}

/// A part of the picture that can have its own theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    /// All of it, unless the other parts say something else.
    Picture,
    /// The colours change gently towards this theme, from the top to the bottom.
    Bottom,
    /// The lines that a game keeps fixed at the top.
    Bar,
}

impl Part {
    pub const ALL: [Self; 3] = [Self::Picture, Self::Bottom, Self::Bar];

    /// Its name in the files.
    fn id(self) -> &'static str {
        match self {
            Self::Picture => "theme",
            Self::Bottom => "theme-bottom",
            Self::Bar => "theme-bar",
        }
    }
}

/// What is chosen at one level. Everything else comes from the level below.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layer {
    pub options: BTreeMap<Opt, i32>,
    /// Names of the colour themes. An empty name means none, even when the level below has one.
    pub themes: BTreeMap<Part, String>,
    /// Path of a BIOS that the user owns, instead of the open one.
    pub bios: Option<String>,
    /// The folder that receives the saves instead of the usual one.
    pub saves: Option<String>,
    /// The folder that receives the applications made of the games instead of the usual one.
    pub exports: Option<String>,
    /// Path of a RetroArch preset that takes the place of the filters. An empty one means none, even when the level below has one.
    pub retroarch: Option<String>,
}

/// The two levels above the defaults.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    /// For all games.
    pub general: Layer,
    /// For the game being played. Empty without one.
    pub game: Layer,
}

impl Kind {
    pub fn allows(self, value: i32) -> bool {
        match self {
            Self::Switch => (0..=1).contains(&value),
            Self::Number { min, max, .. } => (min..=max).contains(&value),
            Self::Choice(names) => usize::try_from(value).is_ok_and(|value| value < names.len()),
        }
    }

    fn read(self, value: &Value) -> Option<i32> {
        let value = match (self, value) {
            (Self::Switch, Value::Bool(on)) => i32::from(*on),
            (Self::Number { .. }, Value::Whole(value)) => i32::try_from(*value).ok()?,
            (Self::Choice(names), Value::Text(name)) => {
                names.iter().position(|other| other == name)? as i32
            }
            _ => return None,
        };
        self.allows(value).then_some(value)
    }

    fn write(self, value: i32) -> Value {
        match self {
            Self::Switch => Value::Bool(value != 0),
            Self::Number { .. } => Value::Whole(value.into()),
            Self::Choice(names) => Value::Text(names[value as usize].into()),
        }
    }
}

impl Layer {
    /// Ignores a value that the option does not allow.
    pub fn set(&mut self, opt: Opt, value: i32) {
        if opt.spec().kind.allows(value) {
            self.options.insert(opt, value);
        }
    }

    /// Goes back to the level below for a whole page.
    pub fn reset(&mut self, page: Page) {
        self.options.retain(|opt, _| opt.spec().page != page);
        if page == Page::Picture {
            self.themes.clear();
        }
        if page == Page::Filters {
            self.retroarch = None;
        }
    }

    pub fn from_tables(tables: &[Table]) -> Self {
        let mut layer = Self::default();
        for table in tables.iter().filter(|table| table.is(&["settings"])) {
            for &opt in Opt::ALL {
                let spec = opt.spec();
                if let Some(value) = table.get(spec.id).and_then(|value| spec.kind.read(value)) {
                    layer.options.insert(opt, value);
                }
            }
            let text = |key| table.get(key).and_then(Value::text).map(str::to_owned);
            for part in Part::ALL {
                layer
                    .themes
                    .extend(text(part.id()).map(|name| (part, name)));
            }
            layer.bios = text("bios");
            layer.saves = text("saves");
            layer.exports = text("exports");
            layer.retroarch = text("retroarch");
        }
        layer
    }

    pub fn table(&self) -> Table {
        let mut table = Table::new(&["settings"]);
        for (opt, &value) in &self.options {
            let spec = opt.spec();
            table.values.push((spec.id.into(), spec.kind.write(value)));
        }
        let themes = self.themes.iter().map(|(part, name)| (part.id(), name));
        let bios = self.bios.iter().map(|path| ("bios", path));
        let saves = self.saves.iter().map(|path| ("saves", path));
        let exports = self.exports.iter().map(|path| ("exports", path));
        let retroarch = self.retroarch.iter().map(|path| ("retroarch", path));
        for (key, text) in themes
            .chain(bios)
            .chain(saves)
            .chain(exports)
            .chain(retroarch)
        {
            table.values.push((key.into(), Value::Text(text.clone())));
        }
        table
    }
}

impl Settings {
    /// The value in use.
    pub fn get(&self, opt: Opt) -> i32 {
        let chosen = self.game.options.get(&opt);
        *chosen
            .or_else(|| self.general.options.get(&opt))
            .unwrap_or(&opt.spec().default)
    }

    pub fn is_on(&self, opt: Opt) -> bool {
        self.get(opt) != 0
    }

    /// A percentage as a part of 1.
    pub fn part(&self, opt: Opt) -> f32 {
        self.get(opt) as f32 / 100.0
    }

    /// The name of a theme. `None` when nothing was chosen, or when a part has none.
    pub fn theme(&self, part: Part) -> Option<&str> {
        let name = self.game.themes.get(&part);
        let name = name.or_else(|| self.general.themes.get(&part))?;
        (!name.is_empty()).then_some(name)
    }

    /// Path of the RetroArch preset, when this program can use one.
    pub fn retroarch(&self) -> Option<&str> {
        let path = self.game.retroarch.as_ref();
        let path = path.or(self.general.retroarch.as_ref())?;
        (cartshard_present::RETROARCH && !path.is_empty()).then_some(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cartshard_files::toml;

    #[test]
    fn a_game_overrides_the_general_choice_which_overrides_the_default() {
        let mut settings = Settings::default();
        assert_eq!(settings.get(Opt::Grid), 30);
        settings.general.set(Opt::Grid, 60);
        assert_eq!(settings.get(Opt::Grid), 60);
        settings.game.set(Opt::Grid, 0);
        assert_eq!(settings.get(Opt::Grid), 0);
        settings.game.options.remove(&Opt::Grid);
        assert_eq!(settings.get(Opt::Grid), 60);
    }

    #[test]
    fn a_page_is_reset_without_touching_the_others() {
        let mut layer = Layer::default();
        layer.set(Opt::Brightness, 60);
        layer.set(Opt::Volume, 10);
        layer.themes.insert(Part::Bottom, "Neon".into());
        layer.reset(Page::Sound);
        assert_eq!(layer.options, BTreeMap::from([(Opt::Brightness, 60)]));
        layer.reset(Page::Picture);
        assert_eq!(layer, Layer::default());
    }

    #[test]
    fn choices_are_read_back_from_their_file() {
        let mut layer = Layer::default();
        layer.set(Opt::Resume, 2);
        layer.set(Opt::Mute, 1);
        layer.set(Opt::Warmth, -35);
        layer.themes.insert(Part::Picture, "My \"sunset\"".into());
        layer.themes.insert(Part::Bar, String::new());
        layer.bios = Some("/a folder/bios.bin".into());
        layer.saves = Some("/a folder/saves".into());
        layer.exports = Some("/a folder/games".into());
        layer.retroarch = Some("/a folder/soft.slangp".into());
        let text = toml::write(&[layer.table()]);
        assert!(text.contains("resume = \"never\"\n"), "{text}");
        assert!(text.contains("mute = true\n"), "{text}");
        assert_eq!(Layer::from_tables(&toml::read(&text).unwrap()), layer);
    }

    #[test]
    fn wrong_values_in_a_file_are_ignored() {
        let text = "[settings]\nresume = \"sometimes\"\nmute = 1\ngrid = 1000\nwarmth = \"hot\"\nunknown = 3\ntheme = 4\nvolume = 35\n";
        let layer = Layer::from_tables(&toml::read(text).unwrap());
        assert_eq!(layer.options, BTreeMap::from([(Opt::Volume, 35)]));
        assert_eq!(layer.themes, BTreeMap::new());
    }

    #[test]
    fn every_default_is_a_possible_value() {
        for &opt in Opt::ALL {
            assert!(opt.spec().kind.allows(opt.spec().default), "{opt:?}");
        }
    }
}
