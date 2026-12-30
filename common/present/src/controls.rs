//! Everything that can be pressed, with a name that settings files can keep.

use std::fmt;
use std::str::FromStr;

use winit::keyboard::KeyCode;

/// A key, a mouse button or a pad button. Keys are named by their place on a US keyboard, so they stay in place on every
/// layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Input {
    /// A key of the keyboard.
    Key(KeyCode),
    /// A button or the wheel of the mouse.
    Mouse(Mouse),
    /// A button or a direction of a pad.
    Pad(Pad),
}

/// Lists the values of a type once, to find them again by name.
macro_rules! named {
    ($(#[$doc:meta])* $name:ident { $($value:ident),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum $name { $($value),* }

        impl $name {
            const ALL: &[Self] = &[$(Self::$value),*];
        }
    };
}

named!(
    /// A turn of the wheel is pressed for a moment, because nothing says when it ends.
    Mouse {
        Left,
        Right,
        Middle,
        Back,
        Forward,
        WheelUp,
        WheelDown
    }
);

named!(
    /// The names of the Xbox pad. The stick is the left one, past its dead zone.
    Pad {
        Up,
        Down,
        Left,
        Right,
        A,
        B,
        X,
        Y,
        LB,
        RB,
        LT,
        RT,
        View,
        Menu,
        LeftStick,
        RightStick,
        StickUp,
        StickDown,
        StickLeft,
        StickRight,
    }
);

macro_rules! keys {
    ($($key:ident),*) => { &[$(KeyCode::$key),*] };
}

/// Every key that can be found again by its name. `KeyCode` cannot list its own values.
const KEYS: &[KeyCode] = keys![
    Backquote,
    Backslash,
    BracketLeft,
    BracketRight,
    Comma,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Equal,
    IntlBackslash,
    IntlRo,
    IntlYen,
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    Minus,
    Period,
    Quote,
    Semicolon,
    Slash,
    AltLeft,
    AltRight,
    Backspace,
    CapsLock,
    ContextMenu,
    ControlLeft,
    ControlRight,
    Enter,
    SuperLeft,
    SuperRight,
    ShiftLeft,
    ShiftRight,
    Space,
    Tab,
    Convert,
    KanaMode,
    Lang1,
    Lang2,
    Lang3,
    Lang4,
    Lang5,
    NonConvert,
    Delete,
    End,
    Help,
    Home,
    Insert,
    PageDown,
    PageUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    NumLock,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadAdd,
    NumpadBackspace,
    NumpadClear,
    NumpadClearEntry,
    NumpadComma,
    NumpadDecimal,
    NumpadDivide,
    NumpadEnter,
    NumpadEqual,
    NumpadHash,
    NumpadMemoryAdd,
    NumpadMemoryClear,
    NumpadMemoryRecall,
    NumpadMemoryStore,
    NumpadMemorySubtract,
    NumpadMultiply,
    NumpadParenLeft,
    NumpadParenRight,
    NumpadStar,
    NumpadSubtract,
    Escape,
    Fn,
    FnLock,
    PrintScreen,
    ScrollLock,
    Pause,
    BrowserBack,
    BrowserFavorites,
    BrowserForward,
    BrowserHome,
    BrowserRefresh,
    BrowserSearch,
    BrowserStop,
    Eject,
    LaunchApp1,
    LaunchApp2,
    LaunchMail,
    MediaPlayPause,
    MediaSelect,
    MediaStop,
    MediaTrackNext,
    MediaTrackPrevious,
    Power,
    Sleep,
    AudioVolumeDown,
    AudioVolumeMute,
    AudioVolumeUp,
    WakeUp,
    Meta,
    Hyper,
    Turbo,
    Abort,
    Resume,
    Suspend,
    Again,
    Copy,
    Cut,
    Find,
    Open,
    Paste,
    Props,
    Select,
    Undo,
    Hiragana,
    Katakana,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    F13,
    F14,
    F15,
    F16,
    F17,
    F18,
    F19,
    F20,
    F21,
    F22,
    F23,
    F24,
    F25,
    F26,
    F27,
    F28,
    F29,
    F30,
    F31,
    F32,
    F33,
    F34,
    F35
];

impl fmt::Display for Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(key) => write!(f, "{key:?}"),
            Self::Mouse(button) => write!(f, "Mouse {button:?}"),
            Self::Pad(button) => write!(f, "Pad {button:?}"),
        }
    }
}

/// The name belongs to nothing that can be pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownInput;

impl FromStr for Input {
    type Err = UnknownInput;

    fn from_str(name: &str) -> Result<Self, UnknownInput> {
        fn find<T: Copy + fmt::Debug>(all: &[T], name: &str) -> Option<T> {
            all.iter()
                .copied()
                .find(|value| format!("{value:?}") == name)
        }
        let input = if let Some(name) = name.strip_prefix("Mouse ") {
            find(Mouse::ALL, name).map(Self::Mouse)
        } else if let Some(name) = name.strip_prefix("Pad ") {
            find(Pad::ALL, name).map(Self::Pad)
        } else {
            find(KEYS, name).map(Self::Key)
        };
        input.ok_or(UnknownInput)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_finds_its_input_again() {
        let keys = KEYS.iter().copied().map(Input::Key);
        let mouse = Mouse::ALL.iter().copied().map(Input::Mouse);
        let pad = Pad::ALL.iter().copied().map(Input::Pad);
        for input in keys.chain(mouse).chain(pad) {
            assert_eq!(input.to_string().parse(), Ok(input));
        }
        assert_eq!("Pad A".parse(), Ok(Input::Pad(Pad::A)));
        assert_eq!("KeyA".parse(), Ok(Input::Key(KeyCode::KeyA)));
        assert_eq!("Pad Z".parse::<Input>(), Err(UnknownInput));
    }
}
