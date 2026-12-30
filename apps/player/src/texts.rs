//! The texts of the program, in the language of the user.
//!
//! The files are in the format of Fluent, inside the program. A text that a language misses is shown in English, and one that
//! English misses is shown as its name: the menus never have an empty button.

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};

const ENGLISH: &str = include_str!("../locales/en/player.ftl");
const FRENCH: &str = include_str!("../locales/fr/player.ftl");

pub struct Texts {
    /// The chosen language, then English for what it misses.
    bundles: Vec<FluentBundle<FluentResource>>,
}

impl Texts {
    /// `language` is the value of the option.
    pub fn new(language: i32) -> Self {
        let mut bundles = Vec::new();
        if language == 1 {
            bundles.push(bundle("fr", FRENCH));
        }
        bundles.push(bundle("en", ENGLISH));
        Self { bundles }
    }

    pub fn get(&self, id: &str) -> String {
        self.format(id, None)
    }

    /// A text with one value inside.
    pub fn with(&self, id: &str, name: &str, value: &str) -> String {
        let mut args = FluentArgs::new();
        // A number chooses between singular and plural.
        match value.parse::<i64>() {
            Ok(number) => args.set(name.to_owned(), number),
            Err(_) => args.set(name.to_owned(), value.to_owned()),
        }
        self.format(id, Some(&args))
    }

    fn format(&self, id: &str, args: Option<&FluentArgs<'_>>) -> String {
        for bundle in &self.bundles {
            if let Some(pattern) = bundle.get_message(id).and_then(|text| text.value()) {
                return bundle
                    .format_pattern(pattern, args, &mut Vec::new())
                    .into_owned();
            }
        }
        id.to_owned()
    }
}

fn bundle(language: &str, text: &str) -> FluentBundle<FluentResource> {
    let mut bundle = FluentBundle::new(language.parse().into_iter().collect());
    // The marks around values are for texts that go in two directions, and the menus would show them.
    bundle.set_use_isolating(false);
    // A wrong line is left out. The tests refuse it.
    let text = FluentResource::try_new(text.to_owned()).unwrap_or_else(|(text, _)| text);
    bundle.add_resource_overriding(text);
    bundle
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::bindings::Command;
    use crate::menus::RESET;
    use crate::settings::{Kind, Opt, Settings};
    use crate::style::{Style, display};
    use cartshard_present::egui::{self, FontId};

    fn ids(text: &str) -> BTreeSet<&str> {
        assert!(FluentResource::try_new(text.to_owned()).is_ok());
        text.lines()
            .filter(|line| line.starts_with(|c: char| c.is_ascii_lowercase()))
            .filter_map(|line| line.split_once(" ="))
            .map(|(id, _)| id)
            .collect()
    }

    #[test]
    fn both_languages_have_the_same_texts() {
        let (english, french) = (ids(ENGLISH), ids(FRENCH));
        assert_eq!(
            english.symmetric_difference(&french).collect::<Vec<_>>(),
            [&""; 0]
        );
    }

    #[test]
    fn no_text_is_written_twice() {
        for file in [ENGLISH, FRENCH] {
            let texts = file
                .lines()
                .filter(|line| line.starts_with(|c: char| c.is_ascii_lowercase()));
            assert_eq!(texts.count(), ids(file).len());
        }
    }

    #[test]
    fn no_text_is_missing_or_useless() {
        let mut used: BTreeSet<String> = BTreeSet::new();
        for opt in Opt::ALL {
            let spec = opt.spec();
            used.insert(spec.id.into());
            used.insert(format!("{}-help", spec.id));
            if let Kind::Choice(names) = spec.kind {
                used.extend(names.iter().map(|name| format!("{}-{name}", spec.id)));
            }
        }
        used.extend(
            Command::ALL
                .iter()
                .map(|command| format!("do-{}", command.id())),
        );
        // In the code, every text is asked with its name between quotes, just after one of these.
        for code in [
            include_str!("menus.rs"),
            include_str!("names.rs"),
            include_str!("program.rs"),
        ] {
            let code: String = code.split_whitespace().collect();
            for start in ["text(p,\"", "texts.get(\"", "texts.with(\""] {
                for (at, _) in code.match_indices(start) {
                    let id = &code[at + start.len()..];
                    used.extend(id.split_once('"').map(|(id, _)| id.to_owned()));
                }
            }
        }
        let known: BTreeSet<String> = ids(ENGLISH).into_iter().map(str::to_owned).collect();
        assert_eq!(
            (
                used.difference(&known).collect::<Vec<_>>(),
                known.difference(&used).collect::<Vec<_>>()
            ),
            (vec![], vec![]),
            "(missing, unused)"
        );
    }

    #[test]
    fn the_font_can_draw_every_character() {
        let context = egui::Context::default();
        Style::of(&Settings::default()).apply(&context);
        context
            .run_ui(egui::RawInput::default(), |_| {})
            .drop_without_applying_deltas();
        let texts = [ENGLISH, FRENCH, RESET].concat();
        // The titles are in capitals.
        let titles = texts.to_uppercase();
        for (texts, font) in [(texts, FontId::default()), (titles, display(32.0))] {
            let mut used: BTreeSet<char> = texts.chars().collect();
            used.retain(|c| !c.is_whitespace());
            used.retain(|&c| !context.fonts_mut(|fonts| fonts.has_glyph(&font, c)));
            assert_eq!(used, BTreeSet::new(), "{font:?}");
        }
    }

    #[test]
    fn values_and_plurals_are_filled_in() {
        for (language, one, many) in [
            (0, "1 new game added.", "3 new games added."),
            (1, "1 nouveau jeu ajouté.", "3 nouveaux jeux ajoutés."),
        ] {
            let texts = Texts::new(language);
            assert_eq!(texts.with("games-added", "count", "1"), one);
            assert_eq!(texts.with("games-added", "count", "3"), many);
        }
        assert_eq!(Texts::new(0).get("no-such-text"), "no-such-text");
    }
}
