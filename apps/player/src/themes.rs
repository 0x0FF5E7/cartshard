//! Colour themes: four colours, from the lightest shade to the darkest.
//!
//! No colour of a real Gamate was measured. The four greens of the first theme are those of MAME, whose source says that they come
//! from another console. Wiki: *Gamate-Graphics*, *Bibliography*.

use std::io;
use std::path::{Path, PathBuf};

use cartshard_files::toml::{self, Table, Value};

pub type Colour = [u8; 3];

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub name: String,
    pub colours: [Colour; 4],
}

/// The name of the tables of themes beyond the first one.
pub const MORE_THEMES: &str = "more-themes";

/// The included themes. The first one is used until another is chosen.
pub const INCLUDED: &[(&str, [Colour; 4])] = &[
    (
        "Original green",
        [
            [0x6B, 0xA6, 0x4A],
            [0x43, 0x7A, 0x63],
            [0x25, 0x59, 0x55],
            [0x12, 0x42, 0x4C],
        ],
    ),
    (
        "Greys",
        [
            [0xF2, 0xF2, 0xF2],
            [0xA8, 0xA8, 0xA8],
            [0x5C, 0x5C, 0x5C],
            [0x14, 0x14, 0x14],
        ],
    ),
    (
        "Sunset",
        [
            [0xFF, 0xE9, 0xB0],
            [0xF0, 0x78, 0x5F],
            [0x6A, 0x3B, 0x86],
            [0x16, 0x16, 0x38],
        ],
    ),
    (
        "Neon",
        [
            [0xF4, 0xFF, 0x61],
            [0x2E, 0xE6, 0xC5],
            [0xC2, 0x1C, 0xA8],
            [0x14, 0x08, 0x2E],
        ],
    ),
    (
        "Ocean",
        [
            [0xE3, 0xF8, 0xF2],
            [0x6C, 0xC5, 0xCF],
            [0x1F, 0x6F, 0xA3],
            [0x0A, 0x1F, 0x44],
        ],
    ),
    (
        "Ember",
        [
            [0xFF, 0xE0, 0xA3],
            [0xF2, 0x8C, 0x28],
            [0xA3, 0x2A, 0x1C],
            [0x26, 0x0A, 0x0D],
        ],
    ),
    (
        "Clear",
        [
            [0xFF, 0xFF, 0xFF],
            [0x9A, 0xC4, 0xE8],
            [0x3A, 0x63, 0x8C],
            [0x00, 0x00, 0x00],
        ],
    ),
];

/// Two shades closer than this are hard to tell apart.
const CLOSE: f32 = 1.35;

/// The themes of the user, one file each.
pub struct Themes {
    folder: PathBuf,
    pub own: Vec<Theme>,
}

/// The amount of light of each channel, from 0 to 1.
fn linear(colour: Colour) -> [f32; 3] {
    colour.map(|value| {
        let value = f32::from(value) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    })
}

fn encoded(linear: [f32; 3]) -> Colour {
    linear.map(|value| {
        let value = if value <= 0.003_130_8 {
            value * 12.92
        } else {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        };
        (value * 255.0).round() as u8
    })
}

fn luminance([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Relative luminance, from 0 to 1.
fn light(colour: Colour) -> f32 {
    luminance(linear(colour))
}

/// How light a colour looks: equal steps look equal.
fn lightness(colour: Colour) -> f32 {
    light(colour).cbrt()
}

/// The game needs this order: its shades always go from light to dark.
pub fn sorted(mut colours: [Colour; 4]) -> [Colour; 4] {
    colours.sort_by(|a, b| light(*b).total_cmp(&light(*a)));
    colours
}

/// The first shade that is hard to tell from the next one.
pub fn close_shades(colours: &[Colour; 4]) -> Option<usize> {
    colours
        .windows(2)
        .position(|pair| (light(pair[0]) + 0.05) / (light(pair[1]) + 0.05) < CLOSE)
}

/// Reads a code such as `#F0785F`.
pub fn read_code(text: &str) -> Option<Colour> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

pub fn code([r, g, b]: Colour) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// The light of the four shades made from one colour.
const LEVELS: [f32; 4] = [0.8, 0.3, 0.085, 0.012];

/// Four shades with the hue of one colour.
pub fn from_colour(colour: Colour) -> [Colour; 4] {
    let colour = linear(colour);
    let strongest = colour.iter().copied().fold(0.0, f32::max);
    // Black has no hue, like grey.
    let full = if strongest > 0.0 {
        colour.map(|value| value / strongest)
    } else {
        [1.0; 3]
    };
    let light = luminance(full);
    LEVELS.map(|level| {
        encoded(if level <= light {
            full.map(|value| value * level / light)
        } else {
            // Nothing is lighter with this hue alone.
            let white = (level - light) / (1.0 - light);
            full.map(|value| value + (1.0 - value) * white)
        })
    })
}

/// More colours than this are not a palette for a game.
const LARGEST_PALETTE: usize = 256;

/// The colours of a `.hex` file, of a `.gpl` file, or of a list of codes. Everything else is ignored.
pub fn read_palette(text: &str) -> Vec<Colour> {
    let text = text.trim_start_matches('\u{feff}');
    if text.starts_with("GIMP Palette") {
        let colour = |line: &str| {
            let mut numbers = line.split_whitespace().map(|part| part.parse().ok());
            Some([numbers.next()??, numbers.next()??, numbers.next()??])
        };
        return text
            .lines()
            .filter_map(colour)
            .take(LARGEST_PALETTE)
            .collect();
    }
    let codes = text.split(|c: char| c.is_whitespace() || ",;\"'".contains(c));
    codes.filter_map(read_code).take(LARGEST_PALETTE).collect()
}

/// Is this the end of the name of a palette file?
pub fn is_palette(extension: &std::ffi::OsStr) -> bool {
    ["hex", "gpl"]
        .iter()
        .any(|end| extension.eq_ignore_ascii_case(end))
}

/// Four shades from a palette: the lightest colour, the darkest one, and two in between.
pub fn from_palette(palette: &[Colour]) -> Option<[Colour; 4]> {
    let mut colours = palette.to_vec();
    colours.sort_by(|a, b| light(*b).total_cmp(&light(*a)));
    colours.dedup();
    if let [colour] = colours[..] {
        return Some(from_colour(colour));
    }
    while (2..4).contains(&colours.len()) {
        // The missing colours are mixed where the step is the largest.
        let step = |&place: &usize| lightness(colours[place]) - lightness(colours[place + 1]);
        let place = (0..colours.len() - 1).max_by(|a, b| step(a).total_cmp(&step(b)))?;
        let mix = |channel: usize| colours[place][channel].midpoint(colours[place + 1][channel]);
        let mixed = [mix(0), mix(1), mix(2)];
        colours.insert(place + 1, mixed);
    }
    let (first, last) = (*colours.first()?, *colours.last()?);
    let place = |part: f32| {
        let (first, last) = (lightness(first), lightness(last));
        first + (last - first) * part
    };
    let far = |colour: Colour, part: f32| (lightness(colour) - place(part)).powi(2);
    let between = &colours[1..colours.len() - 1];
    let pairs = between.iter().enumerate().flat_map(|(i, &second)| {
        let darker = between[i + 1..].iter();
        darker.map(move |&third| [second, third])
    });
    let cost = |[second, third]: [Colour; 2]| far(second, 1.0 / 3.0) + far(third, 2.0 / 3.0);
    let [second, third] = pairs.min_by(|a, b| cost(*a).total_cmp(&cost(*b)))?;
    Some([first, second, third, last])
}

impl Theme {
    pub fn read(text: &str) -> Option<Self> {
        Self::from_tables(&toml::read(text).ok()?)
    }

    pub fn from_tables(tables: &[Table]) -> Option<Self> {
        Self::from_table(tables.iter().find(|table| table.is(&["theme"]))?)
    }

    pub fn from_table(table: &Table) -> Option<Self> {
        let colours: Option<Vec<_>> = table
            .get("colors")?
            .list()
            .iter()
            .map(|colour| read_code(colour.text()?))
            .collect();
        Some(Self {
            name: table.get("name")?.text()?.to_owned(),
            colours: sorted(colours?.try_into().ok()?),
        })
    }

    pub fn table(&self) -> Table {
        let colours = self.colours.map(|colour| Value::Text(code(colour)));
        let mut table = Table::new(&["theme"]);
        table.values = vec![
            ("name".into(), Value::Text(self.name.clone())),
            ("colors".into(), Value::List(colours.into())),
        ];
        table
    }
}

impl Themes {
    pub fn open(data: &Path) -> Self {
        let folder = data.join("themes");
        let files = std::fs::read_dir(&folder).into_iter().flatten().flatten();
        let mut own: Vec<Theme> = files
            .filter_map(|file| {
                let bytes = cartshard_files::read(&file.path(), 1 << 16).ok()?;
                Theme::read(std::str::from_utf8(&bytes).ok()?)
            })
            .collect();
        own.sort_by(|a, b| a.name.cmp(&b.name));
        own.dedup_by(|a, b| a.name == b.name);
        Self { folder, own }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The theme with this name, or the first included one.
    pub fn find(&self, name: &str) -> Theme {
        let own = self.own.iter().find(|theme| theme.name == name).cloned();
        own.unwrap_or_else(|| {
            let included = INCLUDED.iter().find(|(other, _)| *other == name);
            let (name, colours) = included.unwrap_or(&INCLUDED[0]);
            Theme {
                name: (*name).into(),
                colours: *colours,
            }
        })
    }

    /// The theme with this name, if it still exists.
    pub fn known(&self, name: &str) -> Option<Theme> {
        self.exists(name).then(|| self.find(name))
    }

    pub fn is_own(&self, name: &str) -> bool {
        self.own.iter().any(|theme| theme.name == name)
    }

    fn exists(&self, name: &str) -> bool {
        self.is_own(name) || INCLUDED.iter().any(|(other, _)| *other == name)
    }

    /// This name, or the same with a number when it is taken.
    pub fn free_name(&self, name: &str) -> String {
        std::iter::once(name.to_owned())
            .chain((2..).map(|number| format!("{name} {number}")))
            .find(|name| !self.exists(name))
            .unwrap_or_default()
    }

    /// Keeps a new theme, or replaces the one that had the name `old`.
    pub fn save(&mut self, old: Option<&str>, theme: Theme) -> io::Result<()> {
        if theme.name.trim().is_empty() {
            return Err(io::Error::other("a theme needs a name"));
        }
        if old != Some(&theme.name) && self.exists(&theme.name) {
            return Err(io::Error::other("this name is already used"));
        }
        cartshard_files::write(
            &path(&self.folder, &theme.name),
            toml::write(&[theme.table()]).as_bytes(),
        )?;
        if let Some(old) = old
            && old != theme.name
        {
            self.delete(old)?;
        }
        self.own.retain(|other| other.name != theme.name);
        self.own.push(theme);
        self.own.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(())
    }

    /// Uses a theme without keeping it on the disk.
    pub fn include(&mut self, theme: Theme) {
        self.own.retain(|other| other.name != theme.name);
        if self.find(&theme.name) != theme {
            self.own.push(theme);
        }
    }

    /// Adds a theme from a file, and gives its name here.
    pub fn import(&mut self, file: &Path) -> io::Result<String> {
        let bytes = cartshard_files::read(file, 1 << 16)?;
        let theme = std::str::from_utf8(&bytes).ok().and_then(Theme::read);
        let mut theme =
            theme.ok_or_else(|| io::Error::other(format!("{}: not a theme", file.display())))?;
        theme.name = self.free_name(&theme.name);
        let name = theme.name.clone();
        self.save(None, theme)?;
        Ok(name)
    }

    pub fn delete(&mut self, name: &str) -> io::Result<()> {
        // Its file can have any name, when it comes from someone else.
        let files = std::fs::read_dir(&self.folder)?.flatten();
        for path in files.map(|file| file.path()) {
            let theme = cartshard_files::read(&path, 1 << 16)
                .ok()
                .and_then(|bytes| Theme::read(std::str::from_utf8(&bytes).ok()?));
            if theme.is_some_and(|theme| theme.name == name) {
                std::fs::remove_file(path)?;
            }
        }
        self.own.retain(|theme| theme.name != name);
        Ok(())
    }

    /// The name of a theme with these colours, kept under another name when this one is taken by other colours.
    pub fn adopt(&mut self, theme: &Theme) -> io::Result<String> {
        let names = std::iter::once(theme.name.clone())
            .chain((2..).map(|number| format!("{} {number}", theme.name)));
        for name in names {
            match self.known(&name) {
                Some(known) if known.colours == theme.colours => return Ok(name),
                Some(_) => {}
                None => {
                    let colours = theme.colours;
                    let name_kept = name.clone();
                    self.save(None, Theme { name, colours })?;
                    return Ok(name_kept);
                }
            }
        }
        Err(io::Error::other("no free name"))
    }
}

/// The file of something that the user named. A name never becomes a path.
pub fn path(folder: &Path, name: &str) -> PathBuf {
    let hash = cartshard_core::hash(name.as_bytes());
    let readable: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(24)
        .collect();
    folder.join(format!("{readable}-{hash:016x}.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::folder;

    #[test]
    fn every_included_theme_is_clear() {
        for (name, colours) in INCLUDED {
            assert_eq!(sorted(*colours), *colours, "{name}");
            assert_eq!(close_shades(colours), None, "{name}");
        }
    }

    #[test]
    fn colours_are_sorted_from_light_to_dark() {
        let [white, red, blue, black] = [[255; 3], [255, 0, 0], [0, 0, 255], [0; 3]];
        assert_eq!(sorted([blue, black, white, red]), [white, red, blue, black]);
    }

    #[test]
    fn close_shades_are_found() {
        let grey = |value| [value; 3];
        assert_eq!(
            close_shades(&[grey(250), grey(120), grey(116), grey(0)]),
            Some(1)
        );
    }

    #[test]
    fn codes_are_read_and_written() {
        assert_eq!(read_code("#F0785F"), Some([0xF0, 0x78, 0x5F]));
        assert_eq!(read_code(" f0785f "), Some([0xF0, 0x78, 0x5F]));
        for wrong in ["", "#F0785", "#F0785F0", "#G0785F", "+F0785", "é0785"] {
            assert_eq!(read_code(wrong), None, "{wrong}");
        }
        assert_eq!(code([0xF0, 0x78, 0x5F]), "#F0785F");
    }

    #[test]
    fn one_colour_gives_four_clear_shades_of_the_same_hue() {
        for colour in [
            [0xF0, 0x78, 0x5F],
            [0, 0, 255],
            [255, 255, 0],
            [0, 40, 0],
            [128; 3],
            [0; 3],
            [255; 3],
        ] {
            let shades = from_colour(colour);
            assert_eq!(sorted(shades), shades, "{colour:?}");
            assert_eq!(close_shades(&shades), None, "{colour:?}: {shades:?}");
            for shade in shades {
                // The channels keep their order, so blue stays blue.
                for (a, b) in [(0, 1), (1, 2), (0, 2)] {
                    let (before, now) = (colour[a].cmp(&colour[b]), shade[a].cmp(&shade[b]));
                    assert!(now == before || now.is_eq(), "{colour:?}: {shade:?}");
                }
            }
        }
        // Grey stays grey.
        assert!(
            from_colour([90; 3])
                .iter()
                .all(|[r, g, b]| r == g && g == b)
        );
    }

    #[test]
    fn palettes_are_read_from_their_usual_forms() {
        let wanted = vec![[0xFF, 0xE9, 0xB0], [0xF0, 0x78, 0x5F], [0x16, 0x16, 0x38]];
        for text in [
            "ffe9b0\nf0785f\n161638\n",
            "\u{feff}FFE9B0\r\nF0785F\r\n161638",
            "#FFE9B0, #F0785F; #161638",
            "GIMP Palette\nName: Evening\nColumns: 4\n# a comment\n255 233 176\tsand\n240 120  95 coral\n 22  22  56\n",
        ] {
            assert_eq!(read_palette(text), wanted, "{text}");
        }
        for wrong in ["", "hello", "GIMP Palette\n300 0 0\n1 2\n", "12345"] {
            assert_eq!(read_palette(wrong), [[0; 3]; 0], "{wrong}");
        }
        let long = "010203\n".repeat(5000);
        assert_eq!(read_palette(&long).len(), 256, "never more than this");
    }

    #[test]
    fn a_palette_proposes_its_lightest_its_darkest_and_two_between() {
        let grey = |value| [value; 3];
        let palette: Vec<Colour> = (0..=10).map(|step| grey(step * 25)).rev().collect();
        let [first, second, third, last] = from_palette(&palette).unwrap();
        assert_eq!((first, last), (grey(250), grey(0)));
        assert!(palette.contains(&second) && palette.contains(&third));
        assert_eq!(close_shades(&[first, second, third, last]), None);
        // Four colours are kept as they are.
        let four = INCLUDED[2].1;
        assert_eq!(
            from_palette(&[four[3], four[0], four[2], four[1]]),
            Some(four)
        );
        // With fewer, the missing ones are mixed.
        let two = from_palette(&[grey(0), grey(255)]).unwrap();
        assert_eq!((two[0], two[3]), (grey(255), grey(0)));
        assert_eq!(close_shades(&two), None);
        assert_eq!(from_palette(&[]), None);
    }

    #[test]
    fn a_theme_is_kept_changed_and_deleted() {
        let folder = folder("themes");
        let mut themes = Themes::open(&folder);
        let theme = Theme {
            name: "My: sunset / 2".into(),
            colours: INCLUDED[2].1,
        };
        themes.save(None, theme.clone()).unwrap();
        assert_eq!(Themes::open(&folder).own, std::slice::from_ref(&theme));

        // Another name, still one theme.
        let renamed = Theme {
            name: "Evening".into(),
            ..theme
        };
        themes
            .save(Some("My: sunset / 2"), renamed.clone())
            .unwrap();
        assert_eq!(Themes::open(&folder).own, std::slice::from_ref(&renamed));
        assert_eq!(themes.find("Evening"), renamed);
        themes.delete("Evening").unwrap();
        assert!(Themes::open(&folder).own.is_empty());
        assert_eq!(
            themes.find("Evening").name,
            "Original green",
            "a missing theme is replaced"
        );
    }

    #[test]
    fn a_name_is_used_once() {
        let folder = folder("theme-names");
        let mut themes = Themes::open(&folder);
        let theme = |name: &str| Theme {
            name: name.into(),
            colours: INCLUDED[1].1,
        };
        assert!(themes.save(None, theme("Sunset")).is_err(), "included");
        assert!(themes.save(None, theme("  ")).is_err(), "empty");
        themes.save(None, theme("Mine")).unwrap();
        assert!(themes.save(None, theme("Mine")).is_err());
        assert_eq!(themes.free_name("Mine"), "Mine 2");
        assert_eq!(themes.free_name("Sunset"), "Sunset 2");
        assert_eq!(themes.free_name("Yours"), "Yours");
    }

    #[test]
    fn a_theme_file_with_the_wrong_colours_is_refused() {
        for text in [
            "",
            "[theme]\nname = \"a\"\n",
            "[theme]\nname = \"a\"\ncolors = [\"#FFFFFF\"]\n",
            "[theme]\nname = \"a\"\ncolors = [\"#FFFFFF\", \"#FFFFFF\", \"#FFFFFF\", 3]\n",
            "[theme]\ncolors = [\"#FFFFFF\", \"#FFFFFF\", \"#FFFFFF\", \"#000000\"]\n",
        ] {
            assert_eq!(Theme::read(text), None, "{text}");
        }
        let text = "[theme]\nname   = \"My sunset\"\ncolors = [\"#FFE9B0\", \"#F0785F\", \"#6A3B86\", \"#161638\"]   # lightest to darkest\n";
        assert_eq!(Theme::read(text).unwrap().colours, INCLUDED[2].1);
    }
}
