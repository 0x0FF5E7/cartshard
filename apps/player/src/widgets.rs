//! The components of the "Rétro Console" design, drawn with `egui`. Only the selected entry rises, with the thickest outline.

use std::sync::Arc;

use cartshard_present::egui::text::{LayoutJob, TextFormat};
use cartshard_present::egui::{
    self, Align2, Color32, CornerRadius, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind,
    TextStyle, TextureHandle, Ui, Vec2, Widget, WidgetInfo, pos2, vec2,
};

use crate::focus;
use crate::icons::Icon;
use crate::style::{BORDER, CARD, Colours, HEIGHT, KEY, SELECTED, Style, display};

/// Both ends are half circles.
const PILL: u8 = 20;
/// Side of an icon next to a text.
const ICON: f32 = 20.0;
/// The reflection on the selected entry: a cycle in seconds, and when it starts to cross.
const SHINE: (f64, f64) = (4.0, 2.8);

pub fn colours(ui: &Ui) -> &'static Colours {
    Style::now(ui.ctx()).colours()
}

fn paint_text(ui: &Ui, area: Rect, align: Align2, galley: Arc<egui::Galley>, colour: Color32) {
    let place = align.align_size_within_rect(galley.size(), area);
    ui.painter().galley(place.min, galley, colour);
}

/// These signs are small and low in the letters of the design: they come from the other typeface.
const SIGNS: [char; 3] = ['×', '+', '↺'];

fn layout(ui: &Ui, text: &str, style: TextStyle, width: f32) -> Arc<egui::Galley> {
    let font = style.resolve(ui.style());
    let usual = TextFormat {
        line_height: Some(font.size),
        valign: egui::Align::Center,
        ..TextFormat::simple(font.clone(), Color32::PLACEHOLDER)
    };
    let mut large = usual.clone();
    large.font_id = egui::FontId::monospace(font.size * 1.25);
    let mut job = LayoutJob::default();
    job.wrap.max_width = width.max(20.0);
    for part in text.split_inclusive(SIGNS) {
        let end = part.trim_end_matches(SIGNS);
        job.append(end, 0.0, usual.clone());
        job.append(&part[end.len()..], 0.0, large.clone());
    }
    ui.painter().layout_job(job)
}

/// A box with its relief. The answer is where it is now: the selected one rises, and the one being pressed goes down.
fn relief(ui: &Ui, area: Rect, radius: u8, fill: Option<Color32>, entry: &Response) -> Rect {
    let style = Style::now(ui.ctx());
    let colours = style.colours();
    let selected = entry.has_focus();
    let up = ui.ctx().animate_bool(entry.id, selected);
    let pressed = entry.is_pointer_button_down_on();
    let now = area.translate(vec2(0.0, if pressed { 2.0 } else { -3.0 * up }));
    let painter = ui.painter();
    if !pressed {
        let under = if selected {
            colours.relief
        } else {
            colours.rest
        };
        painter.rect_filled(area.translate(vec2(0.0, 3.0)), radius, under);
    }
    let fill = fill.unwrap_or(if selected || entry.hovered() {
        colours.raised
    } else {
        colours.surface
    });
    painter.rect(
        now,
        radius,
        fill,
        edge(colours, selected),
        StrokeKind::Inside,
    );
    if selected && !style.still {
        shine(ui, now);
    }
    now
}

fn edge(colours: &Colours, selected: bool) -> Stroke {
    if selected {
        Stroke::new(SELECTED, colours.focus)
    } else {
        Stroke::new(BORDER, colours.line)
    }
}

/// A reflection that crosses the selected entry from time to time.
fn shine(ui: &Ui, area: Rect) {
    let (cycle, start) = SHINE;
    let time = ui.input(|input| input.time) % cycle;
    if time < start {
        let left = std::time::Duration::from_secs_f64(start - time);
        return ui.ctx().request_repaint_after(left);
    }
    ui.ctx().request_repaint();
    let part = ((time - start) / (cycle - start)) as f32;
    let inside = area.shrink(SELECTED + 1.0);
    let lean = inside.height() * 0.3;
    let x = inside.left() - 20.0 - lean + part * (inside.width() + 40.0 + 2.0 * lean);
    let corners = vec![
        pos2(x + lean, inside.top()),
        pos2(x + lean + 16.0, inside.top()),
        pos2(x + 16.0, inside.bottom()),
        pos2(x, inside.bottom()),
    ];
    let light = Color32::from_white_alpha(70);
    let painter = ui.painter();
    let painter = painter.with_clip_rect(inside.intersect(painter.clip_rect()));
    painter.add(Shape::convex_polygon(corners, light, Stroke::NONE));
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Face {
    /// As wide as its text.
    Key,
    /// As wide as the page.
    Row,
    /// The one that accepts.
    Validate,
    /// The one that cancels.
    Cancel,
}

/// Something to press.
pub struct Press {
    label: String,
    icon: Option<Icon>,
    face: Face,
    chosen: Option<bool>,
}

impl<T: Into<String>> From<T> for Press {
    fn from(label: T) -> Self {
        Self {
            label: label.into(),
            icon: None,
            face: Face::Key,
            chosen: None,
        }
    }
}

impl Press {
    pub fn new(label: impl Into<String>) -> Self {
        label.into().into()
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn row(mut self) -> Self {
        self.face = Face::Row;
        self
    }

    pub fn validate(mut self) -> Self {
        self.face = Face::Validate;
        self
    }

    pub fn cancel(mut self) -> Self {
        self.face = Face::Cancel;
        self
    }

    /// It stays pressed, or not.
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = Some(chosen);
        self
    }
}

impl Widget for Press {
    fn ui(self, ui: &mut Ui) -> Response {
        let colours = colours(ui);
        let chosen = self.chosen == Some(true);
        let row = self.face == Face::Row;
        let side = if row { 16.0 } else { 14.0 };
        let before = self.icon.map_or(0.0, |_| ICON + 9.0);
        let around = 2.0 * side + before;
        // Alone on a new line when there is not enough room after the others.
        let galley = layout(
            ui,
            &self.label,
            TextStyle::Button,
            ui.max_rect().width() - around,
        );
        let size = vec2(
            if row {
                ui.available_width()
            } else {
                galley.size().x + around
            },
            (galley.size().y + 18.0).max(if row { 46.0 } else { HEIGHT }),
        );
        let (area, entry) = ui.allocate_exact_size(size, Sense::click());
        let enabled = ui.is_enabled();
        entry.widget_info(|| match self.chosen {
            Some(on) => WidgetInfo::selected(Role::Button, enabled, on, &self.label),
            None => WidgetInfo::labeled(Role::Button, enabled, &self.label),
        });
        if ui.is_rect_visible(area.expand(6.0)) {
            let (fill, ink) = match self.face {
                Face::Validate => (Some(colours.validate), colours.on_validate),
                Face::Cancel => (Some(colours.cancel), colours.on_cancel),
                _ if chosen && !entry.has_focus() => (Some(colours.chosen), colours.on_chosen),
                _ => (None, colours.text),
            };
            let radius = if row { CARD } else { PILL };
            let area = relief(ui, area, radius, fill, &entry);
            let mut ink = ink;
            if chosen && entry.has_focus() {
                let inside = area.shrink(SELECTED + 2.0);
                ui.painter().rect_filled(inside, radius - 7, colours.chosen);
                ink = colours.on_chosen;
            }
            let inside = area.shrink2(vec2(side, 0.0));
            if let Some(icon) = self.icon {
                let place = Align2::LEFT_CENTER.align_size_within_rect(Vec2::splat(ICON), inside);
                icon.paint(ui.painter(), place, ink);
            }
            let text = inside.with_min_x(inside.left() + before);
            paint_text(ui, text, Align2::LEFT_CENTER, galley, ink);
        }
        entry
    }
}

pub fn press(ui: &mut Ui, label: impl Into<Press>) -> Response {
    ui.add(label.into())
}

/// One choice among a few, in a pill of one line. The answer is the one that was pressed. When there is not enough room, only the
/// icons stay, then only the choice in use, between two arrows.
pub fn segments(
    ui: &mut Ui,
    items: impl IntoIterator<Item = (Option<Icon>, String, bool)>,
) -> Option<usize> {
    const SIDE: f32 = 13.0;
    const GAP: f32 = 4.0;
    let colours = colours(ui);
    let most = ui.max_rect().width() - 2.0 * INSIDE;
    let items: Vec<_> = items.into_iter().collect();
    let sized = |ui: &Ui, short: bool| {
        let one = |(icon, label, on): &(Option<Icon>, String, bool)| {
            let named = !short || *on;
            let galley = named.then(|| layout(ui, label, TextStyle::Button, f32::INFINITY));
            let text = galley.as_ref().map_or(0.0, |galley| galley.size().x);
            let between = if named { 7.0 } else { 0.0 };
            let before = icon.map_or(0.0, |_| ICON + between);
            (2.0 * SIDE + before + text, galley)
        };
        items.iter().map(one).collect::<Vec<_>>()
    };
    let fits = |sizes: &[(f32, Option<Arc<egui::Galley>>)]| {
        let all: f32 = sizes.iter().map(|(width, _)| width + GAP).sum();
        all - GAP <= most
    };
    let mut sizes = sized(ui, false);
    if !fits(&sizes) && items.iter().all(|(icon, ..)| icon.is_some()) {
        sizes = sized(ui, true);
    }
    if !fits(&sizes) {
        return arrows(ui, &items);
    }
    let width = sizes.iter().map(|(width, _)| width + GAP).sum::<f32>() - GAP;
    let size = vec2(width.max(0.0) + 2.0 * INSIDE, HEIGHT);
    let (area, group) = ui.allocate_exact_size(size, Sense::hover());
    let edges = edge(colours, false);
    let radius = (size.y / 2.0) as u8;
    ui.painter()
        .rect(area, radius, colours.surface, edges, StrokeKind::Inside);
    let mut pressed = None;
    let mut left = area.left() + INSIDE;
    for (index, ((icon, label, on), (width, galley))) in items.into_iter().zip(sizes).enumerate() {
        let place = Rect::from_min_size(
            pos2(left, area.top() + INSIDE),
            vec2(width, HEIGHT - 2.0 * INSIDE),
        );
        left += width + GAP;
        let mut entry = ui.interact(place, group.id.with(index), Sense::click());
        let enabled = ui.is_enabled();
        entry.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, on, &label));
        if galley.is_none() {
            entry = entry.on_hover_text(&label);
        }
        if entry.clicked() {
            pressed = Some(index);
        }
        let ink = part(ui, place, on, &entry);
        let mut text = place.shrink2(vec2(SIDE, 0.0));
        if let Some(icon) = icon {
            let place = Align2::LEFT_CENTER.align_size_within_rect(Vec2::splat(ICON), text);
            icon.paint(ui.painter(), place, ink);
            text = text.with_min_x(text.left() + ICON + 7.0);
        }
        if let Some(galley) = galley {
            paint_text(ui, text, Align2::LEFT_CENTER, galley, ink);
        }
    }
    pressed
}

/// Between the edge of a pill and what it holds.
const INSIDE: f32 = 4.0 + BORDER;

/// A part of a pill that can be pressed. The answer is the colour of what is written on it.
fn part(ui: &Ui, place: Rect, on: bool, entry: &Response) -> Color32 {
    let colours = colours(ui);
    let radius = ((place.height() / 2.0) as u8).min(PILL);
    let selected = entry.has_focus();
    let painter = ui.painter();
    if selected || entry.hovered() && !on {
        painter.rect_filled(place, radius, colours.raised);
    }
    if on {
        let gap = if selected { SELECTED } else { 0.0 };
        painter.rect_filled(place.shrink(gap), radius, colours.chosen);
    }
    if selected {
        let edge = edge(colours, true);
        painter.rect_stroke(place.expand(1.0), radius, edge, StrokeKind::Inside);
    }
    if on { colours.on_chosen } else { colours.text }
}

/// The choice in use, between two arrows that go to the one before and to the next one.
fn arrows(ui: &mut Ui, items: &[(Option<Icon>, String, bool)]) -> Option<usize> {
    const ARROW: f32 = 32.0;
    let colours = colours(ui);
    let most = ui.max_rect().width() - 2.0 * (INSIDE + ARROW + 6.0);
    let used = items.iter().position(|(_, _, on)| *on);
    let names = items.iter().map(|(_, label, _)| {
        let galley = layout(ui, label, TextStyle::Button, f32::INFINITY);
        galley.size().x
    });
    // As wide as the longest choice, so the arrows stay in place.
    let width = names.fold(0.0, f32::max).min(most);
    let size = vec2(width + 2.0 * (INSIDE + ARROW + 6.0), HEIGHT);
    let (area, group) = ui.allocate_exact_size(size, Sense::hover());
    let edges = edge(colours, false);
    ui.painter().rect(
        area,
        (HEIGHT / 2.0) as u8,
        colours.surface,
        edges,
        StrokeKind::Inside,
    );
    let last = items.len().checked_sub(1)?;
    let before = used.map_or(last, |used| used.checked_sub(1).unwrap_or(last));
    let after = used.map_or(0, |used| if used == last { 0 } else { used + 1 });
    let inside = area.shrink(INSIDE);
    let mut pressed = None;
    for (index, place, tip) in [
        (before, inside.with_max_x(inside.left() + ARROW), -1.0),
        (after, inside.with_min_x(inside.right() - ARROW), 1.0),
    ] {
        let entry = ui.interact(place, group.id.with(tip as i32), Sense::click());
        let enabled = ui.is_enabled();
        let name = &items.get(index)?.1;
        entry.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
        if entry.clicked() {
            pressed = Some(index);
        }
        let ink = part(ui, place, false, &entry);
        let tip = vec2(4.0 * tip, 0.0);
        let points = [-7.0, 0.0, 7.0].map(|y| {
            let side = if y == 0.0 { tip } else { -tip };
            place.center() + side + vec2(0.0, y)
        });
        let line = Stroke::new(BORDER, ink);
        ui.painter().line(points.to_vec(), line);
    }
    if let Some((_, label, _)) = used.and_then(|used| items.get(used)) {
        let galley = layout(ui, label, TextStyle::Button, width);
        paint_text(ui, area, Align2::CENTER_CENTER, galley, colours.text);
    }
    pressed
}

/// The outline of something that does not rise.
fn ring(ui: &Ui, area: Rect, radius: u8, entry: &Response) {
    if entry.has_focus() {
        let edge = edge(colours(ui), true);
        ui.painter()
            .rect_stroke(area, radius, edge, StrokeKind::Inside);
    }
}

/// On or off, at once.
pub fn switch(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    let size = vec2(62.0, 34.0);
    let (area, mut entry) = ui.allocate_exact_size(size, Sense::click());
    if entry.clicked() {
        *on = !*on;
        entry.mark_changed();
    }
    let enabled = ui.is_enabled();
    entry.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, *on, name));
    if ui.is_rect_visible(area) {
        let colours = colours(ui);
        let part = ui.ctx().animate_bool(entry.id.with("switch"), *on);
        let (fill, knob) = if *on {
            (colours.chosen, colours.on_chosen)
        } else if entry.hovered() || entry.has_focus() {
            (colours.raised, colours.line)
        } else {
            (colours.surface, colours.line)
        };
        let radius = (size.y / 2.0) as u8;
        let painter = ui.painter();
        painter.rect(area, radius, fill, edge(colours, false), StrokeKind::Inside);
        let x = egui::lerp(area.left() + 17.0..=area.right() - 17.0, part);
        painter.circle_filled(pos2(x, area.center().y), 10.0, knob);
        if entry.has_focus() {
            // Outside, so that it also shows around a switch that is on.
            let gap = Stroke::new(2.0, colours.page);
            painter.rect_stroke(area, radius, gap, StrokeKind::Outside);
        }
        ring(ui, area.expand(2.0 + SELECTED), radius + 7, &entry);
    }
    entry
}

/// A choice in a list, with its text.
pub fn check(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    const BOX: f32 = 26.0;
    let before = BOX + 10.0;
    let width = ui.max_rect().width() - before - 8.0;
    let galley = layout(ui, label, TextStyle::Body, width);
    let size = vec2(
        before + galley.size().x + 8.0,
        galley.size().y.max(HEIGHT - 4.0),
    );
    let (area, mut entry) = ui.allocate_exact_size(size, Sense::click());
    if entry.clicked() {
        *on = !*on;
        entry.mark_changed();
    }
    let enabled = ui.is_enabled();
    entry.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, *on, label));
    if ui.is_rect_visible(area) {
        let colours = colours(ui);
        let place = Align2::LEFT_CENTER.align_size_within_rect(Vec2::splat(BOX), area);
        let place = place.translate(vec2(2.0, 0.0));
        let fill = if entry.has_focus() || entry.hovered() {
            colours.raised
        } else {
            colours.surface
        };
        let painter = ui.painter();
        painter.rect(place, 8, fill, edge(colours, false), StrokeKind::Inside);
        if *on {
            painter.rect_filled(place, 8, colours.chosen);
            Icon::Check.paint(painter, place.shrink(4.0), colours.on_chosen);
        }
        ring(ui, area.expand2(vec2(4.0, 0.0)), KEY, &entry);
        let text = area.with_min_x(area.left() + before);
        paint_text(ui, text, Align2::LEFT_CENTER, galley, colours.text);
    }
    entry
}

/// A number, with a handle to move and a field to write in.
pub fn slider(ui: &mut Ui, value: &mut i32, range: (i32, i32), step: i32, unit: &str, name: &str) {
    let (least, most) = range;
    let handle = ui.scope(|ui| {
        // `egui` moves the value. The drawing is the one of the design.
        let widgets = &mut ui.visuals_mut().widgets;
        for widget in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
        ] {
            widget.bg_fill = Color32::TRANSPARENT;
            widget.bg_stroke = Stroke::NONE;
            widget.fg_stroke = Stroke::NONE;
        }
        let slider = egui::Slider::new(value, least..=most)
            .step_by(step.into())
            .show_value(false);
        ui.add(slider)
    });
    let entry = handle.inner;
    entry.widget_info(|| WidgetInfo::slider(true, f64::from(*value), name));
    let entry = entry.accessible_name(name);
    let area = entry.rect;
    if ui.is_rect_visible(area) {
        let colours = colours(ui);
        let radius = area.height() / 2.5;
        let part = (*value - least) as f32 / (most - least).max(1) as f32;
        let x = egui::lerp(area.left() + radius..=area.right() - radius, part);
        let rail = Rect::from_center_size(area.center(), vec2(area.width(), 16.0));
        let painter = ui.painter();
        painter.rect_filled(rail, 8, colours.surface);
        painter.rect_filled(rail.with_max_x(x), 8, colours.fill);
        painter.rect_stroke(rail, 8, edge(colours, false), StrokeKind::Inside);
        let selected = entry.has_focus();
        let centre = pos2(x, area.center().y);
        let under = if selected {
            colours.relief
        } else {
            colours.rest
        };
        painter.circle_filled(centre + vec2(0.0, 3.0), 14.0, under);
        let fill = if selected || entry.hovered() {
            colours.raised
        } else {
            colours.surface
        };
        let knob = Rect::from_center_size(centre, Vec2::splat(28.0));
        painter.rect(knob, 14, fill, edge(colours, selected), StrokeKind::Inside);
    }
    let number = egui::DragValue::new(value)
        .range(least..=most)
        .speed(f64::from(step) * 0.2)
        .suffix(unit);
    ui.add(number).accessible_name(name);
}

/// The size of the letters of a title.
pub fn title_size(ui: &Ui) -> f32 {
    match ui.max_rect().width() {
        ..400.0 => 26.0,
        400.0..900.0 => 34.0,
        _ => 46.0,
    }
}

/// The name of a page, with its three bands.
pub fn heading(ui: &mut Ui, label: &str) {
    let style = Style::now(ui.ctx());
    let colours = style.colours();
    let mut size = title_size(ui);
    let width = ui.available_width();
    // A long title has smaller letters, to leave the page to its content.
    let galley = loop {
        let galley = ui.painter().layout(
            label.to_uppercase(),
            display(size),
            Color32::PLACEHOLDER,
            width - 4.0,
        );
        if galley.rows.len() == 1 || size <= 20.0 {
            break galley;
        }
        size -= 2.0;
    };
    let text = galley.size();
    let (area, entry) = ui.allocate_exact_size(vec2(width, text.y + 3.0), Sense::hover());
    entry.widget_info(|| WidgetInfo::labeled(Role::Label, true, label));
    let painter = ui.painter();
    if colours.band != colours.line && colours.rest != colours.page {
        painter.galley(area.min + vec2(3.0, 3.0), galley.clone(), colours.band);
    }
    painter.galley(area.min, galley, colours.text);
    bands(ui, area.with_min_x(area.left() + text.x + 22.0));
}

/// Three lines, in the room that is left.
pub fn bands(ui: &Ui, area: Rect) {
    if area.width() < 40.0 {
        return;
    }
    let colours = colours(ui);
    for (place, colour) in [colours.band, colours.relief, colours.line]
        .into_iter()
        .enumerate()
    {
        let y = area.center().y + (place as f32 - 1.0) * 8.0;
        let line = Rect::from_center_size(pos2(area.center().x, y), vec2(area.width(), 4.0));
        ui.painter().rect_filled(line, 2, colour);
    }
}

/// Between two parts of a page.
pub fn rule(ui: &mut Ui) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::hover());
    ui.painter().rect_filled(area, 1, colours(ui).band);
}

/// A text with one sentence on each line.
pub fn lines(ui: &mut Ui, text: &str, soft: bool) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let ends = |pair: [char; 2]| matches!(pair, ['.' | '?' | '!', ' ']);
        let mut from = 0;
        let mut before = ' ';
        for (at, letter) in text.char_indices() {
            if ends([before, letter]) {
                sentence(ui, &text[from..at], soft);
                from = at + 1;
            }
            before = letter;
        }
        sentence(ui, &text[from..], soft);
    });
}

fn sentence(ui: &mut Ui, text: &str, soft: bool) {
    if soft {
        ui.label(egui::RichText::new(text).small().weak());
    } else {
        ui.label(text);
    }
}

/// The place of a folder or a file, on one line. Its end is cut when it is too long: the pointer shows all of it.
pub fn path(ui: &mut Ui, path: &std::path::Path) {
    let text = egui::RichText::new(path.display().to_string())
        .small()
        .weak();
    ui.add(egui::Label::new(text).truncate());
}

/// A box that holds other things.
pub fn panel<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    let colours = colours(ui);
    let frame = egui::Frame::new()
        .fill(colours.surface)
        .stroke(Stroke::new(BORDER, colours.line))
        .corner_radius(CARD)
        .inner_margin(12.0)
        .shadow(egui::Shadow {
            offset: [0, 3],
            blur: 0,
            spread: 0,
            color: colours.rest,
        });
    frame.show(ui, content).inner
}

/// What the buttons of the pad do, as on the pad.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    Validate,
    Cancel,
    X,
    Y,
}

/// A button of the player, and what it does here. It can be pressed with a mouse too, and never takes the selection.
pub fn hint(ui: &mut Ui, sign: Sign, key: &str, pad: bool, label: &str) -> Response {
    let colours = colours(ui);
    let disc = pad && key.chars().count() <= 2;
    let name = layout(ui, key, TextStyle::Small, f32::INFINITY);
    let text = layout(ui, label, TextStyle::Button, f32::INFINITY);
    let wide = if disc { 26.0 } else { name.size().x + 16.0 };
    let size = vec2(wide + 8.0 + text.size().x, 30.0);
    let (area, entry) = ui.allocate_exact_size(size, Sense::CLICK);
    let place = Align2::LEFT_CENTER.align_size_within_rect(vec2(wide, 26.0), area);
    let mut ink = colours.text;
    if disc {
        let (fill, on) = match sign {
            Sign::Validate => (colours.validate, colours.on_validate),
            Sign::Cancel => (colours.cancel, colours.on_cancel),
            Sign::X => (colours.pad_x, colours.on_pad_x),
            Sign::Y => (colours.pad_y, colours.on_pad_y),
        };
        ui.painter().circle_filled(place.center(), 13.0, fill);
        ink = on;
    } else {
        let corners = CornerRadius {
            nw: KEY,
            ..CornerRadius::same(5)
        };
        let edge = Stroke::new(2.0, colours.line);
        ui.painter()
            .rect_stroke(place, corners, edge, StrokeKind::Inside);
    }
    paint_text(ui, place, Align2::CENTER_CENTER, name, ink);
    let after = area.with_min_x(place.right() + 8.0);
    paint_text(ui, after, Align2::LEFT_CENTER, text, colours.text);
    entry
}

/// A command, and the keys that give it, for the reminder above the game.
pub fn command(ui: &mut Ui, width: f32, label: &str, keys: &[String]) {
    let colours = colours(ui);
    let (area, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    let mut right = area.right();
    for key in keys.iter().rev() {
        let galley = layout(ui, key, TextStyle::Small, f32::INFINITY);
        let size = vec2((galley.size().x + 14.0).max(28.0), 26.0);
        let place = Rect::from_min_size(pos2(right - size.x, area.top() + 1.0), size);
        let line = Stroke::new(2.0, colours.line);
        ui.painter()
            .rect(place, 7, colours.raised, line, StrokeKind::Inside);
        paint_text(ui, place, Align2::CENTER_CENTER, galley, colours.text);
        right = place.left() - 5.0;
    }
    let galley = layout(ui, label, TextStyle::Small, f32::INFINITY);
    paint_text(ui, area, Align2::LEFT_CENTER, galley, colours.text);
}

/// A game of the library.
pub struct Tile<'a> {
    pub name: &'a str,
    pub picture: Option<&'a TextureHandle>,
    pub favourite: bool,
    /// What its two small buttons do.
    pub labels: [&'a str; 2],
}

/// The three parts of a tile that can be pressed.
pub struct Tiled {
    pub play: Response,
    pub favourite: Response,
    pub sheet: Response,
}

impl Tile<'_> {
    const NAME: f32 = 34.0;
    const STRIP: f32 = 40.0;

    pub fn show(self, ui: &mut Ui, width: f32) -> Tiled {
        let colours = colours(ui);
        let size = vec2(width, width * 0.72 + Self::NAME + Self::STRIP);
        let (area, whole) = ui.allocate_exact_size(size, Sense::hover());
        let (top, strip) = area.split_top_bottom_at_y(area.bottom() - Self::STRIP);
        let (left, right) = strip.split_left_right_at_fraction(0.5);
        let part = |place, name| ui.interact(place, whole.id.with(name), Sense::click());
        let tiled = Tiled {
            play: part(top, "play"),
            favourite: part(left, "favourite"),
            sheet: part(right, "sheet"),
        };
        focus::belongs(&tiled.play, area);
        let [favourite, sheet] = self.labels.map(|label| format!("{label}: {}", self.name));
        let (play, star) = (&tiled.play, self.favourite);
        play.widget_info(|| WidgetInfo::labeled(Role::Button, true, self.name));
        let info = || WidgetInfo::selected(Role::CheckBox, true, star, &favourite);
        tiled.favourite.widget_info(info);
        let info = || WidgetInfo::labeled(Role::Button, true, &sheet);
        tiled.sheet.widget_info(info);
        if !ui.is_rect_visible(area.expand(6.0)) {
            return tiled;
        }

        let now = relief(ui, area, CARD, None, play);
        let moved = now.min - area.min;
        let (strip, left, right) = (
            strip.translate(moved),
            left.translate(moved),
            right.translate(moved),
        );
        let selected = play.has_focus();
        let (fill, ink) = if selected {
            (colours.chosen, colours.on_chosen)
        } else {
            (colours.strip, colours.text)
        };
        let border = edge(colours, selected).width;
        let bottom = CornerRadius {
            sw: CARD - border as u8,
            se: CARD - border as u8,
            ..CornerRadius::ZERO
        };
        let painter = ui.painter();
        let inside = Rect::from_min_max(
            strip.min + vec2(border, 0.0),
            strip.max - Vec2::splat(border),
        );
        painter.rect_filled(inside, bottom, fill);
        if !selected {
            let line = Stroke::new(BORDER, colours.line);
            painter.hline(inside.x_range(), inside.top(), line);
        }
        for (place, icon, entry) in [
            (left, Icon::Star, &tiled.favourite),
            (right, Icon::Sheet, &tiled.sheet),
        ] {
            let mut ink = ink;
            let key = place.shrink2(vec2(6.0, 5.0));
            if entry.has_focus() || entry.hovered() {
                painter.rect_filled(key, KEY, colours.raised);
                ink = colours.text;
            }
            let centre = Rect::from_center_size(place.center(), Vec2::splat(ICON));
            if icon == Icon::Star && star {
                icon.paint_full(painter, centre, ink);
            } else {
                icon.paint(painter, centre, ink);
            }
            ring(ui, key, KEY, entry);
        }

        let top = top.translate(moved).shrink(BORDER + 7.0);
        let art = top.with_max_y(top.bottom() - Self::NAME + 8.0);
        match self.picture {
            Some(texture) => {
                let size = texture.resolution_vec2();
                let scale = (art.size() / size.max(Vec2::splat(1.0))).min_elem();
                let place = Rect::from_center_size(art.center(), size * scale);
                egui::Image::new(texture)
                    .corner_radius(8)
                    .paint_at(ui, place);
            }
            None => cartridge(ui, art, self.name),
        }
        let font = TextStyle::Button.resolve(ui.style());
        let mut job = LayoutJob::simple(
            self.name.to_owned(),
            font,
            Color32::PLACEHOLDER,
            top.width(),
        );
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.halign = egui::Align::Center;
        let galley = painter.layout_job(job);
        let name = top.with_min_y(art.bottom());
        let y = name.center().y - galley.size().y / 2.0 + 2.0;
        painter.galley(pos2(name.center().x, y), galley, colours.text);
        tiled
    }
}

/// For a game without a picture: a cartridge with its first letter.
pub fn cartridge(ui: &Ui, area: Rect, name: &str) {
    let colours = colours(ui);
    let height = area.height().min(area.width());
    let body = Rect::from_center_size(area.center(), vec2(height * 0.84, height));
    let painter = ui.painter();
    let edge = Stroke::new(BORDER, colours.line);
    let shell = body.with_max_y(body.bottom() - height * 0.1);
    // The contacts come out below, under a label with two grooves above it.
    let side = body.width() * 0.14;
    let foot = Rect::from_min_max(
        pos2(body.left() + side, body.center().y),
        pos2(body.right() - side, body.bottom()),
    );
    painter.rect(foot, 3, colours.fill, edge, StrokeKind::Inside);
    for part in 1..5 {
        let x = egui::lerp(foot.x_range(), part as f32 / 5.0);
        painter.vline(x, foot.y_range(), Stroke::new(2.0, colours.line));
    }
    painter.rect(shell, 8, colours.band, edge, StrokeKind::Inside);
    for part in [0.09, 0.16] {
        let groove = shell.x_range().shrink(body.width() * 0.3);
        let y = shell.top() + height * part;
        painter.hline(groove, y, Stroke::new(2.0, colours.line));
    }
    let label = Rect::from_min_max(
        pos2(shell.left() + side, shell.top() + height * 0.23),
        pos2(shell.right() - side, shell.bottom() - height * 0.09),
    );
    painter.rect(label, 5, colours.surface, edge, StrokeKind::Inside);
    let letter = name.chars().next().unwrap_or('?').to_uppercase();
    let letter = painter.layout_no_wrap(
        letter.to_string(),
        display(height * 0.36),
        Color32::PLACEHOLDER,
    );
    paint_text(ui, label, Align2::CENTER_CENTER, letter, colours.text);
}

/// A message that goes away alone.
pub fn toast(ui: &mut Ui, content: impl FnOnce(&mut Ui, Color32)) {
    let colours = colours(ui);
    egui::Frame::new()
        .fill(colours.chosen)
        .corner_radius(22)
        .inner_margin(egui::Margin::symmetric(18, 11))
        .shadow(egui::Shadow {
            offset: [0, 6],
            blur: 0,
            spread: 0,
            color: colours.relief,
        })
        .show(ui, |ui| content(ui, colours.on_chosen));
}

/// The steps already done, and the one being done.
pub fn steps(ui: &mut Ui, now: usize, all: usize) {
    let colours = colours(ui);
    let (area, _) = ui.allocate_exact_size(vec2(all as f32 * 52.0, 14.0), Sense::hover());
    for step in 0..all {
        let corner = area.min + vec2(step as f32 * 52.0, 0.0);
        let place = Rect::from_min_size(corner, vec2(44.0, 14.0));
        let fill = if step < now {
            colours.chosen
        } else {
            colours.surface
        };
        let edge = edge(colours, false);
        ui.painter().rect(place, 7, fill, edge, StrokeKind::Inside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn choices_never_go_to_a_second_line() {
        let names = ["Picture", "Filters", "Sound", "Controls", "Accessibility"];
        for icon in [None, Some(Icon::Pad)] {
            for width in (240..900).step_by(20) {
                let context = egui::Context::default();
                Style::of(&Settings::default()).apply(&context);
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(width as f32, 600.0),
                    )),
                    ..Default::default()
                };
                let mut used = Rect::NOTHING;
                let drawn = |ui: &mut Ui| {
                    let items = names.map(|name| (icon, name.to_owned(), name == "Sound"));
                    segments(ui, items);
                    used = ui.min_rect();
                };
                context.run_ui(input, drawn).drop_without_applying_deltas();
                assert!(used.height() <= HEIGHT + 1.0, "{width}: {used:?}");
                assert!(used.width() <= width as f32, "{width}: {used:?}");
            }
        }
    }
}
