//! The pages of the menus. What they are made of is in `widgets.rs`.
//!
//! `egui` draws everything again for each picture: a page is a function that reads [`Program`], draws, and calls it when something
//! is pressed. [`Page`] says which one is open. [`State`] holds only what the program has no use for, such as a text being
//! written, and what would be slow to read again for each picture.
//!
//! Wiki: *User-Interface*.

use std::path::{Path, PathBuf};
use std::time::Duration;

use cartshard_core::{Change, Format, SavedState, percent};
use cartshard_files::png::{self, Picture};
use cartshard_present::egui::output::OutputEvent;
use cartshard_present::egui::{self, Color32, RichText, TextureHandle, Ui};
use cartshard_present::{Chime, Input, Pad, RETROARCH, Time};

use crate::bindings::{ANY_PAD, Action, Command, Hand, KEYBOARD, Layout, Layouts, ready};
use crate::cheats::Cheat;
use crate::export;
use crate::focus::{self, scrolled};
use crate::icons::Icon;
use crate::library::{Art, Filter, Hash, Order, Report, Sheet, Status, Trouble};
use crate::names;
use crate::program::{Program, read_replay};
use crate::saves::Slot;
use crate::session::FilmState;
use crate::settings::{self, Kind, Layer, Opt, Part, Profile};
use crate::style::{Style, display};
use crate::themes::{self, INCLUDED, Theme};
use crate::widgets::{
    self, Press, Sign, Tile, bands, cartridge, check, colours, heading, hint, lines, panel, path,
    press, rule, segments, slider, switch, title_size, toast,
};

/// A page. The game stands still while one is open.
#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    /// The questions of the first launch.
    First(First),
    Library,
    /// The sheet of a game: before its first start, or to change it.
    Sheet(Hash),
    /// What the player wrote about this game.
    Notes(Hash),
    /// Go on where the game was left, or start again?
    Resume,
    Pause,
    Slots,
    Settings(settings::Page),
    /// The assignments of a device.
    Controls(String),
    /// The themes that a part of the picture can have.
    Themes(Part),
    Browse(Purpose),
    /// The copies and the damaged files of the library.
    Files,
    /// What can be shared when something is wrong.
    Problem,
    /// The recordings of the game.
    Replays,
    /// The game as an application.
    Export,
    /// The cheats of the game, and how to find new ones.
    Cheats,
    /// The cheats of a file, before they are kept.
    ImportCheats,
}

/// The steps of the first launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum First {
    Language,
    Games,
    Profile,
}

/// On the button that resets one option. Short in every language.
pub const RESET: &str = "↺";

/// What a file is chosen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Games,
    Bios,
    /// The folder of the saves.
    Saves,
    /// A RetroArch preset.
    Retroarch,
    /// A backup to restore.
    Backup,
    /// The package of Cartshard that becomes an application. `true` while a game is added.
    Package(bool),
    /// The folder of the applications. The same.
    Exports(bool),
    Cheats,
    /// Becomes the theme of this part.
    Palette(Part),
    /// A picture for the sheet of this game.
    Art(Hash, Art),
}

/// What the pages remember between two pictures.
#[derive(Default)]
pub struct State {
    search: String,
    filter: Filter,
    /// Only the games of this collection.
    chosen: Option<String>,
    order: Order,
    /// The name of the next collection.
    pub collection: String,
    /// Name, year and genre being written.
    sheet: Option<(Hash, [String; 3])>,
    /// Notes being written.
    pub notes: Option<(Hash, String)>,
    /// The keys go to a text.
    pub writes: bool,
    /// Changes are for the game being played only.
    pub for_game: bool,
    /// The package of Cartshard that receives the game of an export.
    pub package: Option<PathBuf>,
    /// Also make an application of the next game that is added.
    pub make: bool,
    /// Where the games were looked for, while something else is.
    games: Option<PathBuf>,
    /// A game starts: its commands are shown for some time.
    pub remind: bool,
    /// When they were first shown, in seconds.
    reminded: Option<f64>,
    /// What the option under the pointer or the outline does.
    about: Option<String>,
    /// The next thing pressed on this device gets this action.
    waiting: Option<(String, Action)>,
    /// A key keeps its other actions when it gets a new one.
    combine: bool,
    /// Names of the pads that were used.
    pads: Vec<String>,
    /// The one that was pressed last.
    pub last_pad: String,
    /// The theme being changed, and its name before.
    pub draft: Option<Draft>,
    /// A colour that becomes a theme.
    pub colour: themes::Colour,
    /// Codes of colours that become a theme.
    pub codes: String,
    /// The name of the next preset.
    pub preset: String,
    /// Where files are looked for.
    pub folder: Option<PathBuf>,
    /// The number seen on the screen, for the search.
    number: String,
    cheat: Option<NewCheat>,
    /// The cheats to export, in the order of the list.
    shared: Vec<bool>,
    /// The cheats of a file, before they are kept.
    pub import: Vec<Cheat>,
    /// The player must accept the flashes first.
    warn: bool,
    /// The page that is already open: a new one gives the focus to its first button.
    open: Option<Page>,
    focus: bool,
    pictures: Vec<(Slot, u64, TextureHandle)>,
    /// The pictures of the sheets already read. `None` for a sheet without one.
    arts: Vec<(Hash, Art, Option<TextureHandle>)>,
    /// The same, small, for the rows of the library.
    covers: Vec<(Hash, Option<TextureHandle>)>,
    /// What the page of a game shows, read once when it opens.
    kept: Option<Kept>,
    /// Files of this session that could not be added.
    pub damaged: Vec<String>,
    /// The sound to play next.
    pub chime: Option<Chime>,
    /// The game under the outline in the library: X and Y of a pad act on it.
    pub selected: Option<Hash>,
    /// The last thing pressed was on a pad: the help shows its buttons.
    pub with_pad: bool,
    /// The name of Cartshard, as drawn for its logo.
    logo: Option<TextureHandle>,
    /// When the page opened, in seconds.
    since: f64,
    /// The first launch is not finished: games are added from there.
    pub first: bool,
    /// The problem report being read.
    pub problem: String,
    /// Made once when its page opens.
    report: Option<Report>,
    /// The recordings of the game, with what they hold. Read once when their page opens.
    films: Option<Vec<(PathBuf, String)>>,
}

struct Kept {
    hash: Hash,
    saves: Vec<(Slot, SavedState)>,
    /// The last screenshots, with their names.
    photos: Vec<(String, Option<TextureHandle>)>,
    settings: usize,
}

/// How long a page takes to appear, in seconds.
const APPEARS: f64 = 0.12;
/// The narrowest tile of the library, the widest one, and the space between two.
const TILE: (f32, f32, f32) = (176.0, 240.0, 14.0);
/// Room for the questions of the first launch, in the middle of the window.
const FIRST: (f32, f32) = (780.0, 430.0);
/// Side of the picture on the page of a game.
const COVER: f32 = 200.0;
/// Width of the pause page.
const COLUMN: f32 = 400.0;
/// A page is not wider than this: a line stays easy to follow with the eyes.
const WIDEST: f32 = 1100.0;
/// Width of the list of the pages of the settings, and the room that it needs.
const SIDE: f32 = 220.0;
const SIDE_ROOM: (f32, f32) = (830.0, 460.0);
/// Height of the line that explains an option.
const ABOUT: f32 = 28.0;
/// How long the commands stay above a game that starts, in seconds, and how long they take to go.
const REMINDS: f64 = 12.0;
const GOES: f64 = 0.6;
/// Size of a command in the reminder. A window with less room than twice this width does not show it.
const COMMAND: (f32, f32) = (360.0, 32.0);
/// A page with less room puts its options below their names.
const NARROW: f32 = 520.0;
/// The name of an option, when its choices are next to it: a part of the page, and at most this.
const NAME: (f32, f32) = (0.42, 340.0);
/// The same for the keys and the buttons, which have more to show.
const WIDE: f32 = 760.0;
/// With less height than this, nothing stays in place when a page scrolls.
const LOW: f32 = 400.0;
/// The same for the library, whose top is higher.
const LOW_LIBRARY: f32 = 520.0;
/// Height of the help at the bottom of a page.
const HELP: f32 = 44.0;
const WORDMARK: &[u8] = include_bytes!("../../../assets/wordmark.png");
/// Size of a slot on the page of the saves.
const SLOT: (f32, f32) = (240.0, 330.0);
/// Characters in the notes of a game.
const NOTES: usize = 20_000;
/// Recordings on their page.
const FILMS: usize = 20;
/// Screenshots on the page of a game.
const PHOTOS: usize = 12;

impl State {
    /// They belong to one game.
    pub fn forget_cheats(&mut self) {
        self.cheat = None;
        self.shared.clear();
        self.import.clear();
    }

    /// A picture of a sheet changed.
    pub fn forget_arts(&mut self) {
        self.arts.clear();
        self.covers.clear();
    }

    /// Opens the editor with new colours.
    pub fn propose(&mut self, themes: &themes::Themes, name: &str, colours: [themes::Colour; 4]) {
        let name = themes.free_name(name);
        self.draft = Some(Draft::new(None, Theme { name, colours }));
    }
}

/// A place found by the search, before it becomes a cheat.
struct NewCheat {
    address: u16,
    format: Format,
    name: String,
    number: String,
}

/// A theme being changed. The game shows it at once, and nothing is written before the user keeps it.
pub struct Draft {
    pub old: Option<String>,
    pub theme: Theme,
    codes: [String; 4],
}

impl Draft {
    fn new(old: Option<String>, theme: Theme) -> Self {
        Self {
            old,
            codes: theme.colours.map(themes::code),
            theme,
        }
    }
}

fn text(p: &Program, id: &str) -> String {
    p.texts.get(id)
}

/// Something was pressed while a menu is open. `false` leaves it to the menu itself.
pub fn input(p: &mut Program, device: &str, input: Input, pressed: bool) -> bool {
    if matches!(input, Input::Pad(_)) && !p.menu.pads.iter().any(|name| name == device) {
        p.menu.pads.push(device.to_owned());
    }
    let menu = Some(&vec![Action::Command(Command::Menu)]);
    let escape = input.to_string() == "Escape"
        || !p.menu.writes && p.controls.layout(KEYBOARD).get(&input) == menu;
    if let Some((expected, action)) = &p.menu.waiting {
        let same = (expected == KEYBOARD) == !matches!(input, Input::Pad(_));
        if !pressed || !same {
            return true;
        }
        if !escape {
            let device = if expected == ANY_PAD { ANY_PAD } else { device }.to_owned();
            let mut actions = if p.menu.combine {
                p.controls
                    .layout(&device)
                    .remove(&input)
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            if !actions.contains(action) {
                actions.push(action.clone());
            }
            p.controls.for_game = p.menu.for_game && p.playing.is_some();
            p.controls.set(&device, input, actions);
        }
        p.menu.waiting = None;
        return true;
    }
    if let (Input::Pad(button @ (Pad::X | Pad::Y)), Some(Page::Library)) = (input, &p.page) {
        if let Some(hash) = p.menu.selected.filter(|_| pressed) {
            match button {
                Pad::X => favourite(p, &hash),
                _ => p.go(Some(Page::Sheet(hash))),
            }
        }
        return true;
    }
    // One on each side of the pad, for those who play with one hand.
    let back_button = matches!(input, Input::Pad(Pad::B | Pad::LB));
    if pressed && (escape && device == KEYBOARD || back_button) {
        back(p);
        return true;
    }
    false
}

/// Goes to the page before this one.
fn back(p: &mut Program) {
    let home = if p.playing.is_some() {
        Page::Pause
    } else {
        Page::Library
    };
    let page = match &p.page {
        None | Some(Page::Library) if p.playing.is_none() => return,
        Some(Page::First(First::Language)) => return,
        Some(Page::First(First::Games)) => Some(Page::First(First::Language)),
        Some(Page::First(First::Profile)) => Some(Page::First(First::Games)),
        Some(Page::Browse(Purpose::Games)) if p.menu.first => Some(Page::First(First::Games)),
        None | Some(Page::Library | Page::Pause | Page::Resume) => None,
        Some(
            Page::Sheet(_)
            | Page::Slots
            | Page::Settings(_)
            | Page::Export
            | Page::Cheats
            | Page::Files
            | Page::Replays
            | Page::Browse(Purpose::Games),
        ) => Some(home),
        Some(Page::Notes(hash)) if p.playing.is_none() => Some(Page::Sheet(*hash)),
        Some(Page::Notes(_)) => Some(home),
        Some(Page::Browse(Purpose::Package(adding) | Purpose::Exports(adding))) => {
            let adding = *adding;
            Some(application_page(p, adding))
        }
        Some(Page::Browse(Purpose::Cheats) | Page::ImportCheats) => Some(Page::Cheats),
        Some(Page::Controls(_)) => Some(Page::Settings(settings::Page::Controls)),
        Some(Page::Themes(_)) => Some(Page::Settings(settings::Page::Picture)),
        Some(Page::Browse(Purpose::Palette(part))) => Some(Page::Themes(*part)),
        Some(Page::Browse(Purpose::Art(hash, _))) => Some(Page::Sheet(*hash)),
        Some(Page::Problem | Page::Browse(Purpose::Bios | Purpose::Saves | Purpose::Backup)) => {
            Some(Page::Settings(settings::Page::Program))
        }
        Some(Page::Browse(Purpose::Retroarch)) => Some(Page::Settings(settings::Page::Filters)),
    };
    p.menu.draft = None;
    p.go(page);
    p.menu.chime = Some(Chime::Back);
}

/// Draws the page that is open, then what stands above the game: notes in the corners, reminder and message.
pub fn show(p: &mut Program, ui: &mut Ui) {
    let style = Style::of(&p.settings);
    style.apply(ui.ctx());
    let page = p.page.clone();
    if page != p.menu.open {
        p.menu.open.clone_from(&page);
        p.menu.focus = true;
        p.menu.pictures.clear();
        p.menu.kept = None;
        p.menu.report = None;
        p.menu.films = None;
        p.menu.warn = false;
        p.menu.since = ui.input(|input| input.time);
    }
    crate::bezel::show(p, ui);
    if let Some(page) = page {
        let fill = style.page(p.playing.is_some());
        let margin = if ui.available_width() < 400.0 {
            12.0
        } else {
            20.0
        };
        let frame = egui::Frame::default().fill(fill).inner_margin(margin);
        // The game stays visible next to the settings that change it.
        let beside = p.playing.is_some()
            && matches!(
                page,
                Page::Pause | Page::Settings(_) | Page::Themes(_) | Page::Cheats
            );
        let pause = page == Page::Pause;
        let age = ui.input(|input| input.time) - p.menu.since;
        let content = |ui: &mut Ui| {
            if age < APPEARS && !p.settings.is_on(Opt::LessMotion) {
                ui.multiply_opacity((0.3 + 0.7 * age / APPEARS) as f32);
                ui.ctx().request_repaint();
            }
            let mut room = ui.max_rect();
            let whole = matches!(page, Page::Library | Page::First(_) | Page::Slots);
            if !whole && room.width() > WIDEST {
                room = room.shrink2([(room.width() - WIDEST) / 2.0, 0.0].into());
            }
            let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(room));
            if ui.available_height() >= LOW {
                let explains = matches!(page, Page::Settings(_));
                egui::Panel::bottom("help")
                    .resizable(false)
                    .show_separator_line(false)
                    .exact_size(HELP + 8.0 + if explains { ABOUT } else { 0.0 })
                    .frame(egui::Frame::new().inner_margin(egui::Margin {
                        top: 8,
                        ..egui::Margin::ZERO
                    }))
                    .show(ui, |ui| help(p, ui, &page));
            }
            match page {
                Page::First(step) => scrolled(ui, |ui| {
                    let room = ui.available_size();
                    let aside = ((room.x - FIRST.0) / 2.0).max(0.0);
                    ui.add_space(((room.y - FIRST.1) / 2.0).max(0.0));
                    ui.horizontal_top(|ui| {
                        ui.add_space(aside);
                        ui.vertical(|ui| {
                            ui.set_max_width(FIRST.0.min(room.x));
                            first(p, ui, step);
                        });
                    });
                }),
                Page::Library => library(p, ui),
                Page::Sheet(hash) => sheet(p, ui, &hash),
                Page::Notes(hash) => notes(p, ui, &hash),
                Page::Resume => scrolled(ui, |ui| resume(p, ui)),
                Page::Pause => scrolled(ui, |ui| pause_page(p, ui)),
                Page::Slots => slots(p, ui),
                Page::Settings(page) => settings_page(p, ui, page),
                Page::Controls(device) => controls(p, ui, &device),
                Page::Themes(part) => themes_page(p, ui, part),
                Page::Browse(purpose) => browse(p, ui, purpose),
                Page::Files => files(p, ui),
                Page::Replays => replays(p, ui),
                Page::Problem => problem(p, ui),
                Page::Export => export_page(p, ui),
                Page::Cheats => cheats(p, ui),
                Page::ImportCheats => import_cheats(p, ui),
            }
        };
        if beside {
            let width = ui.available_width();
            let width = if pause {
                COLUMN.min(width)
            } else {
                (width * 0.55).clamp(640.0, 960.0).min(width)
            };
            egui::Panel::left("settings")
                .resizable(false)
                .exact_size(width)
                .frame(frame)
                .show(ui, content);
        } else {
            egui::CentralPanel::default().frame(frame).show(ui, content);
        }
    }
    let writes = matches!(p.page, Some(Page::Notes(_))) && ui.ctx().text_edit_focused();
    let moved = focus::turn(ui.ctx(), writes);
    let clicked = |event: &OutputEvent| matches!(event, OutputEvent::Clicked(_));
    let clicked = ui.ctx().output(|out| out.events.iter().any(clicked));
    if p.menu.chime.is_none() && (moved || clicked) {
        p.menu.chime = Some(if clicked { Chime::Choose } else { Chime::Move });
    }
    p.menu.writes = ui.ctx().egui_wants_keyboard_input();
    let on = p
        .playing
        .iter()
        .flat_map(|playing| &playing.cheats.list)
        .filter(|cheat| cheat.on)
        .count();
    if on > 0 && p.page.is_none() {
        let label = p.texts.with("cheats-on", "count", &on.to_string());
        note(ui, egui::Align2::RIGHT_TOP, &label);
    }
    if p.settings.is_on(Opt::Times) && p.page.is_none() {
        let names = [
            text(p, "stage-input"),
            text(p, "stage-machine"),
            text(p, "stage-drawing"),
            text(p, "stage-display"),
        ];
        let ms = |time: Duration| time.as_secs_f64() * 1000.0;
        let line = |(name, time): (&String, Time)| {
            let (average, longest) = (ms(time.average), ms(time.longest));
            format!("{name} {average:.2} ms ({longest:.2})")
        };
        let lines: Vec<_> = names.iter().zip(p.times).map(line).collect();
        note(ui, egui::Align2::LEFT_BOTTOM, &lines.join("\n"));
    }
    let film = p
        .playing
        .as_ref()
        .and_then(|playing| playing.session.film());
    if let (Some(film), None) = (film, &p.page) {
        let label = match film {
            FilmState::Recording(frames) => {
                p.texts.with("replay-recording", "time", &p.length(frames))
            }
            FilmState::Playing(shown, all) => {
                let time = format!("{} / {}", p.length(shown), p.length(all));
                p.texts.with("replay-playing", "time", &time)
            }
        };
        note(ui, egui::Align2::LEFT_TOP, &label);
    }
    reminder(p, ui);
    let mut line = p.message().map(str::to_owned);
    if p.page.is_none() {
        if p.has_stopped() {
            line = line.or_else(|| Some(text(p, "stopped")));
        } else if p.paused {
            line = line.or_else(|| Some(text(p, "paused")));
        }
    }
    if let Some(line) = line {
        egui::Area::new(egui::Id::unique("message"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -22.0])
            .interactable(false)
            .default_width(ui.ctx().content_rect().width() * 0.94)
            .show(ui.ctx(), |ui| {
                toast(ui, |ui, ink| {
                    let short = line.chars().count() < 50;
                    if !short {
                        ui.set_min_width(ui.ctx().content_rect().width() * 0.94 - 36.0);
                    }
                    let line = RichText::new(line).color(ink);
                    let line = if short { line } else { line.small() };
                    let label = egui::Label::new(line);
                    ui.add(if short { label.extend() } else { label.wrap() });
                });
            });
        // To remove the message at its end.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(250));
    }
}

/// A page whose top stays in place, unless the window is too low for that.
fn below(
    p: &mut Program,
    ui: &mut Ui,
    low: f32,
    top: impl FnOnce(&mut Program, &mut Ui),
    rest: impl FnOnce(&mut Program, &mut Ui),
) {
    let mut top = Some(top);
    if ui.available_height() >= low
        && let Some(top) = top.take()
    {
        top(p, ui);
        rule(ui);
    }
    scrolled(ui, |ui| {
        if let Some(top) = top {
            top(p, ui);
            rule(ui);
        }
        rest(p, ui);
    });
}

/// The name of a part of a page.
fn section(ui: &mut Ui, text: String) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).font(display(22.0)));
}

fn warning(ui: &mut Ui, text: String) {
    panel(ui, |ui| {
        ui.horizontal_top(|ui| {
            let (area, _) = ui.allocate_exact_size([20.0; 2].into(), egui::Sense::hover());
            Icon::Info.paint(ui.painter(), area, colours(ui).text);
            lines(ui, &text, false);
        });
    });
}

/// The commands of the game and of the player, on the right of the picture: for some time when a game starts, and during a pause.
fn reminder(p: &mut Program, ui: &Ui) {
    if p.page.is_some() || p.playing.is_none() {
        return;
    }
    let time = ui.input(|input| input.time);
    if std::mem::take(&mut p.menu.remind) {
        p.menu.reminded = Some(time);
    }
    let left = p.menu.reminded.map_or(0.0, |start| start + REMINDS - time);
    let left = if p.paused { REMINDS } else { left };
    let room = ui.ctx().content_rect().size();
    if left <= 0.0 || room.x < 2.0 * COMMAND.0 {
        return;
    }
    let device = if p.menu.with_pad {
        p.menu.last_pad.clone()
    } else {
        KEYBOARD.to_owned()
    };
    let layout = p.controls.layout(&device);
    let key = |action: &Action| {
        let gives = |(_, actions): &(&Input, &Vec<Action>)| actions.contains(action);
        let (input, _) = layout.iter().find(gives)?;
        Some(input_name(p, &device, *input))
    };
    let buttons = p.info().buttons.iter();
    let mut buttons = buttons.map(|&name| Action::Button(name.into()));
    // The first four are the directions.
    let moves: Vec<_> = buttons
        .by_ref()
        .take(4)
        .filter_map(|side| key(&side))
        .collect();
    let commands = [
        Command::Menu,
        Command::Pause,
        Command::FastForward,
        Command::SlowMotion,
        Command::Rewind,
        Command::Save,
        Command::Load,
        Command::Mute,
        Command::FullScreen,
        Command::Screenshot,
    ];
    let mut rows = vec![(text(p, "reminder-move"), moves)];
    for action in buttons.chain(commands.map(Action::Command)) {
        rows.push((action_name(p, &action), key(&action).into_iter().collect()));
    }
    rows.retain(|(_, keys)| !keys.is_empty());
    rows.truncate(((room.y - 130.0) / COMMAND.1).max(0.0) as usize);
    egui::Area::new(egui::Id::unique("reminder"))
        .anchor(egui::Align2::RIGHT_CENTER, [-16.0, 0.0])
        .interactable(false)
        .show(ui.ctx(), |ui| {
            if left < GOES && !p.settings.is_on(Opt::LessMotion) {
                ui.multiply_opacity((left / GOES) as f32);
                ui.ctx().request_repaint();
            }
            panel(ui, |ui| {
                ui.spacing_mut().item_spacing.y = COMMAND.1 - 28.0;
                ui.label(RichText::new(text(p, "reminder")).font(display(22.0)));
                for (label, keys) in &rows {
                    widgets::command(ui, COMMAND.0, label, keys);
                }
            });
        });
    if !p.paused {
        let next = (left - GOES).max(0.0);
        let next = std::time::Duration::from_secs_f64(next);
        ui.ctx().request_repaint_after(next);
    }
}

/// A few words in a corner of the picture, that the player must know about all the time.
fn note(ui: &Ui, corner: egui::Align2, label: &str) {
    // Each side is 8 away from the one of the window.
    let inside = egui::Rect::from_center_size(egui::Pos2::ZERO, [16.0; 2].into());
    let offset = -corner.pos_in_rect(&inside).to_vec2();
    egui::Area::new(egui::Id::unique(("note", corner)))
        .anchor(corner, offset)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            let colours = colours(ui);
            egui::Frame::default()
                .fill(colours.chosen)
                .corner_radius(12)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    let label = RichText::new(label).small().color(colours.on_chosen);
                    ui.add(egui::Label::new(label).extend())
                });
        });
}

/// A button. The first one of a new page has the focus, so a pad or a keyboard can start from it.
fn button(p: &mut Program, ui: &mut Ui, label: impl Into<Press>) -> bool {
    let response = press(ui, label);
    if std::mem::take(&mut p.menu.focus) {
        response.request_focus();
    }
    response.clicked()
}

fn title(p: &mut Program, ui: &mut Ui, label: &str) {
    let leave = Press::new(text(p, "back")).icon(Icon::Back);
    if ui.available_width() < 420.0 {
        if button(p, ui, leave) {
            back(p);
        }
        heading(ui, label);
    } else {
        // The button stands in the middle of the line of the title.
        let line = egui::Vec2::new(ui.available_width(), title_size(ui) * 1.4);
        let place = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(line, place, |ui| {
            if button(p, ui, leave) {
                back(p);
            }
            ui.add_space(6.0);
            heading(ui, label);
        });
    }
    ui.add_space(4.0);
}

/// What the buttons do here, with the names that the player sees on the pad or the keyboard.
fn help(p: &mut Program, ui: &mut Ui, page: &Page) {
    let pad = p.menu.with_pad;
    let library = *page == Page::Library;
    let name = |button, key: &str| match key.parse() {
        Ok(key) if !pad => p.keys.name(&p.texts, key),
        _ => names::button(&p.texts, &p.menu.last_pad, button),
    };
    let choose = if library {
        text(p, "play")
    } else {
        text(p, "help-choose")
    };
    let mut hints = vec![(Sign::Validate, name(Pad::A, "Enter"), choose)];
    if library && pad {
        hints.push((Sign::X, name(Pad::X, ""), text(p, "favourite")));
        hints.push((Sign::Y, name(Pad::Y, ""), text(p, "sheet")));
    }
    if !matches!(page, Page::Library | Page::First(First::Language)) {
        hints.push((Sign::Cancel, name(Pad::B, "Escape"), text(p, "back")));
    }
    let facts = p.menu.selected.filter(|_| library);
    let facts = facts.and_then(|hash| Some(all_facts(p, &p.library.find(&hash)?.sheet)));
    if matches!(page, Page::Settings(_)) {
        let line = egui::Vec2::new(ui.available_width(), ABOUT - 8.0);
        let place = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(line, place, |ui| {
            if let Some(about) = &p.menu.about {
                let (area, _) = ui.allocate_exact_size([20.0; 2].into(), egui::Sense::hover());
                Icon::Info.paint(ui.painter(), area, colours(ui).text);
                ui.add(egui::Label::new(RichText::new(about).small()).truncate());
            }
        });
    }
    let mut leave = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (sign, key, label) in hints {
            leave |= hint(ui, sign, &key, pad, &label).clicked() && sign == Sign::Cancel;
        }
        if let Some(facts) = facts {
            ui.add(egui::Label::new(RichText::new(facts).weak()).truncate());
        } else {
            let (area, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
            bands(ui, area);
        }
    });
    if leave {
        back(p);
    }
}

fn first(p: &mut Program, ui: &mut Ui, step: First) {
    p.menu.first = true;
    let (number, next) = match step {
        First::Language => (1, Page::First(First::Games)),
        First::Games => (2, Page::First(First::Profile)),
        First::Profile => (3, Page::Library),
    };
    ui.horizontal(|ui| {
        logo(p, ui, 64.0);
        rest_of_line(ui);
    });
    ui.add_space(6.0);
    heading(ui, &text(p, "first-title"));
    ui.horizontal_wrapped(|ui| {
        widgets::steps(ui, number, 3);
        ui.weak(p.texts.with("first-step", "step", &number.to_string()));
    });
    ui.add_space(6.0);
    panel(ui, |ui| {
        ui.set_width(ui.available_width());
        match step {
            First::Language => option(p, ui, Opt::Language),
            First::Games => {
                lines(ui, &text(p, "first-games"), false);
                if press(ui, Press::new(text(p, "add-games")).icon(Icon::Plus)).clicked() {
                    p.go(Some(Page::Browse(Purpose::Games)));
                }
                let count = p.library.games.len();
                if count > 0 {
                    ui.label(p.texts.with("first-found", "count", &count.to_string()));
                }
            }
            First::Profile => {
                profile(p, ui);
                ui.label(text(p, "first-lcd"));
                ui.label(text(p, "first-hd"));
                ui.weak(text(p, "first-later"));
            }
        }
    });
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let (label, icon) = match step {
            First::Profile => (text(p, "first-start"), Icon::Play),
            _ => (text(p, "first-next"), Icon::Check),
        };
        if button(p, ui, Press::new(label).icon(icon).validate()) {
            p.go(Some(next));
        }
        let leave = Press::new(text(p, "back")).icon(Icon::Back);
        if step != First::Language && press(ui, leave).clicked() {
            back(p);
        }
    });
}

/// The name of Cartshard, as drawn for its logo.
fn logo(p: &mut Program, ui: &mut Ui, height: f32) {
    if p.menu.logo.is_none() {
        p.menu.logo = texture(ui, png::read(WORDMARK).ok());
    }
    let Some(logo) = &p.menu.logo else {
        return;
    };
    let size = logo.resolution_vec2();
    let size = size * (height / size.y).min(ui.max_rect().width() / size.x);
    let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    egui::Image::new(logo).paint_at(ui, area);
    ui.add_space(8.0);
}

/// The bands of the pages, up to the end of the line.
fn rest_of_line(ui: &mut Ui) {
    let room = ui.available_size_before_wrap().x - ui.spacing().item_spacing.x;
    let size = egui::Vec2::new(room, ui.spacing().interact_size.y);
    if size.x > 60.0 {
        let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        bands(ui, area.with_min_x(area.left() + 8.0));
    }
}

fn library(p: &mut Program, ui: &mut Ui) {
    p.menu.first = false;
    below(p, ui, LOW_LIBRARY, library_top, games);
}

fn library_top(p: &mut Program, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        logo(p, ui, 44.0);
        if button(p, ui, Press::new(text(p, "add-games")).icon(Icon::Plus)) {
            p.go(Some(Page::Browse(Purpose::Games)));
        }
        let files = Press::new(text(p, "files")).icon(Icon::Check);
        if !p.library.games.is_empty() && button(p, ui, files) {
            p.go(Some(Page::Files));
        }
        if button(p, ui, Press::new(text(p, "settings")).icon(Icon::Sliders)) {
            p.menu.for_game = false;
            p.go(Some(Page::Settings(settings::Page::Game)));
        }
        if button(p, ui, Press::new(text(p, "quit")).icon(Icon::Exit)) {
            p.quit = true;
        }
        rest_of_line(ui);
    });
    let orders = [
        (Order::Name, text(p, "sort-name")),
        (Order::LastPlayed, text(p, "sort-last")),
        (Order::PlayTime, text(p, "sort-time")),
    ];
    let filters = [
        (Filter::All, text(p, "filter-all")),
        (Filter::Favourites, text(p, "filter-favourites")),
        (Filter::Recent, text(p, "filter-recent")),
        (Filter::Unplayed, text(p, "filter-unplayed")),
        (Filter::Works, text(p, "filter-works")),
        (Filter::Stops, text(p, "filter-stops")),
    ];
    ui.horizontal_wrapped(|ui| {
        let label = text(p, "search");
        let (area, _) = ui.allocate_exact_size([20.0; 2].into(), egui::Sense::hover());
        Icon::Search.paint(ui.painter(), area, colours(ui).text);
        let field = egui::TextEdit::singleline(&mut p.menu.search)
            .hint_text(&label)
            .desired_width(130.0);
        text_field(ui, field, &label);
        let items = filters
            .clone()
            .map(|(filter, label)| (None, label, p.menu.filter == filter));
        if let Some(place) = segments(ui, items) {
            p.menu.filter = filters[place].0;
        }
        ui.label(text(p, "sort-by"));
        let items = orders
            .clone()
            .map(|(order, label)| (None, label, p.menu.order == order));
        if let Some(place) = segments(ui, items) {
            p.menu.order = orders[place].0;
        }
    });
    let collections = p.library.collections();
    // A collection disappears with its last game.
    p.menu.chosen = p
        .menu
        .chosen
        .take()
        .filter(|name| collections.contains(name));
    if !collections.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(text(p, "collection"));
            let all = (None, text(p, "collection-all"), p.menu.chosen.is_none());
            let chosen = p.menu.chosen.as_ref();
            let names = collections.iter();
            let names = names.map(|name| (None, name.clone(), chosen == Some(name)));
            if let Some(place) = segments(ui, std::iter::once(all).chain(names)) {
                p.menu.chosen = place.checked_sub(1).map(|place| collections[place].clone());
            }
        });
    }
}

/// Adds what is at this path, with its application when it is asked.
fn add(p: &mut Program, path: &Path) {
    let found = p.add_games(path);
    if p.menu.make {
        p.make_application(&found);
    }
    p.go(Some(match p.menu.first {
        true => Page::First(First::Games),
        false => Page::Library,
    }));
}

fn games(p: &mut Program, ui: &mut Ui) {
    if p.library.games.is_empty() {
        lines(ui, &text(p, "library-empty"), false);
        return;
    }
    let games: Vec<_> = p
        .library
        .list(
            &p.menu.search,
            p.menu.filter,
            p.menu.chosen.as_deref(),
            p.menu.order,
        )
        .iter()
        .map(|game| (game.hash, game.sheet.clone()))
        .collect();
    let (least, most, gap) = TILE;
    let room = ui.available_width() - 4.0;
    let columns = ((room + gap) / (least + gap)).max(1.0).floor();
    let width = ((room - gap * (columns - 1.0)) / columns).min(most);
    let labels = [text(p, "favourite"), text(p, "sheet")];
    let mut selected = None;
    ui.add_space(3.0);
    ui.spacing_mut().item_spacing = [gap; 2].into();
    for row in games.chunks(columns as usize) {
        ui.horizontal(|ui| {
            for (hash, sheet) in row {
                ui.push_id(hash, |ui| {
                    let picture = cover(p, ui, hash);
                    let tile = Tile {
                        name: &sheet.name,
                        picture: picture.as_ref(),
                        favourite: sheet.favourite,
                        labels: labels.each_ref().map(String::as_str),
                    };
                    let tile = tile.show(ui, width);
                    if std::mem::take(&mut p.menu.focus) {
                        tile.play.request_focus();
                    }
                    let parts = [&tile.play, &tile.favourite, &tile.sheet];
                    if parts.iter().any(|part| part.has_focus()) {
                        selected = Some(*hash);
                    }
                    tile.play.clone().on_hover_text(all_facts(p, sheet));
                    if tile.play.clicked() {
                        p.open_game(hash);
                    }
                    if tile.favourite.on_hover_text(&labels[0]).clicked() {
                        favourite(p, hash);
                    }
                    if tile.sheet.on_hover_text(&labels[1]).clicked() {
                        p.go(Some(Page::Sheet(*hash)));
                    }
                });
            }
        });
    }
    p.menu.selected = selected;
}

fn favourite(p: &mut Program, hash: &Hash) {
    let change = p
        .library
        .change(hash, |file| file.sheet.favourite = !file.sheet.favourite);
    if let Err(error) = change {
        p.say_error(&error);
    }
}

/// The whole name of a game, which can be cut on its tile, and what is known about it.
fn all_facts(p: &Program, sheet: &Sheet) -> String {
    let facts = facts_of(p, sheet);
    if facts.is_empty() {
        sheet.name.clone()
    } else {
        format!("{} · {facts}", sheet.name)
    }
}

/// What is known about a game, on one line.
fn facts_of(p: &Program, sheet: &Sheet) -> String {
    let mut facts = vec![sheet.year.clone(), sheet.genre.clone()];
    if sheet.last > 0 {
        let minutes = (sheet.played / 60).to_string();
        facts.push(p.texts.with("play-time", "minutes", &minutes));
        facts.push(date(sheet.last));
    }
    match sheet.status {
        Status::Unknown => {}
        Status::Works => facts.push(text(p, "filter-works")),
        Status::Stops => facts.push(text(p, "filter-stops")),
    }
    facts.retain(|fact| !fact.is_empty());
    facts.join(" · ")
}

/// Nothing is deleted here: the user decides, outside of the program.
fn files(p: &mut Program, ui: &mut Ui) {
    title(p, ui, &text(p, "files"));
    let report = p.menu.report.take().unwrap_or_else(|| p.library.check());
    scrolled(ui, |ui| {
        if report.copies.is_empty() && report.lost.is_empty() && p.menu.damaged.is_empty() {
            ui.label(text(p, "files-good"));
            return;
        }
        ui.label(text(p, "files-kept"));
        if !report.lost.is_empty() {
            section(ui, text(p, "files-lost"));
        }
        for lost in &report.lost {
            let trouble = match lost.trouble {
                Trouble::Missing => text(p, "file-missing"),
                Trouble::Changed => text(p, "file-changed"),
                Trouble::Damaged => text(p, "file-damaged"),
            };
            ui.label(format!("{} · {trouble}", lost.game));
            ui.weak(&lost.place);
        }
        if !p.menu.damaged.is_empty() {
            section(ui, text(p, "files-unreadable"));
        }
        for file in &p.menu.damaged {
            ui.weak(file);
        }
        if !report.copies.is_empty() {
            section(ui, text(p, "files-copies"));
        }
        for (game, places) in &report.copies {
            ui.label(game);
            for place in places {
                ui.weak(place);
            }
        }
    });
    p.menu.report = Some(report);
}

fn sheet(p: &mut Program, ui: &mut Ui, hash: &Hash) {
    // The first button of this page is the one that starts the game.
    let focus = std::mem::take(&mut p.menu.focus);
    title(p, ui, &text(p, "sheet"));
    scrolled(ui, |ui| sheet_content(p, ui, hash, focus));
}

fn sheet_content(p: &mut Program, ui: &mut Ui, hash: &Hash, focus: bool) {
    let Some(game) = p.library.find(hash) else {
        return;
    };
    let (new, files) = (game.sheet.last == 0, game.places.clone());
    let sheet = &game.sheet;
    let written = [&sheet.name, &sheet.year, &sheet.genre].map(Clone::clone);
    let (known, mut fields) = p.menu.sheet.take().unwrap_or((*hash, written.clone()));
    if known != *hash {
        fields = written;
    }
    let wide = ui.available_width() >= 600.0;
    if wide {
        ui.horizontal_top(|ui| {
            panel(ui, |ui| {
                let size = [COVER; 2].into();
                let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                match art_texture(p, ui, hash, Art::Picture) {
                    Some(texture) => {
                        let size = texture.resolution_vec2();
                        let size = size * COVER / size.max_elem().max(1.0);
                        let area = egui::Rect::from_center_size(area.center(), size);
                        egui::Image::new(&texture).paint_at(ui, area);
                    }
                    None => cartridge(ui, area.shrink(8.0), &fields[0]),
                }
            });
            ui.add_space(10.0);
            ui.vertical(|ui| sheet_main(p, ui, hash, &mut fields, focus));
        });
    } else {
        sheet_main(p, ui, hash, &mut fields, focus);
    }
    if !p.alone {
        ui.weak(text(p, "remove-game-help"));
    }
    rule(ui);
    for art in Art::ALL {
        ui.horizontal_wrapped(|ui| {
            let (choose, remove) = match art {
                Art::Picture => (text(p, "art-picture"), text(p, "art-no-picture")),
                Art::Bezel => (text(p, "art-bezel"), text(p, "art-no-bezel")),
            };
            let shown = art_texture(p, ui, hash, art);
            // The picture is already at the top of a wide page.
            if let Some(texture) = shown.as_ref().filter(|_| !wide || art == Art::Bezel) {
                ui.add(egui::Image::new(texture).max_height(96.0));
            }
            if p.alone {
                return;
            }
            if press(ui, choose).clicked() {
                p.go(Some(Page::Browse(Purpose::Art(*hash, art))));
            }
            if shown.is_some() && press(ui, remove).clicked() {
                change_art(p, hash, art, None);
            }
        });
    }
    if !p.alone {
        collect(p, ui, hash);
    }
    for place in files {
        path(ui, Path::new(&place.text()));
    }
    if !new {
        played(p, ui, hash);
    }
    // Choosing a picture must not lose what was written.
    let chooses = matches!(&p.page, Some(Page::Browse(Purpose::Art(..))));
    if chooses || p.page == Some(Page::Sheet(*hash)) {
        p.menu.sheet = Some((*hash, fields));
    }
}

/// What the player writes about a game, and what can be done with it.
fn sheet_main(p: &mut Program, ui: &mut Ui, hash: &Hash, fields: &mut [String; 3], focus: bool) {
    let new = p.library.find(hash).is_none_or(|game| game.sheet.last == 0);
    egui::Grid::new("sheet").num_columns(2).show(ui, |ui| {
        let labels = [text(p, "name"), text(p, "year"), text(p, "genre")];
        for (label, field) in labels.into_iter().zip(fields.iter_mut()) {
            ui.label(&label);
            text_field(
                ui,
                egui::TextEdit::singleline(field).char_limit(100),
                &label,
            );
            ui.end_row();
        }
    });
    let named = !fields[0].trim().is_empty();
    if !named {
        warning(ui, text(p, "name-needed"));
    }
    ui.horizontal_wrapped(|ui| {
        let start = Press::new(text(p, "play")).icon(Icon::Play).validate();
        let start = ui.add_enabled(named, start);
        if focus {
            start.request_focus();
        }
        let start = start.clicked();
        let keep = !new
            && ui
                .add_enabled(named, Press::new(text(p, "keep")).icon(Icon::Disk))
                .clicked();
        if start || keep {
            let [name, year, genre] = fields.clone().map(|field| field.trim().to_owned());
            let change = p.library.change(hash, |file| {
                (file.sheet.name, file.sheet.year, file.sheet.genre) = (name, year, genre);
            });
            if let Err(error) = change {
                p.say_error(&error);
            }
            if start {
                if let Err(error) = p.play(hash) {
                    p.say_error(&error);
                }
            } else {
                back(p);
            }
        }
        if !new && press(ui, Press::new(text(p, "notes")).icon(Icon::Pencil)).clicked() {
            p.go(Some(Page::Notes(*hash)));
        }
        if !p.alone && p.shortcuts.is_some() && press(ui, text(p, "shortcut")).clicked() {
            p.make_shortcut(hash);
        }
        if !p.alone && press(ui, text(p, "remove-game")).clicked() {
            p.library.remove(hash);
            if let Err(error) = p.library.save() {
                p.say_error(&error);
            }
            p.go(Some(Page::Library));
        }
    });
}

fn notes(p: &mut Program, ui: &mut Ui, hash: &Hash) {
    let focus = std::mem::take(&mut p.menu.focus);
    title(p, ui, &text(p, "notes"));
    let Some(game) = p.library.find(hash) else {
        return;
    };
    let (known, mut notes) = p
        .menu
        .notes
        .take()
        .unwrap_or((*hash, game.sheet.notes.clone()));
    let field = egui::TextEdit::multiline(&mut notes)
        .hint_text(text(p, "notes-hint"))
        .char_limit(NOTES)
        .desired_width(f32::INFINITY)
        .desired_rows(20);
    scrolled(ui, |ui| {
        let field = text_field(ui, field, &text(p, "notes"));
        if focus {
            field.request_focus();
        }
    });
    // `back` can have closed the page, and kept them.
    if p.page == Some(Page::Notes(*hash)) {
        p.menu.notes = Some((known, notes));
    }
}

/// The collections that this game is in, or can join.
fn collect(p: &mut Program, ui: &mut Ui, hash: &Hash) {
    let game = p.library.find(hash);
    let own = game.map_or(Vec::new(), |game| game.sheet.collections.clone());
    let mut change = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(text(p, "collections"));
        for name in p.library.collections() {
            let inside = own.contains(&name);
            if press(ui, Press::new(&name).chosen(inside)).clicked() {
                change = Some((name, !inside));
            }
        }
        let field = egui::TextEdit::singleline(&mut p.menu.collection)
            .hint_text(p.texts.get("collection-new"))
            .char_limit(40)
            .desired_width(215.0);
        text_field(ui, field, &p.texts.get("collection-new"));
        if press(ui, text(p, "collection-add")).clicked() {
            change = Some((std::mem::take(&mut p.menu.collection), true));
        }
    });
    if let Some((name, inside)) = change
        && let Err(error) = p.library.collect(hash, &name, inside)
    {
        p.say_error(&error);
    }
}

/// A picture of a sheet, ready to be drawn.
pub fn art_texture(p: &mut Program, ui: &Ui, hash: &Hash, art: Art) -> Option<TextureHandle> {
    let same = |(other, kind, _): &&(Hash, Art, _)| (other, *kind) == (hash, art);
    if let Some((_, _, texture)) = p.menu.arts.iter().find(same) {
        return texture.clone();
    }
    let picture = p.library.art(hash, art);
    let texture = texture(ui, picture);
    p.menu.arts.push((*hash, art, texture.clone()));
    texture
}

fn texture(ui: &Ui, picture: Option<Picture>) -> Option<TextureHandle> {
    let largest = ui.ctx().input(|input| input.max_texture_side);
    let picture = picture.filter(|picture| picture.width.max(picture.height) <= largest)?;
    let size = [picture.width, picture.height];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &picture.pixels);
    let linear = egui::TextureOptions::LINEAR;
    Some(ui.ctx().load_texture("art", image, linear))
}

/// The picture of a game in the library.
fn cover(p: &mut Program, ui: &Ui, hash: &Hash) -> Option<TextureHandle> {
    let known = p.menu.covers.iter().find(|(other, _)| other == hash);
    if let Some((_, texture)) = known {
        return texture.clone();
    }
    // Twice as large as it is shown, for a sharp picture with a large text.
    let picture = p.library.art(hash, Art::Picture);
    let texture = texture(
        ui,
        picture.map(|picture| picture.within(2 * TILE.1 as usize)),
    );
    p.menu.covers.push((*hash, texture.clone()));
    texture
}

/// What the player did with a game: its time, its saves, its screenshots and its settings.
fn played(p: &mut Program, ui: &mut Ui, hash: &Hash) {
    let Some(game) = p.library.find(hash) else {
        return;
    };
    let sheet = game.sheet.clone();
    let kept = p.menu.kept.take().filter(|kept| kept.hash == *hash);
    let kept = kept.unwrap_or_else(|| {
        let photos = p
            .files_of("screenshots", &sheet.name)
            .into_iter()
            .take(PHOTOS)
            .map(|path| {
                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                let small = cartshard_files::read(&path.with_extension("original.png"), 1 << 20);
                let small = small.ok().and_then(|bytes| png::read(&bytes).ok());
                (name.into_owned(), texture(ui, small))
            });
        Kept {
            hash: *hash,
            saves: p.saves_of(hash),
            photos: photos.collect(),
            settings: p.library.own_settings(hash),
        }
    });
    rule(ui);
    let minutes = (sheet.played / 60).to_string();
    let time = p.texts.with("play-time", "minutes", &minutes);
    ui.label(format!("{} · {}", time, date(sheet.last)));
    ui.label(match sheet.status {
        Status::Unknown => text(p, "compatibility-unknown"),
        Status::Works => text(p, "compatibility-works"),
        Status::Stops => text(p, "compatibility-stops"),
    });
    let mut forget = false;
    if kept.settings > 0 {
        ui.horizontal_wrapped(|ui| {
            let count = kept.settings.to_string();
            ui.label(p.texts.with("own-settings", "count", &count));
            forget = press(ui, text(p, "own-settings-forget")).clicked();
        });
    }
    let mut load = None;
    if !kept.saves.is_empty() {
        section(ui, text(p, "slots"));
        ui.horizontal_wrapped(|ui| {
            for (slot, saved) in &kept.saves {
                ui.push_id(format!("{slot:?}"), |ui| {
                    ui.vertical(|ui| {
                        ui.label(p.slot_name(*slot));
                        picture(p, ui, *slot, saved, 1.0);
                        ui.weak(date(saved.time));
                        if press(ui, text(p, "do-load")).clicked() {
                            load = Some(*slot);
                        }
                    });
                });
            }
        });
    }
    if !kept.photos.is_empty() {
        section(ui, text(p, "photos"));
        ui.horizontal_wrapped(|ui| {
            for (name, texture) in &kept.photos {
                ui.vertical(|ui| {
                    if let Some(texture) = texture {
                        ui.add(egui::Image::new(texture).max_width(160.0));
                    }
                    ui.weak(name);
                });
            }
        });
        path(ui, &p.folders.data.join("screenshots"));
    }
    if forget {
        p.forget_settings_of(hash);
    } else {
        p.menu.kept = Some(kept);
    }
    if let Some(slot) = load {
        match p.play(hash) {
            Ok(()) => {
                p.load(slot);
                p.go(None);
            }
            Err(error) => p.say_error(&error),
        }
    }
}

fn change_art(p: &mut Program, hash: &Hash, art: Art, file: Option<&Path>) {
    if let Err(error) = p.library.set_art(hash, art, file) {
        p.say_error(&error);
    }
    p.menu.forget_arts();
}

fn resume(p: &mut Program, ui: &mut Ui) {
    let name = p.playing.as_ref().map(|playing| playing.name.clone());
    heading(ui, &name.unwrap_or_default());
    if let Some(saved) = p.saved(Slot::Resume) {
        ui.weak(date(saved.time));
        let room = ui.available_width().min(ui.available_height() - 130.0);
        let scale = if room < 340.0 { 1.0 } else { 2.0 };
        picture(p, ui, Slot::Resume, &saved, scale);
    }
    ui.add_space(4.0);
    let size = [COLUMN.min(ui.available_width()), 0.0];
    ui.allocate_ui(size.into(), |ui| resume_choices(p, ui));
}

fn resume_choices(p: &mut Program, ui: &mut Ui) {
    if button(
        p,
        ui,
        Press::new(text(p, "resume-game")).icon(Icon::Play).row(),
    ) {
        p.resume();
    }
    if button(
        p,
        ui,
        Press::new(text(p, "start-again")).icon(Icon::Restart).row(),
    ) {
        p.go(None);
    }
}

fn pause_page(p: &mut Program, ui: &mut Ui) {
    let Some(playing) = &p.playing else {
        return p.go(Some(Page::Library));
    };
    let native = playing.session.console().native_share();
    let (name, hash) = (playing.name.clone(), playing.hash);
    heading(ui, &name);
    ui.add_space(2.0);
    if entry(p, ui, Icon::Play, text(p, "continue")) {
        p.go(None);
    }
    if entry(p, ui, Icon::Disk, text(p, "slots")) {
        p.go(Some(Page::Slots));
    }
    if entry(p, ui, Icon::Undo, text(p, "do-undo")) {
        p.undo();
    }
    if entry(p, ui, Icon::Restart, text(p, "do-restart")) {
        p.restart();
    }
    rule(ui);
    if entry(p, ui, Icon::Sliders, text(p, "settings")) {
        p.go(Some(Page::Settings(settings::Page::Picture)));
    }
    if entry(p, ui, Icon::Sheet, text(p, "sheet")) {
        p.go(Some(Page::Sheet(hash)));
    }
    if entry(p, ui, Icon::Pencil, text(p, "notes")) {
        p.go(Some(Page::Notes(hash)));
    }
    if entry(p, ui, Icon::Bolt, text(p, "cheats")) {
        p.go(Some(Page::Cheats));
    }
    rule(ui);
    if entry(p, ui, Icon::Camera, text(p, "do-screenshot")) {
        p.command(Command::Screenshot);
    }
    if entry(p, ui, Icon::Film, text(p, "replays")) {
        p.go(Some(Page::Replays));
    }
    if !p.alone && entry(p, ui, Icon::Export, text(p, "export")) {
        p.go(Some(Page::Export));
    }
    rule(ui);
    if entry(p, ui, Icon::Exit, text(p, "leave-game")) {
        p.leave();
    }
    ui.weak(p.texts.with("native-share", "share", &percent(native)));
}

fn entry(p: &mut Program, ui: &mut Ui, icon: Icon, label: String) -> bool {
    button(p, ui, Press::new(label).icon(icon).row())
}

fn replays(p: &mut Program, ui: &mut Ui) {
    title(p, ui, &text(p, "replays"));
    let Some(playing) = &p.playing else {
        return p.go(Some(Page::Library));
    };
    let name = playing.name.clone();
    if playing.session.film().is_none() {
        if press(ui, text(p, "replay-record")).clicked() {
            p.record();
            p.go(None);
        }
        lines(ui, &text(p, "replay-help"), true);
    } else {
        let stop = match playing.session.film() {
            Some(FilmState::Playing(..)) => text(p, "replay-end"),
            _ => text(p, "replay-stop"),
        };
        if press(ui, stop).clicked() {
            p.end_film();
            p.menu.films = None;
        }
    }
    rule(ui);
    let films = p.menu.films.take().unwrap_or_else(|| {
        let files = p.files_of("replays", &name).into_iter().take(FILMS);
        let facts = files.map(|file| {
            let facts = match read_replay(&file) {
                Ok(replay) if replay.has_kept() => {
                    format!(
                        "{} · {}",
                        p.length(replay.inputs.len()),
                        text(p, "replay-cheat")
                    )
                }
                Ok(replay) => p.length(replay.inputs.len()),
                Err(error) => error.to_string(),
            };
            (file, facts)
        });
        facts.collect()
    });
    scrolled(ui, |ui| {
        for (file, facts) in &films {
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            ui.push_id(file, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if press(ui, text(p, "play")).clicked() {
                        p.play_film(file);
                    }
                    ui.label(name);
                    ui.weak(facts);
                });
            });
        }
        lines(ui, &text(p, "replay-folder"), true);
        path(ui, &p.folders.data.join("replays"));
    });
    if p.page == Some(Page::Replays) {
        p.menu.films = Some(films);
    }
}

/// Where a cheat writes, and what: `0032 = 66 ($42)`.
fn effect(cheat: &Cheat) -> String {
    let (address, value) = (cheat.address, cheat.value);
    format!("{address:04X} = {value} (${value:02X})")
}

fn cheats(p: &mut Program, ui: &mut Ui) {
    title(p, ui, &text(p, "cheats"));
    scrolled(ui, |ui| {
        own_cheats(p, ui);
        rule(ui);
        finder(p, ui);
    });
}

fn own_cheats(p: &mut Program, ui: &mut Ui) {
    let Some(playing) = &p.playing else {
        return;
    };
    let list = playing.cheats.list.clone();
    p.menu.shared.resize(list.len(), true);
    if list.is_empty() {
        lines(ui, &text(p, "cheats-none"), true);
    }
    for (index, cheat) in list.iter().enumerate() {
        ui.push_id(index, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut on = cheat.on;
                if check(ui, &mut on, &cheat.name).changed() {
                    p.turn_cheat(index, on);
                }
                ui.weak(effect(cheat));
                if cheat.imported {
                    ui.weak(text(p, "cheat-imported"));
                }
                check(ui, &mut p.menu.shared[index], &p.texts.get("cheat-share"));
                if press(ui, text(p, "delete")).clicked() {
                    p.remove_cheat(index);
                    p.menu.shared.remove(index);
                }
            });
        });
        // The list is another one now.
        if p.menu.shared.len() != list.len() {
            return;
        }
    }
    ui.horizontal_wrapped(|ui| {
        if press(ui, text(p, "cheats-import")).clicked() {
            p.go(Some(Page::Browse(Purpose::Cheats)));
        }
        let some = p.menu.shared.contains(&true);
        let export = Press::new(text(p, "cheats-export"));
        if ui.add_enabled(some, export).clicked() {
            match p.export_cheats(&p.menu.shared) {
                Ok(file) => {
                    let path = file.display().to_string();
                    p.say(p.texts.with("exported", "path", &path));
                }
                Err(error) => p.say_error(&error),
            }
        }
    });
}

/// More places than this are not worth trying one by one.
const FEW: usize = 24;

fn finder(p: &mut Program, ui: &mut Ui) {
    section(ui, text(p, "finder"));
    lines(ui, &text(p, "finder-help"), true);
    let Some(playing) = &mut p.playing else {
        return;
    };
    let places = playing
        .search
        .as_ref()
        .map(|search| search.places().collect::<Vec<_>>());
    let ram = playing.session.ram().to_vec();
    let Some(places) = places else {
        if press(ui, text(p, "finder-start")).clicked() {
            p.search_again();
        }
        return;
    };
    ui.label(
        p.texts
            .with("finder-left", "count", &places.len().to_string()),
    );
    ui.horizontal_wrapped(|ui| {
        for (label, change) in [
            (text(p, "finder-lower"), Change::Lower),
            (text(p, "finder-higher"), Change::Higher),
            (text(p, "finder-same"), Change::Same),
            (text(p, "finder-changed"), Change::Changed),
        ] {
            if press(ui, label).clicked() {
                p.answer(change);
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let label = text(p, "cheat-value");
        let field = egui::TextEdit::singleline(&mut p.menu.number).char_limit(5);
        text_field(ui, field.desired_width(60.0), &label);
        let number = p.menu.number.trim().parse().ok();
        let exact = Press::new(text(p, "finder-exact"));
        if ui.add_enabled(number.is_some(), exact).clicked()
            && let Some(number) = number
        {
            p.answer(Change::Exactly(number));
        }
    });
    if press(ui, text(p, "finder-again")).clicked() {
        p.search_again();
    }
    if places.len() <= FEW {
        for (address, format) in places {
            let now = format.read(&ram, address).unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.monospace(format!("{address:04X} = {now}"));
                ui.push_id(address, |ui| {
                    if press(ui, text(p, "finder-use")).clicked() {
                        p.menu.cheat = Some(NewCheat {
                            address,
                            format,
                            name: String::new(),
                            number: now.to_string(),
                        });
                    }
                });
            });
        }
    }
    new_cheat(p, ui);
}

fn new_cheat(p: &mut Program, ui: &mut Ui) {
    let Some(mut cheat) = p.menu.cheat.take() else {
        return;
    };
    rule(ui);
    ui.monospace(format!("{:04X}", cheat.address));
    egui::Grid::new("cheat").num_columns(2).show(ui, |ui| {
        let fields = [
            (text(p, "name"), &mut cheat.name, 100),
            (text(p, "cheat-value"), &mut cheat.number, 5),
        ];
        for (label, field, most) in fields {
            ui.label(&label);
            text_field(
                ui,
                egui::TextEdit::singleline(field).char_limit(most),
                &label,
            );
            ui.end_row();
        }
    });
    let number = cheat.number.trim().parse().ok();
    let number = number.filter(|&number| cheat.format.store(number).is_some());
    let ready = number.is_some() && !cheat.name.trim().is_empty();
    let (mut keep, mut cancel) = (false, false);
    ui.horizontal_wrapped(|ui| {
        let button = Press::new(text(p, "cheat-add"));
        keep = ui.add_enabled(ready, button).clicked();
        cancel = press(ui, Press::new(text(p, "cancel")).cancel()).clicked();
    });
    match number {
        Some(number) if keep => p.add_cheat(&cheat.name, cheat.address, cheat.format, number),
        _ if cancel => {}
        _ => p.menu.cheat = Some(cheat),
    }
}

fn import_cheats(p: &mut Program, ui: &mut Ui) {
    title(p, ui, &text(p, "cheats-import"));
    let top = |p: &mut Program, ui: &mut Ui| {
        lines(ui, &text(p, "cheats-import-help"), true);
        if press(ui, text(p, "cheats-accept")).clicked() {
            p.accept_cheats();
        }
    };
    below(p, ui, LOW, top, |p, ui| {
        for cheat in &p.menu.import {
            ui.horizontal_wrapped(|ui| {
                ui.label(&cheat.name);
                ui.weak(effect(cheat));
            });
        }
    });
}

fn export_page(p: &mut Program, ui: &mut Ui) {
    title(p, ui, &text(p, "export"));
    scrolled(ui, |ui| export_content(p, ui));
}

fn export_content(p: &mut Program, ui: &mut Ui) {
    lines(ui, &text(p, "export-help"), true);
    warning(ui, text(p, "export-personal"));
    application(p, ui, false);
    ui.add_space(4.0);
    let (package, playing) = (p.menu.package.clone(), p.playing.as_ref());
    let game = playing.map(|playing| playing.hash);
    let ready = Press::new(text(p, "export-now"))
        .icon(Icon::Export)
        .validate();
    if ui.add_enabled(package.is_some(), ready).clicked()
        && let Some(hash) = game
    {
        p.make_application(&[hash]);
    }
}

/// The system and the folder of an application. `adding` while a game is added to the library.
fn application(p: &mut Program, ui: &mut Ui, adding: bool) {
    let width = (ui.available_width() * 0.3).min(110.0);
    let name = |ui: &mut Ui, name: String| {
        let size = [width, ui.spacing().interact_size.y];
        let place = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(size.into(), place, |ui| {
            ui.set_min_width(width);
            ui.label(name);
        });
    };
    let used = p.menu.package.as_deref().and_then(export::kind);
    let kinds = [
        (export::Kind::Exe, text(p, "package-exe")),
        (export::Kind::AppImage, text(p, "package-appimage")),
    ];
    ui.horizontal_wrapped(|ui| {
        name(ui, text(p, "package"));
        let items = kinds.clone();
        let items = items.map(|(kind, label)| (None, label, used == Some(kind)));
        let Some((kind, _)) = segments(ui, items).and_then(|place| kinds.get(place)) else {
            return;
        };
        if used == Some(*kind) {
            return;
        }
        // Both packages are often in the same folder.
        let other = format!("Cartshard.{}", kind.extension());
        let other = p.menu.package.as_ref().map(|own| own.with_file_name(other));
        match other.filter(|other| export::kind(other) == Some(*kind)) {
            Some(other) => p.menu.package = Some(other),
            None => look_for(p, Purpose::Package(adding)),
        }
    });
    ui.horizontal_wrapped(|ui| {
        name(ui, text(p, "export-folder"));
        let choose = Press::new(text(p, "export-folder-choose")).icon(Icon::Folder);
        if press(ui, choose).clicked() {
            look_for(p, Purpose::Exports(adding));
        }
        if p.settings.general.exports.is_some() && reset(p, ui) {
            p.settings.general.exports = None;
        }
    });
    path(ui, &p.exports_folder());
}

/// Looks for something that an application needs. The folder of the games is kept for later.
fn look_for(p: &mut Program, purpose: Purpose) {
    p.menu.games = p.menu.folder.clone();
    p.go(Some(Page::Browse(purpose)));
}

/// The page that asked for a package or a folder.
fn application_page(p: &mut Program, adding: bool) -> Page {
    p.menu.folder = p.menu.games.take();
    if adding {
        Page::Browse(Purpose::Games)
    } else {
        Page::Export
    }
}

/// The picture of a saved moment.
fn picture(p: &mut Program, ui: &mut Ui, slot: Slot, saved: &SavedState, scale: f32) {
    let info = p.info();
    if saved.pixels.len() != info.width * info.height {
        return;
    }
    let colours = p.theme(Part::Picture).colours;
    let pictures = &mut p.menu.pictures;
    let known = pictures
        .iter()
        .find(|(other, time, _)| (*other, *time) == (slot, saved.time));
    let texture = if let Some((_, _, texture)) = known {
        texture.clone()
    } else {
        let pixels = saved.pixels.iter().map(|&shade| {
            let [r, g, b] = colours[usize::from(shade & 3)];
            Color32::from_rgb(r, g, b)
        });
        let image = egui::ColorImage::new([info.width, info.height], pixels.collect());
        let texture = ui
            .ctx()
            .load_texture("saved", image, egui::TextureOptions::NEAREST);
        pictures.push((slot, saved.time, texture.clone()));
        texture
    };
    let size = egui::Vec2::new(info.width as f32, info.height as f32) * scale;
    ui.image((texture.id(), size));
}

fn slots(p: &mut Program, ui: &mut Ui) {
    title(p, ui, &text(p, "slots"));
    scrolled(ui, |ui| {
        let columns = ((ui.available_width() + 8.0) / (SLOT.0 + 38.0)).max(1.0) as usize;
        egui::Grid::new("slots").show(ui, |ui| {
            for (place, slot) in Slot::all().enumerate() {
                if place > 0 && place.is_multiple_of(columns) {
                    ui.end_row();
                }
                ui.push_id(format!("{slot:?}"), |ui| {
                    panel(ui, |ui| ui.vertical(|ui| one_slot(p, ui, slot)));
                });
            }
        });
    });
}

fn one_slot(p: &mut Program, ui: &mut Ui, slot: Slot) {
    ui.set_min_size(SLOT.into());
    ui.set_max_width(SLOT.0);
    ui.label(RichText::new(p.slot_name(slot)).font(display(20.0)));
    let saved = p.saved(slot);
    let user = matches!(slot, Slot::User(_));
    match &saved {
        Some(saved) => {
            picture(p, ui, slot, saved, 1.0);
            ui.weak(date(saved.time));
        }
        None => {
            let info = p.info();
            let size = egui::Vec2::new(info.width as f32, info.height as f32);
            let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            ui.painter().rect_filled(area, 8, colours(ui).strip);
            ui.weak(text(p, "empty-slot"));
        }
    }
    let locked = saved.as_ref().is_some_and(|saved| saved.locked);
    ui.horizontal_wrapped(|ui| {
        if user
            && ui
                .add_enabled(!locked, Press::new(text(p, "do-save")))
                .clicked()
        {
            p.save(slot);
        }
        if saved.is_some() && press(ui, text(p, "do-load")).clicked() {
            p.load(slot);
            p.go(None);
        }
        if user && saved.is_some() {
            let mut lock = locked;
            if check(ui, &mut lock, &text(p, "lock")).changed()
                && let Some(playing) = &mut p.playing
                && let Err(error) = playing.session.set_locked(slot, lock)
            {
                p.say_error(&error);
            }
        }
    });
}

/// The level that the settings pages change now.
fn layer(p: &mut Program) -> &mut Layer {
    if p.menu.for_game && p.playing.is_some() {
        &mut p.settings.game
    } else {
        &mut p.settings.general
    }
}

fn settings_page(p: &mut Program, ui: &mut Ui, page: settings::Page) {
    let before = p.menu.about.take();
    let room = ui.available_size();
    let side = room.x >= SIDE_ROOM.0 && room.y >= SIDE_ROOM.1;
    // The page that is open is selected first, and not the button that leaves.
    let focus = side && std::mem::take(&mut p.menu.focus);
    title(p, ui, &text(p, "settings"));
    if side {
        let list = egui::Panel::left("pages")
            .resizable(false)
            .show_separator_line(false)
            .exact_size(SIDE + 20.0)
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                right: 20,
                ..egui::Margin::ZERO
            }))
            .show(ui, |ui| {
                for (other, icon, label) in settings_pages(p) {
                    let tab = Press::new(label).icon(icon).row();
                    let tab = press(ui, tab.chosen(page == other));
                    if focus && page == other {
                        tab.request_focus();
                    }
                    if tab.clicked() {
                        p.go(Some(Page::Settings(other)));
                    }
                }
            });
        focus::side(ui, list.response.rect);
    }
    below(
        p,
        ui,
        LOW,
        |p, ui| {
            if !side {
                let pages = settings_pages(p);
                let items = pages.clone();
                let items = items.map(|(other, icon, label)| (Some(icon), label, page == other));
                if let Some(place) = segments(ui, items) {
                    p.go(Some(Page::Settings(pages[place].0)));
                }
            }
            level(p, ui);
            profile(p, ui);
        },
        |p, ui| settings_content(p, ui, page),
    );
    if p.menu.about != before {
        ui.ctx().request_repaint();
    }
}

fn settings_pages(p: &Program) -> [(settings::Page, Icon, String); 7] {
    [
        (settings::Page::Game, Icon::Cartridge, text(p, "page-game")),
        (
            settings::Page::Picture,
            Icon::Screen,
            text(p, "page-picture"),
        ),
        (
            settings::Page::Filters,
            Icon::Filters,
            text(p, "page-filters"),
        ),
        (settings::Page::Sound, Icon::Sound, text(p, "page-sound")),
        (
            settings::Page::Controls,
            Icon::Pad,
            text(p, "page-controls"),
        ),
        (settings::Page::Access, Icon::Person, text(p, "page-access")),
        (settings::Page::Program, Icon::Info, text(p, "page-program")),
    ]
}

fn settings_content(p: &mut Program, ui: &mut Ui, page: settings::Page) {
    match page {
        settings::Page::Picture => {
            if p.menu.warn {
                flash_warning(p, ui);
            }
            for part in Part::ALL {
                if press(ui, part_label(p, part)).clicked() {
                    p.go(Some(Page::Themes(part)));
                }
            }
            rule(ui);
        }
        settings::Page::Controls => {
            if press(ui, text(p, "assign")).clicked() {
                p.go(Some(Page::Controls(KEYBOARD.into())));
            }
            rule(ui);
        }
        settings::Page::Filters if RETROARCH => {
            retroarch(p, ui);
            rule(ui);
        }
        _ => {}
    }
    let here = |opt: &&Opt| opt.spec().page == page && opt.works_here();
    let options = Opt::ALL.iter().copied().filter(|opt| here(&opt));
    for opt in options {
        option(p, ui, opt);
        rule(ui);
    }
    if page == settings::Page::Program && !p.alone {
        bios(p, ui);
        rule(ui);
    }
    ui.horizontal_wrapped(|ui| {
        if press(ui, text(p, "reset-page")).clicked() {
            layer(p).reset(page);
            applied(p);
        }
        if press(ui, text(p, "reset-all")).clicked() {
            let layer = layer(p);
            // Otherwise the saves would seem lost.
            let (saves, exports) = (layer.saves.take(), layer.exports.take());
            *layer = Layer {
                saves,
                exports,
                ..Layer::default()
            };
            let layouts = if p.menu.for_game {
                &mut p.controls.game
            } else {
                &mut p.controls.general
            };
            *layouts = Layouts::default();
            applied(p);
        }
    });
    if page == settings::Page::Filters {
        rule(ui);
        presets(p, ui);
    }
}

/// A filter made for another program, instead of those of the page.
fn retroarch(p: &mut Program, ui: &mut Ui) {
    let used = p.settings.retroarch().map(Path::new);
    let used = used.map(|path| path.file_name().unwrap_or_default().to_string_lossy());
    let used = used.map(|name| p.texts.with("retroarch-used", "name", &name));
    ui.horizontal_wrapped(|ui| {
        if press(ui, text(p, "retroarch-choose")).clicked() {
            p.go(Some(Page::Browse(Purpose::Retroarch)));
        }
        if used.is_some() && press(ui, text(p, "retroarch-none")).clicked() {
            layer(p).retroarch = None;
            // A game can refuse the one of all games.
            if p.menu.for_game && p.playing.is_some() && p.settings.retroarch().is_some() {
                p.settings.game.retroarch = Some(String::new());
            }
        }
    });
    if let Some(used) = used {
        ui.label(used);
    }
    lines(ui, &text(p, "retroarch-help"), true);
}

/// The looks that the user kept.
fn presets(p: &mut Program, ui: &mut Ui) {
    section(ui, text(p, "presets"));
    ui.horizontal_wrapped(|ui| {
        let hint = text(p, "name");
        let field = egui::TextEdit::singleline(&mut p.menu.preset)
            .hint_text(&hint)
            .char_limit(60)
            .desired_width(160.0);
        text_field(ui, field, &hint);
        if press(ui, text(p, "preset-save")).clicked() {
            match p.presets.save(&p.menu.preset, &p.settings, &p.themes) {
                Ok(()) => p.menu.preset.clear(),
                Err(error) => p.say_error(&error),
            }
        }
    });
    for preset in p.presets.list.clone() {
        ui.push_id(&preset.name, |ui| {
            ui.horizontal_wrapped(|ui| {
                if press(ui, &preset.name).clicked() {
                    let layer = if p.menu.for_game && p.playing.is_some() {
                        &mut p.settings.game
                    } else {
                        &mut p.settings.general
                    };
                    if let Err(error) = preset.apply(layer, &mut p.themes) {
                        p.say_error(&error);
                    }
                }
                if press(ui, text(p, "delete")).clicked()
                    && let Err(error) = p.presets.delete(&preset.name)
                {
                    p.say_error(&error);
                }
            });
        });
    }
    lines(ui, &text(p, "share-presets"), true);
    path(ui, p.presets.folder());
}

/// After a reset, any option can be different.
fn applied(p: &mut Program) {
    for &opt in Opt::ALL {
        p.applied(opt);
    }
}

/// For all games, or for the one being played?
fn level(p: &mut Program, ui: &mut Ui) {
    if let Some(playing) = &p.playing
        && !p.alone
    {
        let one = p.texts.with("for-this-game", "name", &playing.name);
        let own = p.menu.for_game;
        let items = [(None, text(p, "for-all-games"), !own), (None, one, own)];
        if let Some(place) = segments(ui, items) {
            p.menu.for_game = place == 1;
        }
    }
}

/// One choice for the picture and the sound. Each can still be changed alone, on its page.
fn profile(p: &mut Program, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.label(text(p, "profile"));
        let profiles = [
            (Profile::Lcd, text(p, "profile-lcd")),
            (Profile::Hd, text(p, "profile-hd")),
        ];
        let items = profiles.clone().map(|(profile, label)| {
            let mut modes = profile.modes().into_iter();
            let chosen = modes.all(|(opt, value)| shown(p, opt) == value);
            (None, label, chosen)
        });
        let custom = items.iter().all(|(_, _, chosen)| !chosen);
        if let Some(place) = segments(ui, items) {
            for (opt, value) in profiles[place].0.modes() {
                layer(p).set(opt, value);
                p.applied(opt);
            }
        }
        if custom {
            ui.weak(text(p, "profile-custom"));
        }
    });
}

/// The value of the level that is changed now: a game shows what it really uses.
fn shown(p: &Program, opt: Opt) -> i32 {
    if p.menu.for_game && p.playing.is_some() {
        p.settings.get(opt)
    } else {
        let general = &p.settings.general.options;
        *general.get(&opt).unwrap_or(&opt.spec().default)
    }
}

/// Tells a screen reader what the text next to an entry says. Without it, the entry has no name.
fn named(entry: egui::Response, name: &str) -> egui::Response {
    let context = entry.ctx.clone();
    context.accesskit_node_builder(entry.id, |node| node.set_label(name));
    entry
}

/// A field to write in, with the outline of the selected entry while it is used.
fn text_field(ui: &mut Ui, field: egui::TextEdit, name: &str) -> egui::Response {
    let field = named(ui.add(field), name);
    if field.has_focus() {
        let active = &ui.visuals().widgets.active;
        let (corners, stroke) = (active.corner_radius, active.bg_stroke);
        let painter = ui.painter();
        painter.rect_stroke(field.rect, corners, stroke, egui::StrokeKind::Inside);
    }
    field
}

/// An option on its line, which the page explains when it is selected.
fn option(p: &mut Program, ui: &mut Ui, opt: Opt) {
    let row = ui.scope(|ui| option_line(p, ui, opt)).response.rect;
    let row = row.with_max_x(ui.max_rect().right());
    let focused = ui.memory(|memory| memory.focused());
    let focused = focused.and_then(|id| ui.ctx().read_response(id));
    let focused = focused.is_some_and(|entry| row.contains(entry.rect.center()));
    if ui.rect_contains_pointer(row) || focused && p.menu.about.is_none() {
        p.menu.about = Some(p.texts.get(&format!("{}-help", opt.spec().id)));
    }
}

fn option_line(p: &mut Program, ui: &mut Ui, opt: Opt) {
    let spec = opt.spec();
    let now = shown(p, opt);
    let mut value = now;
    let name = p.texts.get(spec.id);
    let mut forget = false;
    let wide = ui.available_width() >= NARROW;
    let on_line = wide || spec.kind == Kind::Switch;
    let mut control = |ui: &mut Ui, clicked: bool| {
        match spec.kind {
            Kind::Switch => {
                let mut on = (value != 0) != clicked;
                switch(ui, &mut on, &name);
                value = i32::from(on);
            }
            Kind::Number {
                min,
                max,
                step,
                unit,
            } => slider(ui, &mut value, (min, max), step, unit, &name),
            Kind::Choice(names) => {
                let items = names.iter().enumerate().map(|(place, name)| {
                    let label = p.texts.get(&format!("{}-{name}", spec.id));
                    (None, label, value == place as i32)
                });
                if let Some(place) = segments(ui, items) {
                    value = place as i32;
                }
            }
        }
        forget = layer(p).options.contains_key(&opt) && reset(p, ui);
    };
    // Without the focus: the keyboard and the pad already stop at the choice.
    let label = || egui::Label::new(&name).sense(egui::Sense::CLICK);
    if on_line {
        let room = ui.available_width();
        let width = if wide {
            (room * NAME.0).min(NAME.1)
        } else {
            room - 130.0
        };
        ui.horizontal(|ui| {
            let height = ui.spacing().interact_size.y;
            let place = egui::Layout::left_to_right(egui::Align::Center);
            let clicked = ui.allocate_ui_with_layout([width, height].into(), place, |ui| {
                ui.set_min_width(width);
                ui.add(label().wrap()).clicked()
            });
            ui.horizontal_wrapped(|ui| control(ui, clicked.inner));
        });
    } else {
        ui.add(label());
        ui.horizontal_wrapped(|ui| control(ui, false));
    }
    if opt == Opt::Dark && value > now {
        p.menu.warn = true;
    } else if value != now {
        layer(p).set(opt, value);
        p.applied(opt);
    }
    if forget {
        layer(p).options.remove(&opt);
        p.applied(opt);
    }
}

/// Dark pictures flash: they are never turned on without a warning.
fn flash_warning(p: &mut Program, ui: &mut Ui) {
    panel(ui, |ui| {
        lines(ui, &text(p, "dark-warning"), false);
        ui.horizontal_wrapped(|ui| {
            if press(ui, Press::new(text(p, "cancel")).cancel()).clicked() {
                p.menu.warn = false;
            }
            if press(ui, Press::new(text(p, "dark-accept")).validate()).clicked() {
                layer(p).set(Opt::Dark, 1);
                p.menu.warn = false;
            }
        });
    });
}

/// The button that resets one option.
fn reset(p: &Program, ui: &mut Ui) -> bool {
    let button = press(ui, RESET).on_hover_text(text(p, "reset"));
    named(button, &text(p, "reset")).clicked()
}

fn bios(p: &mut Program, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.label("BIOS");
        match p.settings.general.bios.clone() {
            None => ui.weak(text(p, "bios-open")),
            Some(path) => ui.weak(path),
        };
        if press(ui, text(p, "bios-choose")).clicked() {
            p.go(Some(Page::Browse(Purpose::Bios)));
        }
        if p.settings.general.bios.is_some() && reset(p, ui) {
            p.settings.general.bios = None;
        }
    });
    lines(ui, &text(p, "bios-help"), true);
    rule(ui);
    ui.horizontal_wrapped(|ui| {
        if press(ui, text(p, "saves-choose")).clicked() {
            p.go(Some(Page::Browse(Purpose::Saves)));
        }
        if p.settings.general.saves.is_some() && reset(p, ui) {
            p.choose_saves(None);
        }
    });
    let saves = p.saves_folder().display().to_string();
    let saves = p.texts.with("saves-folder", "path", &saves);
    ui.add(egui::Label::new(RichText::new(saves).small().weak()).truncate());
    let data = p.folders.data.display().to_string();
    let data = p.texts.with("data-folder", "path", &data);
    ui.add(egui::Label::new(RichText::new(data).small().weak()).truncate());
    rule(ui);
    ui.horizontal_wrapped(|ui| {
        let ready = p.playing.is_none();
        let make = Press::new(text(p, "backup-make"));
        if ui.add_enabled(ready, make).clicked() {
            match p.back_up() {
                Ok(file) => {
                    let path = file.display().to_string();
                    p.say(p.texts.with("exported", "path", &path));
                }
                Err(error) => p.say_error(&error),
            }
        }
        let restore = Press::new(text(p, "backup-restore"));
        if ui.add_enabled(ready, restore).clicked() {
            p.go(Some(Page::Browse(Purpose::Backup)));
        }
    });
    lines(ui, &text(p, "backup-help"), true);
    rule(ui);
    if press(ui, text(p, "report")).clicked() {
        p.menu.problem = p.report();
        p.go(Some(Page::Problem));
    }
}

fn problem(p: &mut Program, ui: &mut Ui) {
    title(p, ui, &text(p, "report"));
    let report = std::mem::take(&mut p.menu.problem);
    let top = |p: &mut Program, ui: &mut Ui| {
        lines(ui, &text(p, "report-help"), true);
        if button(p, ui, text(p, "report-save")) {
            match p.save_report(&report) {
                Ok(file) => {
                    let path = file.display().to_string();
                    p.say(p.texts.with("exported", "path", &path));
                }
                Err(error) => p.say_error(&error),
            }
        }
    };
    below(p, ui, LOW, top, |_, ui| {
        for line in report.lines() {
            ui.label(line);
        }
    });
    p.menu.problem = report;
}

fn controls(p: &mut Program, ui: &mut Ui, device: &str) {
    title(p, ui, &text(p, "assign"));
    below(
        p,
        ui,
        LOW,
        |p, ui| controls_top(p, ui, device),
        |p, ui| assignments(p, ui, device),
    );
}

fn controls_top(p: &mut Program, ui: &mut Ui, device: &str) {
    ui.horizontal_wrapped(|ui| {
        let mut devices = vec![
            (KEYBOARD.to_owned(), text(p, "keyboard")),
            (ANY_PAD.to_owned(), text(p, "any-pad")),
        ];
        devices.extend(p.menu.pads.iter().map(|name| (name.clone(), name.clone())));
        let items = devices.iter();
        let items = items.map(|(other, label)| (None, label.clone(), device == other));
        if let Some(place) = segments(ui, items) {
            p.go(Some(Page::Controls(devices.swap_remove(place).0)));
        }
    });
    level(p, ui);
    let combine = text(p, "combine");
    check(ui, &mut p.menu.combine, &combine);
    p.controls.for_game = p.menu.for_game && p.playing.is_some();
    ui.horizontal_wrapped(|ui| {
        ui.label(text(p, "layouts"));
        let hands = [
            (ready(device, None), text(p, "layout-usual")),
            (ready(device, Some(Hand::Left)), text(p, "layout-left")),
            (ready(device, Some(Hand::Right)), text(p, "layout-right")),
        ];
        let used = p.controls.layout(device);
        let items = hands.each_ref();
        let items = items.map(|(layout, label)| (None, label.clone(), used == *layout));
        if let Some(place) = segments(ui, items) {
            let [.., (layout, _)] = &hands[..=place] else {
                return;
            };
            p.controls.replace(device, layout.clone());
        }
    });
    lines(ui, &text(p, "press-once-help"), true);
}

fn assignments(p: &mut Program, ui: &mut Ui, device: &str) {
    if let Some((_, action)) = p.menu.waiting.clone() {
        let action = action_name(p, &action);
        warning(ui, p.texts.with("press-now", "action", &action));
    }
    let layout = p.controls.layout(device);
    let info = p.info();
    let buttons = info.buttons.iter().map(|&name| Action::Button(name.into()));
    // The directions have no use for turbo.
    let turbo = info.buttons.iter().skip(4);
    let turbo = turbo.map(|&name| Action::Turbo(name.into()));
    let commands = Command::ALL.iter().map(|&command| Action::Command(command));
    let actions = buttons.chain(turbo).chain(commands);
    if ui.available_width() < WIDE {
        for action in actions {
            ui.horizontal_wrapped(|ui| assignment(p, ui, device, &layout, &action, false));
        }
    } else {
        egui::Grid::new("controls").num_columns(3).show(ui, |ui| {
            for action in actions {
                assignment(p, ui, device, &layout, &action, true);
                ui.end_row();
            }
        });
    }
    if press(ui, text(p, "reset-page")).clicked() {
        let layouts = if p.menu.for_game && p.playing.is_some() {
            &mut p.controls.game
        } else {
            &mut p.controls.general
        };
        layouts.devices.remove(device);
        layouts.once = None;
    }
}

/// What gives an action, and how to change it.
fn assignment(
    p: &mut Program,
    ui: &mut Ui,
    device: &str,
    layout: &Layout,
    action: &Action,
    in_grid: bool,
) {
    let name = action_name(p, action);
    ui.label(&name);
    let keys = |ui: &mut Ui| assigned(p, ui, device, layout, action, &name);
    // A column of a grid has no width of its own, where a line could end.
    if in_grid {
        ui.horizontal(keys);
    } else {
        ui.horizontal_wrapped(keys);
    }
    if action.is_held() {
        let mut once = p.controls.is_once(action);
        let label = text(p, "press-once");
        let name = format!("{name}: {label}");
        if named(check(ui, &mut once, &label), &name).changed() {
            p.controls.set_once(action.clone(), once);
        }
    } else {
        ui.label("");
    }
}

/// The keys of an action, each with a way to remove it, then a way to add one.
fn assigned(
    p: &mut Program,
    ui: &mut Ui,
    device: &str,
    layout: &Layout,
    action: &Action,
    name: &str,
) {
    for (input, actions) in layout {
        if actions.contains(action)
            && press(ui, format!("{} ×", input_name(p, device, *input))).clicked()
        {
            let mut actions = actions.clone();
            actions.retain(|other| other != action);
            p.controls.set(device, *input, actions);
        }
    }
    if named(press(ui, "+"), name).clicked() {
        p.menu.waiting = Some((device.to_owned(), action.clone()));
    }
}

fn action_name(p: &Program, action: &Action) -> String {
    match action {
        Action::Button(name) => name.clone(),
        Action::Turbo(name) => p.texts.with("turbo", "button", name),
        Action::Command(command) => p.texts.get(&format!("do-{}", command.id())),
    }
}

/// As printed on the pad or the keyboard that the player has.
fn input_name(p: &Program, device: &str, input: Input) -> String {
    match input {
        Input::Pad(button) => {
            let pad = if device == ANY_PAD {
                &p.menu.last_pad
            } else {
                device
            };
            names::button(&p.texts, pad, button)
        }
        _ => p.keys.name(&p.texts, input),
    }
}

/// A part of the picture, with the name of its theme.
fn part_label(p: &Program, part: Part) -> String {
    let none = || text(p, "theme-none").to_lowercase();
    let name = p.settings.theme(part).map(str::to_owned);
    match part {
        Part::Picture => p.texts.with("theme", "name", &p.theme(part).name),
        Part::Bottom => {
            let name = name.unwrap_or_else(none);
            p.texts.with("theme-bottom", "name", &name)
        }
        Part::Bar => {
            let name = name.unwrap_or_else(none);
            p.texts.with("theme-bar", "name", &name)
        }
    }
}

fn themes_page(p: &mut Program, ui: &mut Ui, part: Part) {
    title(p, ui, &part_label(p, part));
    level(p, ui);
    if p.menu.draft.is_some() {
        return editor(p, ui, part);
    }
    new_theme(p, ui, part);
    rule(ui);
    let chosen = if part == Part::Picture {
        Some(p.theme(part).name)
    } else {
        let none = p.settings.theme(part).is_none();
        if press(ui, Press::new(text(p, "theme-none")).chosen(none)).clicked() {
            layer(p).themes.insert(part, String::new());
        }
        p.settings.theme(part).map(str::to_owned)
    };
    let own = p.themes.own.clone();
    let included = INCLUDED.iter().map(|(name, _)| p.themes.find(name));
    let list: Vec<Theme> = own.into_iter().chain(included).collect();
    scrolled(ui, |ui| {
        for theme in list {
            ui.push_id(&theme.name, |ui| {
                ui.horizontal_wrapped(|ui| {
                    shades(ui, &theme);
                    let used = chosen.as_ref() == Some(&theme.name);
                    if press(ui, Press::new(&theme.name).chosen(used)).clicked() {
                        layer(p).themes.insert(part, theme.name.clone());
                    }
                    if press(ui, text(p, "copy")).clicked() {
                        let mut copy = theme.clone();
                        copy.name = p.themes.free_name(&theme.name);
                        p.menu.draft = Some(Draft::new(None, copy));
                    }
                    if p.themes.is_own(&theme.name) {
                        if press(ui, text(p, "change")).clicked() {
                            let draft = Draft::new(Some(theme.name.clone()), theme.clone());
                            p.menu.draft = Some(draft);
                        }
                        if press(ui, text(p, "delete")).clicked()
                            && let Err(error) = p.themes.delete(&theme.name)
                        {
                            p.say_error(&error);
                        }
                    }
                });
            });
        }
        lines(ui, &text(p, "share-themes"), true);
        path(ui, p.themes.folder());
    });
}

/// The four colours of a theme, in one pill.
fn shades(ui: &mut Ui, theme: &Theme) {
    let (area, _) = ui.allocate_exact_size([96.0, 28.0].into(), egui::Sense::hover());
    let painter = ui.painter();
    for (place, [r, g, b]) in theme.colours.into_iter().enumerate() {
        let left = area.left() + 24.0 * place as f32;
        let part = egui::Rect::from_min_size([left, area.top()].into(), [24.0, 28.0].into());
        let corners = egui::CornerRadius {
            nw: if place == 0 { 14 } else { 0 },
            sw: if place == 0 { 14 } else { 0 },
            ne: if place == 3 { 14 } else { 0 },
            se: if place == 3 { 14 } else { 0 },
        };
        painter.rect_filled(part, corners, Color32::from_rgb(r, g, b));
    }
    let line = egui::Stroke::new(3.0, colours(ui).line);
    painter.rect_stroke(area, 14, line, egui::StrokeKind::Inside);
}

/// The ways to make a theme without starting from another one.
fn new_theme(p: &mut Program, ui: &mut Ui, part: Part) {
    let name = text(p, "theme-new");
    ui.horizontal_wrapped(|ui| {
        ui.color_edit_button_srgb(&mut p.menu.colour);
        if press(ui, text(p, "theme-one-colour")).clicked() {
            let colours = themes::from_colour(p.menu.colour);
            p.menu.propose(&p.themes, &name, colours);
        }
    });
    ui.horizontal_wrapped(|ui| {
        let label = text(p, "theme-codes");
        let field = egui::TextEdit::singleline(&mut p.menu.codes)
            .hint_text("#FFE9B0 #F0785F")
            .desired_width(210.0);
        text_field(ui, field, &label);
        if press(ui, label).clicked() {
            match themes::from_palette(&themes::read_palette(&p.menu.codes)) {
                Some(colours) => p.menu.propose(&p.themes, &name, colours),
                None => p.say(text(p, "palette-wrong")),
            }
        }
    });
    if press(ui, text(p, "palette-open")).clicked() {
        p.go(Some(Page::Browse(Purpose::Palette(part))));
    }
}

fn editor(p: &mut Program, ui: &mut Ui, part: Part) {
    let Some(mut draft) = p.menu.draft.take() else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        let label = text(p, "name");
        ui.label(&label);
        let field = egui::TextEdit::singleline(&mut draft.theme.name).char_limit(60);
        text_field(ui, field, &label);
    });
    let shades = [
        text(p, "shade-1"),
        text(p, "shade-2"),
        text(p, "shade-3"),
        text(p, "shade-4"),
    ];
    for (place, label) in shades.into_iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            let colour = &mut draft.theme.colours[place];
            if named(ui.color_edit_button_srgb(colour), &label).changed() {
                draft.codes[place] = themes::code(*colour);
            }
            let code = &mut draft.codes[place];
            let field = egui::TextEdit::singleline(code).desired_width(80.0);
            if text_field(ui, field, &label).changed()
                && let Some(new) = themes::read_code(code)
            {
                *colour = new;
            }
            ui.label(label);
        });
    }
    let colours = themes::sorted(draft.theme.colours);
    if themes::close_shades(&colours).is_some() {
        warning(ui, text(p, "close-shades"));
    }
    let mut done = false;
    ui.horizontal_wrapped(|ui| {
        if press(ui, text(p, "keep")).clicked() {
            draft.theme.name = draft.theme.name.trim().to_owned();
            draft.theme.colours = colours;
            match p.themes.save(draft.old.as_deref(), draft.theme.clone()) {
                Ok(()) => {
                    layer(p).themes.insert(part, draft.theme.name.clone());
                    done = true;
                }
                Err(error) => p.say_error(&error),
            }
        }
        done |= press(ui, Press::new(text(p, "cancel")).cancel()).clicked();
    });
    // `back` was pressed when the page is another one.
    if !done && p.page == Some(Page::Themes(part)) {
        p.menu.draft = Some(draft);
    }
}

fn browse(p: &mut Program, ui: &mut Ui, purpose: Purpose) {
    let label = match purpose {
        Purpose::Games => text(p, "add-games"),
        Purpose::Bios => text(p, "bios-choose"),
        Purpose::Saves => text(p, "saves-choose"),
        Purpose::Retroarch => text(p, "retroarch-choose"),
        Purpose::Backup => text(p, "backup-restore"),
        Purpose::Package(_) => text(p, "package-choose"),
        Purpose::Exports(_) => text(p, "export-folder-choose"),
        Purpose::Cheats => text(p, "cheats-import"),
        Purpose::Palette(_) => text(p, "palette-open"),
        Purpose::Art(_, Art::Picture) => text(p, "art-picture"),
        Purpose::Art(_, Art::Bezel) => text(p, "art-bezel"),
    };
    title(p, ui, &label);
    let home = || std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    let folder = p.menu.folder.clone().unwrap_or_else(home);
    path(ui, &folder);
    ui.horizontal_wrapped(|ui| {
        if let Some(parent) = folder.parent()
            && press(ui, Press::new(text(p, "folder-above")).icon(Icon::Up)).clicked()
        {
            p.menu.folder = Some(parent.to_owned());
        }
        if press(ui, Press::new(text(p, "folder-home")).icon(Icon::Home)).clicked() {
            p.menu.folder = None;
        }
        if let Purpose::Exports(adding) = purpose {
            let choose = Press::new(text(p, "folder-use")).icon(Icon::Check);
            if press(ui, choose.validate()).clicked() {
                match folder.to_str() {
                    Some(path) => {
                        p.settings.general.exports = Some(path.to_owned());
                        let page = application_page(p, adding);
                        p.go(Some(page));
                    }
                    None => p.say(text(p, "saves-wrong-name")),
                }
            }
        }
        if purpose == Purpose::Games
            && press(
                ui,
                Press::new(text(p, "add-folder"))
                    .icon(Icon::Plus)
                    .validate(),
            )
            .clicked()
        {
            add(p, &folder);
        }
        if purpose == Purpose::Saves
            && press(
                ui,
                Press::new(text(p, "folder-use"))
                    .icon(Icon::Check)
                    .validate(),
            )
            .clicked()
        {
            p.choose_saves(Some(&folder));
            p.go(Some(Page::Settings(settings::Page::Program)));
        }
    });
    if purpose == Purpose::Games {
        panel(ui, |ui| {
            ui.set_width(ui.available_width());
            let label = text(p, "make");
            check(ui, &mut p.menu.make, &label);
            if p.menu.make {
                lines(ui, &text(p, "make-help"), true);
                application(p, ui, true);
                lines(ui, &text(p, "export-personal"), true);
            }
        });
    }
    if matches!(purpose, Purpose::Package(_)) {
        lines(ui, &text(p, "package-needed"), true);
    }
    rule(ui);
    let (folders, files) = content(&folder);
    scrolled(ui, |ui| {
        for path in folders {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if press(ui, Press::new(format!("{name}/")).icon(Icon::Folder).row()).clicked() {
                p.menu.folder = Some(path);
            }
        }
        for path in files {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if press(ui, Press::new(name).icon(Icon::File).row()).clicked() {
                match purpose {
                    Purpose::Games => {
                        add(p, &path);
                    }
                    Purpose::Cheats => p.import_cheats(&path),
                    // Only a folder can be used.
                    Purpose::Saves | Purpose::Exports(_) => {}
                    Purpose::Backup => {
                        match p.restore(&path) {
                            Ok(before) => {
                                let before = before.display().to_string();
                                p.say(p.texts.with("backup-restored", "path", &before));
                            }
                            Err(error) => p.say_error(&error),
                        }
                        p.go(Some(Page::Settings(settings::Page::Program)));
                    }
                    Purpose::Retroarch => {
                        layer(p).retroarch = path.to_str().map(str::to_owned);
                        p.go(Some(Page::Settings(settings::Page::Filters)));
                    }
                    Purpose::Art(hash, art) => {
                        change_art(p, &hash, art, Some(&path));
                        p.go(Some(Page::Sheet(hash)));
                    }
                    Purpose::Palette(part) => p.import_palette(&path, part),
                    Purpose::Package(adding) => {
                        if export::kind(&path).is_some() {
                            p.menu.package = Some(path);
                            let page = application_page(p, adding);
                            p.go(Some(page));
                        } else {
                            p.say(text(p, "package-wrong"));
                        }
                    }
                    Purpose::Bios => {
                        p.settings.general.bios = path.to_str().map(str::to_owned);
                        p.go(Some(Page::Settings(settings::Page::Program)));
                    }
                }
            }
        }
    });
}

/// The folders and the files of a folder, without the hidden ones.
fn content(folder: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut paths: Vec<PathBuf> = entries
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    paths.into_iter().partition(|path| path.is_dir())
}

/// A day and an hour, in universal time: the standard library does not know the one of the user.
fn date(time: u64) -> String {
    let (days, seconds) = (time / 86_400, time % 86_400);
    // Counted from 1 March of the year 0, so a leap day is always the last of a year.
    let days = days + 719_468;
    let era = days / 146_097;
    let day = days % 146_097;
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year + era * 400 + u64::from(month <= 2);
    let (hour, minute) = (seconds / 3600, seconds / 60 % 60);
    format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_right() {
        assert_eq!(date(0), "1970-01-01 00:00 UTC");
        assert_eq!(date(951_782_400), "2000-02-29 00:00 UTC");
        assert_eq!(date(1_798_416_000 + 3_723), "2026-12-28 01:02 UTC");
        assert_eq!(date(4_107_542_399), "2100-02-28 23:59 UTC");
    }
}
