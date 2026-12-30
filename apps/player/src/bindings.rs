//! What each key and button does.
//!
//! The way of a press: an [`Input`] of a device gives actions through the layout in use, and [`Controls::turn`] makes the buttons
//! of the console from them, once per frame of the machine. A press that ends before the next frame still counts for one frame:
//! without this, a quick tap could be lost.

use std::collections::{BTreeMap, BTreeSet};

use cartshard_core::Buttons;
use cartshard_files::toml::{Table, Value};
use cartshard_present::{Input, Mouse};

/// Name of the keyboard and the mouse, and of the pads that have no layout of their own.
pub const KEYBOARD: &str = "";
pub const ANY_PAD: &str = "pad";

/// What an input can do.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    /// A button of the console, by its name.
    Button(String),
    /// The same, pressed again and again.
    Turbo(String),
    Command(Command),
}

macro_rules! commands {
    ($($name:ident $id:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Command { $($name),* }

        impl Command {
            pub const ALL: &[Self] = &[$(Self::$name),*];

            /// Also the name of the text in the languages.
            pub fn id(self) -> &'static str {
                match self { $(Self::$name => $id),* }
            }
        }
    };
}

commands! {
    Menu "menu";
    Pause "pause";
    Rewind "rewind";
    FastForward "fast-forward";
    FastForwardSwitch "fast-forward-switch";
    SlowMotion "slow-motion";
    NextFrame "next-frame";
    Save "save";
    Load "load";
    NextSlot "next-slot";
    PreviousSlot "previous-slot";
    Undo "undo";
    Restart "restart";
    Screenshot "screenshot";
    FullScreen "full-screen";
    Louder "louder";
    Quieter "quieter";
    Mute "mute";
}

/// The actions of each input of one device. One input can have several.
pub type Layout = BTreeMap<Input, Vec<Action>>;

/// What was changed at one level: for all games, or for one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layouts {
    /// By name of the device.
    pub devices: BTreeMap<String, Layout>,
    /// The actions that stay on from one press to the next, instead of being held.
    pub once: Option<BTreeSet<Action>>,
}

/// The hand that plays alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Left,
    Right,
}

impl Action {
    /// It lasts as long as its key is held.
    pub fn is_held(&self) -> bool {
        match self {
            Self::Command(command) => matches!(command, Command::Rewind | Command::FastForward),
            _ => true,
        }
    }

    fn read(name: &str) -> Self {
        if let Some(button) = name.strip_prefix("turbo ") {
            return Self::Turbo(button.into());
        }
        match Command::ALL.iter().find(|command| command.id() == name) {
            Some(&command) => Self::Command(command),
            // Another console may have this button.
            None => Self::Button(name.into()),
        }
    }

    fn name(&self) -> String {
        match self {
            Self::Button(button) => button.clone(),
            Self::Turbo(button) => format!("turbo {button}"),
            Self::Command(command) => command.id().into(),
        }
    }
}

impl Layouts {
    pub fn from_tables(tables: &[Table]) -> Self {
        let mut layouts = Self::default();
        for table in tables {
            if table.is(&["controls"]) {
                let once = table.get("press-once").map(Value::list);
                layouts.once = once.map(|names| {
                    let names = names.iter().filter_map(Value::text);
                    names.map(Action::read).collect()
                });
            }
            let [section, device] = table.path.as_slice() else {
                continue;
            };
            if section != "controls" {
                continue;
            }
            let device = if device == "keyboard" {
                KEYBOARD
            } else {
                device
            };
            let layout = table.values.iter().filter_map(|(input, actions)| {
                let actions = actions.list().iter().filter_map(Value::text);
                Some((input.parse().ok()?, actions.map(Action::read).collect()))
            });
            layouts.devices.insert(device.into(), layout.collect());
        }
        layouts
    }

    pub fn tables(&self) -> Vec<Table> {
        let table = |(device, layout): (&String, &Layout)| {
            let device = if device == KEYBOARD {
                "keyboard"
            } else {
                device
            };
            let mut table = Table::new(&["controls", device]);
            for (input, actions) in layout {
                let actions = actions.iter().map(|action| Value::Text(action.name()));
                table
                    .values
                    .push((input.to_string(), Value::List(actions.collect())));
            }
            table
        };
        let once = self.once.iter().map(|once| {
            let names = once.iter().map(|action| Value::Text(action.name()));
            let mut table = Table::new(&["controls"]);
            let names = Value::List(names.collect());
            table.values.push(("press-once".into(), names));
            table
        });
        once.chain(self.devices.iter().map(table)).collect()
    }
}

/// The layout of a device before any change, or one that a single hand can reach. The other keys keep what they do.
pub fn ready(device: &str, hand: Option<Hand>) -> Layout {
    const LEFT_KEYS: &[(&str, &str)] = &[
        ("KeyW", "Up"),
        ("KeyS", "Down"),
        ("KeyA", "Left"),
        ("KeyD", "Right"),
        ("Space", "A"),
        ("KeyE", "B"),
        ("KeyQ", "turbo A"),
        ("KeyC", "turbo B"),
        ("KeyR", "Start"),
        ("KeyF", "Select"),
        ("KeyX", "rewind"),
        ("KeyZ", "slow-motion"),
    ];
    const RIGHT_KEYS: &[(&str, &str)] = &[
        ("KeyI", "Up"),
        ("KeyK", "Down"),
        ("KeyJ", "Left"),
        ("KeyL", "Right"),
        ("Space", "A"),
        ("KeyU", "B"),
        ("KeyO", "turbo A"),
        ("KeyM", "turbo B"),
        ("Enter", "Start"),
        ("KeyH", "Select"),
        ("Backspace", "menu"),
        ("Comma", "rewind"),
        ("Period", "fast-forward"),
        ("Semicolon", "slow-motion"),
        ("Quote", "mute"),
    ];
    const LEFT_PAD: &[(&str, &str)] = &[
        ("Pad LT", "A"),
        ("Pad LB", "B"),
        ("Pad View", "Start"),
        ("Pad LeftStick", "Select"),
        ("Pad Up", "menu"),
        ("Pad Down", "rewind"),
        ("Pad Left", "slow-motion"),
        ("Pad Right", "fast-forward"),
    ];
    // Only the left stick is read, so the four buttons move.
    const RIGHT_PAD: &[(&str, &str)] = &[
        ("Pad Y", "Up"),
        ("Pad A", "Down"),
        ("Pad X", "Left"),
        ("Pad B", "Right"),
        ("Pad RT", "A"),
        ("Pad RB", "B"),
        ("Pad RightStick", "Start"),
        ("Pad View", "Select"),
        ("Pad Menu", "menu"),
    ];
    let changes = match (hand, device == KEYBOARD) {
        (None, _) => &[],
        (Some(Hand::Left), true) => LEFT_KEYS,
        (Some(Hand::Right), true) => RIGHT_KEYS,
        (Some(Hand::Left), false) => LEFT_PAD,
        (Some(Hand::Right), false) => RIGHT_PAD,
    };
    let mut layout = usual(device);
    layout.extend(read(changes));
    layout
}

fn read(layout: &[(&str, &str)]) -> Layout {
    let read =
        |(input, action): &(&str, &str)| Some((input.parse().ok()?, vec![Action::read(action)]));
    layout.iter().filter_map(read).collect()
}

fn usual(device: &str) -> Layout {
    const KEYS: &[(&str, &str)] = &[
        ("ArrowUp", "Up"),
        ("ArrowDown", "Down"),
        ("ArrowLeft", "Left"),
        ("ArrowRight", "Right"),
        ("KeyX", "A"),
        ("Space", "A"),
        ("KeyZ", "B"),
        ("KeyS", "turbo A"),
        ("KeyA", "turbo B"),
        ("Enter", "Start"),
        ("ShiftLeft", "Select"),
        ("ShiftRight", "Select"),
        ("Escape", "menu"),
        ("KeyP", "pause"),
        ("Backspace", "rewind"),
        ("Tab", "fast-forward"),
        ("F1", "fast-forward-switch"),
        ("F2", "slow-motion"),
        ("KeyN", "next-frame"),
        ("F5", "save"),
        ("F8", "load"),
        ("F6", "previous-slot"),
        ("F7", "next-slot"),
        ("F9", "undo"),
        ("F11", "full-screen"),
        ("F12", "screenshot"),
        ("Equal", "louder"),
        ("Minus", "quieter"),
        ("KeyM", "mute"),
    ];
    const PAD: &[(&str, &str)] = &[
        ("Pad Up", "Up"),
        ("Pad Down", "Down"),
        ("Pad Left", "Left"),
        ("Pad Right", "Right"),
        ("Pad StickUp", "Up"),
        ("Pad StickDown", "Down"),
        ("Pad StickLeft", "Left"),
        ("Pad StickRight", "Right"),
        ("Pad A", "A"),
        ("Pad B", "B"),
        ("Pad X", "turbo A"),
        ("Pad Y", "turbo B"),
        ("Pad Menu", "Start"),
        ("Pad View", "Select"),
        ("Pad LT", "rewind"),
        ("Pad RT", "fast-forward"),
        ("Pad LB", "slow-motion"),
        ("Pad RB", "menu"),
    ];
    read(if device == KEYBOARD { KEYS } else { PAD })
}

/// A turn of the wheel counts as pressed for this many turns of the machine.
const WHEEL: u32 = 10;

/// Something that is pressed now.
struct Held {
    device: String,
    input: Input,
    /// Turns of the machine since it was pressed.
    age: u32,
    released: bool,
}

/// The layouts in use, and what is pressed now.
#[derive(Default)]
pub struct Controls {
    pub general: Layouts,
    pub game: Layouts,
    /// Changes are for this game, not for all games.
    pub for_game: bool,
    held: Vec<Held>,
    /// The actions that stay on, and since how many turns. The last one was pressed last.
    on: Vec<(Action, u32)>,
}

impl Controls {
    pub fn new(general: Layouts) -> Self {
        Self {
            general,
            ..Self::default()
        }
    }

    /// The layout that a device uses now.
    pub fn layout(&self, device: &str) -> Layout {
        let find = |device: &str| {
            self.game
                .devices
                .get(device)
                .or_else(|| self.general.devices.get(device))
                .cloned()
        };
        find(device)
            .or_else(|| (device != KEYBOARD).then(|| find(ANY_PAD)).flatten())
            .unwrap_or_else(|| usual(device))
    }

    /// Changes what an input does. The rest of the layout stays as it is now.
    pub fn set(&mut self, device: &str, input: Input, actions: Vec<Action>) {
        let mut layout = self.layout(device);
        layout.insert(input, actions);
        self.replace(device, layout);
    }

    /// Replaces the layout of a device.
    pub fn replace(&mut self, device: &str, layout: Layout) {
        self.level().devices.insert(device.into(), layout);
    }

    fn level(&mut self) -> &mut Layouts {
        if self.for_game {
            &mut self.game
        } else {
            &mut self.general
        }
    }

    /// `true` for an action that stays on from one press to the next.
    pub fn is_once(&self, action: &Action) -> bool {
        let once = self.game.once.as_ref().or(self.general.once.as_ref());
        once.is_some_and(|once| once.contains(action))
    }

    pub fn set_once(&mut self, action: Action, once: bool) {
        let known = self.game.once.as_ref().or(self.general.once.as_ref());
        let mut actions = known.cloned().unwrap_or_default();
        self.on.retain(|(other, _)| *other != action);
        if once {
            actions.insert(action);
        } else {
            actions.remove(&action);
        }
        self.level().once = Some(actions);
    }

    /// What an input does as long as it is held.
    fn actions(&self, held: &Held) -> Vec<Action> {
        let layout = self.layout(&held.device).remove(&held.input);
        let mut actions = layout.unwrap_or_default();
        actions.retain(|action| !self.is_once(action));
        actions
    }

    /// Something is pressed: gives the commands to do now.
    pub fn press(&mut self, device: &str, input: Input) -> Vec<Command> {
        let wheel = matches!(input, Input::Mouse(Mouse::WheelUp | Mouse::WheelDown));
        let same = |held: &Held| held.device == device && held.input == input;
        if !wheel && self.held.iter().any(|held| same(held) && !held.released) {
            return Vec::new();
        }
        self.held.retain(|held| !same(held));
        let held = Held {
            device: device.into(),
            input,
            age: 0,
            released: false,
        };
        let actions = self.layout(device).remove(&input).unwrap_or_default();
        for action in &actions {
            if !self.is_once(action) {
                continue;
            }
            let known = self.on.iter().position(|(other, _)| other == action);
            match known {
                Some(place) => drop(self.on.remove(place)),
                None => self.on.push((action.clone(), 0)),
            }
        }
        let commands = actions.into_iter().filter_map(|action| {
            let Action::Command(command) = action else {
                return None;
            };
            Some(command)
        });
        let commands = commands.collect();
        self.held.push(held);
        commands
    }

    pub fn release(&mut self, device: &str, input: Input) {
        for held in &mut self.held {
            if held.device == device && held.input == input {
                held.released = true;
            }
        }
        // It was already seen by the machine.
        self.held.retain(|held| !held.released || held.age == 0);
    }

    pub fn unplugged(&mut self, device: &str) {
        self.held.retain(|held| held.device != device);
        self.on.clear();
    }

    pub fn release_all(&mut self) {
        self.held.clear();
        self.on.clear();
    }

    pub fn holds(&self, command: Command) -> bool {
        let action = Action::Command(command);
        self.on.iter().any(|(other, _)| *other == action)
            || self
                .held
                .iter()
                .any(|held| self.actions(held).contains(&action))
    }

    /// The buttons for the next turn of the machine. The first four names are the directions, in opposite pairs.
    /// `period` is the time from one turbo press to the next, in turns.
    pub fn turn(&mut self, names: &[&str], period: u32, opposites: bool) -> Buttons {
        // Of two opposite directions that stay on, only the last one counts.
        for pair in names.as_chunks::<2>().0.iter().take(2) {
            let is = |action: &Action| matches!(action, Action::Button(name) if pair.contains(&name.as_str()));
            let found = |(action, _): &(Action, u32)| is(action);
            if self.on.iter().filter(|on| found(on)).count() > 1
                && let Some(first) = self.on.iter().position(found)
            {
                self.on.remove(first);
            }
        }
        let held = self.held.iter();
        let mut active: Vec<_> = held
            .flat_map(|held| {
                self.actions(held)
                    .into_iter()
                    .map(|action| (action, held.age))
            })
            .collect();
        active.extend(self.on.iter().cloned());
        let mut buttons = 0u8;
        for (action, age) in active {
            let name = match action {
                Action::Button(name) => name,
                Action::Turbo(name) if age % period < period.div_ceil(2) => name,
                _ => continue,
            };
            if let Some(bit) = names.iter().position(|&other| other == name) {
                buttons |= 1u8.checked_shl(bit as u32).unwrap_or(0);
            }
        }
        for (_, age) in &mut self.on {
            *age = age.wrapping_add(1);
        }
        for held in &mut self.held {
            held.age += 1;
            if matches!(held.input, Input::Mouse(Mouse::WheelUp | Mouse::WheelDown)) {
                held.released = held.age >= WHEEL;
            }
        }
        self.held.retain(|held| !held.released);
        for both in [0b0011, 0b1100] {
            if !opposites && buttons & both == both {
                buttons &= !both;
            }
        }
        Buttons(buttons)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cartshard_files::toml;
    use cartshard_present::Pad;

    fn key(name: &str) -> Input {
        name.parse().unwrap()
    }

    const NAMES: &[&str] = &["Up", "Down", "Left", "Right", "A", "B", "Start", "Select"];
    const A: Buttons = Buttons(1 << 4);
    const B: Buttons = Buttons(1 << 5);
    const NONE: Buttons = Buttons(0);

    fn controls() -> Controls {
        Controls::default()
    }

    fn turn(controls: &mut Controls) -> Buttons {
        controls.turn(NAMES, 5, false)
    }

    #[test]
    fn keys_become_buttons_until_they_are_released() {
        let mut c = controls();
        c.press(KEYBOARD, key("Space"));
        c.press(KEYBOARD, key("Space"));
        c.press(KEYBOARD, key("KeyX"));
        assert_eq!(turn(&mut c), A);
        c.release(KEYBOARD, key("Space"));
        assert_eq!(turn(&mut c), A, "the other key for A is still down");
        c.release(KEYBOARD, key("KeyX"));
        assert_eq!(turn(&mut c), NONE);
    }

    #[test]
    fn a_very_short_press_is_not_lost() {
        let mut c = controls();
        c.press(KEYBOARD, key("KeyX"));
        c.release(KEYBOARD, key("KeyX"));
        assert_eq!(turn(&mut c), A);
        assert_eq!(turn(&mut c), NONE);
    }

    #[test]
    fn opposite_directions_cancel_each_other_unless_allowed() {
        let mut c = controls();
        c.press(KEYBOARD, key("ArrowLeft"));
        c.press("Xbox", Input::Pad(Pad::Right));
        c.press("Xbox", Input::Pad(Pad::StickUp));
        assert_eq!(turn(&mut c), Buttons(0b0001));
        assert_eq!(c.turn(NAMES, 5, true), Buttons(0b1101));
        c.unplugged("Xbox");
        assert_eq!(turn(&mut c), Buttons(0b0100));
    }

    #[test]
    fn turbo_counts_machine_frames_and_starts_at_once() {
        let mut c = controls();
        c.set(KEYBOARD, key("KeyT"), vec![Action::Turbo("A".into())]);
        c.press(KEYBOARD, key("KeyT"));
        // A period of five frames: three pressed, two released.
        let played: Vec<_> = (0..10).map(|_| turn(&mut c) == A).collect();
        assert_eq!(
            played,
            [
                true, true, true, false, false, true, true, true, false, false
            ]
        );
    }

    #[test]
    fn one_key_can_press_two_buttons() {
        let mut c = controls();
        let both = vec![Action::Button("A".into()), Action::Button("B".into())];
        c.set(KEYBOARD, key("KeyC"), both);
        c.press(KEYBOARD, key("KeyC"));
        assert_eq!(turn(&mut c), Buttons(A.0 | B.0));
    }

    #[test]
    fn commands_are_given_once_and_can_be_held() {
        let mut c = controls();
        assert_eq!(c.press(KEYBOARD, key("Backspace")), [Command::Rewind]);
        assert_eq!(c.press(KEYBOARD, key("Backspace")), []);
        assert!(c.holds(Command::Rewind));
        c.release(KEYBOARD, key("Backspace"));
        turn(&mut c);
        assert!(!c.holds(Command::Rewind));
    }

    #[test]
    fn a_turn_of_the_wheel_lasts_a_moment() {
        let mut c = controls();
        let wheel = Input::Mouse(Mouse::WheelUp);
        c.set(KEYBOARD, wheel, vec![Action::Command(Command::Rewind)]);
        c.press(KEYBOARD, wheel);
        let held = (0..60)
            .take_while(|_| {
                turn(&mut c);
                c.holds(Command::Rewind)
            })
            .count();
        assert!((5..20).contains(&held), "{held}");
        assert_eq!(c.press(KEYBOARD, wheel), [Command::Rewind]);
    }

    #[test]
    fn an_action_can_stay_on_from_one_press_to_the_next() {
        let mut c = controls();
        let tap = |c: &mut Controls, name: &str| {
            c.press(KEYBOARD, key(name));
            c.press(KEYBOARD, key(name));
            c.release(KEYBOARD, key(name));
        };
        let button = |name: &str| Action::Button(name.into());
        for action in [
            button("A"),
            button("Left"),
            button("Right"),
            Action::Command(Command::Rewind),
        ] {
            c.set_once(action, true);
        }
        tap(&mut c, "KeyX");
        assert_eq!([turn(&mut c), turn(&mut c), turn(&mut c)], [A; 3]);
        tap(&mut c, "KeyZ");
        assert_eq!(turn(&mut c), Buttons(A.0 | B.0));
        assert_eq!(turn(&mut c), A, "B is still held or released");
        // Another key for the same button ends it.
        tap(&mut c, "Space");
        assert_eq!(turn(&mut c), NONE);

        // To turn around, one press is enough.
        tap(&mut c, "ArrowLeft");
        assert_eq!(turn(&mut c), Buttons(0b0100));
        tap(&mut c, "ArrowRight");
        assert_eq!([turn(&mut c), turn(&mut c)], [Buttons(0b1000); 2]);

        tap(&mut c, "Backspace");
        assert!(c.holds(Command::Rewind));
        tap(&mut c, "Backspace");
        assert!(!c.holds(Command::Rewind));

        // A menu, or a pad without battery: nothing stays pressed.
        tap(&mut c, "KeyX");
        c.release_all();
        assert_eq!(turn(&mut c), NONE);
        tap(&mut c, "KeyX");
        c.unplugged("Xbox");
        assert_eq!(turn(&mut c), NONE);
        c.set_once(button("A"), false);
        tap(&mut c, "KeyX");
        assert_eq!([turn(&mut c), turn(&mut c)], [A, NONE]);
    }

    #[test]
    fn turbo_can_stay_on_too() {
        let mut c = controls();
        c.set_once(Action::Turbo("A".into()), true);
        c.press(KEYBOARD, key("KeyS"));
        c.release(KEYBOARD, key("KeyS"));
        let played: Vec<_> = (0..10).map(|_| turn(&mut c) == A).collect();
        assert_eq!(
            played,
            [
                true, true, true, false, false, true, true, true, false, false
            ]
        );
    }

    #[test]
    fn a_layout_for_one_hand_reaches_everything_on_its_side() {
        const LEFT: &[&str] = &[
            "KeyQ", "KeyW", "KeyE", "KeyR", "KeyA", "KeyS", "KeyD", "KeyF", "KeyZ", "KeyX", "KeyC",
            "Space", "Tab", "Escape",
        ];
        const RIGHT: &[&str] = &[
            "KeyU",
            "KeyI",
            "KeyO",
            "KeyP",
            "KeyH",
            "KeyJ",
            "KeyK",
            "KeyL",
            "KeyM",
            "Comma",
            "Period",
            "Space",
            "Enter",
            "Backspace",
        ];
        const LEFT_PAD: &[&str] = &[
            "Pad StickUp",
            "Pad StickDown",
            "Pad StickLeft",
            "Pad StickRight",
            "Pad Up",
            "Pad Down",
            "Pad Left",
            "Pad Right",
            "Pad LB",
            "Pad LT",
            "Pad View",
            "Pad LeftStick",
        ];
        const RIGHT_PAD: &[&str] = &[
            "Pad A",
            "Pad B",
            "Pad X",
            "Pad Y",
            "Pad RB",
            "Pad RT",
            "Pad Menu",
            "Pad RightStick",
            "Pad View",
        ];
        for (device, hand, inputs) in [
            (KEYBOARD, Hand::Left, LEFT),
            (KEYBOARD, Hand::Right, RIGHT),
            (ANY_PAD, Hand::Left, LEFT_PAD),
            (ANY_PAD, Hand::Right, RIGHT_PAD),
        ] {
            let layout = ready(device, Some(hand));
            let near: Vec<_> = inputs
                .iter()
                .flat_map(|name| layout[&key(name)].clone())
                .collect();
            for name in NAMES {
                assert!(
                    near.contains(&Action::Button((*name).into())),
                    "{device} {hand:?} {name}"
                );
            }
            assert!(
                near.contains(&Action::Command(Command::Menu)),
                "{device} {hand:?}"
            );
        }
        assert_eq!(ready(KEYBOARD, None), controls().layout(KEYBOARD));
    }

    #[test]
    fn a_pad_keeps_its_own_layout_and_the_game_comes_first() {
        let mut c = controls();
        let button = Input::Pad(Pad::X);
        c.general.devices.insert(
            "Xbox".into(),
            Layout::from([(button, vec![Action::Button("B".into())])]),
        );
        c.press("Other", button);
        assert_eq!(turn(&mut c), A, "the usual layout has turbo A on X");
        c.release_all();
        c.press("Xbox", button);
        assert_eq!(turn(&mut c), B);
        c.release_all();
        c.game.devices.insert(
            "Xbox".into(),
            Layout::from([(button, vec![Action::Button("A".into())])]),
        );
        c.press("Xbox", button);
        assert_eq!(turn(&mut c), A);
    }

    #[test]
    fn a_change_starts_from_the_layout_in_use() {
        let mut c = controls();
        c.set("Xbox", Input::Pad(Pad::A), vec![Action::Button("B".into())]);
        assert_eq!(
            c.layout("Xbox").get(&Input::Pad(Pad::B)),
            c.layout("Other").get(&Input::Pad(Pad::B))
        );
        assert!(
            c.game.devices.is_empty(),
            "without a game, the change is for all games"
        );
    }

    #[test]
    fn layouts_are_read_back_from_their_file() {
        let mut layouts = Layouts::default();
        layouts.devices.insert(
            KEYBOARD.into(),
            Layout::from([
                (
                    key("KeyC"),
                    vec![Action::Button("A".into()), Action::Turbo("B".into())],
                ),
                (
                    Input::Mouse(Mouse::Back),
                    vec![Action::Command(Command::Undo)],
                ),
                (key("KeyX"), vec![]),
            ]),
        );
        layouts.devices.insert("Pad \"1\"".into(), Layout::new());
        layouts.once = Some([Action::Turbo("A".into()), Action::Command(Command::Rewind)].into());
        let text = toml::write(&layouts.tables());
        assert!(text.contains("KeyC = [\"A\", \"turbo B\"]\n"), "{text}");
        assert!(
            text.contains("press-once = [\"turbo A\", \"rewind\"]\n"),
            "{text}"
        );
        assert_eq!(Layouts::from_tables(&toml::read(&text).unwrap()), layouts);
    }

    #[test]
    fn unknown_names_in_a_file_are_ignored() {
        let text = "[controls.keyboard]\nKeyC = [\"A\", 3]\nNoKey = [\"A\"]\nKeyD = [\"dance\"]\n[controls]\nx = 1\n";
        let layouts = Layouts::from_tables(&toml::read(text).unwrap());
        let layout = &layouts.devices[KEYBOARD];
        assert_eq!(layout.len(), 2);
        assert_eq!(layout[&key("KeyC")], [Action::Button("A".into())]);
        // Buttons of a console that this version does not know stay in the file.
        assert_eq!(layout[&key("KeyD")], [Action::Button("dance".into())]);
    }
}
