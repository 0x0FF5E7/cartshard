//! The program behind the window: the game being played, the settings and the menus.
//!
//! [`Program`] is the whole state of the application, and it is the [`App`] of the window. Each turn goes one way:
//!
//! 1. The window calls [`App::input`]. It reaches the menus when a page is open, or the controls of the game.
//! 2. [`App::frame`] runs one frame of the machine, unless a page, a pause or a fault stops it.
//! 3. [`App::view`] and [`App::picture`] say what to show. They only read.
//! 4. [`App::menus`] draws the page. A click changes `Program` through its methods, and the next turn shows it.
//!
//! There is no event queue and no copy of the state for the menus: what they show is always what is.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cartshard_core::{Change, ConsoleInfo, ConsoleKind, Format, Media, Replay, SavedState, Search};
use cartshard_files::png;
use cartshard_present::{
    App, Bar, Chime, Heard, Image, Input, Look, Mode, Sound, SoundMode, Speed, Time, Tone, View,
    egui,
};

use crate::backup::{self, SETTINGS};
use crate::bindings::{Command, Controls, Layouts};
use crate::cheats::{self, Cheat, Cheats, Refused};
use crate::export::Included;
use crate::folders::Folders;
use crate::library::{Art, GameFile, Hash, Library, Status, file_name, read_hash, read_tables};
use crate::menus::{First, Page, State};
use crate::names::KeyNames;
use crate::presets::Presets;
use crate::problem;
use crate::saves::{self, Saves, Slot, USER_SLOTS};
use crate::session::{FilmState, Session};
use crate::settings::{Layer, Opt, Part, Settings};
use crate::shortcut::Shortcuts;
use crate::texts::Texts;
use crate::themes::{self, Theme, Themes};

/// A game that ran this long without a problem works.
const WORKS: u64 = 120;
/// The icon of Cartshard. The one of the `.exe` file is put there by `build.rs`.
const ICON: &[u8] = include_bytes!("../../../assets/icon.png");
/// How long a message stays on the picture.
const MESSAGE: Duration = Duration::from_secs(3);
/// For each letter of it.
const LETTER: Duration = Duration::from_millis(50);

/// The state of the application.
pub struct Program {
    pub consoles: &'static [ConsoleKind],
    pub folders: Folders,
    /// Both levels: for all games, and for the one being played.
    pub settings: Settings,
    pub controls: Controls,
    pub themes: Themes,
    pub presets: Presets,
    pub library: Library,
    pub texts: Texts,
    /// `None` in the library.
    pub playing: Option<Playing>,
    /// `None` while the game is alone on the screen.
    pub page: Option<Page>,
    pub menu: State,
    /// The next save or load uses this one.
    pub slot: u8,
    pub paused: bool,
    /// Fast-forward and slow motion that stay on. Holding the key of the first one turns it around for a moment.
    fast: bool,
    slow: bool,
    /// Run one frame, then stay in pause.
    step: bool,
    focused: bool,
    pub quit: bool,
    /// An exported game: there is no library, and the settings of Cartshard are not touched.
    pub alone: bool,
    message: Option<(String, Instant)>,
    /// What went wrong since the start, for the problem report.
    pub errors: Vec<String>,
    /// Of each stage, measured by the window.
    pub times: [Time; 4],
    /// The graphics card and its driver.
    pub card: String,
    photo: bool,
    /// `None` when this system has no shortcuts.
    pub shortcuts: Option<Shortcuts>,
    pub keys: KeyNames,
}

/// The game being played.
pub struct Playing {
    pub hash: Hash,
    pub console: usize,
    pub name: String,
    pub session: Session,
    pub cheats: Cheats,
    pub search: Option<Search>,
    /// Machine frames since the start of this session, and since the last automatic save.
    frames: u64,
    unsaved: u64,
    /// The sound registers must be read again.
    jumped: bool,
    /// The machine met something that it does not know. It stays there until a load or a restart.
    fault: bool,
}

/// A recording with more frames is ended: about fourteen hours. Its file stays below the limit.
const LONGEST_FILM: usize = 3_000_000;
const LARGEST_REPLAY: u64 = 32 << 20;

pub fn read_replay(file: &Path) -> Result<Replay, Box<dyn Error>> {
    let bytes = cartshard_files::read(file, LARGEST_REPLAY)?;
    Ok(Replay::from_bytes(&bytes)?)
}

/// Seconds since 1970.
pub fn unix_time() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs())
}

impl Program {
    pub fn open(folders: Folders, consoles: &'static [ConsoleKind]) -> Self {
        let path = folders.settings.join(SETTINGS);
        // The settings are written at the end of the first session.
        let first = !path.exists();
        let tables = read_tables(&path);
        let settings = Settings {
            general: Layer::from_tables(&tables),
            game: Layer::default(),
        };
        Self {
            consoles,
            texts: Texts::new(settings.get(Opt::Language)),
            settings,
            controls: Controls::new(Layouts::from_tables(&tables)),
            themes: Themes::open(&folders.data),
            presets: Presets::open(&folders.data),
            library: Library::open(&folders.data, consoles),
            folders,
            playing: None,
            page: Some(if first {
                Page::First(First::Language)
            } else {
                Page::Library
            }),
            menu: State::default(),
            slot: 0,
            paused: false,
            fast: false,
            slow: false,
            step: false,
            focused: true,
            quit: false,
            alone: false,
            message: None,
            errors: Vec::new(),
            card: String::new(),
            times: [Time::default(); 4],
            photo: false,
            shortcuts: None,
            keys: KeyNames::from_tables(&tables),
        }
    }

    /// Opens the game of an exported application, with the choices made at the export.
    pub fn open_included(
        folders: Folders,
        consoles: &'static [ConsoleKind],
        included: Included,
    ) -> Result<Self, Box<dyn Error>> {
        let mut themes = Themes::open(&folders.data);
        for theme in included.more_themes.into_iter().chain([included.theme]) {
            themes.include(theme);
        }
        let (cartridge, sheet, art) = (included.cartridge, included.sheet, included.art);
        let library = Library::alone(&folders.data, consoles, cartridge, sheet, art)
            .ok_or("this application holds no known game")?;
        let hash = library.games[0].hash;
        let settings = Settings {
            general: included.settings,
            game: Layer::default(),
        };
        let mut program = Self {
            consoles,
            texts: Texts::new(settings.get(Opt::Language)),
            settings,
            controls: Controls::new(included.controls),
            themes,
            presets: Presets::open(&folders.data),
            library,
            folders,
            playing: None,
            page: None,
            menu: State::default(),
            slot: 0,
            paused: false,
            fast: false,
            slow: false,
            step: false,
            focused: true,
            quit: false,
            alone: true,
            message: None,
            errors: Vec::new(),
            card: String::new(),
            times: [Time::default(); 4],
            photo: false,
            shortcuts: None,
            keys: KeyNames::default(),
        };
        // Changes stay above the choices of the export, for this game only.
        program.menu.for_game = true;
        program.play(&hash)?;
        Ok(program)
    }

    /// Makes an application of a game, from a package of Cartshard.
    pub fn export(&mut self, hash: &Hash, package: &Path) -> Result<PathBuf, Box<dyn Error>> {
        self.save_settings();
        // The choices of a game that is not being played are in its file.
        let playing = self.playing.as_ref().map(|playing| playing.hash);
        let file = (playing != Some(*hash)).then(|| GameFile::read(&self.folders.data, hash));
        let now = file.map(|file| {
            let settings = std::mem::replace(&mut self.settings.game, file.settings);
            (
                settings,
                std::mem::replace(&mut self.controls.game, file.controls),
            )
        });
        let included = self.included(hash);
        if let Some((settings, controls)) = now {
            (self.settings.game, self.controls.game) = (settings, controls);
        }
        let folder = self.exports_folder();
        crate::export::export(package, &included?, &folder).map_err(|error| {
            if error.kind() != std::io::ErrorKind::AlreadyExists {
                return error.into();
            }
            let folder = folder.display().to_string();
            self.texts.with("export-exists", "path", &folder).into()
        })
    }

    /// The game whose choices are in use, with everything that its application needs.
    fn included(&self, hash: &Hash) -> Result<Included, Box<dyn Error>> {
        let mut settings = self.settings.general.clone();
        settings.options.extend(&self.settings.game.options);
        settings.themes.extend(self.settings.game.themes.clone());
        let theme = self.theme(Part::Picture);
        settings.themes.insert(Part::Picture, theme.name.clone());
        let more_themes = [Part::Bottom, Part::Bar].map(|part| self.other_theme(part));
        let mut controls = self.controls.general.clone();
        controls.devices.extend(self.controls.game.devices.clone());
        controls.once = self.controls.game.once.clone().or(controls.once);
        let game = self
            .library
            .find(hash)
            .ok_or("this game is not in the library")?;
        Ok(Included {
            sheet: game.sheet.clone(),
            settings,
            theme,
            more_themes: more_themes.into_iter().flatten().collect(),
            controls,
            cartridge: self.library.read(hash)?,
            art: Art::ALL.map(|art| self.library.art_file(hash, art)),
        })
    }

    /// The folder that receives the applications.
    pub fn exports_folder(&self) -> PathBuf {
        let chosen = self.settings.general.exports.as_ref();
        chosen.map_or_else(|| self.folders.data.join("exports"), PathBuf::from)
    }

    /// Makes an application of the game that was just added. One file has the size of Cartshard: a whole folder of games could fill
    /// the disk.
    pub fn make_application(&mut self, added: &[Hash]) {
        let package = self.menu.package.clone();
        match (added, package) {
            ([], _) => {}
            ([hash], Some(package)) => match self.export(hash, &package) {
                Ok(file) => {
                    let path = file.display().to_string();
                    self.say(self.texts.with("exported", "path", &path));
                }
                Err(error) => self.say_error(&error),
            },
            ([_], None) => self.say(self.texts.get("package-needed")),
            _ => self.say(self.texts.get("make-one")),
        }
    }

    /// Shows a short message on the picture.
    pub fn say(&mut self, text: String) {
        self.message = Some((text, Instant::now()));
    }

    pub fn say_error(&mut self, error: &dyn std::fmt::Display) {
        self.fail(self.texts.with("problem", "text", &error.to_string()));
    }

    /// Says what went wrong, and remembers it.
    fn fail(&mut self, text: String) {
        if self.errors.len() < problem::MOST {
            self.errors.push(text.clone());
        }
        self.say(text);
    }

    /// The text of a problem report. Nothing is written.
    pub fn report(&self) -> String {
        problem::write(self)
    }

    /// Keeps a report in a new file, once the player has read it.
    pub fn save_report(&self, report: &str) -> std::io::Result<PathBuf> {
        let path = self.free_path("reports", "Cartshard", "txt");
        cartshard_files::write(&path, report.as_bytes())?;
        Ok(path)
    }

    pub fn message(&self) -> Option<&str> {
        let (text, since) = self.message.as_ref()?;
        let shown = MESSAGE + LETTER * text.chars().count() as u32;
        (since.elapsed() < shown).then_some(text)
    }

    /// Starts a game of the library. The page tells what comes next: the game, or a question.
    pub fn play(&mut self, hash: &Hash) -> Result<(), Box<dyn Error>> {
        self.leave();
        // A disk that is not connected: other saves would start without a word.
        if self.settings.general.saves.is_some() && !self.saves_folder().is_dir() {
            let path = self.saves_folder().display().to_string();
            return Err(self.texts.with("saves-missing", "path", &path).into());
        }
        let game = self
            .library
            .find(hash)
            .ok_or("this game is not in the library")?;
        let (console, name) = (game.console, game.sheet.name.clone());
        let kind = &self.consoles[console];
        let file = GameFile::read(&self.folders.data, hash);
        self.settings.game = file.settings;
        self.controls.game = file.controls;
        let own_bios = self.settings.general.bios.as_ref();
        let bios = own_bios
            .map(|path| cartshard_files::read(Path::new(path), 1 << 20))
            .transpose()?;
        let mut session = Session::new(
            (kind.new)(),
            &Media {
                cartridge: &self.library.read(hash)?,
                bios: bios.as_deref().unwrap_or(kind.open_bios),
            },
            self.saves_folder(),
            self.settings.is_on(Opt::SkipStartUp),
        )?;
        session.set_rewind(self.settings.get(Opt::RewindLength) as u32);
        let cheats = Cheats::open(&self.folders.data, hash, session.ram().len());
        let resume = session.saves.read(Slot::Resume).ok().flatten().is_some();
        self.library
            .change(hash, |file| file.sheet.last = unix_time())?;
        self.playing = Some(Playing {
            hash: *hash,
            console,
            name,
            session,
            cheats,
            search: None,
            frames: 0,
            unsaved: 0,
            jumped: true,
            fault: false,
        });
        self.page = None;
        self.paused = false;
        (self.fast, self.slow) = (false, false);
        self.menu.remind = true;
        if resume {
            match self.settings.get(Opt::Resume) {
                0 => self.page = Some(Page::Resume),
                1 => self.resume(),
                _ => {}
            }
        }
        Ok(())
    }

    /// Goes on from the moment when the game was left.
    pub fn resume(&mut self) {
        self.page = None;
        self.load(Slot::Resume);
    }

    /// Closes the game. Its moment, its settings and its play time are kept.
    pub fn leave(&mut self) {
        self.end_film();
        let Some(mut playing) = self.playing.take() else {
            return;
        };
        let info = playing.session.console().info();
        let seconds = playing.frames * u64::from(info.clocks_per_frame) / u64::from(info.clock_hz);
        // A game that stopped would stop again at the same place.
        let saved = if playing.frames == 0 || playing.fault {
            Ok(())
        } else {
            playing.session.save(Slot::Resume, unix_time())
        };
        let kept = self.library.change(&playing.hash, |file| {
            file.sheet.played += seconds;
            if playing.fault {
                file.sheet.status = Status::Stops;
            } else if seconds >= WORKS {
                file.sheet.status = Status::Works;
            }
        });
        self.save_settings_of(&playing.hash);
        self.menu.forget_cheats();
        self.settings.game = Layer::default();
        self.controls.game = Layouts::default();
        self.controls.release_all();
        self.page = Some(Page::Library);
        self.quit |= self.alone;
        if let Err(error) = saved {
            self.say_error(&error);
        }
        if let Err(error) = kept {
            self.say_error(&error);
        }
    }

    fn save_settings_of(&mut self, hash: &Hash) {
        let settings = self.settings.game.clone();
        let controls = self.controls.game.clone();
        let result = self.library.change(hash, |file| {
            file.settings = settings;
            file.controls = controls;
        });
        if let Err(error) = result {
            self.say_error(&error);
        }
    }

    /// The game follows the general settings and controls again.
    pub fn forget_settings_of(&mut self, hash: &Hash) {
        let result = self.library.change(hash, |file| {
            file.settings = Layer::default();
            file.controls = Layouts::default();
        });
        if let Err(error) = result {
            return self.say_error(&error);
        }
        if self.playing.as_ref().is_some_and(|game| game.hash == *hash) {
            self.settings.game = Layer::default();
            self.controls.game = Layouts::default();
            for &opt in Opt::ALL {
                self.applied(opt);
            }
        }
    }

    /// Writes the settings of the program, and those of the game being played.
    pub fn save_settings(&mut self) {
        if let Some(hash) = self.playing.as_ref().map(|playing| playing.hash) {
            self.save_settings_of(&hash);
        }
        if self.alone {
            return;
        }
        let path = self.folders.settings.join(SETTINGS);
        if let Err(error) = cartshard_files::write(&path, self.settings_text().as_bytes()) {
            self.say_error(&error);
        }
    }

    fn settings_text(&self) -> String {
        let mut tables = vec![self.settings.general.table()];
        tables.extend(self.controls.general.tables());
        tables.push(self.keys.table());
        cartshard_files::toml::write(&tables)
    }

    /// Puts the saves, the sheets and the settings in one new file.
    pub fn back_up(&self) -> Result<PathBuf, Box<dyn Error>> {
        let settings = self.settings_text();
        let files = backup::collect(&self.folders.data, self.saves_folder(), &settings)?;
        let bytes = cartshard_files::zip::write(&files).ok_or("too many files")?;
        let path = self.free_path("backups", "Cartshard", "zip");
        cartshard_files::write(&path, &bytes)?;
        Ok(path)
    }

    /// Brings back everything that a backup holds, and gives the backup of what was there before. The files that it does not
    /// have stay as they are.
    pub fn restore(&mut self, file: &Path) -> Result<PathBuf, Box<dyn Error>> {
        if self.playing.is_some() || self.alone {
            return Err("a game is open".into());
        }
        let files = backup::read(file)?.ok_or_else(|| self.texts.get("backup-wrong"))?;
        let before = self.back_up()?;
        let (data, saves) = (self.folders.data.clone(), self.saves_folder().to_owned());
        for (name, content) in &files {
            if let Some(place) = backup::place(name, &data, &saves) {
                cartshard_files::write(&place, content)?;
            }
        }
        let settings = files.iter().find(|(name, _)| name == SETTINGS);
        let text = settings.map(|(_, text)| String::from_utf8_lossy(text));
        let tables = cartshard_files::toml::read(&text.unwrap_or_default()).unwrap_or_default();
        let here = |path: &Option<String>| path.clone().filter(|path| Path::new(path).exists());
        let general = Layer::from_tables(&tables);
        self.settings.general = Layer {
            // The backup can come from another PC.
            bios: here(&general.bios),
            retroarch: here(&general.retroarch),
            saves: self.settings.general.saves.take(),
            exports: self.settings.general.exports.take(),
            ..general
        };
        self.controls = Controls::new(Layouts::from_tables(&tables));
        self.keys = KeyNames::from_tables(&tables);
        self.themes = Themes::open(&data);
        self.presets = Presets::open(&data);
        self.library = Library::open(&data, self.consoles);
        self.menu.forget_arts();
        for &opt in Opt::ALL {
            self.applied(opt);
        }
        self.save_settings();
        Ok(before)
    }

    /// Changes an option for all games, or for this game when it already has its own value.
    pub fn set(&mut self, opt: Opt, value: i32) {
        let layer = if self.alone || self.settings.game.options.contains_key(&opt) {
            &mut self.settings.game
        } else {
            &mut self.settings.general
        };
        layer.set(opt, value);
        self.applied(opt);
    }

    /// An option changed: some of them need more than being read at the next turn.
    pub fn applied(&mut self, opt: Opt) {
        match opt {
            Opt::Language => self.texts = Texts::new(self.settings.get(Opt::Language)),
            Opt::RewindLength => {
                let seconds = self.settings.get(opt) as u32;
                if let Some(playing) = &mut self.playing {
                    playing.session.set_rewind(seconds);
                }
            }
            _ => {}
        }
    }

    /// Keeps the notes being written, once their page is left.
    fn save_notes(&mut self) {
        let Some((hash, notes)) = self.menu.notes.take() else {
            return;
        };
        let known = self.library.find(&hash).map(|game| &game.sheet.notes);
        if known.is_some_and(|known| *known != notes)
            && let Err(error) = self.library.change(&hash, |file| file.sheet.notes = notes)
        {
            self.say_error(&error);
        }
    }

    /// Opens a page, or goes back to the game.
    pub fn go(&mut self, page: Option<Page>) {
        self.controls.release_all();
        self.save_settings();
        self.save_notes();
        self.menu.writes = false;
        self.page = page;
        if self.page.is_none() {
            self.paused = false;
        }
    }

    pub fn save(&mut self, slot: Slot) {
        let Some(playing) = &mut self.playing else {
            return;
        };
        match playing.session.save(slot, unix_time()) {
            Ok(()) => self.say(self.texts.with("saved", "slot", &self.slot_name(slot))),
            Err(error) => self.say_error(&error),
        }
    }

    pub fn load(&mut self, slot: Slot) {
        self.end_film();
        let Some(playing) = &mut self.playing else {
            return;
        };
        match playing.session.load(slot) {
            Ok(()) => {
                playing.jumped = true;
                playing.fault = false;
                self.say(self.texts.with("loaded", "slot", &self.slot_name(slot)));
            }
            Err(error) => self.say_error(&error),
        }
    }

    pub fn slot_name(&self, slot: Slot) -> String {
        match slot {
            Slot::User(number) => (number + 1).to_string(),
            Slot::Auto(number) => self
                .texts
                .with("slot-auto", "number", &(number + 1).to_string()),
            Slot::Resume => self.texts.get("slot-resume"),
            Slot::BeforeCheat => self.texts.get("slot-before-cheat"),
        }
    }

    pub fn undo(&mut self) {
        self.end_film();
        let Some(playing) = &mut self.playing else {
            return;
        };
        match playing.session.undo() {
            Ok(true) => {
                playing.jumped = true;
                self.say(self.texts.get("undone"));
            }
            Ok(false) => self.say(self.texts.get("nothing-to-undo")),
            Err(error) => self.say_error(&error),
        }
    }

    pub fn restart(&mut self) {
        self.end_film();
        if let Some(playing) = &mut self.playing {
            playing.session.restart();
            playing.jumped = true;
            playing.fault = false;
            self.page = None;
            self.paused = false;
        }
    }

    pub fn command(&mut self, command: Command) {
        match command {
            // Held: they are read at each frame.
            Command::Rewind | Command::FastForward => {}
            Command::Menu => self.go(match self.page {
                None => Some(Page::Pause),
                Some(_) => None,
            }),
            Command::Pause => self.paused = !self.paused,
            Command::FastForwardSwitch => self.fast = !self.fast,
            Command::SlowMotion => self.slow = !self.slow,
            Command::NextFrame => (self.paused, self.step) = (true, true),
            Command::Save => self.save(Slot::User(self.slot)),
            Command::Load => self.load(Slot::User(self.slot)),
            Command::NextSlot | Command::PreviousSlot => {
                let step = if command == Command::NextSlot {
                    1
                } else {
                    USER_SLOTS - 1
                };
                self.slot = (self.slot + step) % USER_SLOTS;
                let slot = self.slot_name(Slot::User(self.slot));
                self.say(self.texts.with("slot-chosen", "slot", &slot));
            }
            Command::Undo => self.undo(),
            Command::Restart => self.restart(),
            Command::Screenshot => self.photo = true,
            Command::FullScreen => {
                self.set(Opt::FullScreen, 1 - self.settings.get(Opt::FullScreen));
                self.save_settings();
            }
            Command::Louder | Command::Quieter => {
                let step = if command == Command::Louder { 5 } else { -5 };
                let volume = (self.settings.get(Opt::Volume) + step).clamp(0, 100);
                self.set(Opt::Volume, volume);
                self.say(self.texts.with("volume-now", "value", &volume.to_string()));
            }
            Command::Mute => self.set(Opt::Mute, 1 - self.settings.get(Opt::Mute)),
        }
    }

    /// The console whose game is played, or a usual one.
    pub fn info(&self) -> &'static ConsoleInfo {
        let playing = self.playing.as_ref();
        self.consoles[playing.map_or(0, |playing| playing.console)].info
    }

    /// The theme of the picture, or the usual one.
    pub fn theme(&self, part: Part) -> Theme {
        self.themes
            .find(self.settings.theme(part).unwrap_or_default())
    }

    /// The theme of a part that does not need one.
    fn other_theme(&self, part: Part) -> Option<Theme> {
        self.themes.known(self.settings.theme(part)?)
    }

    pub fn look(&self) -> Look {
        let settings = &self.settings;
        // A theme being changed is seen at once.
        let draft = |part| match (&self.menu.draft, &self.page) {
            (Some(draft), Some(Page::Themes(page))) if *page == part => {
                Some(themes::sorted(draft.theme.colours))
            }
            _ => None,
        };
        let theme = draft(Part::Picture).unwrap_or_else(|| self.theme(Part::Picture).colours);
        let other = |part| {
            let known = || self.other_theme(part).map(|theme| theme.colours);
            draft(part).or_else(known)
        };
        let lines = self
            .playing
            .as_ref()
            .map_or(0, |playing| playing.session.shown().bar);
        let (mode, grid, ghosting) = match settings.get(Opt::PictureMode) {
            0 => (Mode::Lcd, Opt::Grid, Opt::Ghosting),
            _ => {
                let flat_shades = settings.is_on(Opt::FlatShades);
                (Mode::Hd { flat_shades }, Opt::GridHd, Opt::GhostingHd)
            }
        };
        Look {
            mode,
            theme,
            bottom: other(Part::Bottom),
            bar: other(Part::Bar)
                .filter(|_| lines > 0)
                .map(|theme| Bar { lines, theme }),
            flicker: settings.is_on(Opt::Flicker),
            ghosting: settings.part(ghosting),
            grid: settings.part(grid),
            shadow: settings.part(Opt::Shadow),
            lines: settings.part(Opt::Scanlines),
            glow: settings.part(Opt::Glow),
            curve: settings.part(Opt::Curve),
            brightness: settings.part(Opt::Brightness),
            contrast: settings.part(Opt::Contrast),
            saturation: settings.part(Opt::Saturation),
            gamma: settings.part(Opt::Gamma),
            warmth: settings.part(Opt::Warmth),
        }
    }

    fn speed(&self) -> Speed {
        if self.controls.holds(Command::FastForward) != self.fast {
            return match self.settings.get(Opt::FastSpeed) {
                3 => Speed::Fastest,
                times => Speed::Times(f64::from(times + 2)),
            };
        }
        if self.slow {
            return Speed::Times(f64::from(self.settings.get(Opt::SlowSpeed)) / 100.0);
        }
        Speed::Times(1.0)
    }

    fn volume(&self) -> f32 {
        if self.settings.is_on(Opt::Mute) {
            return 0.0;
        }
        let background = match self.settings.get(Opt::Background) {
            _ if self.focused => 1.0,
            0 => 1.0,
            1 => 0.3,
            _ => 0.0,
        };
        self.settings.part(Opt::Volume) * background
    }

    /// A numbered name that does not exist yet, in one of the folders of the data.
    fn free_path(&self, folder: &str, game: &str, extension: &str) -> PathBuf {
        let folder = self.folders.data.join(folder);
        let name = file_name(game);
        let path = |number| folder.join(format!("{name} {number:03}.{extension}"));
        let mut number = 1;
        while path(number).exists() {
            number += 1;
        }
        path(number)
    }

    /// Records the session from this moment on.
    pub fn record(&mut self) {
        self.end_film();
        if let Some(playing) = &mut self.playing {
            playing.session.record();
        }
    }

    /// Ends the recording and writes its file, or ends the replay and goes back to the game.
    pub fn end_film(&mut self) {
        let Some(playing) = &mut self.playing else {
            return;
        };
        if let Some(FilmState::Playing(..)) = playing.session.film() {
            playing.jumped = true;
            playing.fault = false;
        }
        let replay = match playing.session.end_film() {
            Ok(Some(replay)) => replay,
            Ok(None) => return,
            Err(error) => return self.say_error(&error),
        };
        let name = playing.name.clone();
        let path = self.free_path("replays", &name, "csreplay");
        match cartshard_files::write(&path, &replay.to_bytes()) {
            Ok(()) => {
                let path = path.display().to_string();
                self.say(self.texts.with("replay-saved", "path", &path));
            }
            Err(error) => self.say_error(&error),
        }
    }

    /// Shows a recording of the game being played.
    pub fn play_film(&mut self, file: &Path) {
        self.end_film();
        let Some(playing) = &mut self.playing else {
            return self.say(self.texts.get("replay-needs-game"));
        };
        let replay = read_replay(file);
        let result = replay.and_then(|replay| Ok(playing.session.play_film(replay)?));
        match result {
            Ok(()) => {
                playing.jumped = true;
                playing.fault = false;
                self.go(None);
            }
            Err(error) => self.say_error(&error),
        }
    }

    /// Minutes and seconds of a number of frames.
    pub fn length(&self, frames: usize) -> String {
        let info = self.info();
        let clocks = frames as u64 * u64::from(info.clocks_per_frame);
        let seconds = clocks / u64::from(info.clock_hz);
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }

    /// Writes a screenshot under a name that does not exist yet.
    fn write_photo(&mut self, image: &Image) -> Result<PathBuf, Box<dyn Error>> {
        let playing = self.playing.as_ref().ok_or("no game is open")?;
        let info = playing.session.console().info();
        let shown = self.free_path("screenshots", &playing.name, "png");
        cartshard_files::write(
            &shown,
            &cartshard_files::png::write(
                image.width as usize,
                image.height as usize,
                &image.pixels,
            ),
        )?;
        let look = self.look();
        let mut small = Vec::new();
        for (y, line) in playing
            .session
            .shown()
            .pixels
            .chunks(info.width)
            .enumerate()
        {
            let theme = look.theme_at(y, info.height, 1);
            for &shade in line {
                let [r, g, b] = theme[usize::from(shade & 3)];
                small.extend([r, g, b, 0xFF]);
            }
        }
        let small = cartshard_files::png::write(info.width, info.height, &small);
        cartshard_files::write(&shown.with_extension("original.png"), &small)?;
        Ok(shown)
    }

    /// The files of a game with this name in one of the folders of the data, the last one first.
    pub fn files_of(&self, folder: &str, game: &str) -> Vec<PathBuf> {
        let game = file_name(game);
        let entries = std::fs::read_dir(self.folders.data.join(folder));
        let mut paths: Vec<PathBuf> = entries
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                stem.rsplit_once(' ').is_some_and(|(name, number)| {
                    name == game && number.bytes().all(|c| c.is_ascii_digit())
                })
            })
            .collect();
        paths.sort();
        paths.reverse();
        paths
    }

    /// Where the saves are: next to the other data, unless the user chose a folder.
    pub fn saves_folder(&self) -> &Path {
        let chosen = self.settings.general.saves.as_ref();
        chosen.map_or(&self.folders.data, |path| Path::new(path))
    }

    /// Keeps the saves in another folder from now on, or in the usual one again. Those that it does not have are copied, and
    /// nothing is replaced or deleted.
    pub fn choose_saves(&mut self, folder: Option<&Path>) {
        let chosen = match folder.map(Path::to_str) {
            Some(None) => return self.say(self.texts.get("saves-wrong-name")),
            chosen => chosen.flatten().map(str::to_owned),
        };
        let from = self.saves_folder().to_owned();
        let to = folder.unwrap_or(&self.folders.data).to_owned();
        match saves::copy(&from, &to) {
            Ok(count) => {
                self.settings.general.saves = chosen;
                if let Some(playing) = &mut self.playing {
                    playing.session.saves = Saves::new(&to, &playing.hash);
                }
                self.save_settings();
                self.say(self.texts.with("saves-moved", "count", &count.to_string()));
            }
            Err(error) => self.say_error(&error),
        }
    }

    /// The saves of a game that is not being played.
    pub fn saves_of(&self, hash: &Hash) -> Vec<(Slot, SavedState)> {
        let saves = Saves::new(self.saves_folder(), hash);
        let read = |slot| Some((slot, saves.read(slot).ok()??));
        Slot::all().filter_map(read).collect()
    }

    /// Adds what was found at a path, and says it.
    pub fn add_games(&mut self, path: &Path) -> Vec<Hash> {
        let added = self.library.add(path);
        let mut text = if added.found.is_empty() {
            self.texts.get("no-game-found")
        } else {
            self.texts
                .with("games-added", "count", &added.new.to_string())
        };
        if !added.damaged.is_empty() {
            text.push(' ');
            text.push_str(&self.texts.with(
                "files-damaged",
                "count",
                &added.damaged.len().to_string(),
            ));
        }
        for file in added.damaged {
            if !self.menu.damaged.contains(&file) {
                self.menu.damaged.push(file);
            }
        }
        self.say(text);
        if let Err(error) = self.library.save() {
            self.say_error(&error);
        }
        added.found
    }

    /// Opens what the command line gives: a file, or a game of the library by its hash, as a shortcut does.
    pub fn launch(&mut self, argument: PathBuf) {
        let hash = argument.to_str().and_then(read_hash);
        match hash.filter(|hash| self.library.find(hash).is_some()) {
            Some(hash) => self.open_game(&hash),
            None => self.dropped(argument),
        }
    }

    /// Makes a file that starts this game.
    pub fn make_shortcut(&mut self, hash: &Hash) {
        let (Some(shortcuts), Some(game)) = (&self.shortcuts, self.library.find(hash)) else {
            return;
        };
        let icon = Art::Picture.path(&self.folders.data, hash);
        let icon = Some(&*icon).filter(|icon| icon.exists());
        match shortcuts.write(&game.sheet.name, hash, icon) {
            Ok(path) => {
                let path = path.display().to_string();
                self.say(self.texts.with("shortcut-made", "path", &path));
            }
            Err(error) => self.say_error(&error),
        }
    }

    /// Starts a game, or shows its sheet when it was never confirmed.
    pub fn open_game(&mut self, hash: &Hash) {
        let known = self
            .library
            .find(hash)
            .is_some_and(|game| game.sheet.last > 0);
        if !known {
            self.leave();
            return self.go(Some(Page::Sheet(*hash)));
        }
        if let Err(error) = self.play(hash) {
            self.say_error(&error);
        }
    }

    /// Every address can hold the number again.
    pub fn search_again(&mut self) {
        if let Some(playing) = &mut self.playing {
            playing.search = Some(Search::new(playing.session.ram()));
        }
    }

    /// Tells the search what happened to the number.
    pub fn answer(&mut self, change: Change) {
        if let Some(playing) = &mut self.playing
            && let Some(search) = &mut playing.search
        {
            search.keep(playing.session.ram(), change);
        }
    }

    /// Keeps a new cheat, turned off.
    pub fn add_cheat(&mut self, name: &str, address: u16, format: Format, number: u16) {
        let Some(value) = format.store(number) else {
            return;
        };
        let name: String = name.chars().filter(|c| !c.is_control()).collect();
        self.keep_cheats(vec![Cheat {
            name: name.trim().into(),
            address,
            value,
            size: format.size(),
            imported: false,
            on: false,
            tried: false,
        }]);
    }

    fn keep_cheats(&mut self, new: Vec<Cheat>) {
        if let Some(playing) = &mut self.playing {
            playing.cheats.add(new);
            if let Err(error) = playing.cheats.save() {
                self.say_error(&error);
            }
        }
    }

    pub fn remove_cheat(&mut self, index: usize) {
        self.turn_cheat(index, false);
        if let Some(playing) = &mut self.playing
            && index < playing.cheats.list.len()
        {
            playing.cheats.list.remove(index);
            if let Err(error) = playing.cheats.save() {
                self.say_error(&error);
            }
        }
    }

    pub fn turn_cheat(&mut self, index: usize, on: bool) {
        let Some(playing) = &mut self.playing else {
            return;
        };
        let Some(cheat) = playing.cheats.list.get_mut(index) else {
            return;
        };
        if on && !cheat.tried {
            // A wrong value can block the game: there must be a way back.
            if let Err(error) = playing.session.save(Slot::BeforeCheat, unix_time()) {
                return self.say_error(&error);
            }
            cheat.tried = true;
        }
        cheat.on = on;
        let on = playing.cheats.list.iter().filter(|cheat| cheat.on);
        playing.session.kept = on.flat_map(Cheat::bytes).collect();
    }

    /// Copies the chosen cheats to a new file for someone else.
    pub fn export_cheats(&self, chosen: &[bool]) -> Result<PathBuf, Box<dyn Error>> {
        let playing = self.playing.as_ref().ok_or("no game is open")?;
        let folder = self.folders.data.join("exports");
        let name = file_name(&playing.name);
        let path = std::iter::once(folder.join(format!("{name}.cscheat")))
            .chain((2..).map(|number| folder.join(format!("{name} {number}.cscheat"))))
            .find(|path| !path.exists())
            .ok_or("no free name")?;
        let cheats = playing.cheats.list.iter().zip(chosen);
        let cheats: Vec<_> = cheats
            .filter(|(_, chosen)| **chosen)
            .map(|(cheat, _)| cheat.clone())
            .collect();
        cheats::export(&path, &playing.hash, &cheats)?;
        Ok(path)
    }

    /// Shows the cheats of a file. They are kept when the user agrees.
    pub fn import_cheats(&mut self, file: &Path) {
        let Some(playing) = &mut self.playing else {
            return self.say(self.texts.get("cheats-need-game"));
        };
        let ram = playing.session.ram().len();
        match cheats::import(file, &playing.hash, ram) {
            Ok(found) => {
                self.menu.import = found;
                self.go(Some(Page::ImportCheats));
            }
            Err(Refused::OtherGame) => self.say(self.texts.get("cheats-other-game")),
            Err(Refused::NotCheats) => self.say(self.texts.get("cheats-wrong-file")),
        }
    }

    /// Proposes a theme with the colours of a file.
    pub fn import_palette(&mut self, file: &Path, part: Part) {
        let bytes = cartshard_files::read(file, 1 << 16);
        let colours = bytes.ok().and_then(|bytes| {
            let palette = themes::read_palette(std::str::from_utf8(&bytes).ok()?);
            themes::from_palette(&palette)
        });
        let Some(colours) = colours else {
            return self.say(self.texts.get("palette-wrong"));
        };
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        self.go(Some(Page::Themes(part)));
        self.menu.propose(&self.themes, &name, colours);
    }

    pub fn accept_cheats(&mut self) {
        let found = std::mem::take(&mut self.menu.import);
        self.keep_cheats(found);
        self.go(Some(Page::Cheats));
    }

    /// The saves of the game being played, for the menus.
    pub fn saved(&self, slot: Slot) -> Option<SavedState> {
        self.playing.as_ref()?.session.saves.read(slot).ok()?
    }

    pub fn has_stopped(&self) -> bool {
        self.playing.as_ref().is_some_and(|playing| playing.fault)
    }
}

/// Closing the window must keep the game, like leaving it from the menu.
impl Drop for Program {
    fn drop(&mut self) {
        self.save_notes();
        self.leave();
        self.save_settings();
    }
}

impl App for Program {
    fn console(&self) -> &'static ConsoleInfo {
        self.info()
    }

    fn view(&self) -> View {
        let part = |opt| self.settings.part(opt);
        View {
            title: match &self.playing {
                Some(playing) => format!("{} - Cartshard", playing.name),
                None => "Cartshard".into(),
            },
            quit: self.quit,
            menu: self.page.is_some(),
            fullscreen: self.settings.is_on(Opt::FullScreen),
            monitor: self.settings.get(Opt::Monitor) as usize,
            exact: self.settings.get(Opt::PictureSize) == 0,
            wait_for_screen: self.settings.is_on(Opt::WaitForScreen),
            smooth: self.settings.is_on(Opt::Smooth),
            dark: self.settings.is_on(Opt::Dark),
            calm: self.settings.is_on(Opt::Flashes),
            speed: self.speed(),
            dead_zone: part(Opt::DeadZone),
            vibration: part(Opt::Vibration),
            look: self.look(),
            retroarch: self.settings.retroarch().map(PathBuf::from),
            sound: Sound {
                mode: match self.settings.get(Opt::SoundMode) {
                    0 => SoundMode::Original,
                    1 => SoundMode::Clean,
                    _ => SoundMode::Hd {
                        strength: part(Opt::HdStrength),
                    },
                },
                volume: self.volume(),
                channels: [
                    part(Opt::ChannelA),
                    part(Opt::ChannelB),
                    part(Opt::ChannelC),
                ],
                tone: Tone {
                    bass: self.settings.get(Opt::Bass) as f32,
                    treble: self.settings.get(Opt::Treble) as f32,
                    width: part(Opt::Width),
                    room: part(Opt::Room),
                },
                night: self.settings.is_on(Opt::Night),
            },
        }
    }

    fn key_name(&mut self, key: Input, name: &str) {
        self.keys.learn(key, name);
    }

    fn input(&mut self, device: &str, input: Input, pressed: bool) -> bool {
        self.menu.with_pad = matches!(input, Input::Pad(_));
        if matches!(input, Input::Pad(_)) && self.menu.last_pad != device {
            self.menu.last_pad = device.to_owned();
        }
        if self.page.is_some() {
            return crate::menus::input(self, device, input, pressed);
        }
        if pressed {
            for command in self.controls.press(device, input) {
                self.command(command);
            }
        } else {
            self.controls.release(device, input);
        }
        true
    }

    fn unplugged(&mut self, device: &str) {
        self.controls.unplugged(device);
        if self.page.is_none() && self.settings.is_on(Opt::AutoPause) {
            self.go(Some(Page::Pause));
        }
    }

    fn icon(&self) -> Option<Image> {
        // An exported game looks like a program of its own.
        let game = self.library.games.first().filter(|_| self.alone);
        let picture = game.and_then(|game| self.library.art(&game.hash, Art::Picture));
        let picture = picture.or_else(|| png::read(ICON).ok())?;
        Some(Image {
            width: picture.width as u32,
            height: picture.height as u32,
            pixels: picture.pixels,
        })
    }

    fn focused(&mut self, focused: bool) {
        self.focused = focused;
        self.controls.release_all();
    }

    fn dropped(&mut self, file: PathBuf) {
        if file
            .extension()
            .is_some_and(|extension| extension == "toml")
        {
            // The two kinds of files have the same end.
            if let Ok(name) = self.presets.import(&file) {
                return self.say(self.texts.with("preset-added", "name", &name));
            }
            match self.themes.import(&file) {
                Ok(name) => self.say(self.texts.with("theme-added", "name", &name)),
                Err(error) => self.say_error(&error),
            }
            return;
        }
        if file.extension().is_some_and(themes::is_palette) {
            return self.import_palette(&file, Part::Picture);
        }
        if file
            .extension()
            .is_some_and(|extension| extension == "cscheat")
        {
            return self.import_cheats(&file);
        }
        if file
            .extension()
            .is_some_and(|extension| extension == "csreplay")
        {
            return self.play_film(&file);
        }
        if self.alone {
            return;
        }
        if let [hash] = self.add_games(&file)[..] {
            self.open_game(&hash);
        }
    }

    fn frame(&mut self) -> Option<Heard<'_>> {
        let away = !self.focused && self.settings.is_on(Opt::AutoPause);
        if self.page.is_some() || away {
            return None;
        }
        let playing = self.playing.as_mut()?;
        let info = playing.session.console().info();
        let rate = f64::from(info.clock_hz) / f64::from(info.clocks_per_frame);
        let period = (rate / f64::from(self.settings.get(Opt::TurboSpeed))).round() as u32;
        let rewind = self.controls.holds(Command::Rewind);
        let buttons = self.controls.turn(
            info.buttons,
            period.max(2),
            self.settings.is_on(Opt::Opposites),
        );
        if rewind {
            playing.session.back();
            playing.jumped = true;
            playing.fault = false;
            return Some(Heard {
                writes: &[],
                registers: None,
                audible: false,
            });
        }
        let film = playing.session.film();
        let shows_film = matches!(film, Some(FilmState::Playing(..)));
        // A fault or another picture also ends a replay. Then it is the turn of the player: not at once.
        let exact = playing.session.is_exact();
        let ends = match film {
            Some(FilmState::Playing(shown, all)) => shown >= all || playing.fault || !exact,
            _ => false,
        };
        if ends {
            self.end_film();
            self.paused = true;
            self.say(if exact {
                self.texts.get("replay-ended")
            } else {
                self.texts.get("replay-different")
            });
            return None;
        }
        if (self.paused && !std::mem::take(&mut self.step)) || playing.fault {
            return None;
        }
        let registers = std::mem::take(&mut playing.jumped)
            .then(|| playing.session.console().sound_registers());
        playing.session.ahead = self.settings.get(Opt::RunAhead) as u32;
        playing.session.run_frame(buttons);
        if !shows_film {
            playing.frames += 1;
            playing.unsaved += 1;
        }
        let interval = f64::from(self.settings.get(Opt::AutoSave)) * 60.0 * rate;
        let mut problem = None;
        if let Some(fault) = playing.session.out.fault {
            playing.fault = true;
            problem = Some(
                self.texts
                    .with("game-stopped", "reason", &fault.to_string()),
            );
        } else if !shows_film && interval > 0.0 && playing.unsaved as f64 >= interval {
            playing.unsaved = 0;
            let slot = playing.session.saves.next_auto();
            let time = unix_time();
            let result = playing
                .session
                .save(slot, time)
                .and_then(|()| playing.session.save(Slot::Resume, time));
            problem = result
                .err()
                .map(|error| self.texts.with("problem", "text", &error.to_string()));
        }
        if let Some(text) = problem {
            self.fail(text);
        }
        if film.is_some_and(|film| film == FilmState::Recording(LONGEST_FILM)) {
            self.end_film();
        }
        let playing = self.playing.as_ref()?;
        Some(Heard {
            writes: &playing.session.out.sound,
            registers,
            audible: true,
        })
    }

    fn picture(&self) -> Option<&[u8]> {
        Some(&self.playing.as_ref()?.session.shown().pixels)
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        crate::menus::show(self, ui);
    }

    fn retroarch_refused(&mut self, reason: &str) {
        self.fail(self.texts.with("retroarch-refused", "text", reason));
    }

    fn chime(&mut self) -> Option<Chime> {
        let chime = self.menu.chime.take();
        chime.filter(|_| self.settings.is_on(Opt::MenuSounds))
    }

    fn times(&mut self, times: [Time; 4]) {
        self.times = times;
    }

    fn card(&mut self, name: &str) {
        self.card = name.to_owned();
    }

    fn wants_photo(&mut self) -> bool {
        std::mem::take(&mut self.photo)
    }

    fn photo(&mut self, image: Image) {
        match self.write_photo(&image) {
            Ok(path) => {
                let path = path.file_name().unwrap_or_default().to_string_lossy();
                self.say(self.texts.with("photo-saved", "path", &path));
            }
            Err(error) => self.say_error(&error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{ANY_PAD, Action, KEYBOARD};
    use crate::menus::RESET;
    use crate::settings;
    use crate::testing::{Folder, folder};
    use cartshard_core::{Format, sha256};
    use cartshard_gamate::{CONSOLE, LANTERN_RUN};

    fn key(name: &str) -> Input {
        name.parse().unwrap()
    }

    /// The program of someone who already answered the questions of the first launch.
    fn open(folder: &Path) -> Program {
        std::fs::create_dir_all(folder.join("settings")).unwrap();
        let mut settings = std::fs::OpenOptions::new();
        let settings = settings.create(true).append(true);
        settings
            .open(folder.join("settings/settings.toml"))
            .unwrap();
        open_new(folder)
    }

    fn open_new(folder: &Path) -> Program {
        let folders = Folders {
            settings: folder.join("settings"),
            data: folder.join("data"),
        };
        Program::open(folders, &[CONSOLE])
    }

    /// Lantern Run in the library, and started.
    fn started(name: &str) -> (Folder, Program) {
        let folder = folder(name);
        std::fs::write(folder.join("Lantern Run.bin"), LANTERN_RUN).unwrap();
        let mut program = open(&folder);
        program.library.add(&folder.join("Lantern Run.bin"));
        program.library.save().unwrap();
        program.play(&hash()).unwrap();
        (folder, program)
    }

    fn hash() -> Hash {
        sha256(LANTERN_RUN)
    }

    fn frames(program: &mut Program, count: usize) -> usize {
        (0..count).filter(|_| program.frame().is_some()).count()
    }

    fn tap(program: &mut Program, name: &str) {
        program.input(KEYBOARD, key(name), true);
        program.input(KEYBOARD, key(name), false);
    }

    fn picture(program: &Program) -> Vec<u8> {
        program.picture().unwrap().to_vec()
    }

    #[test]
    fn a_game_runs_and_the_menu_stops_it() {
        let (_folder, mut program) = started("menu");
        assert_eq!(frames(&mut program, 10), 10);
        assert!(!program.view().menu);
        tap(&mut program, "Escape");
        assert!(program.view().menu);
        assert_eq!(frames(&mut program, 10), 0);
        tap(&mut program, "Escape");
        assert_eq!(frames(&mut program, 10), 10);
    }

    #[test]
    fn hotkeys_save_and_load_the_chosen_slot() {
        let (_folder, mut program) = started("hotkeys");
        frames(&mut program, 30);
        // The game does not read the buttons at every frame.
        program.input(KEYBOARD, key("Enter"), true);
        frames(&mut program, 4);
        program.input(KEYBOARD, key("Enter"), false);
        frames(&mut program, 20);
        tap(&mut program, "F7");
        tap(&mut program, "F5");
        let saved = picture(&program);
        assert!(
            program
                .playing
                .as_ref()
                .unwrap()
                .session
                .saves
                .read(Slot::User(1))
                .unwrap()
                .is_some()
        );
        frames(&mut program, 40);
        assert!(picture(&program) != saved);
        tap(&mut program, "F8");
        assert!(picture(&program) == saved);
        tap(&mut program, "F9");
        assert!(picture(&program) != saved, "the load is undone");
    }

    #[test]
    fn the_hd_picture_changes_the_look_and_never_the_game() {
        let (_folder, mut lcd) = started("picture-lcd");
        let (_folder, mut hd) = started("picture-hd");
        assert_eq!(lcd.view().look.mode, Mode::Lcd);
        assert!(lcd.view().look.grid > 0.0 && lcd.view().look.ghosting > 0.0);

        hd.settings.general.set(Opt::PictureMode, 1);
        let look = hd.view().look;
        assert_eq!(look.mode, Mode::Hd { flat_shades: true });
        // They imitate the original screen, so the HD picture starts without them.
        assert_eq!((look.grid, look.ghosting), (0.0, 0.0));
        hd.settings.general.set(Opt::GridHd, 20);
        hd.settings.general.set(Opt::GhostingHd, 40);
        let look = hd.view().look;
        assert_eq!((look.grid, look.ghosting), (0.2, 0.4));
        hd.settings.general.set(Opt::FlatShades, 0);
        assert_eq!(hd.view().look.mode, Mode::Hd { flat_shades: false });

        frames(&mut lcd, 120);
        frames(&mut hd, 120);
        assert!(picture(&lcd) == picture(&hd));
        let state = |program: &Program| {
            let mut state = cartshard_core::StateWriter::default();
            let session = &program.playing.as_ref().unwrap().session;
            session.console().save(&mut state);
            state.0
        };
        assert!(state(&lcd) == state(&hd));
    }

    #[test]
    fn the_sound_mode_is_chosen_for_all_games_or_one_and_never_changes_the_game() {
        let (_folder, mut original) = started("sound-original");
        let (_folder, mut clean) = started("sound-clean");
        assert_eq!(original.view().sound.mode, SoundMode::Original);

        clean.settings.general.set(Opt::SoundMode, 1);
        assert_eq!(clean.view().sound.mode, SoundMode::Clean);
        clean.settings.game.set(Opt::SoundMode, 0);
        assert_eq!(clean.view().sound.mode, SoundMode::Original);
        clean.settings.general.set(Opt::SoundMode, 0);
        clean.settings.game.set(Opt::SoundMode, 1);
        assert_eq!(clean.view().sound.mode, SoundMode::Clean);

        let (_folder, mut hd) = started("sound-hd");
        hd.settings.general.set(Opt::SoundMode, 2);
        assert_eq!(hd.view().sound.mode, SoundMode::Hd { strength: 0.5 });
        hd.settings.game.set(Opt::HdStrength, 80);
        assert_eq!(hd.view().sound.mode, SoundMode::Hd { strength: 0.8 });

        let played = |program: &mut Program| {
            let mut writes = Vec::new();
            for _ in 0..120 {
                writes.push(program.frame().unwrap().writes.to_vec());
            }
            let mut state = cartshard_core::StateWriter::default();
            let session = &program.playing.as_ref().unwrap().session;
            session.console().save(&mut state);
            (writes, state.0)
        };
        let original = played(&mut original);
        assert!(original == played(&mut clean));
        assert!(original == played(&mut hd));
    }

    /// The menus without a window: what they show, and a click on one of their texts.
    #[derive(Default)]
    struct Screen(egui::Context);

    /// A text of the menus.
    struct Shown {
        text: String,
        middle: egui::Pos2,
        /// Its right side, with the edge of its button, is not cut off.
        whole: bool,
    }

    impl Screen {
        fn shapes(
            &self,
            program: &mut Program,
            size: [f32; 2],
            events: Vec<egui::Event>,
        ) -> Vec<egui::epaint::ClippedShape> {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())),
                events,
                ..Default::default()
            };
            let mut output = self.0.run_ui(input, |ui| program.menus(ui));
            let shapes = std::mem::take(&mut output.shapes);
            output.drop_without_applying_deltas();
            shapes
        }

        /// In a window as wide as it usually is at first, on a whole screen. It is high enough for the longest page: other tests scroll.
        fn texts(&self, program: &mut Program, events: Vec<egui::Event>) -> Vec<Shown> {
            let shapes = self.shapes(program, [1920.0, 2400.0], events);
            // A checkbox without a label draws an empty text, which has no place.
            let shown = |shape: egui::epaint::ClippedShape| match shape.shape {
                egui::Shape::Text(text) if !text.galley.text().is_empty() => {
                    let place = text.visual_bounding_rect();
                    Some(Shown {
                        text: text.galley.text().to_owned(),
                        middle: place.center(),
                        whole: place.right() + 8.0 <= shape.clip_rect.right(),
                    })
                }
                _ => None,
            };
            shapes.into_iter().filter_map(shown).collect()
        }

        /// The first time, a page only measures itself.
        fn settled(&self, program: &mut Program) -> Vec<Shown> {
            self.texts(program, Vec::new());
            self.texts(program, Vec::new())
        }

        fn find(&self, program: &mut Program, text: &str) -> Option<egui::Pos2> {
            let mut texts = self.settled(program).into_iter();
            texts
                .find(|shown| shown.text == text && shown.whole)
                .map(|shown| shown.middle)
        }

        fn shows(&self, program: &mut Program, text: &str) -> bool {
            self.find(program, text).is_some()
        }

        fn click(&self, program: &mut Program, text: &str) {
            let pos = self.find(program, text);
            let pos = pos.unwrap_or_else(|| panic!("no text {text:?}"));
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            };
            self.texts(program, vec![egui::Event::PointerMoved(pos)]);
            self.texts(program, vec![button(true)]);
            self.texts(program, vec![button(false)]);
        }
    }

    /// Everything a game does in two seconds: pictures, orders to the sound chip and state.
    fn played(program: &mut Program) -> (Vec<Vec<u8>>, Vec<u8>) {
        let mut seen = Vec::new();
        for _ in 0..120 {
            seen.push(format!("{:?}", program.frame().unwrap().writes).into_bytes());
            seen.push(picture(program));
        }
        let mut state = cartshard_core::StateWriter::default();
        let session = &program.playing.as_ref().unwrap().session;
        session.console().save(&mut state);
        (seen, state.0)
    }

    const LCD: (Mode, SoundMode) = (Mode::Lcd, SoundMode::Original);
    const HD: (Mode, SoundMode) = (
        Mode::Hd { flat_shades: true },
        SoundMode::Hd { strength: 0.5 },
    );

    fn modes(program: &Program) -> (Mode, SoundMode) {
        let view = program.view();
        (view.look.mode, view.sound.mode)
    }

    #[test]
    fn a_profile_sets_the_picture_and_the_sound_and_each_can_still_change_alone() {
        let (_folder, mut program) = started("profile");
        let screen = Screen::default();
        program.settings.general.set(Opt::Grid, 60);
        program.go(Some(Page::Settings(settings::Page::Sound)));
        assert_eq!(modes(&program), LCD);
        assert!(!screen.shows(&mut program, "Custom"));

        screen.click(&mut program, "HD");
        assert_eq!(modes(&program), HD);
        assert!(!screen.shows(&mut program, "Custom"));

        screen.click(&mut program, "Original");
        assert_eq!(modes(&program), (HD.0, LCD.1));
        assert!(screen.shows(&mut program, "Custom"));

        // Every page shows the same choice.
        for page in ["Game", "Picture", "Filters", "Controls", "Program"] {
            screen.click(&mut program, page);
            assert!(screen.shows(&mut program, "Custom"), "{page}");
        }
        screen.click(&mut program, "LCD");
        assert_eq!(modes(&program), LCD);
        assert!(!screen.shows(&mut program, "Custom"));
        // The other options are kept.
        assert_eq!(program.settings.get(Opt::Grid), 60);
    }

    #[test]
    fn a_profile_is_chosen_for_one_game_and_comes_back_after_a_restart() {
        let (folder, mut program) = started("profile-game");
        let screen = Screen::default();
        program.go(Some(Page::Settings(settings::Page::Sound)));
        screen.click(&mut program, "Only for Lantern Run");
        screen.click(&mut program, "HD");
        assert_eq!(modes(&program), HD);

        // For all games, nothing changed.
        screen.click(&mut program, "For all games");
        assert!(!screen.shows(&mut program, "Custom"));
        program.leave();
        assert_eq!(modes(&program), LCD);
        drop(program);

        let mut program = open(&folder);
        assert_eq!(modes(&program), LCD);
        program.play(&hash()).unwrap();
        assert_eq!(modes(&program), HD);
    }

    #[test]
    fn nothing_is_cut_off_in_the_settings() {
        use settings::Page::{Access, Controls, Filters, Game, Picture, Program, Sound};
        let (_folder, mut program) = started("settings-pages");
        // Each option also shows its button to reset it, at the right of everything else.
        for &opt in Opt::ALL {
            program.settings.general.set(opt, opt.spec().default);
        }
        for language in [0, 1] {
            program.settings.general.set(Opt::Language, language);
            program.applied(Opt::Language);
            for page in [Game, Picture, Filters, Sound, Controls, Access, Program] {
                program.go(Some(Page::Settings(page)));
                let mut texts = Screen::default().settled(&mut program);
                let resets = texts.iter().filter(|shown| shown.text == RESET).count();
                let options = Opt::ALL.iter().filter(|opt| opt.works_here());
                let options = options.filter(|opt| opt.spec().page == page);
                assert_eq!(resets, options.count(), "{page:?}, language {language}");
                texts.retain(|shown| !shown.whole);
                let cut: Vec<_> = texts.iter().map(|shown| &shown.text).collect();
                assert_eq!(cut, [""; 0], "{page:?}, language {language}");
            }
            for device in [KEYBOARD, ANY_PAD] {
                program.go(Some(Page::Controls(device.into())));
                let mut texts = Screen::default().settled(&mut program);
                texts.retain(|shown| !shown.whole);
                let cut: Vec<_> = texts.iter().map(|shown| &shown.text).collect();
                assert_eq!(cut, [""; 0], "{device:?}, language {language}");
            }
        }
    }

    #[test]
    fn the_filters_change_the_look_and_never_the_game() {
        let (_folder, mut plain) = started("filters-off");
        let (_folder, mut filtered) = started("filters-on");
        let off = plain.view().look;
        assert_eq!(
            (off.shadow, off.lines, off.glow, off.curve),
            (0.0, 0.0, 0.0, 0.0)
        );
        assert!(!off.flicker && off.bottom.is_none() && off.bar.is_none());

        let general = &mut filtered.settings.general;
        for opt in [Opt::Shadow, Opt::Scanlines, Opt::Glow, Opt::Curve] {
            general.set(opt, 50);
        }
        general.set(Opt::Flicker, 1);
        let on = filtered.view().look;
        assert_eq!(
            (on.shadow, on.lines, on.glow, on.curve),
            (0.5, 0.5, 0.5, 0.5)
        );
        assert!(on.flicker);
        assert!(played(&mut plain) == played(&mut filtered));
    }

    #[test]
    fn the_bottom_and_the_status_bar_can_have_their_own_theme() {
        let (folder, mut program) = started("theme-parts");
        let screen = Screen::default();
        let colours = |name| Themes::open(&folder).find(name).colours;
        frames(&mut program, 30);
        program.go(Some(Page::Settings(settings::Page::Picture)));
        screen.click(&mut program, "Bottom of the picture: none");
        screen.click(&mut program, "Neon");
        assert_eq!(program.look().bottom, Some(colours("Neon")));
        assert_eq!(program.look().theme, colours("Original green"));

        program.go(Some(Page::Settings(settings::Page::Picture)));
        screen.click(&mut program, "Status bar: none");
        screen.click(&mut program, "Ocean");
        // Lantern Run keeps its score in the fixed window.
        let bar = program.look().bar.unwrap();
        assert_eq!((bar.lines, bar.theme), (16, colours("Ocean")));

        // For this game only, no gradient.
        program.menu.for_game = true;
        program.go(Some(Page::Themes(Part::Bottom)));
        screen.click(&mut program, "None");
        assert_eq!(program.look().bottom, None);
        drop(program);
        let mut program = open(&folder);
        assert_eq!(program.look().bottom, Some(colours("Neon")));
        program.play(&hash()).unwrap();
        assert_eq!(program.look().bottom, None);
    }

    #[test]
    fn a_preset_is_kept_dropped_and_applied_to_one_game() {
        let (folder, mut program) = started("preset");
        let screen = Screen::default();
        program.settings.general.set(Opt::Glow, 70);
        program.menu.preset = "Old television".into();
        program.go(Some(Page::Settings(settings::Page::Filters)));
        screen.click(&mut program, "Save this look");
        screen.click(&mut program, "Reset this page");
        assert_eq!(program.look().glow, 0.0);
        let file = std::fs::read_dir(folder.join("data/presets"))
            .unwrap()
            .next();
        let shared = folder.join("shared.toml");
        std::fs::rename(file.unwrap().unwrap().path(), &shared).unwrap();
        drop(program);

        let mut program = open(&folder);
        program.play(&hash()).unwrap();
        program.dropped(shared);
        program.menu.for_game = true;
        program.go(Some(Page::Settings(settings::Page::Filters)));
        screen.click(&mut program, "Old television");
        assert_eq!(program.look().glow, 0.7);
        program.leave();
        assert_eq!(program.look().glow, 0.0, "only for this game");
    }

    #[test]
    fn the_sheet_receives_a_picture_and_keeps_what_was_written() {
        let (folder, mut program) = started("sheet-art");
        program.leave();
        let screen = Screen::default();
        let png = cartshard_files::png::write(1, 1, &[1, 2, 3, 4]);
        std::fs::write(folder.join("cover.png"), png).unwrap();
        program.menu.folder = Some(folder.to_path_buf());
        program.go(Some(Page::Sheet(hash())));
        screen.click(&mut program, "Choose a picture");
        screen.click(&mut program, "cover.png");
        assert_eq!(program.page, Some(Page::Sheet(hash())));
        let art = program.library.art(&hash(), Art::Picture).unwrap();
        assert_eq!(art.pixels, [1, 2, 3, 255]);
        screen.click(&mut program, "Without a picture");
        assert_eq!(program.library.art(&hash(), Art::Picture), None);
    }

    #[test]
    fn a_save_is_loaded_from_the_page_of_the_game() {
        let (_folder, mut program) = started("page-saves");
        frames(&mut program, 100);
        let moment = picture(&program);
        program.save(Slot::User(2));
        program.input(KEYBOARD, key("Enter"), true);
        frames(&mut program, 100);
        assert!(picture(&program) != moment);
        program.leave();
        let screen = Screen::default();
        program.go(Some(Page::Sheet(hash())));
        assert!(screen.shows(&mut program, "Compatibility: not known yet"));
        assert!(screen.shows(&mut program, "Last moment"));
        // The saves of the player come first.
        screen.click(&mut program, "Load");
        assert!(program.playing.is_some() && program.page.is_none());
        assert!(picture(&program) == moment);
    }

    #[test]
    fn the_page_of_a_game_shows_its_screenshots_only() {
        let (_folder, mut program) = started("page-photos");
        let image = || Image {
            width: 2,
            height: 1,
            pixels: vec![1; 8],
        };
        program.photo(image());
        program.photo(image());
        program.playing.as_mut().unwrap().name = "Lantern Run 2".into();
        program.photo(image());
        program.leave();
        assert_eq!(program.files_of("screenshots", "Lantern Run").len(), 2);
        assert_eq!(program.files_of("screenshots", "Lantern Run 2").len(), 1);
        assert!(program.files_of("screenshots", "Lantern").is_empty());
        let screen = Screen::default();
        program.go(Some(Page::Sheet(hash())));
        assert!(screen.shows(&mut program, "Lantern Run 002"));
        assert!(!screen.shows(&mut program, "Lantern Run 2 001"));
    }

    #[test]
    fn a_game_goes_back_to_the_general_settings_from_its_page() {
        let (folder, mut program) = started("page-settings");
        program.settings.game.set(Opt::Grid, 0);
        program.settings.game.set(Opt::Volume, 10);
        program.leave();
        let screen = Screen::default();
        program.go(Some(Page::Sheet(hash())));
        assert!(screen.shows(&mut program, "2 settings of its own"));
        screen.click(&mut program, "Use the general settings");
        assert!(!screen.shows(&mut program, "Use the general settings"));
        let kept = GameFile::read(&folder.join("data"), &hash());
        assert_eq!(kept.settings, Layer::default());
        assert_eq!(kept.sheet.name, "Lantern Run");
    }

    #[test]
    fn the_general_settings_also_come_back_while_the_game_is_played() {
        let (folder, mut program) = started("page-settings-playing");
        program.settings.game.set(Opt::Grid, 0);
        let screen = Screen::default();
        program.go(Some(Page::Sheet(hash())));
        screen.click(&mut program, "Use the general settings");
        assert_eq!(program.settings.game, Layer::default());
        program.leave();
        let kept = GameFile::read(&folder.join("data"), &hash());
        assert_eq!(kept.settings, Layer::default());
    }

    #[test]
    fn the_library_reports_copies_and_damaged_files() {
        let (folder, mut program) = started("report");
        program.leave();
        let screen = Screen::default();
        screen.click(&mut program, "Check the files");
        assert!(screen.shows(&mut program, "Every file is in order."));
        std::fs::create_dir(folder.join("more")).unwrap();
        std::fs::write(folder.join("more/copy.bin"), LANTERN_RUN).unwrap();
        std::fs::write(folder.join("more/broken.zip"), "PK").unwrap();
        program.add_games(&folder.join("more"));
        screen.click(&mut program, "Back");
        screen.click(&mut program, "Check the files");
        assert!(screen.shows(&mut program, "Same game in several files"));
        assert!(screen.shows(&mut program, "Files that cannot be read"));
        assert!(!screen.shows(&mut program, "Every file is in order."));
    }

    #[test]
    fn dark_pictures_are_turned_on_after_a_warning_only() {
        let (_folder, mut program) = started("dark");
        let screen = Screen::default();
        let label = "Clearer motion";
        let warning = "The screen will flash";
        let warns = |program: &mut Program| {
            let texts = screen.settled(program);
            texts.iter().any(|shown| shown.text.starts_with(warning))
        };
        program.go(Some(Page::Settings(settings::Page::Picture)));
        assert!(!warns(&mut program));
        screen.click(&mut program, label);
        assert!(warns(&mut program) && !program.view().dark, "not yet");
        screen.click(&mut program, "Cancel");
        assert!(!warns(&mut program) && !program.view().dark);
        screen.click(&mut program, label);
        screen.click(&mut program, "Turn on");
        assert!(!warns(&mut program) && program.view().dark);
        // Turning it off needs no question.
        screen.click(&mut program, label);
        assert!(!program.view().dark);
    }

    #[test]
    fn the_saves_go_to_a_folder_that_the_user_chooses() {
        let (folder, mut program) = started("saves-folder");
        let cloud = folder.join("cloud");
        std::fs::create_dir(&cloud).unwrap();
        frames(&mut program, 30);
        program.save(Slot::User(0));
        program.save(Slot::User(1));
        let states = |root: &Path| root.join("states").join(crate::saves::hex(&hash()));
        // Another PC already wrote its own first save there.
        std::fs::create_dir_all(states(&cloud)).unwrap();
        let theirs = states(&cloud).join("slot-0.csstate");
        std::fs::write(&theirs, "theirs").unwrap();

        let screen = Screen::default();
        program.menu.folder = Some(cloud.clone());
        program.go(Some(Page::Settings(settings::Page::Program)));
        screen.click(&mut program, "Choose the folder of the saves");
        screen.click(&mut program, "Use this folder");
        assert_eq!(program.page, Some(Page::Settings(settings::Page::Program)));
        assert_eq!(std::fs::read(&theirs).unwrap(), b"theirs", "never replaced");
        assert!(states(&cloud).join("slot-1.csstate").exists(), "copied");
        assert!(
            states(&folder.join("data")).join("slot-1.csstate").exists(),
            "still there"
        );
        // The game being played uses it at once, and the next start too.
        program.go(None);
        program.save(Slot::User(5));
        assert!(states(&cloud).join("slot-5.csstate").exists());
        program.go(None);
        drop(program);
        let mut program = open(&folder);
        assert_eq!(
            program.saves_of(&hash()).len(),
            3,
            "1, 5 and the last moment"
        );

        // Resetting the settings does not lose the saves of sight.
        program.go(Some(Page::Settings(settings::Page::Program)));
        screen.click(&mut program, "Reset everything");
        assert_eq!(program.saves_folder(), cloud);

        // A disk that is not there: the game does not start with other saves.
        std::fs::rename(&cloud, folder.join("away")).unwrap();
        assert!(program.play(&hash()).is_err());
        assert!(!cloud.exists(), "it is not made again");
        program.choose_saves(None);
        program.play(&hash()).unwrap();
        assert_eq!(program.saves_folder(), folder.join("data"));
    }

    #[test]
    #[cfg(feature = "retroarch")]
    fn a_retroarch_filter_is_chosen_for_all_games_or_for_one() {
        let (folder, mut program) = started("retroarch");
        for name in ["soft.slangp", "sharp.slangp"] {
            std::fs::write(folder.join(name), "shaders = 0").unwrap();
        }
        let screen = Screen::default();
        let filters = Page::Settings(settings::Page::Filters);
        let choose = |program: &mut Program, name: &str| {
            program.menu.folder = Some(folder.to_owned());
            program.go(Some(filters.clone()));
            screen.click(program, "Choose a RetroArch filter");
            screen.click(program, name);
            assert_eq!(program.page, Some(filters.clone()));
        };
        let used = |program: &Program| {
            let path = program.view().retroarch?;
            Some(path.file_name()?.to_str()?.to_owned())
        };
        assert_eq!(used(&program), None);
        choose(&mut program, "soft.slangp");
        assert_eq!(used(&program).as_deref(), Some("soft.slangp"));
        assert!(screen.shows(&mut program, "RetroArch filter: soft.slangp"));

        // This game has its own, then none, then the one of all games again.
        screen.click(&mut program, "Only for Lantern Run");
        choose(&mut program, "sharp.slangp");
        assert_eq!(used(&program).as_deref(), Some("sharp.slangp"));
        screen.click(&mut program, "No RetroArch filter");
        assert_eq!(used(&program), None);
        screen.click(&mut program, "Reset this page");
        assert_eq!(used(&program).as_deref(), Some("soft.slangp"));

        program.go(None);
        drop(program);
        let mut program = open(&folder);
        assert_eq!(used(&program).as_deref(), Some("soft.slangp"));
        program.go(Some(filters.clone()));
        screen.click(&mut program, "No RetroArch filter");
        assert_eq!(used(&program), None);
        assert_eq!(program.settings.general.retroarch, None);

        program.retroarch_refused("line 3 is wrong");
        assert!(program.message().unwrap().contains("line 3 is wrong"));
    }

    #[test]
    fn notes_are_kept_for_each_game() {
        let (folder, mut program) = started("notes");
        let screen = Screen::default();
        let write = |program: &mut Program, text: &str| {
            screen.settled(program);
            screen.texts(program, vec![egui::Event::Text(text.into())]);
        };
        program.go(Some(Page::Pause));
        screen.click(&mut program, "Notes");
        assert_eq!(program.page, Some(Page::Notes(hash())));
        // The text has the focus: nothing to click first.
        write(&mut program, "Key under the \"lamp\"");
        tap(&mut program, "Escape");
        assert_eq!(program.page, Some(Page::Pause));

        // Written during a game, read from the page of the game, and closed with the window.
        program.leave();
        program.go(Some(Page::Sheet(hash())));
        screen.click(&mut program, "Notes");
        let shown = screen.settled(&mut program);
        let known = |shown: &Shown| shown.text == "Key under the \"lamp\"";
        assert!(shown.iter().any(known));
        write(&mut program, "\nDoor: 1984");
        drop(program);
        let program = open(&folder);
        let notes = program.library.find(&hash()).unwrap().sheet.notes.clone();
        assert!(notes.contains("Key under the \"lamp\"") && notes.contains("Door: 1984"));
    }

    #[test]
    fn a_letter_that_opens_the_menu_can_still_be_written() {
        let (_folder, mut program) = started("letter");
        let command = vec![Action::Command(Command::Menu)];
        program.controls.set(KEYBOARD, key("KeyM"), command);
        tap(&mut program, "KeyM");
        assert_eq!(program.page, Some(Page::Pause));
        let screen = Screen::default();
        screen.click(&mut program, "Notes");
        screen.settled(&mut program);
        let used = program.input(KEYBOARD, key("KeyM"), true);
        assert!(!used, "the letter goes to the text");
        assert_eq!(program.page, Some(Page::Notes(hash())));
        tap(&mut program, "Escape");
        assert_eq!(program.page, Some(Page::Pause));
        tap(&mut program, "KeyM");
        assert_eq!(program.page, None);
    }

    #[test]
    fn softer_flashes_are_chosen_on_their_page_and_a_shared_look_leaves_them_on() {
        let (_folder, mut program) = started("flashes");
        assert!(!program.view().calm);
        let Program {
            presets,
            settings,
            themes,
            ..
        } = &mut program;
        presets.save("Theirs", settings, themes).unwrap();
        let screen = Screen::default();
        program.go(Some(Page::Settings(settings::Page::Picture)));
        screen.click(&mut program, "Accessibility");
        assert!(screen.shows(&mut program, "Soften flashes"));
        program.settings.general.set(Opt::Flashes, 1);
        assert!(program.view().calm);
        program.go(Some(Page::Settings(settings::Page::Filters)));
        screen.click(&mut program, "Theirs");
        assert!(program.view().calm);
    }

    #[test]
    fn a_layout_for_one_hand_and_simple_presses_are_chosen_in_the_menus() {
        let (folder, mut program) = started("one-hand");
        let screen = Screen::default();
        program.go(Some(Page::Controls(KEYBOARD.into())));
        screen.click(&mut program, "Left hand");
        // The first action of the list: Up.
        screen.click(&mut program, "Press once");
        program.go(None);
        drop(program);
        let mut program = open(&folder);
        let up = Action::Button("Up".into());
        assert_eq!(
            program.controls.layout(KEYBOARD)[&key("KeyW")],
            std::slice::from_ref(&up)
        );
        assert!(program.controls.is_once(&up));
        program.play(&hash()).unwrap();
        program.go(Some(Page::Controls(KEYBOARD.into())));
        screen.click(&mut program, "Press once");
        screen.click(&mut program, "Usual");
        assert!(!program.controls.is_once(&up));
        assert_eq!(
            program.controls.layout(KEYBOARD)[&key("KeyX")],
            [Action::Button("A".into())]
        );

        // The left hand goes back with LB, like the right one with B.
        for button in ["Pad LB", "Pad B"] {
            program.go(Some(Page::Pause));
            assert!(program.input("Xbox", key(button), true));
            assert_eq!(program.page, None);
            program.input("Xbox", key(button), false);
        }
    }

    /// Every page, for a game with a save.
    fn all_pages() -> Vec<Page> {
        use settings::Page as Tab;
        let tabs = [
            Tab::Game,
            Tab::Picture,
            Tab::Filters,
            Tab::Sound,
            Tab::Controls,
            Tab::Access,
            Tab::Program,
        ];
        let mut pages: Vec<Page> = tabs.map(Page::Settings).into();
        pages.extend([
            Page::First(First::Language),
            Page::First(First::Games),
            Page::First(First::Profile),
            Page::Library,
            Page::Sheet(hash()),
            Page::Notes(hash()),
            Page::Pause,
            Page::Resume,
            Page::Slots,
            Page::Cheats,
            Page::Replays,
            Page::Export,
            Page::Files,
            Page::Themes(Part::Picture),
            Page::Controls(KEYBOARD.into()),
            Page::Controls(ANY_PAD.into()),
            Page::Browse(crate::menus::Purpose::Games),
        ]);
        pages
    }

    #[test]
    fn a_screen_reader_has_a_name_for_every_entry() {
        let (_folder, mut program) = started("names");
        frames(&mut program, 10);
        program.save(Slot::User(0));
        // Everything that can be reset has its button, and the editor of colours is open.
        for &opt in Opt::ALL {
            program.settings.general.set(opt, opt.spec().default);
        }
        let colours = program.theme(Part::Picture).colours;
        program.menu.propose(&program.themes, "Mine", colours);
        let mut silent = Vec::new();
        for page in all_pages() {
            let screen = Screen::default();
            screen.0.enable_accesskit();
            program.go(Some(page.clone()));
            screen.settled(&mut program);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    [640.0, 4000.0].into(),
                )),
                ..Default::default()
            };
            let mut output = screen.0.run_ui(input, |ui| program.menus(ui));
            let update = output.platform_output.accesskit_update.take().unwrap();
            output.drop_without_applying_deltas();
            let entries: Vec<_> = screen.0.viewport(|viewport| {
                let all = viewport.prev_pass.widgets.layers();
                let all = all.flat_map(|(_, widgets)| widgets);
                let entries = all.filter(|widget| widget.sense.is_focusable());
                entries.map(|widget| (widget.id, widget.rect)).collect()
            });
            assert!(!entries.is_empty(), "{page:?}");
            for (id, rect) in entries {
                let node = update
                    .nodes
                    .iter()
                    .find(|(node, _)| *node == id.accesskit_id());
                let named = node.is_some_and(|(_, node)| {
                    node.label()
                        .is_some_and(|label| label.chars().any(char::is_alphanumeric))
                        || !node.labelled_by().is_empty()
                });
                if !named {
                    let role = node.map(|(_, node)| node.role());
                    silent.push(format!("{page:?}: {role:?} at {rect:?}"));
                }
            }
        }
        assert!(
            silent.is_empty(),
            "{} silent:\n{}",
            silent.len(),
            silent.join("\n")
        );
    }

    #[test]
    fn everything_fits_in_a_small_window_or_with_a_large_text() {
        let (_folder, mut program) = started("small");
        for &opt in Opt::ALL {
            program.settings.general.set(opt, opt.spec().default);
        }
        frames(&mut program, 10);
        program.save(Slot::User(0));
        let pages = all_pages();
        let mut cut = Vec::new();
        for (language, page) in [0, 1]
            .iter()
            .flat_map(|l| pages.iter().map(move |p| (*l, p)))
        {
            program.settings.general.set(Opt::Language, language);
            program.applied(Opt::Language);
            // The first window with a text at 150 % and at 200 %.
            for size in [[427.0, 400.0], [320.0, 300.0]] {
                program.go(Some(page.clone()));
                let screen = Screen::default();
                screen.shapes(&mut program, size, Vec::new());
                screen.shapes(&mut program, size, Vec::new());
                for shape in screen.shapes(&mut program, size, Vec::new()) {
                    let egui::Shape::Text(text) = shape.shape else {
                        continue;
                    };
                    let over = text.visual_bounding_rect().right() - shape.clip_rect.right();
                    if !text.galley.text().is_empty() && over > 0.0 {
                        cut.push(format!("{size:?} {page:?}: {}", text.galley.text()));
                    }
                }
            }
        }
        assert_eq!(cut, [""; 0]);
    }

    #[test]
    fn the_end_of_every_page_can_be_reached_with_a_large_text() {
        use settings::Page as Tab;
        let (_folder, mut program) = started("large-text");
        for (page, last) in [
            (Page::Pause, "Leave the game"),
            (Page::Resume, "Start from the beginning"),
            (Page::Library, "Lantern Run"),
            (Page::Settings(Tab::Picture), "Reset everything"),
            (Page::Settings(Tab::Program), "Reset everything"),
            (Page::Controls(KEYBOARD.into()), "Reset this page"),
            (Page::Export, "Export"),
            (Page::Cheats, "Start a search"),
        ] {
            program.go(Some(page.clone()));
            let screen = Screen::default();
            // The first window at 200 %. The end must be there after a few turns of the wheel.
            let seen = (0..60).any(|_| {
                let place = egui::Pos2::new(160.0, 250.0);
                let wheel = egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::Vec2::new(0.0, -3.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::default(),
                };
                let events = vec![egui::Event::PointerMoved(place), wheel];
                let shapes = screen.shapes(&mut program, [320.0, 300.0], events);
                shapes.into_iter().any(|shape| match shape.shape {
                    egui::Shape::Text(text) => {
                        let inside = shape
                            .clip_rect
                            .contains(text.visual_bounding_rect().center());
                        text.galley.text() == last && inside
                    }
                    _ => false,
                })
            });
            assert!(seen, "{page:?}: {last}");
        }
    }

    /// The outline of the selected entry, that nothing else has.
    fn outlines(screen: &Screen, program: &mut Program, size: [f32; 2]) -> usize {
        let shapes = screen.shapes(program, size, Vec::new());
        let selected = screen.0.global_style().visuals.widgets.active.bg_stroke;
        let outlined = |shape: &&egui::epaint::ClippedShape| match &shape.shape {
            egui::Shape::Rect(rect) => rect.stroke == selected,
            _ => false,
        };
        shapes.iter().filter(outlined).count()
    }

    #[test]
    fn the_menus_are_beige_unless_dark_green_is_chosen() {
        let (_folder, mut program) = started("beige");
        let screen = Screen::default();
        program.go(Some(Page::Pause));
        let page = |program: &mut Program| {
            screen.settled(program);
            screen.0.global_style().visuals.panel_fill
        };
        assert_eq!(
            page(&mut program),
            egui::Color32::from_rgb(0xCF, 0xC4, 0xAB)
        );
        program.settings.general.set(Opt::MenuColours, 0);
        let [r, g, b, _] = page(&mut program).to_array();
        assert!(g > r && g > b && g < 0x40, "a dark green: {r} {g} {b}");
    }

    #[test]
    fn exactly_one_entry_is_outlined_as_selected() {
        let (_folder, mut program) = started("one-selected");
        let size = [1000.0, 900.0];
        for page in [
            Page::Pause,
            Page::Library,
            Page::Settings(settings::Page::Game),
        ] {
            let screen = Screen::default();
            program.go(Some(page.clone()));
            screen.settled(&mut program);
            press(&screen, &mut program, size, egui::Key::ArrowDown);
            // The page has finished to appear.
            for _ in 0..10 {
                screen.shapes(&mut program, size, Vec::new());
            }
            assert_eq!(outlines(&screen, &mut program, size), 1, "{page:?}");
        }
    }

    #[test]
    fn the_games_are_tiles_side_by_side() {
        let (folder, mut program) = started("tiles");
        program.leave();
        let mut other = LANTERN_RUN.to_vec();
        other[0x7FFF] ^= 1;
        std::fs::write(folder.join("Other.bin"), other).unwrap();
        program.library.add(&folder.join("Other.bin"));
        let screen = Screen::default();
        let first = screen.find(&mut program, "Lantern Run").unwrap();
        let second = screen.find(&mut program, "Other").unwrap();
        assert!((first.y - second.y).abs() < 12.0, "{first} {second}");
        assert!(second.x - first.x > 100.0, "{first} {second}");
    }

    #[test]
    fn x_and_y_of_a_pad_act_on_the_selected_game() {
        let (_folder, mut program) = started("pad-tiles");
        program.leave();
        let (screen, size) = (Screen::default(), [640.0, 600.0]);
        screen.settled(&mut program);
        // Nothing is selected: nothing happens.
        program.menu.selected = None;
        program.input("Xbox", key("Pad Y"), true);
        assert_eq!(program.page, Some(Page::Library));
        for _ in 0..20 {
            if program.menu.selected.is_some() {
                break;
            }
            press(&screen, &mut program, size, egui::Key::ArrowDown);
        }
        let favourite = |program: &Program| program.library.find(&hash()).unwrap().sheet.favourite;
        assert!(!favourite(&program));
        program.input("Xbox", key("Pad X"), true);
        assert!(favourite(&program));
        program.input("Xbox", key("Pad Y"), true);
        assert_eq!(program.page, Some(Page::Sheet(hash())));
    }

    #[test]
    fn the_help_shows_the_buttons_of_the_device_in_use() {
        let (_folder, mut program) = started("hints");
        let screen = Screen::default();
        program.go(Some(Page::Slots));
        assert!(screen.shows(&mut program, "Enter"));
        assert!(!screen.shows(&mut program, "Cross"));
        program.input("DualSense Wireless Controller", key("Pad Up"), true);
        assert!(screen.shows(&mut program, "Cross"));
        assert!(!screen.shows(&mut program, "Enter"));
        program.input(KEYBOARD, key("ArrowUp"), true);
        assert!(screen.shows(&mut program, "Enter"));
    }

    #[test]
    fn the_pause_menu_leaves_the_game_visible() {
        let (_folder, mut program) = started("pause-side");
        let screen = Screen::default();
        program.go(Some(Page::Pause));
        screen.settled(&mut program);
        let shapes = screen.shapes(&mut program, [1280.0, 720.0], Vec::new());
        let right = shapes.iter().filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(rect) if rect.fill.a() > 0 => Some(rect.rect.right()),
            _ => None,
        });
        let right = right.fold(0.0, f32::max);
        assert!((200.0..640.0).contains(&right), "{right}");
    }

    #[test]
    fn nothing_moves_by_itself_when_animations_are_off() {
        let (_folder, mut program) = started("still");
        let moves = |program: &mut Program| {
            let screen = Screen::default();
            program.go(Some(Page::Pause));
            let mut seen = Vec::new();
            for step in 0..40 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        [640.0, 600.0].into(),
                    )),
                    time: Some(f64::from(step) * 0.2),
                    ..Default::default()
                };
                let mut output = screen.0.run_ui(input, |ui| program.menus(ui));
                seen.push(std::mem::take(&mut output.shapes));
                output.drop_without_applying_deltas();
            }
            seen[10..].iter().any(|shapes| *shapes != seen[10])
        };
        assert!(moves(&mut program), "a slow reflection on the selected one");
        program.settings.general.set(Opt::LessMotion, 1);
        program.go(None);
        assert!(!moves(&mut program));
    }

    #[test]
    fn a_long_title_takes_two_lines_at_most() {
        let (_folder, mut program) = started("long-title");
        program.settings.general.set(Opt::Language, 1);
        program.applied(Opt::Language);
        program.go(Some(Page::Themes(Part::Picture)));
        let screen = Screen::default();
        let size = [640.0, 600.0];
        screen.shapes(&mut program, size, Vec::new());
        let shapes = screen.shapes(&mut program, size, Vec::new());
        let title = shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text().starts_with("THÈME") => Some(text),
            _ => None,
        });
        let lines = title.expect("the title").galley.rows.len();
        assert!(lines <= 2, "{lines} lines");
    }

    /// The texts of a page: what they say, how many lines they take, and whether their end is missing.
    fn written(
        program: &mut Program,
        screen: &Screen,
        size: [f32; 2],
    ) -> Vec<(String, usize, bool)> {
        for _ in 0..3 {
            screen.shapes(program, size, Vec::new());
        }
        let shapes = screen.shapes(program, size, Vec::new());
        let texts = shapes.into_iter().filter_map(|shape| match shape.shape {
            egui::Shape::Text(text) => {
                let galley = &text.galley;
                Some((galley.text().to_owned(), galley.rows.len(), galley.elided))
            }
            _ => None,
        });
        texts.collect()
    }

    #[test]
    fn nothing_goes_to_a_second_line_in_a_large_window() {
        let (_folder, mut program) = started("one-line");
        for &opt in Opt::ALL {
            program.settings.general.set(opt, opt.spec().default);
        }
        frames(&mut program, 10);
        program.save(Slot::User(0));
        program.message = None;
        let mut wrong = std::collections::BTreeSet::new();
        for language in [0, 1] {
            program.settings.general.set(Opt::Language, language);
            program.applied(Opt::Language);
            for page in all_pages() {
                program.go(Some(page.clone()));
                for size in [[1280.0, 720.0], [1600.0, 900.0], [1920.0, 1080.0]] {
                    let screen = Screen::default();
                    for (text, lines, cut) in written(&mut program, &screen, size) {
                        // Only the path of a folder can be longer than the page.
                        if lines > 1 || cut && !text.contains('/') {
                            wrong.insert(format!("{page:?} {size:?}: {text}"));
                        }
                    }
                }
            }
        }
        let wrong: Vec<_> = wrong.into_iter().collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn the_pages_of_the_settings_are_a_list_on_the_left() {
        let (_folder, mut program) = started("side");
        program.leave();
        program.settings.general.set(Opt::LessMotion, 1);
        program.go(Some(Page::Settings(settings::Page::Picture)));
        let (screen, size) = (Screen::default(), [1280.0, 720.0]);
        written(&mut program, &screen, size);
        let focused = |screen: &Screen| {
            let id = screen.0.memory(|memory| memory.focused()).unwrap();
            screen.0.read_response(id).unwrap().rect
        };
        // The page that is open is selected first.
        let first = focused(&screen);
        press(&screen, &mut program, size, egui::Key::ArrowDown);
        let second = focused(&screen);
        assert_eq!(first.left(), second.left());
        assert!(second.top() > first.bottom() && second.top() < first.bottom() + 20.0);
        for _ in 0..20 {
            press(&screen, &mut program, size, egui::Key::ArrowDown);
            assert_eq!(focused(&screen).left(), first.left(), "still in the list");
        }
        press(&screen, &mut program, size, egui::Key::ArrowRight);
        let inside = focused(&screen);
        assert!(inside.left() > first.right());
        for _ in 0..60 {
            press(&screen, &mut program, size, egui::Key::ArrowDown);
            assert!(focused(&screen).left() > first.right(), "still in the page");
        }
    }

    #[test]
    fn the_selected_option_is_explained() {
        let (_folder, mut program) = started("explained");
        program.settings.general.set(Opt::LessMotion, 1);
        program.go(Some(Page::Settings(settings::Page::Game)));
        let (screen, size) = (Screen::default(), [1280.0, 720.0]);
        let help = program.texts.get("auto-pause-help");
        assert_ne!(help, "auto-pause-help");
        let explained = |program: &mut Program| {
            let texts = written(program, &screen, size);
            texts.iter().any(|(text, _, _)| *text == help)
        };
        assert!(!explained(&mut program));
        let seen = (0..12).any(|_| {
            press(&screen, &mut program, size, egui::Key::ArrowDown);
            explained(&mut program)
        });
        assert!(seen);
    }

    /// What is drawn over the game, some seconds after the start.
    fn over_the_game(
        program: &mut Program,
        screen: &Screen,
        time: f64,
    ) -> Vec<(String, egui::Pos2)> {
        let mut texts = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    [1280.0, 720.0].into(),
                )),
                time: Some(time),
                ..Default::default()
            };
            let mut output = screen.0.run_ui(input, |ui| program.menus(ui));
            let shapes = std::mem::take(&mut output.shapes);
            output.drop_without_applying_deltas();
            let shown = shapes.into_iter().filter_map(|shape| match shape.shape {
                egui::Shape::Text(text) => Some((
                    text.galley.text().to_owned(),
                    text.visual_bounding_rect().center(),
                )),
                _ => None,
            });
            texts = shown.collect();
        }
        texts
    }

    #[test]
    fn the_commands_are_reminded_when_a_game_starts_then_go_away() {
        let (_folder, mut program) = started("reminder");
        program.message = None;
        let screen = Screen::default();
        let shown = over_the_game(&mut program, &screen, 1.0);
        for id in [
            "menu",
            "pause",
            "rewind",
            "fast-forward",
            "slow-motion",
            "save",
            "load",
        ] {
            let label = program.texts.get(&format!("do-{id}"));
            let place = shown.iter().find(|(text, _)| *text == label);
            let (_, place) = place.unwrap_or_else(|| panic!("{label}: {shown:?}"));
            assert!(place.x > 800.0, "on the right: {label} at {place:?}");
        }
        for key in ["Escape", "F5", "F8", "A", "B"] {
            assert!(
                shown.iter().any(|(text, _)| text == key),
                "{key}: {shown:?}"
            );
        }
        assert_eq!(over_the_game(&mut program, &screen, 30.0), []);

        // A pause leaves the time to read them again.
        tap(&mut program, "KeyP");
        let menu = program.texts.get("do-menu");
        let reminded = |program: &mut Program, time| {
            let shown = over_the_game(program, &screen, time);
            shown.iter().any(|(text, _)| *text == menu)
        };
        assert!(program.paused);
        assert!(reminded(&mut program, 31.0) && reminded(&mut program, 90.0));
        tap(&mut program, "KeyP");
        assert!(!reminded(&mut program, 91.0));
    }

    #[test]
    fn the_reminder_follows_the_assignments_and_the_device_in_use() {
        let (_folder, mut program) = started("reminder-keys");
        program.message = None;
        let screen = Screen::default();
        let shows = |program: &mut Program, wanted: &str| {
            let shown = over_the_game(program, &screen, 1.0);
            shown.iter().any(|(text, _)| text == wanted)
        };
        assert!(!shows(&mut program, "F10"));
        let save = vec![Action::Command(Command::Save)];
        program.controls.set(KEYBOARD, key("F5"), Vec::new());
        program.controls.set(KEYBOARD, key("F10"), save);
        assert!(shows(&mut program, "F10") && !shows(&mut program, "F5"));
        assert!(!shows(&mut program, "RT"));
        program.input("Xbox Wireless Controller", key("Pad A"), true);
        program.input("Xbox Wireless Controller", key("Pad A"), false);
        assert!(shows(&mut program, "RT") && !shows(&mut program, "F10"));
    }

    #[test]
    fn the_program_has_its_icon_and_an_exported_game_its_own() {
        let (_folder, mut program) = started("icon");
        let icon = program.icon().expect("the icon of Cartshard");
        assert_eq!((icon.width, icon.height), (256, 256));
        // Without a picture, an exported game keeps the one of Cartshard.
        program.alone = true;
        assert!(program.icon().is_some());
    }

    #[test]
    fn a_selected_game_is_shown_whole() {
        let (folder, mut program) = started("whole-tile");
        program.leave();
        program.settings.general.set(Opt::LessMotion, 1);
        for number in 1..12 {
            let mut other = LANTERN_RUN.to_vec();
            other[0x7FFF] ^= number;
            let file = folder.join(format!("Other {number}.bin"));
            std::fs::write(&file, other).unwrap();
            program.library.add(&file);
        }
        let (screen, size) = (Screen::default(), [640.0, 600.0]);
        screen.shapes(&mut program, size, Vec::new());
        let mut tiles = 0;
        for _ in 0..16 {
            press(&screen, &mut program, size, egui::Key::ArrowDown);
            let shapes = screen.shapes(&mut program, size, Vec::new());
            let selected = screen.0.global_style().visuals.widgets.active.bg_stroke;
            for shape in shapes {
                let egui::Shape::Rect(rect) = shape.shape else {
                    continue;
                };
                if rect.stroke == selected && rect.rect.height() > 150.0 {
                    tiles += 1;
                    let inside = shape.clip_rect.contains_rect(rect.rect.shrink(4.0));
                    assert!(inside, "{:?} in {:?}", rect.rect, shape.clip_rect);
                }
            }
        }
        assert!(tiles >= 4, "{tiles}");
    }

    #[test]
    fn the_menus_answer_with_short_sounds() {
        let (_folder, mut program) = started("chimes");
        let size = [640.0, 600.0];
        let screen = Screen::default();
        program.go(Some(Page::Pause));
        screen.settled(&mut program);
        assert_eq!(program.chime(), None, "a page that opens is silent");
        press(&screen, &mut program, size, egui::Key::ArrowDown);
        assert_eq!(program.chime(), Some(Chime::Move));
        assert_eq!(program.chime(), None, "only once");
        screen.click(&mut program, "Settings");
        assert_eq!(program.chime(), Some(Chime::Choose));
        screen.settled(&mut program);
        screen.click(&mut program, "Back");
        assert_eq!(program.chime(), Some(Chime::Back));
        program.go(Some(Page::Slots));
        tap(&mut program, "Escape");
        assert_eq!(program.chime(), Some(Chime::Back));

        program.settings.general.set(Opt::MenuSounds, 0);
        screen.settled(&mut program);
        press(&screen, &mut program, size, egui::Key::ArrowDown);
        assert_eq!(program.chime(), None);
    }

    #[test]
    fn a_field_in_use_has_the_colour_of_the_selected_entry() {
        let (_folder, mut program) = started("field");
        program.settings.general.set(Opt::LessMotion, 1);
        for colours in [0, 1] {
            program.settings.general.set(Opt::MenuColours, colours);
            let screen = Screen::default();
            for page in [Page::Pause, Page::Notes(hash())] {
                program.go(Some(page));
                screen.settled(&mut program);
            }
            let shapes = screen.shapes(&mut program, [640.0, 600.0], Vec::new());
            let selected = screen.0.global_style().visuals.widgets.active.bg_stroke;
            let outlined = |shape: &egui::epaint::ClippedShape| match &shape.shape {
                egui::Shape::Rect(rect) => rect.stroke == selected && rect.rect.width() > 500.0,
                _ => false,
            };
            assert!(shapes.iter().any(outlined), "colours {colours}");
        }
    }

    #[test]
    fn a_page_appears_softly_unless_nothing_must_move() {
        let (_folder, mut program) = started("motion");
        let strength = |program: &mut Program, screen: &Screen| {
            let shapes = screen.shapes(program, [640.0, 600.0], Vec::new());
            let text = shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == "Continue" => Some(text.clone()),
                _ => None,
            });
            let colour = text.unwrap().fallback_color;
            f32::from(colour.a()) / 255.0
        };
        program.go(Some(Page::Pause));
        let screen = Screen::default();
        let first = strength(&mut program, &screen);
        assert!((0.1..0.9).contains(&first), "{first}");
        let next = strength(&mut program, &screen);
        assert!(next > first, "{next}");
        for _ in 0..20 {
            strength(&mut program, &screen);
        }
        assert_eq!(strength(&mut program, &screen), 1.0);

        program.settings.general.set(Opt::LessMotion, 1);
        program.go(Some(Page::Slots));
        screen.settled(&mut program);
        program.go(Some(Page::Pause));
        assert_eq!(strength(&mut program, &screen), 1.0);
    }

    #[test]
    fn the_time_of_each_stage_is_shown_when_it_is_asked() {
        let (_folder, mut program) = started("stages");
        let screen = Screen::default();
        let time = |average, longest| Time {
            average: Duration::from_micros(average),
            longest: Duration::from_micros(longest),
        };
        let times = [
            time(20, 40),
            time(410, 900),
            time(1200, 2000),
            time(8000, 16_600),
        ];
        program.times(times);
        let line = "Commands 0.02 ms (0.04)\nMachine 0.41 ms (0.90)\nDrawing 1.20 ms (2.00)\nDisplay 8.00 ms (16.60)";
        assert!(!screen.shows(&mut program, line));
        program.settings.general.set(Opt::Times, 1);
        assert!(screen.shows(&mut program, line));
        program.go(Some(Page::Pause));
        assert!(!screen.shows(&mut program, line), "not above a page");
    }

    #[test]
    fn the_menus_follow_the_choices_of_their_page() {
        let (_folder, mut program) = started("menus-style");
        let screen = Screen::default();
        program.go(Some(Page::Pause));
        screen.settled(&mut program);
        assert_eq!(screen.0.zoom_factor(), 1.0);
        assert!(screen.0.global_style().animation_time > 0.0);
        assert!(!screen.0.global_style().visuals.dark_mode);
        program.settings.general.set(Opt::MenuColours, 0);
        screen.settled(&mut program);
        assert!(screen.0.global_style().visuals.dark_mode);
        let general = &mut program.settings.general;
        general.set(Opt::TextSize, 150);
        general.set(Opt::HighContrast, 1);
        general.set(Opt::LessMotion, 1);
        screen.settled(&mut program);
        screen.settled(&mut program);
        assert_eq!(screen.0.zoom_factor(), 1.5);
        let style = screen.0.global_style();
        assert_eq!(style.visuals.panel_fill, egui::Color32::BLACK);
        assert_eq!(style.animation_time, 0.0);
        assert!(!style.visuals.text_cursor.blink);
    }

    #[test]
    fn a_long_message_can_be_read_to_its_end() {
        let (_folder, mut program) = started("long-message");
        let old = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
        program.message = Some(("Saved".into(), old));
        assert_eq!(program.message(), None);
        program.message = Some(("a word ".repeat(20), old));
        assert!(program.message().is_some());
        let old = old.checked_sub(Duration::from_secs(10)).unwrap();
        program.message = Some(("a word ".repeat(20), old));
        assert_eq!(program.message(), None);
    }

    #[test]
    fn the_first_launch_asks_for_a_language_games_and_a_profile() {
        let folder = folder("first");
        let games = folder.join("games");
        std::fs::create_dir(&games).unwrap();
        std::fs::write(games.join("Lantern Run.bin"), LANTERN_RUN).unwrap();
        let mut program = open_new(&folder);
        let screen = Screen::default();
        assert_eq!(program.page, Some(Page::First(First::Language)));
        assert!(screen.shows(&mut program, "Step 1 of 3"));
        screen.click(&mut program, "Français");
        screen.click(&mut program, "Suivant");

        program.menu.folder = Some(games);
        screen.click(&mut program, "Ajouter des jeux");
        screen.click(&mut program, "Ajouter ce dossier");
        assert_eq!(program.page, Some(Page::First(First::Games)));
        assert_eq!(program.library.games.len(), 1);
        assert!(screen.shows(&mut program, "Jeux trouvés : 1"));
        screen.click(&mut program, "Suivant");

        assert!(screen.shows(&mut program, "Étape 3 sur 3"));
        screen.click(&mut program, "HD");
        screen.click(&mut program, "Commencer");
        assert_eq!(program.page, Some(Page::Library));
        assert!(screen.shows(&mut program, "Lantern Run"));
        // The usual way to add games comes back to the library.
        screen.click(&mut program, "Ajouter des jeux");
        screen.click(&mut program, "Ajouter ce dossier");
        assert_eq!(program.page, Some(Page::Library));

        drop(program);
        let program = open_new(&folder);
        assert_eq!(program.page, Some(Page::Library));
        assert_eq!(program.settings.get(Opt::Language), 1);
        assert_eq!(program.settings.get(Opt::PictureMode), 1);
        assert_eq!(program.settings.get(Opt::SoundMode), 2);
    }

    #[test]
    fn the_first_launch_can_be_passed_and_taken_back() {
        let folder = folder("first-pass");
        let mut program = open_new(&folder);
        let screen = Screen::default();
        screen.click(&mut program, "Next");
        screen.click(&mut program, "Next");
        assert_eq!(program.page, Some(Page::First(First::Profile)));
        tap(&mut program, "Escape");
        assert_eq!(program.page, Some(Page::First(First::Games)));
        screen.click(&mut program, "Back");
        assert_eq!(program.page, Some(Page::First(First::Language)));
        for button in ["Next", "Next", "Start"] {
            screen.click(&mut program, button);
        }
        assert_eq!(program.page, Some(Page::Library));
    }

    #[test]
    fn a_problem_report_is_read_before_it_is_saved() {
        let (folder, mut program) = started("problem");
        let home = std::env::home_dir().unwrap();
        program.card("Test card (Vulkan)");
        program.settings.general.set(Opt::Grid, 65);
        program.settings.general.bios = Some(home.join("secret.bin").display().to_string());
        program.say_error(&format!("cannot open {}", home.join("games").display()));
        program.retroarch_refused("line 3 is wrong");
        let screen = Screen::default();
        program.go(Some(Page::Settings(settings::Page::Program)));
        screen.click(&mut program, "Problem report");
        assert_eq!(program.page, Some(Page::Problem));

        let report = program.report();
        for known in [
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            "Test card (Vulkan)",
            &crate::saves::hex(&hash()),
            "grid = 65",
            "cannot open ~",
            "line 3 is wrong",
        ] {
            assert!(report.contains(known), "{known} is not in:\n{report}");
        }
        assert!(!report.contains("secret.bin"), "{report}");
        assert!(!report.contains(&home.display().to_string()), "{report}");
        // All of it is on the screen, and nothing is on the disk yet.
        assert!(screen.shows(&mut program, "Card: Test card (Vulkan)"));
        let file = folder.join("data/reports/Cartshard 001.txt");
        assert!(!file.exists());
        screen.click(&mut program, "Save to a file");
        assert_eq!(std::fs::read_to_string(file).unwrap(), report);
    }

    /// Presses a key of the menus, like a pad does, then lets the page move.
    fn press(screen: &Screen, program: &mut Program, size: [f32; 2], key: egui::Key) {
        let event = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        };
        screen.shapes(program, size, vec![event(true)]);
        screen.shapes(program, size, vec![event(false)]);
        for _ in 0..3 {
            screen.shapes(program, size, Vec::new());
        }
    }

    #[test]
    fn a_pad_reaches_every_row_and_the_page_follows() {
        let (_folder, mut program) = started("follow");
        program.leave();
        program.settings.general.set(Opt::LessMotion, 1);
        let size = [640.0, 300.0];
        for page in [
            Page::Library,
            Page::Sheet(hash()),
            Page::Settings(settings::Page::Picture),
            Page::Settings(settings::Page::Controls),
            Page::Settings(settings::Page::Program),
        ] {
            let screen = Screen::default();
            program.go(Some(page.clone()));
            screen.shapes(&mut program, size, Vec::new());
            screen.shapes(&mut program, size, Vec::new());
            // Up to the first entry, then down to the last one.
            let mut reached = Vec::new();
            for step in 0..160 {
                let key = match step {
                    0..80 => egui::Key::ArrowUp,
                    _ => egui::Key::ArrowDown,
                };
                press(&screen, &mut program, size, key);
                let focus = screen.0.memory(|memory| memory.focused());
                let widget = screen.0.read_response(focus.unwrap()).unwrap();
                let seen = widget.interact_rect.height() / widget.rect.height();
                assert!(seen > 0.95, "{page:?}: {seen} of {:?}", widget.rect);
                reached.push(widget.id);
            }
            assert_eq!(reached[78], reached[79], "{page:?} has a start");
            assert_eq!(reached[158], reached[159], "{page:?} has an end");
            // Every entry is in the row of one that was reached.
            screen.0.viewport(|viewport| {
                let widgets = &viewport.prev_pass.widgets;
                let row = |id: &egui::Id| widgets.get(*id).unwrap().rect.y_range();
                let rows: Vec<_> = reached.iter().map(row).collect();
                for widget in widgets.get_layer(egui::LayerId::background()) {
                    let middle = widget.rect.center().y;
                    if widget.enabled && widget.sense.is_focusable() {
                        let near = |row: &egui::Rangef| row.expand(2.0).contains(middle);
                        assert!(rows.iter().any(near), "{page:?}: {:?}", widget.rect);
                    }
                }
            });
        }
    }

    #[test]
    fn a_long_text_is_read_to_its_end_with_a_pad() {
        let (_folder, mut program) = started("read");
        for number in 0..45 {
            program.say_error(&format!("number {number}"));
        }
        program.message = None;
        program.menu.problem = program.report();
        program.go(Some(Page::Problem));
        let (screen, size) = (Screen::default(), [640.0, 600.0]);
        let visible = |program: &mut Program, text: &str| {
            let shapes = screen.shapes(program, size, Vec::new());
            shapes.iter().any(|shape| match &shape.shape {
                egui::Shape::Text(drawn) if drawn.galley.text().ends_with(text) => {
                    shape.clip_rect.contains_rect(drawn.visual_bounding_rect())
                }
                _ => false,
            })
        };
        screen.settled(&mut program);
        assert!(!visible(&mut program, "number 44"));
        for _ in 0..60 {
            press(&screen, &mut program, size, egui::Key::ArrowDown);
        }
        assert!(visible(&mut program, "number 44"));
        for _ in 0..60 {
            press(&screen, &mut program, size, egui::Key::ArrowUp);
        }
        assert!(visible(&mut program, "Card: "));
    }

    #[test]
    fn a_report_after_the_game_still_names_it() {
        let (_folder, mut program) = started("problem-after");
        program.leave();
        let report = program.report();
        assert!(report.contains(&crate::saves::hex(&hash())), "{report}");
    }

    #[test]
    fn a_backup_brings_everything_back() {
        let (folder, mut program) = started("backup");
        frames(&mut program, 30);
        program.save(Slot::User(0));
        program.settings.general.set(Opt::Grid, 65);
        program.leave();
        let screen = Screen::default();
        let page = Page::Settings(settings::Page::Program);
        program.go(Some(page.clone()));
        screen.click(&mut program, "Make a backup");
        let backups = folder.join("data/backups");
        let file = backups.join("Cartshard 001.zip");
        assert!(file.exists());

        // Another day: other settings, a save that is lost, and a new one.
        program.settings.general.set(Opt::Grid, 5);
        let states = folder.join("data/states").join(crate::saves::hex(&hash()));
        let kept = std::fs::read(states.join("slot-0.csstate")).unwrap();
        std::fs::remove_file(states.join("slot-0.csstate")).unwrap();
        std::fs::write(states.join("slot-4.csstate"), &kept).unwrap();
        program.go(Some(page.clone()));

        program.menu.folder = Some(backups.clone());
        screen.click(&mut program, "Restore a backup");
        screen.click(&mut program, "Cartshard 001.zip");
        assert_eq!(program.page, Some(page.clone()));
        assert_eq!(program.settings.get(Opt::Grid), 65);
        assert_eq!(std::fs::read(states.join("slot-0.csstate")).unwrap(), kept);
        assert!(states.join("slot-4.csstate").exists(), "nothing is deleted");
        assert!(
            backups.join("Cartshard 002.zip").exists(),
            "the state before"
        );
        drop(program);
        let mut program = open(&folder);
        assert_eq!(program.settings.get(Opt::Grid), 65);

        // The restoration can be taken back.
        program.restore(&backups.join("Cartshard 002.zip")).unwrap();
        assert_eq!(program.settings.get(Opt::Grid), 5);
    }

    #[test]
    fn a_backup_from_another_pc_keeps_the_folders_of_this_one() {
        let (folder, mut program) = started("backup-pc");
        program.leave();
        program.settings.general.bios = Some("/not/here.bin".into());
        program.settings.general.saves = Some("/not/here".into());
        program.settings.general.retroarch = Some("/not/here.slangp".into());
        let file = program.back_up().unwrap();
        program.settings.general.saves = None;
        program.restore(&file).unwrap();
        let general = &program.settings.general;
        assert_eq!(
            (&general.bios, &general.saves, &general.retroarch),
            (&None, &None, &None)
        );
        drop(folder);
    }

    #[test]
    fn a_strange_backup_changes_nothing() {
        use cartshard_files::zip;
        let (folder, mut program) = started("backup-strange");
        program.leave();
        program.save_settings();
        let good = std::fs::read(program.back_up().unwrap()).unwrap();
        let files: Vec<_> = zip::entries(&good).unwrap();
        let files: Vec<_> = files
            .iter()
            .map(|entry| (entry.name.clone(), zip::read(&good, entry).unwrap()))
            .collect();
        let before = std::fs::read(folder.join("settings/settings.toml")).unwrap();
        let strange = folder.join("strange.zip");
        let state = format!("states/{}/", crate::saves::hex(&hash()));
        for name in [
            "../outside.toml",
            "themes/../../outside.toml",
            "/outside.toml",
            "C:\\outside.toml",
            "themes\\outside.toml",
            "themes/more/outside.toml",
            "themes/.hidden.toml",
            "themes/program.exe",
            "themes/con.toml",
            "themes/",
            "outside.toml",
            "states/short/slot-0.csstate",
            &format!("{state}../slot-0.csstate"),
        ] {
            let mut files = files.clone();
            files[0].1 = b"[settings]\ngrid = 0\n".to_vec();
            files.push((name.into(), b"x".to_vec()));
            std::fs::write(&strange, zip::write(&files).unwrap()).unwrap();
            assert!(program.restore(&strange).is_err(), "{name}");
        }
        let nothing = zip::write(&[("notes.txt".into(), Vec::new())]).unwrap();
        for bytes in [&b"not a zip"[..], &good[..good.len() / 2], &nothing] {
            std::fs::write(&strange, bytes).unwrap();
            assert!(program.restore(&strange).is_err());
        }
        assert_eq!(
            std::fs::read(folder.join("settings/settings.toml")).unwrap(),
            before
        );
        assert_eq!(
            std::fs::read_dir(folder.join("data/backups"))
                .unwrap()
                .count(),
            1
        );
        // Damaged anywhere: refused, or the same content.
        for place in (0..good.len()).step_by(97) {
            let mut bytes = good.clone();
            bytes[place] ^= 0x55;
            std::fs::write(&strange, bytes).unwrap();
            let _ = program.restore(&strange);
        }
        assert!(!folder.join("outside.toml").exists());
    }

    /// Runs the game with a button that changes, and gives each picture.
    fn pictures(program: &mut Program, count: usize) -> Vec<Vec<u8>> {
        let picture = |frame: usize, program: &mut Program| {
            program.input(KEYBOARD, key("KeyX"), frame / 9 % 3 == 1);
            assert!(program.frame().is_some(), "frame {frame}");
            self::picture(program)
        };
        (0..count).map(|frame| picture(frame, program)).collect()
    }

    fn state(program: &Program) -> Vec<u8> {
        let mut state = cartshard_core::StateWriter::default();
        let session = &program.playing.as_ref().unwrap().session;
        session.console().save(&mut state);
        state.0
    }

    /// Lantern Run after its title, with a finished recording of 100 frames.
    fn recorded(name: &str) -> (Folder, Program, Vec<Vec<u8>>) {
        let (folder, mut program) = started(name);
        program.input(KEYBOARD, key("Enter"), true);
        frames(&mut program, 10);
        program.input(KEYBOARD, key("Enter"), false);
        program.record();
        let seen = pictures(&mut program, 100);
        program.end_film();
        (folder, program, seen)
    }

    #[test]
    fn a_replay_shows_the_same_session_then_gives_the_game_back() {
        let (folder, mut program, seen) = recorded("film");
        let files = program.files_of("replays", "Lantern Run");
        assert_eq!(
            files,
            [folder.join("data/replays/Lantern Run 001.csreplay")]
        );
        pictures(&mut program, 50);
        let before = state(&program);
        program.play_film(&files[0]);
        // The buttons of the player do nothing.
        assert!(pictures(&mut program, 100) == seen);
        assert_eq!(program.frame().map(|_| ()), None, "a pause at the end");
        assert!(program.paused && program.message().is_some());
        assert!(state(&program) == before);
    }

    #[test]
    fn going_back_in_time_also_works_with_replays() {
        let (_folder, mut program, seen) = recorded("film-back");
        // During a recording: what was undone is not in it.
        program.record();
        pictures(&mut program, 60);
        program.input(KEYBOARD, key("Backspace"), true);
        frames(&mut program, 25);
        program.input(KEYBOARD, key("Backspace"), false);
        pictures(&mut program, 40);
        let end = state(&program);
        program.end_film();
        let files = program.files_of("replays", "Lantern Run");
        assert_eq!(files.len(), 2);
        program.play_film(&files[0]);
        frames(&mut program, 75);
        assert!(state(&program) == end, "60 - 25 + 40 frames");
        program.end_film();
        // During a replay: it goes on from there.
        program.play_film(&files[1]);
        frames(&mut program, 50);
        program.input(KEYBOARD, key("Backspace"), true);
        frames(&mut program, 20);
        program.input(KEYBOARD, key("Backspace"), false);
        assert!(pictures(&mut program, 70) == seen[30..]);
    }

    #[test]
    fn a_replay_remembers_the_cheats() {
        let (_folder, mut program) = started("film-cheats");
        program.input(KEYBOARD, key("Enter"), true);
        program.record();
        frames(&mut program, 30);
        let playing = program.playing.as_mut().unwrap();
        playing.session.kept = (0x10..0x40).map(|address| (address, 1)).collect();
        frames(&mut program, 60);
        let end = state(&program);
        program.end_film();
        program.playing.as_mut().unwrap().session.kept.clear();
        let file = program.files_of("replays", "Lantern Run").remove(0);
        program.play_film(&file);
        frames(&mut program, 90);
        assert!(state(&program) == end);
        let screen = Screen::default();
        program.go(Some(Page::Replays));
        assert!(screen.shows(&mut program, "0:01 · with a cheat"));
    }

    #[test]
    fn a_load_or_an_exit_ends_a_recording_and_keeps_it() {
        let (_folder, mut program, _) = recorded("film-end");
        program.save(Slot::User(0));
        program.record();
        frames(&mut program, 20);
        program.load(Slot::User(0));
        assert_eq!(program.files_of("replays", "Lantern Run").len(), 2);
        program.record();
        frames(&mut program, 20);
        program.leave();
        assert_eq!(program.files_of("replays", "Lantern Run").len(), 3);
        // Nothing was played: there is nothing to keep.
        program.play(&hash()).unwrap();
        program.record();
        program.leave();
        assert_eq!(program.files_of("replays", "Lantern Run").len(), 3);
    }

    #[test]
    fn leaving_during_a_replay_keeps_the_moment_of_the_game() {
        let (folder, mut program, _) = recorded("film-leave");
        let before = state(&program);
        let file = program.files_of("replays", "Lantern Run").remove(0);
        program.play_film(&file);
        frames(&mut program, 40);
        assert!(state(&program) != before);
        program.leave();
        let saves = crate::saves::Saves::new(&folder.join("data"), &hash());
        assert!(saves.read(Slot::Resume).unwrap().unwrap().state == before);
        assert_eq!(
            program.library.games[0].sheet.played, 1,
            "a replay is not played"
        );
    }

    #[test]
    fn a_wrong_replay_is_refused_and_the_game_goes_on() {
        let (folder, mut program, _) = recorded("film-wrong");
        let before = state(&program);
        let file = folder.join("wrong.csreplay");
        std::fs::write(&file, b"CSREPLAY").unwrap();
        program.dropped(file.clone());
        assert!(program.message().is_some() && state(&program) == before);
        frames(&mut program, 1);
        // Without a game, there is no machine to play it.
        program.leave();
        program.dropped(file);
        assert!(program.message().is_some());
    }

    #[test]
    fn a_recording_starts_and_stops_from_its_page() {
        let (_folder, mut program) = started("film-page");
        let screen = Screen::default();
        program.go(Some(Page::Pause));
        screen.click(&mut program, "Replays");
        screen.click(&mut program, "Record from here");
        assert_eq!(program.page, None);
        frames(&mut program, 61);
        assert!(screen.shows(&mut program, "Recording 0:01"));
        program.go(Some(Page::Replays));
        screen.click(&mut program, "Stop the recording");
        assert!(screen.shows(&mut program, "Lantern Run 001"));
        screen.click(&mut program, "Play");
        assert_eq!(program.page, None);
        assert!(screen.shows(&mut program, "Replay 0:00 / 0:01"));
    }

    #[test]
    fn frames_ahead_are_an_option_and_never_change_the_game() {
        let (_folder, mut usual) = started("ahead-usual");
        let (_other, mut ahead) = started("ahead");
        ahead.set(Opt::RunAhead, 2);
        for program in [&mut usual, &mut ahead] {
            program.input(KEYBOARD, key("Enter"), true);
            frames(program, 60);
        }
        assert!(picture(&usual) != picture(&ahead));
        assert!(state(&usual) == state(&ahead));
        frames(&mut usual, 2);
        assert!(picture(&usual) == picture(&ahead));
        // Going back in time shows the past at once.
        ahead.input(KEYBOARD, key("Backspace"), true);
        frames(&mut ahead, 1);
        let playing = ahead.playing.as_ref().unwrap();
        assert!(ahead.picture() == Some(&playing.session.out.pixels));
    }

    #[test]
    fn the_buttons_have_the_names_of_the_pad_in_use() {
        let (_folder, mut program) = started("pad-names");
        let screen = Screen::default();
        program.input("DualSense Wireless Controller", key("Pad A"), true);
        program.go(Some(Page::Controls(ANY_PAD.into())));
        assert!(screen.shows(&mut program, "Cross ×"));
        assert!(screen.shows(&mut program, "Circle ×"));
        assert!(!screen.shows(&mut program, "A ×"));
        // Each pad keeps its own names on its own page.
        program.input("Nintendo Switch Pro Controller", key("Pad Up"), true);
        assert!(!screen.shows(&mut program, "Cross ×"));
        assert!(screen.shows(&mut program, "ZL ×"));
        program.go(Some(Page::Controls("DualSense Wireless Controller".into())));
        assert!(screen.shows(&mut program, "Cross ×"));
        program.input("Microsoft X-Box 360 pad", key("Pad Up"), true);
        program.go(Some(Page::Controls(ANY_PAD.into())));
        assert!(screen.shows(&mut program, "A ×"));
    }

    #[test]
    fn a_key_has_the_name_printed_on_the_keyboard() {
        let (folder, mut program) = started("key-names");
        let screen = Screen::default();
        program
            .controls
            .set(KEYBOARD, key("KeyW"), vec![Action::Button("A".into())]);
        program.go(Some(Page::Controls(KEYBOARD.into())));
        assert!(screen.shows(&mut program, "W ×"), "nothing is known yet");
        // Not a US keyboard.
        program.key_name(key("KeyW"), "ö");
        program.key_name(key("Space"), " ");
        assert!(screen.shows(&mut program, "Ö ×"));
        assert!(!screen.shows(&mut program, "W ×"));
        assert!(screen.shows(&mut program, "Space ×"));
        program.go(None);
        drop(program);
        let mut program = open(&folder);
        program.go(Some(Page::Controls(KEYBOARD.into())));
        assert!(screen.shows(&mut program, "Ö ×"), "kept");
    }

    #[test]
    fn a_long_message_uses_the_width_of_the_window() {
        let (_folder, mut program) = started("long-message");
        let message =
            "Picture saved: /home/somebody/.local/share/cartshard/screenshots/Lantern Run 001.png";
        let screen = Screen::default();
        // The box of a short message must not hold the long one.
        program.say("Saved: 1".into());
        screen.settled(&mut program);
        program.say(message.into());
        screen.settled(&mut program);
        let shapes = screen.shapes(&mut program, [640.0, 600.0], Vec::new());
        let height = shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == message => {
                Some(text.galley.rows.len())
            }
            _ => None,
        });
        assert!(height.unwrap() <= 2, "{height:?} lines");
    }

    #[test]
    fn a_shortcut_opens_its_game() {
        let (folder, mut program) = started("shortcut-start");
        program.leave();
        program.shortcuts = Some(Shortcuts {
            folder: folder.join("Desktop"),
            program: "/opt/cartshard".into(),
        });
        let screen = Screen::default();
        program.go(Some(Page::Sheet(hash())));
        screen.click(&mut program, "Make a shortcut");
        let text = std::fs::read_to_string(folder.join("Desktop/Lantern Run.desktop")).unwrap();
        let exec = text.lines().find(|line| line.starts_with("Exec=")).unwrap();
        let argument = exec.rsplit_once(' ').unwrap().1;

        // The program starts again, with the argument of the shortcut.
        let mut program = open(&folder);
        program.launch(argument.into());
        assert_eq!(program.playing.as_ref().unwrap().hash, hash());
        let mut program = open(&folder);
        program.launch("00".repeat(32).into());
        assert!(program.playing.is_none(), "this game is not known");
        program.launch(folder.join("Lantern Run.bin"));
        assert!(program.playing.is_some(), "a file still starts");
    }

    #[test]
    fn a_game_joins_a_collection_that_the_library_shows() {
        let (folder, mut program) = started("collection");
        program.leave();
        let mut other = LANTERN_RUN.to_vec();
        other[0x7FFF] ^= 1;
        std::fs::write(folder.join("Other.bin"), other).unwrap();
        program.library.add(&folder.join("Other.bin"));
        let screen = Screen::default();
        assert!(!screen.shows(&mut program, "Collection"), "there is none");
        program.go(Some(Page::Sheet(hash())));
        program.menu.collection = "Best".into();
        screen.click(&mut program, "Add");
        assert!(program.menu.collection.is_empty());
        screen.click(&mut program, "Back");
        assert!(screen.shows(&mut program, "Other"));
        screen.click(&mut program, "Best");
        assert!(screen.shows(&mut program, "Lantern Run"));
        assert!(!screen.shows(&mut program, "Other"));

        // The last game leaves it: every game is shown again.
        program.go(Some(Page::Sheet(hash())));
        screen.click(&mut program, "Best");
        screen.click(&mut program, "Back");
        assert!(screen.shows(&mut program, "Other"));
    }

    #[test]
    fn a_bezel_covers_everything_except_the_picture() {
        let (folder, mut program) = started("bezel");
        let covered = |program: &mut Program| {
            let shapes = Screen::default().shapes(program, [1000.0, 700.0], Vec::new());
            let places = shapes.iter().filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(shape) if shape.fill != egui::Color32::TRANSPARENT => {
                    Some(shape.rect)
                }
                egui::Shape::Mesh(mesh) => Some(mesh.calc_bounds()),
                _ => None,
            });
            places.collect::<Vec<_>>()
        };
        assert_eq!(covered(&mut program), [], "a sheet without a bezel");

        // The picture is 640×600 in the middle.
        let picture = egui::Rect::from_min_max([180.0, 50.0].into(), [820.0, 650.0].into());
        let whole = 1000.0 * 700.0 - picture.area();
        let bezel = |program: &mut Program| {
            let places = covered(program);
            let outside = |place: &egui::Rect| !place.shrink(0.1).intersects(picture);
            assert!(places.iter().all(outside), "{places:?}");
            places.iter().map(egui::Rect::area).sum::<f32>()
        };
        program.settings.general.set(Opt::Bezel, 1);
        assert_eq!(bezel(&mut program), whole);

        program.settings.general.set(Opt::Bezel, 0);
        let png = cartshard_files::png::write(4, 2, &[90; 32]);
        std::fs::write(folder.join("bezel.png"), png).unwrap();
        let file = folder.join("bezel.png");
        program
            .library
            .set_art(&hash(), Art::Bezel, Some(&file))
            .unwrap();
        program.menu.forget_arts();
        assert_eq!(bezel(&mut program), whole);
        program.settings.general.set(Opt::Bezel, 2);
        assert_eq!(covered(&mut program), []);
    }

    #[test]
    fn a_dropped_palette_is_seen_at_once_then_kept_as_a_theme() {
        let (folder, mut program) = started("palette");
        let screen = Screen::default();
        let before = program.view().look.theme;
        let file = folder.join("Evening sky.hex");
        std::fs::write(&file, "161638\nffe9b0\nf0785f\n6a3b86\n").unwrap();
        program.dropped(file);
        let evening = [
            [0xFF, 0xE9, 0xB0],
            [0xF0, 0x78, 0x5F],
            [0x6A, 0x3B, 0x86],
            [0x16, 0x16, 0x38],
        ];
        assert_eq!(program.view().look.theme, evening);
        screen.click(&mut program, "Cancel");
        assert_eq!(program.view().look.theme, before);

        program.dropped(folder.join("Evening sky.hex"));
        screen.click(&mut program, "Save");
        program.go(None);
        assert_eq!(program.view().look.theme, evening);
        assert_eq!(program.settings.theme(Part::Picture), Some("Evening sky"));

        // A file without colours changes nothing.
        std::fs::write(folder.join("empty.gpl"), "GIMP Palette\n").unwrap();
        program.dropped(folder.join("empty.gpl"));
        assert_eq!(program.page, None);
        assert_eq!(program.view().look.theme, evening);
    }

    #[test]
    fn a_theme_is_made_from_one_colour_or_from_codes() {
        let (_folder, mut program) = started("one-colour");
        let screen = Screen::default();
        program.go(Some(Page::Themes(Part::Picture)));
        program.menu.colour = [0x20, 0x60, 0xE0];
        screen.click(&mut program, "Four shades of this colour");
        let blue = program.view().look.theme;
        assert!(blue.iter().all(|[r, _, b]| b >= r), "{blue:?}");
        screen.click(&mut program, "Cancel");
        program.menu.codes = "#FFFFFF, #000000".into();
        screen.click(&mut program, "Use these codes");
        let [first, .., last] = program.view().look.theme;
        assert_eq!((first, last), ([255; 3], [0; 3]));
    }

    #[test]
    fn a_profile_never_changes_the_game() {
        let (_folder, mut lcd) = started("profile-lcd");
        let (_folder, mut hd) = started("profile-hd");
        hd.go(Some(Page::Settings(settings::Page::Sound)));
        Screen::default().click(&mut hd, "HD");
        hd.go(None);
        assert_eq!((modes(&lcd), modes(&hd)), (LCD, HD));
        assert!(played(&mut lcd) == played(&mut hd));
    }

    #[test]
    fn the_tone_is_chosen_for_all_games_or_one() {
        let (_folder, mut program) = started("tone");
        assert_eq!(program.view().sound.tone, Tone::default());
        let general = &mut program.settings.general;
        general.set(Opt::Bass, 6);
        general.set(Opt::Treble, -3);
        general.set(Opt::Width, 0);
        general.set(Opt::Room, 150);
        program.settings.game.set(Opt::Bass, -12);
        let chosen = Tone {
            bass: -12.0,
            treble: -3.0,
            width: 0.0,
            room: 1.5,
        };
        assert_eq!(program.view().sound.tone, chosen);
    }

    #[test]
    fn the_night_mode_is_chosen_for_all_games_or_one() {
        let (_folder, mut program) = started("night");
        assert!(!program.view().sound.night);
        program.settings.general.set(Opt::Night, 1);
        assert!(program.view().sound.night);
        program.settings.game.set(Opt::Night, 0);
        assert!(!program.view().sound.night);
    }

    #[test]
    fn a_held_key_rewinds_without_sound() {
        let (_folder, mut program) = started("rewind-key");
        frames(&mut program, 50);
        program.input(KEYBOARD, key("Backspace"), true);
        assert!(!program.frame().unwrap().audible);
        frames(&mut program, 9);
        program.input(KEYBOARD, key("Backspace"), false);
        let heard = program.frame().unwrap();
        assert!(heard.audible && heard.registers.is_some());
        assert!(program.frame().unwrap().registers.is_none());
    }

    #[test]
    fn pause_and_single_frames() {
        let (_folder, mut program) = started("pause");
        tap(&mut program, "KeyP");
        assert_eq!(frames(&mut program, 5), 0);
        tap(&mut program, "KeyN");
        assert_eq!(frames(&mut program, 5), 1);
        tap(&mut program, "KeyP");
        assert_eq!(frames(&mut program, 5), 5);
        // A single frame also starts a pause.
        tap(&mut program, "KeyN");
        assert_eq!(frames(&mut program, 5), 1);
    }

    #[test]
    fn speeds_are_held_or_switched_on() {
        let (_folder, mut program) = started("speed");
        assert_eq!(program.view().speed, Speed::Times(1.0));
        program.input(KEYBOARD, key("Tab"), true);
        assert_eq!(program.view().speed, Speed::Times(2.0));
        frames(&mut program, 1);
        program.input(KEYBOARD, key("Tab"), false);
        assert_eq!(program.view().speed, Speed::Times(1.0));
        tap(&mut program, "F1");
        program.settings.general.set(Opt::FastSpeed, 3);
        assert_eq!(program.view().speed, Speed::Fastest);
        tap(&mut program, "F1");
        tap(&mut program, "F2");
        assert_eq!(program.view().speed, Speed::Times(0.5));
    }

    #[test]
    fn leaving_a_game_keeps_the_moment_and_the_time_played() {
        let (folder, mut program) = started("resume");
        frames(&mut program, 200);
        let last = picture(&program);
        program.leave();
        assert!(program.view().menu && program.picture().is_none());

        let mut program = open(&folder);
        program.play(&hash()).unwrap();
        assert_eq!(program.page, Some(Page::Resume), "the player is asked");
        program.resume();
        assert!(picture(&program) == last);
        let sheet = &program.library.find(&hash()).unwrap().sheet;
        assert_eq!(sheet.played, 3);
        assert!(sheet.last > 0);
    }

    #[test]
    fn closing_the_window_also_keeps_the_moment() {
        let (folder, mut program) = started("close");
        frames(&mut program, 100);
        drop(program);
        let mut program = open(&folder);
        program.play(&hash()).unwrap();
        assert_eq!(program.page, Some(Page::Resume));
        program.settings.general.set(Opt::Resume, 2);
        program.leave();
        program.play(&hash()).unwrap();
        assert_eq!(program.page, None);
    }

    #[test]
    fn automatic_saves_follow_their_interval() {
        let (_folder, mut program) = started("interval");
        program.settings.general.set(Opt::AutoSave, 1);
        frames(&mut program, 3_600);
        let read = |program: &Program, slot| {
            let session = &program.playing.as_ref().unwrap().session;
            session.saves.read(Slot::Auto(slot)).unwrap().is_some()
        };
        assert!(!read(&program, 0));
        frames(&mut program, 100);
        assert!(read(&program, 0) && !read(&program, 1));
        // After a crash, the game also goes on from there.
        assert!(program.saved(Slot::Resume).is_some());
    }

    #[test]
    fn another_window_or_a_lost_pad_pauses_the_game() {
        let (_folder, mut program) = started("focus");
        program.focused(false);
        assert_eq!(frames(&mut program, 3), 0);
        program.focused(true);
        assert_eq!(frames(&mut program, 3), 3);
        program.settings.general.set(Opt::AutoPause, 0);
        program.focused(false);
        assert_eq!(frames(&mut program, 3), 3);
        let sound = |program: &Program| program.view().sound.volume;
        assert!((sound(&program) - 0.8 * 0.3).abs() < 0.001, "lowered");
        program.settings.general.set(Opt::Background, 2);
        assert_eq!(sound(&program), 0.0);
        program.focused(true);
        program.unplugged("Pad 1");
        assert_eq!(frames(&mut program, 3), 3);
        program.settings.general.set(Opt::AutoPause, 1);
        program.unplugged("Pad 1");
        assert_eq!(frames(&mut program, 3), 0);
    }

    #[test]
    fn settings_and_controls_come_back_after_a_restart() {
        let (folder, mut program) = started("kept");
        program.settings.general.set(Opt::Grid, 5);
        program.settings.game.set(Opt::Volume, 15);
        program
            .settings
            .game
            .themes
            .insert(Part::Picture, "Ocean".into());
        program.controls.set(KEYBOARD, key("KeyJ"), vec![]);
        drop(program);
        let mut program = open(&folder);
        assert_eq!(
            (
                program.settings.get(Opt::Grid),
                program.settings.get(Opt::Volume)
            ),
            (5, 80)
        );
        program.settings.general.set(Opt::Resume, 2);
        program.play(&hash()).unwrap();
        assert_eq!(program.settings.get(Opt::Volume), 15);
        assert_eq!(
            program.view().look.theme,
            program.themes.find("Ocean").colours
        );
        assert!(program.controls.layout(KEYBOARD)[&key("KeyJ")].is_empty());
        program.leave();
        assert_eq!(program.settings.get(Opt::Volume), 80, "only for that game");
    }

    #[test]
    fn a_dropped_game_starts() {
        let folder = folder("drop");
        std::fs::write(folder.join("game.bin"), LANTERN_RUN).unwrap();
        let mut program = open(&folder);
        assert!(program.view().menu);
        program.dropped(folder.join("game.bin"));
        assert_eq!(program.library.games.len(), 1);
        assert_eq!(
            program.page,
            Some(Page::Sheet(hash())),
            "a new game first shows its sheet"
        );
        std::fs::write(folder.join("a.toml"), "[theme]\nname = \"Mine\"\ncolors = [\"#FFFFFF\", \"#AAAAAA\", \"#555555\", \"#000000\"]\n").unwrap();
        program.dropped(folder.join("a.toml"));
        assert!(program.themes.is_own("Mine"));
    }

    #[test]
    fn a_game_that_stops_is_marked() {
        let folder = folder("fault");
        let mut game = LANTERN_RUN.to_vec();
        // The program starts on an opcode without a known effect.
        let start = usize::from(u16::from_le_bytes([game[0x21], game[0x22]])) - 0x6000;
        game[start] = 0x02;
        std::fs::write(folder.join("broken.bin"), &game).unwrap();
        let mut program = open(&folder);
        program.library.add(&folder.join("broken.bin"));
        let hash = sha256(&game);
        program.play(&hash).unwrap();
        frames(&mut program, 5);
        program.leave();
        assert_eq!(
            program.library.find(&hash).unwrap().sheet.status,
            Status::Stops
        );
    }

    #[test]
    fn a_screenshot_is_written_twice_at_most_sizes() {
        let (folder, mut program) = started("photo");
        frames(&mut program, 5);
        tap(&mut program, "F12");
        assert!(program.wants_photo());
        assert!(!program.wants_photo(), "only once");
        program.photo(Image {
            width: 2,
            height: 1,
            pixels: vec![1; 8],
        });
        let count = || {
            std::fs::read_dir(folder.join("data/screenshots"))
                .unwrap()
                .count()
        };
        assert_eq!(count(), 2, "as shown, and at the size of the console");
        program.photo(Image {
            width: 2,
            height: 1,
            pixels: vec![1; 8],
        });
        assert_eq!(count(), 4, "the first ones are not replaced");
    }

    /// Exports Lantern Run with a few choices, and gives the file.
    fn exported(folder: &Path, program: &mut Program) -> PathBuf {
        std::fs::write(folder.join("package"), b"MZ a program").unwrap();
        program.settings.general.set(Opt::Grid, 45);
        program.settings.game.set(Opt::Volume, 15);
        let themes = &mut program.settings.general.themes;
        themes.insert(Part::Picture, "Ocean".into());
        themes.insert(Part::Bottom, "Neon".into());
        program.export(&hash(), &folder.join("package")).unwrap()
    }

    fn open_exported(folder: &Path, file: &Path) -> Program {
        let folders = Folders {
            settings: folder.join("other/settings"),
            data: folder.join("other/data"),
        };
        let included = crate::export::read(file).unwrap().unwrap();
        Program::open_included(folders, &[CONSOLE], included).unwrap()
    }

    #[test]
    fn an_exported_game_opens_alone_with_its_choices() {
        let (folder, mut program) = started("exported");
        let png = cartshard_files::png::write(1, 1, &[1, 2, 3, 4]);
        let cover = folder.join("cover.png");
        std::fs::write(&cover, png).unwrap();
        let art = Some(cover.as_path());
        program.library.set_art(&hash(), Art::Picture, art).unwrap();
        assert_eq!(
            program.icon().unwrap().width,
            256,
            "Cartshard keeps its own"
        );
        let file = exported(&folder, &mut program);
        let mut game = open_exported(&folder, &file);
        assert_eq!(game.icon().unwrap().pixels, [1, 2, 3, 255]);
        assert_eq!(
            (game.page.clone(), game.view().title),
            (None, "Lantern Run - Cartshard".into())
        );
        assert_eq!(
            (game.settings.get(Opt::Grid), game.settings.get(Opt::Volume)),
            (45, 15)
        );
        assert_eq!(game.view().look.theme, game.themes.find("Ocean").colours);
        let neon = game.themes.find("Neon").colours;
        assert_eq!(game.view().look.bottom, Some(neon));
        assert_eq!(frames(&mut game, 200), 200);
        let last = picture(&game);
        game.leave();
        assert!(game.quit, "there is no library to go back to");
        drop(game);

        let mut game = open_exported(&folder, &file);
        assert_eq!(game.page, Some(Page::Resume));
        game.resume();
        assert!(picture(&game) == last);
    }

    #[test]
    fn an_application_is_made_in_a_chosen_folder_while_a_game_is_added() {
        let folder = folder("make");
        let games = folder.join("games");
        std::fs::create_dir_all(&games).unwrap();
        std::fs::create_dir_all(folder.join("apps")).unwrap();
        std::fs::write(games.join("Lantern Run.bin"), LANTERN_RUN).unwrap();
        std::fs::write(
            folder.join("Cartshard.AppImage"),
            b"\x7FELF\x02\x01\x01\0AI\x02 linux",
        )
        .unwrap();
        std::fs::write(folder.join("Cartshard.exe"), b"MZ a program for windows").unwrap();
        let mut program = open(&folder);
        program.menu.package = Some(folder.join("Cartshard.AppImage"));
        program.menu.folder = Some(games.clone());
        program.go(Some(Page::Browse(crate::menus::Purpose::Games)));
        let screen = Screen::default();
        assert!(!screen.shows(&mut program, "Windows (.exe)"));
        screen.click(&mut program, "Also make an application");
        // The package for the other system is next to this one.
        screen.click(&mut program, "Windows (.exe)");
        screen.click(&mut program, "Choose the folder");
        screen.click(&mut program, "Folder above");
        screen.click(&mut program, "apps/");
        screen.click(&mut program, "Use this folder");
        assert_eq!(program.exports_folder(), folder.join("apps"));
        // The games are where they were.
        screen.click(&mut program, "Lantern Run.bin");
        assert_eq!(program.page, Some(Page::Library));
        let made = folder.join("apps/Lantern Run.exe");
        let game = open_exported(&folder, &made);
        assert_eq!(game.view().title, "Lantern Run - Cartshard");
        assert!(program.message().unwrap().contains("Lantern Run.exe"));

        // Without the option, a game is only added.
        std::fs::remove_file(&made).unwrap();
        program.menu.make = false;
        program.go(Some(Page::Browse(crate::menus::Purpose::Games)));
        screen.click(&mut program, "Lantern Run.bin");
        assert!(!made.exists());
    }

    #[test]
    fn many_games_never_become_many_applications() {
        let (folder, mut program) = started("make-many");
        let mut other = LANTERN_RUN.to_vec();
        other[0x7FFF] ^= 1;
        std::fs::write(folder.join("Other.bin"), other).unwrap();
        std::fs::write(folder.join("package"), b"MZ a program").unwrap();
        program.menu.package = Some(folder.join("package"));
        let found = program.add_games(&folder);
        assert_eq!(found.len(), 2);
        program.make_application(&found);
        assert!(!program.exports_folder().exists());
        assert!(program.message().unwrap().contains("one game at a time"));
    }

    #[test]
    fn an_application_never_replaces_another_file() {
        let (folder, mut program) = started("make-over");
        std::fs::write(folder.join("package"), b"MZ a program").unwrap();
        std::fs::write(folder.join("Lantern Run.exe"), b"something else").unwrap();
        program.settings.general.exports = Some(folder.display().to_string());
        assert!(program.export(&hash(), &folder.join("package")).is_err());
        let kept = std::fs::read(folder.join("Lantern Run.exe")).unwrap();
        assert_eq!(kept, b"something else");
        std::fs::remove_file(folder.join("Lantern Run.exe")).unwrap();
        // An older application of the same game is brought up to date.
        for _ in 0..2 {
            program.export(&hash(), &folder.join("package")).unwrap();
        }
    }

    #[test]
    fn an_application_has_the_choices_of_its_game_even_when_another_one_is_played() {
        let (folder, mut program) = started("make-choices");
        std::fs::write(folder.join("package"), b"MZ a program").unwrap();
        program.settings.game.set(Opt::Volume, 15);
        program.leave();
        let mut other = LANTERN_RUN.to_vec();
        other[0x7FFF] ^= 1;
        std::fs::write(folder.join("Other.bin"), other).unwrap();
        let [other] = program.add_games(&folder.join("Other.bin"))[..] else {
            panic!("one game");
        };
        program.play(&other).unwrap();
        program.settings.game.set(Opt::Volume, 60);
        let file = program.export(&hash(), &folder.join("package")).unwrap();
        assert_eq!(open_exported(&folder, &file).settings.get(Opt::Volume), 15);
        assert_eq!(program.settings.get(Opt::Volume), 60);
    }

    #[test]
    fn an_exported_game_leaves_the_library_and_the_settings_of_the_user_alone() {
        let (folder, mut program) = started("exported-apart");
        let file = exported(&folder, &mut program);
        let mut game = open_exported(&folder, &file);
        // A change is kept for the next time, but only for this game.
        tap(&mut game, "Minus");
        game.go(None);
        drop(game);
        assert!(!folder.join("other/settings/settings.toml").exists());
        assert!(!folder.join("other/data/library.toml").exists());
        let game = open_exported(&folder, &file);
        assert_eq!(game.settings.get(Opt::Volume), 10);
        assert_eq!(game.settings.general.options[&Opt::Volume], 15);
    }

    /// A run of the test game, until its end.
    fn run(program: &mut Program) {
        program.restart();
        frames(program, 30);
        program.input(KEYBOARD, key("Enter"), true);
        frames(program, 4);
        program.input(KEYBOARD, key("Enter"), false);
        frames(program, 900);
    }

    /// Where the test game keeps the last digit of its score.
    const LAST_DIGIT: u16 = 0x32;

    fn digit(program: &mut Program) -> u8 {
        program.playing.as_mut().unwrap().session.ram()[usize::from(LAST_DIGIT)]
    }

    #[test]
    fn the_score_is_found_locked_saved_and_used_again() {
        let (folder, mut program) = started("cheat-finder");
        frames(&mut program, 30);
        program.search_again();
        // The screen shows 0000, then 0012 at the end of the run.
        program.answer(Change::Exactly(0));
        run(&mut program);
        program.answer(Change::Exactly(2));
        let without = picture(&program);
        program.restart();
        frames(&mut program, 30);
        program.answer(Change::Lower);
        frames(&mut program, 60);
        program.answer(Change::Same);
        let search = program.playing.as_ref().unwrap().search.as_ref().unwrap();
        let places: Vec<_> = search.places().collect();
        assert!(places.contains(&(LAST_DIGIT, Format::Byte)));
        assert!(places.len() <= 3, "{places:?}");

        program.add_cheat(" Last digit ", LAST_DIGIT, Format::Byte, 7);
        run(&mut program);
        assert_eq!(digit(&mut program), 2, "a new cheat is off");
        program.turn_cheat(0, true);
        run(&mut program);
        assert_eq!(digit(&mut program), 7);
        assert!(picture(&program) != without);
        drop(program);

        let mut program = open(&folder);
        program.play(&hash()).unwrap();
        run(&mut program);
        assert_eq!(digit(&mut program), 2, "a cheat is off when the game opens");
        program.turn_cheat(0, true);
        run(&mut program);
        assert_eq!(digit(&mut program), 7);
        program.turn_cheat(0, false);
        run(&mut program);
        assert_eq!(digit(&mut program), 2);
    }

    #[test]
    fn the_moment_before_a_new_cheat_is_kept() {
        let (_folder, mut program) = started("cheat-moment");
        frames(&mut program, 100);
        let before = picture(&program);
        program.add_cheat("Test", LAST_DIGIT, Format::Byte, 7);
        program.turn_cheat(0, true);
        run(&mut program);
        // Only the first time: later, the game may already be blocked.
        program.turn_cheat(0, false);
        program.turn_cheat(0, true);
        program.turn_cheat(0, false);
        program.load(Slot::BeforeCheat);
        assert!(picture(&program) == before);
        assert_eq!(digit(&mut program), 0);
    }

    #[test]
    fn rewinding_with_a_cheat_shows_the_same_pictures() {
        let (_folder, mut program) = started("cheat-rewind");
        program.add_cheat("Test", LAST_DIGIT, Format::Byte, 7);
        program.turn_cheat(0, true);
        frames(&mut program, 60);
        let mut seen = Vec::new();
        program.input(KEYBOARD, key("Enter"), true);
        for _ in 0..200 {
            program.frame();
            seen.push(picture(&program));
        }
        program.input(KEYBOARD, key("Enter"), false);
        let session = &mut program.playing.as_mut().unwrap().session;
        for expected in seen.iter().rev().skip(1) {
            assert!(session.back());
            assert!(session.out.pixels == *expected);
        }
    }

    #[test]
    fn cheats_are_shared_for_the_same_game_only() {
        let (folder, mut program) = started("cheat-share");
        program.add_cheat("One", LAST_DIGIT, Format::Byte, 7);
        program.add_cheat("Two", LAST_DIGIT, Format::Decimal, 42);
        let file = program.export_cheats(&[false, true]).unwrap();
        assert_eq!(file.file_name().unwrap(), "Lantern Run.cscheat");
        let next = program.export_cheats(&[true, true]).unwrap();
        assert_ne!(file, next, "an export never replaces another");

        // Nothing is kept before the user agrees.
        program.remove_cheat(1);
        program.dropped(file.clone());
        assert_eq!(program.page, Some(Page::ImportCheats));
        assert_eq!(program.playing.as_ref().unwrap().cheats.list.len(), 1);
        program.accept_cheats();
        let list = &program.playing.as_ref().unwrap().cheats.list;
        assert_eq!((list[1].name.as_str(), list[1].value), ("Two", 0x42));
        assert!(list[1].imported && !list[1].on);

        // Another version of the game.
        let mut other = LANTERN_RUN.to_vec();
        *other.last_mut().unwrap() ^= 1;
        std::fs::write(folder.join("Other.bin"), &other).unwrap();
        program.library.add(&folder.join("Other.bin"));
        program.play(&sha256(&other)).unwrap();
        program.dropped(file.clone());
        assert_eq!(program.page, None);
        assert_eq!(
            program.message(),
            Some(&*program.texts.get("cheats-other-game"))
        );

        program.leave();
        program.dropped(file);
        assert_eq!(
            program.message(),
            Some(&*program.texts.get("cheats-need-game"))
        );
    }

    #[test]
    fn volume_keys_change_the_setting() {
        let (_folder, mut program) = started("volume");
        tap(&mut program, "Minus");
        assert_eq!(program.settings.get(Opt::Volume), 75);
        tap(&mut program, "KeyM");
        assert_eq!(program.view().sound.volume, 0.0);
        tap(&mut program, "KeyM");
        tap(&mut program, "Equal");
        assert_eq!(program.settings.get(Opt::Volume), 80);
    }
}
