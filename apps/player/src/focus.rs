//! Moves through the menus with a pad or the arrows: row after row, and the page follows. `egui` alone looks in a narrow direction,
//! which jumps over the rows that start further on the right, and it never scrolls.

use cartshard_present::egui::{
    Context, FocusDirection, Id, Key, LayerId, Rect, Response, ScrollArea, Ui,
};

/// How far a press moves a page that has nothing more to select in this direction.
const STEP: f32 = 60.0;
/// What stays visible above and below the selected entry.
const MARGIN: f32 = 8.0;

/// What the last press asks from the page.
#[derive(Clone, Copy, Default)]
struct Follow {
    /// Move by this distance. 0 is to show the selected entry.
    step: f32,
    /// The entry that was selected before.
    before: Option<Id>,
}

fn place() -> Id {
    Id::unique("follow")
}

/// When this entry is selected, the page shows all of `area`, which is larger.
pub fn belongs(entry: &Response, area: Rect) {
    if entry.has_focus() {
        entry.ctx.data_mut(|data| data.insert_temp(entry.id, area));
    }
}

fn side_place() -> Id {
    Id::unique("side")
}

/// A list next to the page: up and down stay in it, or in the page, and left and right go from one to the other.
pub fn side(ui: &Ui, area: Rect) {
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|data| data.insert_temp(side_place(), (pass, area)));
}

/// A part of a page that scrolls, with a wheel, or with a pad.
pub fn scrolled(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        content(ui);
        let Some(Follow { step, .. }) = ui.data(|data| data.get_temp(place())) else {
            return;
        };
        if step != 0.0 {
            return ui.scroll_with_delta([0.0, -step].into());
        }
        let focused = ui.memory(|memory| memory.focused());
        let entry = focused.and_then(|id| ui.ctx().read_response(id));
        let inside = |rect: &Rect| ui.min_rect().contains(rect.center());
        let whole = |entry: Response| {
            ui.data(|data| data.get_temp(entry.id))
                .unwrap_or(entry.rect)
        };
        if let Some(rect) = entry.map(whole).filter(inside) {
            ui.scroll_to_rect(rect.expand2([0.0, MARGIN].into()), None);
        }
    });
}

/// Once per picture, after the page. `writes` when the arrows belong to a long text. `true` when another entry was selected.
pub fn turn(ctx: &Context, writes: bool) -> bool {
    let asked = ctx.data_mut(|data| data.remove_temp::<Follow>(place()));
    let before = ctx.memory(|memory| memory.focused());
    let moved = asked.is_some_and(|asked| asked.before != before);
    let pressed = |key| ctx.input(|input| input.key_pressed(key));
    let (up, down) = (pressed(Key::ArrowUp), pressed(Key::ArrowDown));
    let mut step = 0.0;
    if (up || down) && !writes {
        ctx.memory_mut(|memory| memory.move_focus(FocusDirection::None));
        match next(ctx, down) {
            Some(id) => ctx.memory_mut(|memory| memory.request_focus(id)),
            None => step = if down { STEP } else { -STEP },
        }
    } else if [Key::ArrowLeft, Key::ArrowRight, Key::Tab].map(pressed) == [false; 3] {
        return moved;
    }
    ctx.data_mut(|data| data.insert_temp(place(), Follow { step, before }));
    ctx.request_repaint();
    moved
}

/// The closest entry of the next row.
fn next(ctx: &Context, down: bool) -> Option<Id> {
    let focused = ctx.memory(|memory| memory.focused());
    let pass = ctx.cumulative_pass_nr();
    let side: Option<(u64, Rect)> = ctx.data(|data| data.get_temp(side_place()));
    let side = side.filter(|(shown, _)| *shown == pass);
    ctx.viewport(|viewport| {
        let widgets = &viewport.this_pass.widgets;
        let from = focused.and_then(|id| Some((widgets.order(id)?.0, widgets.get(id)?.rect)));
        let entries = |layer| {
            let all = widgets.get_layer(layer);
            all.filter(|widget| widget.enabled && widget.sense.is_focusable())
        };
        let Some((layer, from)) = from else {
            return entries(LayerId::background()).next().map(|first| first.id);
        };
        let ahead = entries(layer).filter(|widget| match down {
            true => widget.rect.top() >= from.center().y,
            false => widget.rect.bottom() <= from.center().y,
        });
        let mut ahead: Vec<_> = ahead.map(|widget| (widget.id, widget.rect)).collect();
        if let Some((_, side)) = side {
            let inside = |rect: &Rect| side.contains(rect.center());
            let within = inside(&from);
            // From the top of the page, both can be reached. From the list, only the top can.
            if within || from.center().y > side.top() {
                ahead.retain(|(_, rect)| {
                    inside(rect) == within || within && rect.center().y < side.top()
                });
            }
        }
        let far = |rect: &Rect| (rect.center().y - from.center().y).abs();
        let (_, row) = ahead
            .iter()
            .min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b)))?;
        let aside = |rect: &Rect| {
            let gap = (rect.left() - from.right()).max(from.left() - rect.right());
            (gap.max(0.0), (rect.center().x - from.center().x).abs())
        };
        ahead
            .iter()
            .filter(|(_, rect)| rect.y_range().contains(row.center().y))
            .min_by(|(_, a), (_, b)| {
                aside(a)
                    .partial_cmp(&aside(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(id, _)| *id)
    })
}
