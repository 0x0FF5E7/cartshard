//! Colours, letters, sizes and motion of the menus: the "Rétro Console" design.
//!
//! Every colour of the menus is in this file. The tests measure the contrast between a text and what is behind it.
//!
//! Wiki: *User-Interface*, *Feature-Accessibility*.

use std::sync::Arc;

use cartshard_present::egui::epaint::text::{FontTweak, VariationCoords};
use cartshard_present::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};

use crate::settings::{Opt, Settings};

/// Around everything.
pub const BORDER: f32 = 3.0;
/// Around the entry that a pad or a keyboard is on.
pub const SELECTED: f32 = 5.0;
/// Tiles, rows and boxes.
pub const CARD: u8 = 18;
/// Small keys and fields.
pub const KEY: u8 = 12;
/// The height of everything that can be pressed.
pub const HEIGHT: f32 = 44.0;
/// How long an entry takes to rise, in seconds.
const RISES: f32 = 0.2;

/// What the player chose for the menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    /// In percent.
    text: i32,
    look: Look,
    /// Nothing moves by itself.
    pub still: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Dark,
    Light,
    /// High contrast, whatever the colours chosen.
    Strong,
}

pub struct Colours {
    pub page: Color32,
    /// Tiles, rows and fields.
    pub surface: Color32,
    /// The same, selected or under the pointer.
    pub raised: Color32,
    /// Around everything.
    pub line: Color32,
    pub text: Color32,
    /// Facts and help.
    pub soft: Color32,
    /// The bottom of a tile.
    pub strip: Color32,
    /// The part of a slider that is used.
    pub fill: Color32,
    /// Lines and shapes that say nothing.
    pub band: Color32,
    /// Under an entry.
    pub rest: Color32,
    /// Under the selected entry.
    pub relief: Color32,
    pub chosen: Color32,
    pub on_chosen: Color32,
    /// Around the selected entry.
    pub focus: Color32,
    /// Only on what accepts, and on the button of the pad that does it.
    pub validate: Color32,
    pub on_validate: Color32,
    /// Only on what cancels, and on the button of the pad that does it.
    pub cancel: Color32,
    pub on_cancel: Color32,
    /// Only for the X and Y buttons of a pad.
    pub pad_x: Color32,
    pub on_pad_x: Color32,
    pub pad_y: Color32,
    pub on_pad_y: Color32,
}

const INK: Color32 = Color32::from_rgb(0x2F, 0x40, 0x33);
const SAND: Color32 = Color32::from_rgb(0xE0, 0xD7, 0xC0);
const CREAM: Color32 = Color32::from_rgb(0xE9, 0xE6, 0xD3);
const SAGE_600: Color32 = Color32::from_rgb(0x5C, 0x74, 0x57);
const SAGE_300: Color32 = Color32::from_rgb(0x9D, 0xB0, 0x8D);
const SAGE_200: Color32 = Color32::from_rgb(0xB7, 0xC2, 0xA4);
const YELLOW: Color32 = Color32::from_rgb(255, 216, 77);

/// The colours of the design.
const BEIGE: Colours = Colours {
    page: Color32::from_rgb(0xCF, 0xC4, 0xAB),
    surface: SAND,
    raised: CREAM,
    line: INK,
    text: INK,
    soft: Color32::from_rgb(0x38, 0x4B, 0x3C),
    strip: SAGE_200,
    fill: SAGE_600,
    band: SAGE_300,
    rest: INK,
    relief: SAGE_600,
    chosen: INK,
    on_chosen: SAND,
    focus: INK,
    validate: Color32::from_rgb(0x10, 0x7C, 0x10),
    on_validate: Color32::WHITE,
    cancel: Color32::from_rgb(0xB3, 0x26, 0x1E),
    on_cancel: Color32::WHITE,
    pad_x: Color32::from_rgb(0x0E, 0x6F, 0xC0),
    on_pad_x: Color32::WHITE,
    pad_y: Color32::from_rgb(0xF2, 0xB1, 0x00),
    on_pad_y: INK,
};

/// The same family at night: the ink becomes the surface, and the sand writes on it.
const GREEN: Colours = Colours {
    page: Color32::from_rgb(0x1B, 0x26, 0x1E),
    surface: INK,
    raised: Color32::from_rgb(0x3F, 0x56, 0x45),
    line: SAGE_300,
    text: CREAM,
    soft: Color32::from_rgb(0xC3, 0xC9, 0xB0),
    strip: Color32::from_rgb(0x46, 0x5C, 0x4A),
    fill: SAGE_300,
    band: SAGE_600,
    rest: SAGE_600,
    relief: SAGE_300,
    chosen: SAND,
    on_chosen: INK,
    focus: CREAM,
    ..BEIGE
};

const STRONG: Colours = Colours {
    page: Color32::BLACK,
    surface: Color32::BLACK,
    raised: Color32::from_gray(50),
    line: Color32::WHITE,
    text: Color32::WHITE,
    soft: Color32::from_gray(225),
    strip: Color32::BLACK,
    fill: Color32::WHITE,
    band: Color32::from_gray(120),
    rest: Color32::BLACK,
    relief: Color32::BLACK,
    chosen: YELLOW,
    on_chosen: Color32::BLACK,
    focus: YELLOW,
    validate: YELLOW,
    on_validate: Color32::BLACK,
    cancel: Color32::WHITE,
    on_cancel: Color32::BLACK,
    pad_x: Color32::WHITE,
    on_pad_x: Color32::BLACK,
    pad_y: Color32::WHITE,
    on_pad_y: Color32::BLACK,
};

/// The letters of the titles.
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

/// The two typefaces of the design, inside the program. Hack has the characters that they miss, and the numbers of equal width.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, bytes: &'static [u8], tweak| {
        let data = FontData::from_static(bytes).tweak(tweak);
        fonts.font_data.insert(name.into(), Arc::new(data));
    };
    let bold = FontTweak {
        coords: VariationCoords::new([(b"wght", 700.0)]),
        // Its letters stand high on their line.
        y_offset_factor: 0.1,
        ..FontTweak::default()
    };
    add(
        "Josefin Sans",
        include_bytes!("../fonts/JosefinSans.ttf"),
        bold,
    );
    add(
        "Alfa Slab One",
        include_bytes!("../fonts/AlfaSlabOne-Regular.ttf"),
        FontTweak::default(),
    );
    add(
        "Hack",
        include_bytes!("../fonts/Hack-Regular.ttf"),
        FontTweak::default(),
    );
    for (family, names) in [
        (FontFamily::Proportional, &["Josefin Sans", "Hack"][..]),
        (FontFamily::Monospace, &["Hack"]),
        (
            FontFamily::Name("display".into()),
            &["Alfa Slab One", "Josefin Sans", "Hack"],
        ),
    ] {
        let names = names.iter().map(|name| (*name).to_owned()).collect();
        fonts.families.insert(family, names);
    }
    fonts
}

impl Style {
    pub fn of(settings: &Settings) -> Self {
        Self {
            text: settings.get(Opt::TextSize),
            look: match settings.get(Opt::MenuColours) {
                _ if settings.is_on(Opt::HighContrast) => Look::Strong,
                1 => Look::Light,
                _ => Look::Dark,
            },
            still: settings.is_on(Opt::LessMotion),
        }
    }

    /// The one that the menus have now.
    pub fn now(context: &egui::Context) -> Self {
        let known = context.data(|data| data.get_temp(Self::place()));
        known.unwrap_or_else(|| Self::of(&Settings::default()))
    }

    fn place() -> egui::Id {
        egui::Id::unique("style")
    }

    pub fn colours(self) -> &'static Colours {
        match self.look {
            Look::Dark => &GREEN,
            Look::Light => &BEIGE,
            Look::Strong => &STRONG,
        }
    }

    /// Behind a page. The game stays visible through it, unless the contrast must be high.
    pub fn page(self, over_a_game: bool) -> Color32 {
        let [r, g, b, _] = self.colours().page.to_array();
        let opacity = match self.look {
            _ if !over_a_game => 255,
            Look::Dark => 235,
            Look::Light => 245,
            Look::Strong => 255,
        };
        Color32::from_rgba_unmultiplied(r, g, b, opacity)
    }

    /// Does nothing when the menus already look like this.
    pub fn apply(self, context: &egui::Context) {
        let known: Option<Self> = context.data(|data| data.get_temp(Self::place()));
        if known == Some(self) {
            return;
        }
        if known.is_none() {
            context.set_fonts(fonts());
        }
        context.data_mut(|data| data.insert_temp(Self::place(), self));
        context.set_zoom_factor(self.text as f32 / 100.0);
        context.set_theme(match self.look {
            Look::Light => egui::Theme::Light,
            Look::Dark | Look::Strong => egui::Theme::Dark,
        });
        context.all_styles_mut(|style| {
            style.visuals = self.visuals();
            for (kind, font) in [
                (TextStyle::Small, FontId::proportional(17.0)),
                (TextStyle::Body, FontId::proportional(19.0)),
                (TextStyle::Button, FontId::proportional(19.0)),
                (TextStyle::Heading, display(32.0)),
            ] {
                style.text_styles.insert(kind, font);
            }
            style.spacing.item_spacing = [8.0, 8.0].into();
            style.spacing.button_padding = [12.0, 13.0].into();
            style.spacing.interact_size = [40.0, HEIGHT].into();
            style.spacing.slider_width = 150.0;
            if self.still {
                style.animation_time = 0.0;
                style.scroll_animation = egui::style::ScrollAnimation::none();
            } else {
                style.animation_time = RISES;
                style.scroll_animation = egui::Style::default().scroll_animation;
            }
        });
    }

    fn visuals(self) -> egui::Visuals {
        let colours = self.colours();
        let mut visuals = match self.look {
            Look::Light => egui::Visuals::light(),
            Look::Dark | Look::Strong => egui::Visuals::dark(),
        };
        visuals.panel_fill = colours.page;
        visuals.window_fill = colours.surface;
        visuals.window_stroke = Stroke::new(BORDER, colours.line);
        visuals.window_corner_radius = CornerRadius::same(CARD);
        visuals.menu_corner_radius = CornerRadius::same(CARD);
        // The relief of the design has one flat colour, without a halo.
        let shadow = egui::Shadow {
            offset: [0, 3],
            blur: 0,
            spread: 0,
            color: colours.rest,
        };
        (visuals.window_shadow, visuals.popup_shadow) = (shadow, shadow);
        visuals.extreme_bg_color = colours.surface;
        visuals.weak_text_color = Some(colours.soft);
        visuals.warn_fg_color = colours.text;
        visuals.selection.bg_fill = colours.chosen;
        visuals.selection.stroke = Stroke::new(BORDER, colours.on_chosen);
        visuals.text_cursor.blink = !self.still;
        let widgets = &mut visuals.widgets;
        let line = Stroke::new(BORDER, colours.line);
        for (widget, fill, stroke) in [
            (&mut widgets.noninteractive, colours.page, line),
            (&mut widgets.inactive, colours.surface, line),
            (&mut widgets.hovered, colours.raised, line),
            (
                &mut widgets.active,
                colours.raised,
                Stroke::new(SELECTED, colours.focus),
            ),
            (&mut widgets.open, colours.raised, line),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = stroke;
            widget.fg_stroke = Stroke::new(2.0, colours.text);
            widget.corner_radius = CornerRadius::same(KEY);
            widget.expansion = 0.0;
        }
        visuals
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part of the light of a white screen, as in WCAG 2.2.
    fn light(colour: Color32) -> f32 {
        let [r, g, b, _] = colour.to_array().map(|value| {
            let value = f32::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// The page above a game of one colour.
    fn above(page: Color32, game: Color32) -> Color32 {
        let part = f32::from(page.a()) / 255.0;
        let mix = |place: usize| {
            // The colours of egui are already multiplied by their opacity.
            let game = f32::from(game.to_array()[place]) * (1.0 - part);
            (f32::from(page.to_array()[place]) + game).round() as u8
        };
        Color32::from_rgb(mix(0), mix(1), mix(2))
    }

    /// The licence of a font travels with it: a font that `egui` would add by itself would come without one.
    #[test]
    fn every_font_has_its_licence_here() {
        assert!(FontDefinitions::default().font_data.is_empty());
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts");
        for name in fonts().font_data.keys() {
            let licence = folder.join(format!("LICENSE-{}", name.replace(' ', "")));
            assert!(licence.is_file(), "{name}");
        }
    }

    #[test]
    fn every_text_is_readable_above_any_game() {
        for look in [Look::Dark, Look::Light, Look::Strong] {
            let style = Style {
                text: 100,
                look,
                still: false,
            };
            let colours = style.colours();
            let least = if look == Look::Strong { 7.0 } else { 4.5 };
            let mut pairs = vec![
                ("chosen", colours.on_chosen, colours.chosen),
                ("surface", colours.text, colours.surface),
                ("raised", colours.text, colours.raised),
                ("strip", colours.text, colours.strip),
                ("hint", colours.soft, colours.surface),
                ("validate", colours.on_validate, colours.validate),
                ("cancel", colours.on_cancel, colours.cancel),
                ("X", colours.on_pad_x, colours.pad_x),
                ("Y", colours.on_pad_y, colours.pad_y),
            ];
            // The used part of a slider, and what is outlined, next to what is behind.
            for behind in [colours.surface, colours.raised] {
                assert!(contrast(colours.fill, behind) >= 3.0, "{look:?}");
                assert!(contrast(colours.focus, behind) >= 3.0, "{look:?}");
            }
            for game in [Color32::BLACK, Color32::WHITE] {
                let page = above(style.page(true), game);
                pairs.extend([("text", colours.text, page), ("soft", colours.soft, page)]);
                for edge in [colours.line, colours.focus] {
                    assert!(contrast(edge, page) >= 3.0, "{edge:?}, {look:?}");
                }
            }
            for (name, text, behind) in pairs {
                let contrast = contrast(text, behind);
                assert!(contrast >= least, "{name}, {look:?}: {contrast}");
            }
        }
    }
}
