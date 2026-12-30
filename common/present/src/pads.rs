//! Game pads. They can be connected at any time.
//!
//! There are two versions of [`Pads`]. On Windows, `gilrs` reads them. On Linux, the same library needs the package `libudev-dev`
//! to compile, so `joystick.rs` reads the files of the system instead, without the motors. Both give the names of an Xbox pad.

use crate::controls::Pad;

/// What happened to the pad with this name.
pub struct PadEvent {
    /// Two pads of the same model have the same name, and so the same layout.
    pub pad: String,
    /// What happened.
    pub change: PadChange,
}

/// What can happen to a pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadChange {
    /// `true` when it is pressed, `false` when it is released.
    Button(Pad, bool),
    /// The pad went away, with everything that it held.
    Unplugged,
}

/// Turns the position of a stick into four buttons.
#[derive(Default)]
pub struct Stick {
    /// Up, down, left and right, as already announced.
    pressed: [bool; 4],
}

const STICK: [Pad; 4] = [
    Pad::StickUp,
    Pad::StickDown,
    Pad::StickLeft,
    Pad::StickRight,
];

impl Stick {
    /// `x` and `y` go from -1 to 1, right and up. Gives the buttons that change.
    pub fn moved(&mut self, x: f32, y: f32, dead_zone: f32) -> Vec<(Pad, bool)> {
        let push = x.hypot(y);
        // Eight directions of the same width.
        let past = |side: f32| push > dead_zone && side / push > 0.383;
        let mut changes = Vec::new();
        for ((button, pressed), now) in
            STICK
                .into_iter()
                .zip(&mut self.pressed)
                .zip([past(y), past(-y), past(-x), past(x)])
        {
            if *pressed != now {
                *pressed = now;
                changes.push((button, now));
            }
        }
        changes
    }
}

/// Noises below this level are not felt.
const FELT: f32 = 0.3;

/// How strongly the pads vibrate, from the loudest noise of a frame and the choice of the player. All go from 0 to 1.
pub fn vibration(noise: f32, strength: f32) -> f32 {
    ((noise - FELT) / (1.0 - FELT)).clamp(0.0, 1.0) * strength
}

/// The pads of this PC.
#[cfg(windows)]
pub struct Pads {
    /// `None` when the system gives no access. The keyboard still works.
    system: Option<gilrs::Gilrs>,
    sticks: std::collections::HashMap<gilrs::GamepadId, Stick>,
    /// The vibration, and the pads that it was made for.
    effect: Option<(gilrs::ff::Effect, Vec<gilrs::GamepadId>)>,
    felt: f32,
}

#[cfg(windows)]
impl Pads {
    pub fn open() -> Self {
        Self {
            system: gilrs::Gilrs::new()
                .inspect_err(|error| eprintln!("cartshard: no pad: {error}"))
                .ok(),
            sticks: Default::default(),
            effect: None,
            felt: 0.0,
        }
    }

    /// Changes the vibration of every pad that has one. 0 stops it.
    pub fn vibrate(&mut self, strength: f32) {
        use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Repeat, Replay, Ticks};
        let Some(system) = &mut self.system else {
            return;
        };
        if strength == self.felt {
            return;
        }
        let started = self.felt == 0.0;
        self.felt = strength;
        let pads: Vec<_> = system
            .gamepads()
            .filter(|(_, pad)| pad.is_ff_supported())
            .map(|(id, _)| id)
            .collect();
        if self.effect.as_ref().is_none_or(|(_, known)| *known != pads) {
            let rumble = BaseEffect {
                kind: BaseEffectType::Strong {
                    magnitude: u16::MAX,
                },
                scheduling: Replay {
                    play_for: Ticks::from_ms(1_000),
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut builder = EffectBuilder::new();
            let builder = builder.add_effect(rumble).repeat(Repeat::Infinitely);
            let effect = builder.gamepads(&pads).finish(system);
            self.effect = effect.ok().map(|effect| (effect, pads));
            if let Some((effect, _)) = &self.effect {
                let _ = effect.play();
            }
        }
        // A pad that does not answer only stays still.
        if let Some((effect, _)) = &self.effect {
            let _ = effect.set_gain(strength);
            let _ = match (strength == 0.0, started) {
                (true, _) => effect.stop(),
                (false, true) => effect.play(),
                (false, false) => Ok(()),
            };
        }
    }

    /// What happened since the last call.
    pub fn events(&mut self, dead_zone: f32) -> Vec<PadEvent> {
        use gilrs::{Axis, EventType};
        let mut events = Vec::new();
        let Some(system) = &mut self.system else {
            return events;
        };
        while let Some(gilrs::Event { id, event, .. }) = system.next_event() {
            let gamepad = system.gamepad(id);
            let changes: Vec<PadChange> = match event {
                EventType::ButtonPressed(button, _) => named(button)
                    .map(|button| PadChange::Button(button, true))
                    .into_iter()
                    .collect(),
                EventType::ButtonReleased(button, _) => named(button)
                    .map(|button| PadChange::Button(button, false))
                    .into_iter()
                    .collect(),
                EventType::AxisChanged(Axis::LeftStickX | Axis::LeftStickY, ..) => self
                    .sticks
                    .entry(id)
                    .or_default()
                    .moved(
                        gamepad.value(Axis::LeftStickX),
                        gamepad.value(Axis::LeftStickY),
                        dead_zone,
                    )
                    .into_iter()
                    .map(|(button, pressed)| PadChange::Button(button, pressed))
                    .collect(),
                EventType::Disconnected => {
                    self.sticks.remove(&id);
                    vec![PadChange::Unplugged]
                }
                _ => continue,
            };
            events.extend(changes.into_iter().map(|change| PadEvent {
                pad: gamepad.name().to_owned(),
                change,
            }));
        }
        events
    }
}

#[cfg(windows)]
fn named(button: gilrs::Button) -> Option<Pad> {
    use gilrs::Button;
    Some(match button {
        Button::DPadUp => Pad::Up,
        Button::DPadDown => Pad::Down,
        Button::DPadLeft => Pad::Left,
        Button::DPadRight => Pad::Right,
        Button::South => Pad::A,
        Button::East => Pad::B,
        Button::West => Pad::X,
        Button::North => Pad::Y,
        Button::LeftTrigger => Pad::LB,
        Button::RightTrigger => Pad::RB,
        Button::LeftTrigger2 => Pad::LT,
        Button::RightTrigger2 => Pad::RT,
        Button::Select => Pad::View,
        Button::Start => Pad::Menu,
        Button::LeftThumb => Pad::LeftStick,
        Button::RightThumb => Pad::RightStick,
        _ => return None,
    })
}

#[cfg(not(windows))]
pub use crate::joystick::Pads;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loud_noises_are_felt() {
        assert_eq!(vibration(0.0, 1.0), 0.0);
        assert_eq!(vibration(0.25, 1.0), 0.0);
        assert_eq!(vibration(1.0, 1.0), 1.0);
        assert_eq!(vibration(1.0, 0.4), 0.4);
        let middle = vibration(0.6, 1.0);
        assert!((0.1..0.9).contains(&middle), "{middle}");
        assert_eq!(vibration(1.0, 0.0), 0.0, "off");
    }

    #[test]
    fn a_stick_is_a_cross_past_its_dead_zone() {
        let mut stick = Stick::default();
        assert_eq!(stick.moved(0.2, -0.2, 0.3), []);
        assert_eq!(stick.moved(0.9, 0.1, 0.3), [(Pad::StickRight, true)]);
        assert_eq!(stick.moved(0.8, 0.1, 0.3), []);
        // A diagonal, then the other side at once.
        assert_eq!(stick.moved(0.7, 0.7, 0.3), [(Pad::StickUp, true)]);
        assert_eq!(
            stick.moved(-0.9, 0.0, 0.3),
            [
                (Pad::StickUp, false),
                (Pad::StickLeft, true),
                (Pad::StickRight, false)
            ]
        );
        assert_eq!(stick.moved(0.0, 0.0, 0.3), [(Pad::StickLeft, false)]);
    }

    #[test]
    fn a_full_push_to_one_side_does_not_press_a_neighbour() {
        // Thumbs are not exact: 20 degrees away is still straight.
        let mut stick = Stick::default();
        assert_eq!(stick.moved(0.94, 0.34, 0.3), [(Pad::StickRight, true)]);
    }
}
