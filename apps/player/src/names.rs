//! The names printed on the buttons and the keys that the player has.

use std::collections::BTreeMap;

use cartshard_files::toml::{Table, Value};
use cartshard_present::{Input, Pad};

use crate::texts::Texts;

/// The name of a button on the pad with this name. Without a known maker, the names of the Xbox pad.
pub fn button(texts: &Texts, pad: &str, button: Pad) -> String {
    let pad = pad.to_lowercase();
    let is = |names: &[&str]| names.iter().any(|name| pad.contains(name));
    let name = if is(&["dualsense", "dualshock", "playstation", "sony"]) {
        match button {
            Pad::A => return texts.get("pad-cross"),
            Pad::B => return texts.get("pad-circle"),
            Pad::X => return texts.get("pad-square"),
            Pad::Y => return texts.get("pad-triangle"),
            Pad::LB => "L1",
            Pad::RB => "R1",
            Pad::LT => "L2",
            Pad::RT => "R2",
            Pad::View if pad.contains("dualsense") => "Create",
            Pad::View => "Share",
            Pad::Menu => "Options",
            Pad::LeftStick => "L3",
            Pad::RightStick => "R3",
            _ => "",
        }
    } else if is(&["nintendo", "pro controller", "joy-con"]) {
        // The letters are at other places than on an Xbox pad.
        match button {
            Pad::A => "B",
            Pad::B => "A",
            Pad::X => "Y",
            Pad::Y => "X",
            Pad::LB => "L",
            Pad::RB => "R",
            Pad::LT => "ZL",
            Pad::RT => "ZR",
            Pad::View => "-",
            Pad::Menu => "+",
            _ => "",
        }
    } else {
        ""
    };
    if !name.is_empty() {
        return name.to_owned();
    }
    match button {
        Pad::Up => texts.get("side-up"),
        Pad::Down => texts.get("side-down"),
        Pad::Left => texts.get("side-left"),
        Pad::Right => texts.get("side-right"),
        Pad::StickUp => texts.with("stick", "side", &texts.get("side-up")),
        Pad::StickDown => texts.with("stick", "side", &texts.get("side-down")),
        Pad::StickLeft => texts.with("stick", "side", &texts.get("side-left")),
        Pad::StickRight => texts.with("stick", "side", &texts.get("side-right")),
        Pad::LeftStick => texts.get("stick-press-left"),
        Pad::RightStick => texts.get("stick-press-right"),
        _ => format!("{button:?}"),
    }
}

/// What the keyboard of the player prints on its keys. The system tells it when a key is pressed.
#[derive(Debug, Default, PartialEq)]
pub struct KeyNames(BTreeMap<String, String>);

impl KeyNames {
    const TABLE: &str = "keys";

    pub fn from_tables(tables: &[Table]) -> Self {
        let mut names = Self::default();
        let tables = tables.iter().filter(|table| table.is(&[Self::TABLE]));
        for (key, name) in tables.flat_map(|table| &table.values) {
            if let (Ok(key), Some(name)) = (key.parse(), name.text()) {
                names.learn(key, name);
            }
        }
        names
    }

    pub fn table(&self) -> Table {
        let mut table = Table::new(&[Self::TABLE]);
        let names = self.0.iter();
        table.values = names
            .map(|(key, name)| (key.clone(), Value::Text(name.clone())))
            .collect();
        table
    }

    /// Only one visible character is a name: the others are already clear.
    pub fn learn(&mut self, key: Input, name: &str) {
        let mut characters = name.trim().chars();
        if let (Some(name), None) = (characters.next(), characters.next())
            && !name.is_control()
        {
            self.0
                .insert(key.to_string(), name.to_uppercase().collect());
        }
    }

    pub fn name(&self, texts: &Texts, key: Input) -> String {
        let id = key.to_string();
        if let Some(name) = self.0.get(&id) {
            return name.clone();
        }
        match id.as_str() {
            "ArrowUp" => texts.get("side-up"),
            "ArrowDown" => texts.get("side-down"),
            "ArrowLeft" => texts.get("side-left"),
            "ArrowRight" => texts.get("side-right"),
            // The names on a US keyboard.
            _ => ["Key", "Digit"]
                .iter()
                .find_map(|start| id.strip_prefix(start))
                .unwrap_or(&id)
                .to_owned(),
        }
    }
}
