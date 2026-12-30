//! Gives the keyboard, the mouse and the pads to the menus.
//!
//! `egui` knows no pad. A button becomes the key that does the same, so each page works with a pad without any code of its own.

use std::time::Duration;

use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{ModifiersState, PhysicalKey};
use winit::window::Window;

use crate::controls::Pad;
use crate::screen::Menus;

/// The height of a window that shows the menus at their usual size. They are larger in a higher one, so a large screen is easy to
/// read from far away.
const USUAL: f64 = 900.0;

/// Pixels for one unit of the menus, before the size of the text that the player chose.
fn density(window: &Window) -> f64 {
    larger(window.scale_factor(), window.inner_size().height)
}

fn larger(factor: f64, height: u32) -> f64 {
    factor * (f64::from(height) / factor / USUAL).clamp(1.0, 3.0)
}

/// The events since the last picture, and the menus themselves.
#[derive(Default)]
pub struct MenuInput {
    context: egui::Context,
    events: Vec<Event>,
    pointer: Pos2,
    modifiers: Modifiers,
}

impl MenuInput {
    /// Pixels for one unit of the menus. The menus choose the size of their text.
    fn scale(&self, window: &Window) -> f64 {
        density(window) * f64::from(self.context.zoom_factor())
    }

    /// Mouse moves are always followed, so that the pointer is right when a menu opens.
    pub fn window_event(&mut self, window: &Window, event: &WindowEvent) {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let position = position.to_logical::<f32>(self.scale(window));
                self.pointer = Pos2::new(position.x, position.y);
                self.events.push(Event::PointerMoved(self.pointer));
            }
            WindowEvent::CursorLeft { .. } => self.events.push(Event::PointerGone),
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => PointerButton::Primary,
                    MouseButton::Right => PointerButton::Secondary,
                    MouseButton::Middle => PointerButton::Middle,
                    _ => return,
                };
                self.events.push(Event::PointerButton {
                    pos: self.pointer,
                    button,
                    pressed: *state == ElementState::Pressed,
                    modifiers: self.modifiers,
                });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (unit, delta) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => {
                        (egui::MouseWheelUnit::Line, Vec2::new(*x, *y))
                    }
                    MouseScrollDelta::PixelDelta(delta) => {
                        let delta = delta.to_logical::<f32>(self.scale(window));
                        (egui::MouseWheelUnit::Point, Vec2::new(delta.x, delta.y))
                    }
                };
                self.events.push(Event::MouseWheel {
                    unit,
                    delta,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: self.modifiers,
                });
            }
            WindowEvent::ModifiersChanged(state) => {
                let state = state.state();
                self.modifiers = Modifiers {
                    alt: state.contains(ModifiersState::ALT),
                    ctrl: state.contains(ModifiersState::CONTROL),
                    shift: state.contains(ModifiersState::SHIFT),
                    mac_cmd: false,
                    command: state.contains(ModifiersState::CONTROL),
                };
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let physical = match event.physical_key {
                    PhysicalKey::Code(code) => Key::from_name(&format!("{code:?}")),
                    PhysicalKey::Unidentified(_) => None,
                };
                // The letter of the user's own layout, or the place of the key for the others.
                let key = match &event.logical_key {
                    winit::keyboard::Key::Character(text) => Key::from_name(text),
                    winit::keyboard::Key::Named(name) => Key::from_name(&format!("{name:?}")),
                    _ => None,
                };
                let pressed = event.state == ElementState::Pressed;
                if let Some(key) = key.or(physical) {
                    self.key(key, pressed, event.repeat);
                }
                if let Some(text) = &event.text
                    && pressed
                    && !self.modifiers.command
                    && !text.chars().any(char::is_control)
                {
                    self.events.push(Event::Text(text.to_string()));
                }
            }
            _ => {}
        }
    }

    /// The cross and the stick move between the entries, and A chooses. LT chooses too, RT goes to the next entry and RB to the one
    /// before, so each hand can do everything alone.
    pub fn pad(&mut self, button: Pad, pressed: bool) {
        let key = match button {
            Pad::Up | Pad::StickUp => Key::ArrowUp,
            Pad::Down | Pad::StickDown => Key::ArrowDown,
            Pad::Left | Pad::StickLeft => Key::ArrowLeft,
            Pad::Right | Pad::StickRight => Key::ArrowRight,
            Pad::A | Pad::LT => Key::Enter,
            Pad::RT | Pad::RB => Key::Tab,
            _ => return,
        };
        let known = self.modifiers;
        self.modifiers.shift |= button == Pad::RB;
        self.key(key, pressed, false);
        self.modifiers = known;
    }

    fn key(&mut self, key: Key, pressed: bool, repeat: bool) {
        self.events.push(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat,
            modifiers: self.modifiers,
        });
    }

    /// Forgets what was pressed while no menu was open.
    pub fn ignore(&mut self) {
        self.events
            .retain(|event| matches!(event, Event::PointerMoved(_) | Event::PointerGone));
    }

    /// Runs the menus. The second value says when they want to be drawn again.
    pub fn run(
        &mut self,
        window: &Window,
        now: Duration,
        largest_texture: usize,
        focused: bool,
        menus: impl FnMut(&mut egui::Ui),
    ) -> (Menus, Duration) {
        let scale = self.scale(window) as f32;
        let size = window.inner_size();
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(size.width as f32, size.height as f32) / scale,
            )),
            max_texture_side: Some(largest_texture),
            time: Some(now.as_secs_f64()),
            events: std::mem::take(&mut self.events),
            focused,
            ..Default::default()
        };
        if let Some(viewport) = input.viewports.get_mut(&input.viewport_id) {
            viewport.native_pixels_per_point = Some(density(window) as f32);
        }
        let output = self.context.run_ui(input, menus);
        let again = output
            .viewport_output
            .values()
            .map(|viewport| viewport.repaint_delay)
            .min()
            .unwrap_or(Duration::MAX);
        let menus = Menus {
            shapes: self
                .context
                .tessellate(output.shapes, output.pixels_per_point),
            textures: output.textures_delta,
            pixels_per_point: output.pixels_per_point,
        };
        (menus, again)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menus_are_larger_on_a_larger_screen() {
        for (factor, height, wanted) in [
            (1.0, 600, 1.0),
            (1.0, 900, 1.0),
            (1.0, 1080, 1.2),
            (1.0, 2160, 2.4),
            // Windows already makes everything twice as large.
            (2.0, 2160, 2.4),
            (2.0, 1200, 2.0),
            (1.0, 0, 1.0),
        ] {
            assert_eq!(larger(factor, height), wanted, "{factor} {height}");
        }
    }
}
