//! What surrounds the picture of the game: the artwork of its sheet, or a simple frame.

use cartshard_present::egui::{Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
use cartshard_present::place;

use crate::library::Art;
use crate::menus::art_texture;
use crate::program::Program;
use crate::settings::Opt;

const FRAME: Color32 = Color32::from_rgb(28, 28, 32);
const EDGE: Color32 = Color32::from_rgb(58, 58, 66);

/// Everything around `hole`, in four parts.
fn around(window: Rect, hole: Rect) -> [Rect; 4] {
    let part = |left, top, right, bottom| {
        Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom))
    };
    [
        part(window.left(), window.top(), window.right(), hole.top()),
        part(
            window.left(),
            hole.bottom(),
            window.right(),
            window.bottom(),
        ),
        part(window.left(), hole.top(), hole.left(), hole.bottom()),
        part(hole.right(), hole.top(), window.right(), hole.bottom()),
    ]
}

/// Draws under the menus, and never on the picture.
pub fn show(p: &mut Program, ui: &Ui) {
    let Some(playing) = &p.playing else {
        return;
    };
    let hash = playing.hash;
    let artwork = match p.settings.get(Opt::Bezel) {
        0 => match art_texture(p, ui, &hash, Art::Bezel) {
            Some(texture) => Some(texture),
            None => return,
        },
        1 => None,
        _ => return,
    };
    let window = ui.ctx().content_rect();
    let points = ui.ctx().pixels_per_point();
    let pixels = |length: f32| (length * points).round() as u32;
    let info = p.info();
    let scale = p.look().scale();
    let picture = (info.width as u32 * scale, info.height as u32 * scale);
    let exact = p.settings.get(Opt::PictureSize) == 0;
    let area = place(
        (pixels(window.width()), pixels(window.height())),
        picture,
        exact,
    );
    let corner = Pos2::new(area.x as f32, area.y as f32) / points;
    let hole = Rect::from_min_size(
        corner,
        Vec2::new(area.width as f32, area.height as f32) / points,
    );
    let parts = around(window, hole);
    let parts = parts.into_iter().filter(Rect::is_positive);
    let painter = ui.painter();
    let Some(texture) = artwork else {
        for part in parts {
            painter.rect_filled(part, CornerRadius::ZERO, FRAME);
        }
        let stroke = Stroke::new(2.0, EDGE);
        painter.rect_stroke(hole, CornerRadius::ZERO, stroke, StrokeKind::Outside);
        return;
    };
    // The artwork fills the window and keeps its shape. What does not fit is cut on both sides.
    let size = texture.resolution_vec2();
    let size = size * (window.size() / size).max_elem();
    let whole = Rect::from_center_size(window.center(), size);
    for part in parts {
        let place = |corner: Pos2| ((corner - whole.min) / size).to_pos2();
        let uv = Rect::from_min_max(place(part.min), place(part.max));
        painter.image(texture.id(), part, uv, Color32::WHITE);
    }
}
