//! The pads of Linux, read from the joystick files of the system. They need no library.
//!
//! `/dev/input/jsN` gives the events, and `/sys/class/input/jsN` says which buttons and axes the pad has. The format is in the
//! documentation of Linux: *Linux Joystick support, The Linux Joystick API*. The numbers of the buttons follow the order of their
//! codes in `input-event-codes.h`, so `buttons` finds their names from the list of the codes.

use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::controls::Pad;
use crate::pads::{PadChange, PadEvent, Stick};

/// New pads are looked for this often.
const LOOK: Duration = Duration::from_secs(1);
/// Reading gives an answer at once, even without an event: `O_NONBLOCK`.
const AT_ONCE: i32 = 0o4000;
/// An event: a time on 4 bytes, a value on 2, a kind and a number.
const EVENT: usize = 8;
/// The kinds of events. The state at the start also has `0x80`.
const BUTTON: u8 = 1;
const AXIS: u8 = 2;
const START: u8 = 0x80;

/// The buttons of a pad that says nothing about them, in the usual order. They can all be assigned.
const IN_ORDER: [Pad; 12] = [
    Pad::A,
    Pad::B,
    Pad::X,
    Pad::Y,
    Pad::LB,
    Pad::RB,
    Pad::LT,
    Pad::RT,
    Pad::View,
    Pad::Menu,
    Pad::LeftStick,
    Pad::RightStick,
];

/// The pads of this PC.
pub struct Pads {
    /// `/dev/input` and `/sys/class/input`.
    devices: PathBuf,
    system: PathBuf,
    open: Vec<Joystick>,
    /// Names of the pads that went away since the last call.
    gone: Vec<String>,
    next_look: Instant,
}

impl Pads {
    pub fn open() -> Self {
        Self::of(Path::new("/dev/input"), Path::new("/sys/class/input"))
    }

    fn of(devices: &Path, system: &Path) -> Self {
        Self {
            devices: devices.to_owned(),
            system: system.to_owned(),
            open: Vec::new(),
            gone: Vec::new(),
            next_look: Instant::now(),
        }
    }

    /// What happened since the last call.
    pub fn events(&mut self, dead_zone: f32) -> Vec<PadEvent> {
        if Instant::now() >= self.next_look {
            self.look_again();
        }
        let mut events = Vec::new();
        self.open.retain_mut(|pad| {
            let mut changes = Vec::new();
            let here = pad.read(dead_zone, &mut changes);
            events.extend(changes.into_iter().map(|(button, pressed)| PadEvent {
                pad: pad.name.clone(),
                change: PadChange::Button(button, pressed),
            }));
            if !here {
                self.gone.push(pad.name.clone());
            }
            here
        });
        events.extend(self.gone.drain(..).map(|pad| PadEvent {
            pad,
            change: PadChange::Unplugged,
        }));
        events
    }

    /// These files give no access to the motors.
    pub fn vibrate(&mut self, _: f32) {}

    /// Opens the new pads and forgets those that went away.
    fn look_again(&mut self) {
        self.next_look = Instant::now() + LOOK;
        let entries = std::fs::read_dir(&self.devices).into_iter().flatten();
        let names = entries
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok());
        let files: BTreeSet<String> = names
            .filter(|name| {
                let number = name.strip_prefix("js").unwrap_or_default();
                !number.is_empty() && number.bytes().all(|c| c.is_ascii_digit())
            })
            .collect();
        self.open.retain(|pad| {
            let here = files.contains(&pad.file);
            if !here {
                self.gone.push(pad.name.clone());
            }
            here
        });
        for file in files {
            if self.open.iter().all(|pad| pad.file != file) {
                self.open
                    .extend(Joystick::open(&self.devices, &self.system, file));
            }
        }
    }
}

struct Joystick {
    /// Its name in the folder of the devices.
    file: String,
    name: String,
    events: File,
    /// The name of each button, by its number.
    buttons: Vec<Option<Pad>>,
    /// What each axis moves, by its number.
    axes: Vec<Option<Axis>>,
    /// The position of the left stick, right and up.
    position: [f32; 2],
    stick: Stick,
    held: BTreeSet<Pad>,
}

#[derive(Clone, Copy)]
enum Axis {
    StickX,
    StickY,
    /// Pressed past its middle.
    Trigger(Pad),
    /// Two opposite buttons: the negative side, then the positive one.
    Cross(Pad, Pad),
}

impl Joystick {
    /// `None` for a device that is not a pad, or that this user cannot read.
    fn open(devices: &Path, system: &Path, file: String) -> Option<Self> {
        let device = system.join(&file).join("device");
        let read = |name: &str| {
            let bytes = std::fs::read(device.join(name)).unwrap_or_default();
            String::from_utf8_lossy(&bytes).trim().to_owned()
        };
        let driver = std::fs::read_link(device.join("device/driver")).unwrap_or_default();
        let driver = driver.file_name().unwrap_or_default().to_string_lossy();
        let keys = bits(&read("capabilities/key"));
        let buttons = buttons(&keys, &driver);
        if buttons.iter().all(Option::is_none) {
            return None;
        }
        let axes = axes(&bits(&read("capabilities/abs")), &buttons);
        let mut options = OpenOptions::new();
        let options = options.read(true).custom_flags(AT_ONCE);
        Some(Self {
            events: options.open(devices.join(&file)).ok()?,
            name: Some(read("name"))
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| file.clone()),
            file,
            buttons,
            axes,
            position: [0.0; 2],
            stick: Stick::default(),
            held: BTreeSet::new(),
        })
    }

    /// `false` when the pad went away.
    fn read(&mut self, dead_zone: f32, changes: &mut Vec<(Pad, bool)>) -> bool {
        let mut bytes = [0; 64 * EVENT];
        loop {
            match self.events.read(&mut bytes) {
                Ok(length) => {
                    for event in bytes[..length].as_chunks::<EVENT>().0 {
                        let &[_, _, _, _, low, high, kind, number] = event;
                        let value = i16::from_ne_bytes([low, high]);
                        self.event(
                            kind & !START,
                            usize::from(number),
                            value,
                            dead_zone,
                            changes,
                        );
                    }
                    if length < bytes.len() {
                        return true;
                    }
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => return true,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => return false,
            }
        }
    }

    fn event(
        &mut self,
        kind: u8,
        number: usize,
        value: i16,
        dead_zone: f32,
        changes: &mut Vec<(Pad, bool)>,
    ) {
        let mut set = |button: Pad, pressed: bool| {
            let changed = if pressed {
                self.held.insert(button)
            } else {
                self.held.remove(&button)
            };
            if changed {
                changes.push((button, pressed));
            }
        };
        if kind == BUTTON {
            if let Some(&Some(button)) = self.buttons.get(number) {
                set(button, value != 0);
            }
            return;
        }
        let Some(&Some(axis)) = self.axes.get(number).filter(|_| kind == AXIS) else {
            return;
        };
        match axis {
            Axis::Trigger(button) => set(button, value > 0),
            Axis::Cross(negative, positive) => {
                set(negative, value < 0);
                set(positive, value > 0);
            }
            Axis::StickX | Axis::StickY => {
                let place = f32::from(value) / f32::from(i16::MAX);
                if matches!(axis, Axis::StickX) {
                    self.position[0] = place;
                } else {
                    // The system counts towards the bottom.
                    self.position[1] = -place;
                }
                let [x, y] = self.position;
                changes.extend(self.stick.moved(x, y, dead_zone));
            }
        }
    }
}

/// The numbers in a list of capabilities: words of 64 bits in hexadecimal, the highest first. Empty when it is damaged.
fn bits(text: &str) -> BTreeSet<u32> {
    let words: Result<Vec<u64>, _> = text
        .split_whitespace()
        .rev()
        .map(|word| u64::from_str_radix(word, 16))
        .collect();
    let words = words.unwrap_or_default();
    let numbers = (0..).step_by(64).zip(words);
    numbers
        .flat_map(|(first, word)| {
            (0..64).filter_map(move |bit| (word >> bit & 1 == 1).then_some(first + bit))
        })
        .collect()
}

/// The name of each button. The system numbers them from `0x120`, in the order of their codes.
fn buttons(keys: &BTreeSet<u32>, driver: &str) -> Vec<Option<Pad>> {
    let codes = keys.range(0x120..0x300).copied();
    // Codes 0x120 to 0x12F say nothing. With code 0x132, a third button in the row, the others are only numbered too.
    let numbered = keys.range(0x120..0x130).next().is_some() || keys.contains(&0x132);
    if numbered {
        return codes
            .enumerate()
            .map(|(number, _)| IN_ORDER.get(number).copied())
            .collect();
    }
    // These drivers name the two buttons by their place, and the others by the letter of an Xbox pad.
    let by_place = ["playstation", "sony", "nintendo"].contains(&driver);
    codes
        .map(|code| {
            Some(match code {
                0x130 => Pad::A,
                0x131 => Pad::B,
                0x133 if by_place => Pad::Y,
                0x133 => Pad::X,
                0x134 if by_place => Pad::X,
                0x134 => Pad::Y,
                0x136 => Pad::LB,
                0x137 => Pad::RB,
                0x138 => Pad::LT,
                0x139 => Pad::RT,
                0x13A => Pad::View,
                0x13B => Pad::Menu,
                0x13D => Pad::LeftStick,
                0x13E => Pad::RightStick,
                0x220 => Pad::Up,
                0x221 => Pad::Down,
                0x222 => Pad::Left,
                0x223 => Pad::Right,
                _ => return None,
            })
        })
        .collect()
}

fn axes(codes: &BTreeSet<u32>, buttons: &[Option<Pad>]) -> Vec<Option<Axis>> {
    let has_triggers = buttons.contains(&Some(Pad::LT));
    // Without its own axes, the right stick uses those that are the triggers of the other pads.
    let right_stick = codes.contains(&3);
    codes
        .iter()
        .map(|code| {
            Some(match code {
                0x00 => Axis::StickX,
                0x01 => Axis::StickY,
                0x02 if right_stick && !has_triggers => Axis::Trigger(Pad::LT),
                0x05 if right_stick && !has_triggers => Axis::Trigger(Pad::RT),
                0x09 if !has_triggers => Axis::Trigger(Pad::RT),
                0x0A if !has_triggers => Axis::Trigger(Pad::LT),
                0x10 => Axis::Cross(Pad::Left, Pad::Right),
                0x11 => Axis::Cross(Pad::Up, Pad::Down),
                _ => return None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// What the driver of an Xbox pad announces.
    const XBOX_KEYS: &str = "7cdb000000000000 0 0 0 0\n";
    const XBOX_AXES: &str = "3003f\n";

    /// The two folders of the system, with pads that are plain files.
    struct System(PathBuf);

    impl System {
        fn new(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("cartshard-pads-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(folder.join("dev")).unwrap();
            std::fs::create_dir_all(folder.join("sys")).unwrap();
            Self(folder)
        }

        fn plug(&self, file: &str, name: &str, driver: &str, keys: &str, axes: &str) {
            let device = self.0.join("sys").join(file).join("device");
            std::fs::create_dir_all(device.join("capabilities")).unwrap();
            std::fs::create_dir_all(device.join("device")).unwrap();
            std::fs::write(device.join("name"), format!("{name}\n")).unwrap();
            std::fs::write(device.join("capabilities/key"), keys).unwrap();
            std::fs::write(device.join("capabilities/abs"), axes).unwrap();
            std::os::unix::fs::symlink(format!("/drivers/{driver}"), device.join("device/driver"))
                .unwrap();
            std::fs::write(self.0.join("dev").join(file), "").unwrap();
        }

        fn send(&self, file: &str, kind: u8, number: u8, value: i16) {
            let mut bytes = vec![0; 4];
            bytes.extend(value.to_ne_bytes());
            bytes.extend([kind, number]);
            let path = self.0.join("dev").join(file);
            let mut file = std::fs::OpenOptions::new().append(true).open(path).unwrap();
            file.write_all(&bytes).unwrap();
        }

        fn pads(&self) -> Pads {
            Pads::of(&self.0.join("dev"), &self.0.join("sys"))
        }
    }

    impl Drop for System {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn changes(pads: &mut Pads) -> Vec<PadChange> {
        pads.events(0.3)
            .into_iter()
            .map(|event| event.change)
            .collect()
    }

    fn pressed(button: Pad) -> PadChange {
        PadChange::Button(button, true)
    }

    fn released(button: Pad) -> PadChange {
        PadChange::Button(button, false)
    }

    #[test]
    fn every_button_of_an_xbox_pad_has_its_name() {
        let system = System::new("names");
        system.plug(
            "js0",
            "Microsoft X-Box 360 pad",
            "xpad",
            XBOX_KEYS,
            XBOX_AXES,
        );
        let mut pads = system.pads();
        assert_eq!(changes(&mut pads), []);
        let names = [
            Some(Pad::A),
            Some(Pad::B),
            Some(Pad::X),
            Some(Pad::Y),
            Some(Pad::LB),
            Some(Pad::RB),
            Some(Pad::View),
            Some(Pad::Menu),
            // The button of the maker opens the menus of the system.
            None,
            Some(Pad::LeftStick),
            Some(Pad::RightStick),
        ];
        for (number, name) in (0..).zip(names) {
            system.send("js0", BUTTON, number, 1);
            system.send("js0", BUTTON, number, 0);
            let expected = name.map_or(vec![], |name| vec![pressed(name), released(name)]);
            assert_eq!(changes(&mut pads), expected, "button {number}");
        }
        assert_eq!(pads.events(0.3).len(), 0);
        system.send("js0", BUTTON, 0, 1);
        assert_eq!(pads.events(0.3)[0].pad, "Microsoft X-Box 360 pad");
    }

    #[test]
    fn the_cross_the_stick_and_the_triggers_are_buttons() {
        let system = System::new("axes");
        system.plug("js0", "Pad", "xpad", XBOX_KEYS, XBOX_AXES);
        let mut pads = system.pads();
        // The state when it is opened: the triggers rest at one end.
        for axis in 0..8 {
            let rest = if axis == 2 || axis == 5 { -32767 } else { 0 };
            system.send("js0", START | AXIS, axis, rest);
        }
        assert_eq!(changes(&mut pads), []);
        // The axes are X, Y, LT, right X, right Y, RT, and the two of the cross.
        system.send("js0", AXIS, 0, 32767);
        assert_eq!(changes(&mut pads), [pressed(Pad::StickRight)]);
        system.send("js0", AXIS, 0, 0);
        system.send("js0", AXIS, 1, -32767);
        assert_eq!(
            changes(&mut pads),
            [released(Pad::StickRight), pressed(Pad::StickUp)]
        );
        system.send("js0", AXIS, 1, 0);
        changes(&mut pads);
        system.send("js0", AXIS, 3, 32767);
        assert_eq!(changes(&mut pads), [], "the right stick has no name");
        system.send("js0", AXIS, 2, 32767);
        system.send("js0", AXIS, 5, 32767);
        assert_eq!(changes(&mut pads), [pressed(Pad::LT), pressed(Pad::RT)]);
        system.send("js0", AXIS, 6, -32767);
        system.send("js0", AXIS, 6, 32767);
        system.send("js0", AXIS, 7, 32767);
        assert_eq!(
            changes(&mut pads),
            [
                pressed(Pad::Left),
                released(Pad::Left),
                pressed(Pad::Right),
                pressed(Pad::Down)
            ]
        );
    }

    #[test]
    fn the_buttons_on_the_left_and_at_the_top_follow_the_driver() {
        // The driver of Xbox pads calls X the third button. The others name it by its place, at the top.
        let system = System::new("places");
        system.plug(
            "js1",
            "DualSense",
            "playstation",
            "7fdb000000000000 0 0 0 0",
            "3003f",
        );
        let mut pads = system.pads();
        changes(&mut pads);
        system.send("js1", BUTTON, 2, 1);
        system.send("js1", BUTTON, 3, 1);
        assert_eq!(changes(&mut pads), [pressed(Pad::Y), pressed(Pad::X)]);
        // This pad has buttons for its triggers: their axes are not needed.
        system.send("js1", BUTTON, 6, 1);
        system.send("js1", AXIS, 2, 32767);
        assert_eq!(changes(&mut pads), [pressed(Pad::LT)]);
    }

    #[test]
    fn a_pad_comes_and_goes_during_play() {
        let system = System::new("plug");
        let mut pads = system.pads();
        assert_eq!(changes(&mut pads), []);
        system.plug("js0", "Pad", "xpad", XBOX_KEYS, XBOX_AXES);
        pads.look_again();
        system.send("js0", BUTTON, 0, 1);
        assert_eq!(changes(&mut pads), [pressed(Pad::A)]);
        std::fs::remove_file(system.0.join("dev/js0")).unwrap();
        pads.look_again();
        assert_eq!(changes(&mut pads), [PadChange::Unplugged]);
        assert_eq!(changes(&mut pads), []);
    }

    #[test]
    fn old_joysticks_keep_every_button_and_other_devices_are_ignored() {
        let system = System::new("other");
        // Twelve buttons without a meaning.
        system.plug(
            "js0",
            "USB Gamepad",
            "hid-generic",
            "fff00000000 0 0 0 0",
            "3",
        );
        // A mouse that the system takes for a joystick.
        system.plug("js1", "Mouse", "hid-hyperv", "1f0000 0 0 0 0", "3");
        // Nonsense.
        system.plug("js2", "Broken", "x", "zz -1 99999999999999999999999", "");
        std::fs::write(system.0.join("dev/js0x"), "").unwrap();
        std::fs::write(system.0.join("dev/mouse0"), "").unwrap();
        let mut pads = system.pads();
        changes(&mut pads);
        for file in ["js0", "js1", "js2"] {
            for number in [0, 9, 12, 255] {
                system.send(file, BUTTON, number, 1);
            }
        }
        system.send("js0", AXIS, 200, 1);
        system.send("js0", 7, 0, 1);
        let events = pads.events(0.3);
        assert!(events.iter().all(|event| event.pad == "USB Gamepad"));
        let changes: Vec<_> = events.iter().map(|event| event.change).collect();
        assert_eq!(changes, [pressed(Pad::A), pressed(Pad::Menu)]);
    }
}
