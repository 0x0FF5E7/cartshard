//! The window and its loop.
//!
//! One turn of the loop: read the pads, run the frames that are due, follow what the program wants, sleep until the next event
//! or the next frame. The machine, the menus and the drawing share this thread. The sound device has its own, and
//! so has the recompiler, inside the machine.
//!
//! The clock of the PC decides when a frame runs, not the screen: a console at 60.81 Hz keeps its speed on a screen of 60, 144
//! or 240 Hz. See [`crate::pace`].

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cartshard_core::{ConsoleInfo, SoundWrite};
use cartshard_sound::{SoundMode, Synth, Tone};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{Fullscreen, Icon, Window, WindowAttributes, WindowId};

use crate::calm::Calm;
use crate::chime::Chime;
use crate::controls::{Input, Mouse};
use crate::enlarger::Image;
use crate::menus::MenuInput;
use crate::pace::{Pace, Speed, dark_every, smooth_speed};
use crate::pads::{PadChange, Pads, vibration};
use crate::picture::{Look, Painter};
use crate::screen::Screen;
use crate::speaker::Speaker;
use crate::stages::{Stage, Stages, Time};

/// The size of the window when it is no longer maximized, whatever the density of the screen.
const RESTORED: LogicalSize<u32> = LogicalSize::new(1280, 800);
/// With the highest speed, the time given to the machine before the picture is shown.
const TURN: Duration = Duration::from_millis(12);
/// The longest side of the icon of the window.
const ICON: u32 = 64;
/// The same in the taskbar of Windows, which shows it larger.
#[cfg(windows)]
const TASKBAR: u32 = 256;
/// Pads have no event of their own in the window loop.
const PADS: Duration = Duration::from_millis(4);

/// The program shown in the window.
pub trait App {
    /// The console whose game is played, or a usual one.
    fn console(&self) -> &'static ConsoleInfo;

    /// Read at every turn, so any change is visible at once.
    fn view(&self) -> View;

    /// What the keyboard prints on a key, told before the key is pressed.
    fn key_name(&mut self, key: Input, name: &str);

    /// Something was pressed or released. `device` is empty for the keyboard and the mouse.
    /// `false` leaves it to the menus.
    fn input(&mut self, device: &str, input: Input, pressed: bool) -> bool;

    /// A pad went away. What it held is no longer pressed.
    fn unplugged(&mut self, device: &str);

    /// The window became the one in use, or stopped being it. The keys released meanwhile are never told.
    fn focused(&mut self, focused: bool);

    /// The picture of the window in the lists of the system. Asked once.
    fn icon(&self) -> Option<Image>;

    /// A file or a folder was dropped on the window.
    fn dropped(&mut self, file: PathBuf);

    /// One machine frame is due. `None` when nothing moves.
    fn frame(&mut self) -> Option<Heard<'_>>;

    /// Shade numbers of the picture. `None` without a game.
    fn picture(&self) -> Option<&[u8]>;

    /// Draws the menus above the picture. Called for each picture, even without a page: messages are menus too.
    fn menus(&mut self, ui: &mut egui::Ui);

    /// How long the input, the machine, the drawing and the display took. Told twice a second.
    fn times(&mut self, times: [Time; 4]);

    /// The sound that the menus ask for. Asked at every turn, and given once.
    fn chime(&mut self) -> Option<Chime>;

    /// The RetroArch preset cannot be used. The usual filters take its place.
    fn retroarch_refused(&mut self, reason: &str);

    /// The name of the graphics card and of its driver, told once.
    fn card(&mut self, name: &str);

    /// Asked once per turn: `true` to receive the next picture through `photo`.
    fn wants_photo(&mut self) -> bool;

    /// The picture as shown, without the menus.
    fn photo(&mut self, image: Image);
}

/// The sound of one frame.
pub struct Heard<'a> {
    /// What the game wrote to its sound chip, with the moment of each write.
    pub writes: &'a [SoundWrite],
    /// Every register, when the game did not come here by playing: after a load, for example.
    pub registers: Option<[u8; 16]>,
    /// `false` while the time goes back.
    pub audible: bool,
}

/// What the program wants to show and to play, as one value. The window compares it with the last one and only applies what
/// changed, so the program never has to tell what is new.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// Of the window.
    pub title: String,
    /// Close the window, and end [`run`].
    pub quit: bool,
    /// The menus receive the keys and the mouse.
    pub menu: bool,
    /// Without an edge, on one monitor. The mode of the screen never changes.
    pub fullscreen: bool,
    /// Number of the monitor for the full screen. 0 is the one where the window is.
    pub monitor: usize,
    /// Enlarge by a whole number, so that every pixel has the same size.
    pub exact: bool,
    /// Vertical synchronisation: no picture cut in two, for a longer delay.
    pub wait_for_screen: bool,
    /// Follow the rate of the screen, within what nobody can hear.
    pub smooth: bool,
    /// A dark picture between two others, for a clearer motion. Only on screens that are fast enough.
    pub dark: bool,
    /// Soften the flashes of the whole picture.
    pub calm: bool,
    /// Of the game.
    pub speed: Speed,
    /// Of the left stick, from 0 to 1.
    pub dead_zone: f32,
    /// Strength of the vibration of the pads, from 0 to 1.
    pub vibration: f32,
    /// Colours and filters.
    pub look: Look,
    /// The RetroArch preset that takes the place of the filters of the look.
    pub retroarch: Option<PathBuf>,
    /// How the game sounds.
    pub sound: Sound,
}

/// The choices of the player for the sound. They are given to the `Synth` of `cartshard-sound` at each frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    /// Original, clean or HD.
    pub mode: SoundMode,
    /// Of everything, from 0 to 1.
    pub volume: f32,
    /// Of each channel of the chip, from 0 to 1.
    pub channels: [f32; 3],
    /// Bass, treble, width and room.
    pub tone: Tone,
    /// Bring the loud and the soft sounds closer.
    pub night: bool,
}

/// Opens a window for `app`, until it wants to quit.
pub fn run(app: &mut dyn App) -> Result<(), Box<dyn Error>> {
    let events = EventLoop::new()?;
    let console = app.console();
    // A game without sound is better than no game.
    let speaker = Speaker::open()
        .inspect_err(|error| eprintln!("cartshard: no sound: {error}"))
        .ok();
    let mut player = Player {
        console,
        pace: Pace::new(console),
        synth: speaker
            .as_ref()
            .map(|speaker| Synth::new(console, speaker.rate)),
        speaker,
        view: app.view(),
        app,
        screen: None,
        menus: MenuInput::default(),
        pads: Pads::open(),
        painter: Painter::default(),
        calm: Calm::default(),
        painted: Duration::ZERO,
        start: Instant::now(),
        pixels: Vec::new(),
        samples: Vec::new(),
        steps: 0,
        turn: 0,
        stages: Stages::default(),
        again: Duration::ZERO,
        focused: true,
        next_try: Duration::ZERO,
        result: Ok(()),
    };
    events.run_app(&mut player)?;
    player.result
}

/// Everything that the loop needs.
struct Player<'a> {
    app: &'a mut dyn App,
    view: View,
    console: &'static ConsoleInfo,
    screen: Option<Screen>,
    menus: MenuInput,
    pads: Pads,
    pace: Pace,
    painter: Painter,
    calm: Calm,
    /// When the last picture of the game was painted.
    painted: Duration,
    start: Instant,
    pixels: Vec<u8>,
    speaker: Option<Speaker>,
    synth: Option<Synth>,
    samples: Vec<[f32; 2]>,
    /// Machine frames since the last picture.
    steps: u32,
    /// Pictures of the screen since the last dark one.
    turn: u32,
    /// When the menus want to be drawn again.
    again: Duration,
    focused: bool,
    /// When to look for a new sound device again.
    next_try: Duration,
    stages: Stages,
    result: Result<(), Box<dyn Error>>,
}

impl Player<'_> {
    fn open(&mut self, events: &ActiveEventLoop) -> Result<Screen, Box<dyn Error>> {
        let (width, height) = self.size();
        let attributes = attributes(&self.view.title, self.app.icon().as_ref())
            .with_min_inner_size(PhysicalSize::new(width, height));
        let window = Arc::new(events.create_window(attributes)?);
        let mut screen = Screen::new(window, events.owned_display_handle())?;
        self.app.card(&screen.card);
        screen.wait_for_screen(self.view.wait_for_screen);
        screen.set_retroarch(self.view.retroarch.as_deref());
        if self.view.fullscreen {
            set_fullscreen(&screen.window, &self.view);
        }
        Ok(screen)
    }

    /// Of the picture, in its own pixels.
    fn size(&self) -> (u32, u32) {
        (self.console.width as u32, self.console.height as u32)
    }

    fn stop(&mut self, events: &ActiveEventLoop, result: Result<(), Box<dyn Error>>) {
        self.result = result;
        events.exit();
    }

    fn now(&self) -> Duration {
        self.start.elapsed()
    }

    /// Pictures that the screen shows in a second.
    fn rate(&self) -> Option<f64> {
        let monitor = self.screen.as_ref()?.window.current_monitor()?;
        Some(f64::from(monitor.refresh_rate_millihertz()?) / 1000.0)
    }

    /// The speed asked by the program, adjusted to the screen when it is the normal one.
    fn speed(&self, view: &View) -> Speed {
        if view.speed != Speed::Times(1.0) || !view.smooth {
            return view.speed;
        }
        let rate = self.rate();
        Speed::Times(rate.map_or(1.0, |rate| smooth_speed(self.console, rate)))
    }

    /// `true` when it is the turn of a dark picture. Menus never flash, and only the screen gives a regular rhythm.
    fn is_dark_turn(&mut self) -> bool {
        let still = self.view.menu || !self.focused;
        let wanted = self.view.dark && self.view.wait_for_screen && !still;
        let every = self
            .rate()
            .filter(|_| wanted)
            .and_then(|rate| dark_every(self.console, rate));
        let Some(every) = every else {
            self.turn = 0;
            return false;
        };
        // Every picture of the screen counts, even when the game has nothing new.
        self.redraw();
        self.turn = (self.turn + 1) % every;
        self.turn == 0
    }

    fn redraw(&self) {
        if let Some(screen) = &self.screen {
            screen.window.request_redraw();
        }
    }

    /// Follows what the program wants to show.
    fn follow(&mut self, events: &ActiveEventLoop) {
        if !std::ptr::eq(self.console, self.app.console()) {
            self.console = self.app.console();
            self.pace = Pace::new(self.console);
            self.synth = self
                .speaker
                .as_ref()
                .map(|speaker| Synth::new(self.console, speaker.rate));
        }
        let mut view = self.app.view();
        if let (Some(chime), Some(speaker)) = (self.app.chime(), &self.speaker) {
            speaker.chime(chime, view.sound.volume);
        }
        view.speed = self.speed(&view);
        if view.quit {
            return self.stop(events, Ok(()));
        }
        if let Speed::Times(speed) = view.speed {
            let now = self.now();
            self.pace.set_speed(speed, now);
        }
        if view == self.view {
            return;
        }
        if let Some(screen) = &mut self.screen {
            if view.title != self.view.title {
                screen.window.set_title(&view.title);
            }
            if (view.fullscreen, view.monitor) != (self.view.fullscreen, self.view.monitor) {
                set_fullscreen(&screen.window, &view);
            }
            screen.wait_for_screen(view.wait_for_screen);
            if view.retroarch != self.view.retroarch {
                screen.set_retroarch(view.retroarch.as_deref());
            }
            screen
                .window
                .set_cursor_visible(view.menu || !view.fullscreen);
        }
        if view.menu && !self.view.menu {
            self.menus.ignore();
        }
        self.view = view;
        self.redraw();
    }

    fn pad_events(&mut self) {
        for event in self.pads.events(self.view.dead_zone) {
            match event.change {
                PadChange::Unplugged => self.app.unplugged(&event.pad),
                PadChange::Button(button, pressed) => {
                    let used = self.app.input(&event.pad, Input::Pad(button), pressed);
                    if !used && self.view.menu {
                        self.menus.pad(button, pressed);
                    }
                }
            }
            self.redraw();
        }
    }

    fn timed_frame(&mut self) -> bool {
        let start = self.now();
        let played = self.frame();
        if played {
            self.stages.add(Stage::Machine, self.now() - start);
        }
        played
    }

    fn run_due_frames(&mut self) {
        let now = self.now();
        let mut played = 0;
        match self.view.speed {
            Speed::Times(_) => {
                for _ in 0..self.pace.due(now) {
                    played += u32::from(self.timed_frame());
                }
            }
            Speed::Fastest => {
                let due = self.pace.due(now) > 0;
                while due && self.now() - now < TURN && self.timed_frame() {
                    played += 1;
                }
            }
        }
        if played > 0 {
            self.steps = self.steps.saturating_add(played);
            self.redraw();
        }
    }

    /// Runs a machine frame and plays its sound. `false` when nothing moves.
    fn frame(&mut self) -> bool {
        let Some(heard) = self.app.frame() else {
            self.pads.vibrate(0.0);
            return false;
        };
        if let (Some(synth), Some(speaker)) = (&mut self.synth, &self.speaker) {
            if let Some(registers) = heard.registers {
                synth.set_registers(&registers);
            }
            if let (true, Speed::Times(speed)) = (heard.audible, self.view.speed) {
                let Sound {
                    mode,
                    volume,
                    channels,
                    tone,
                    night,
                } = self.view.sound;
                synth.mode = mode;
                synth.tone = tone;
                synth.volumes = channels;
                synth.night = night;
                synth.volume = volume;
                synth.tempo = speed;
                self.samples.clear();
                synth.frame(heard.writes, speaker.speed(), &mut self.samples);
                speaker.push(&self.samples);
            } else {
                // Nothing is heard, but the chip must know what was written.
                self.samples.clear();
                synth.frame(heard.writes, 64.0, &mut self.samples);
            }
        }
        let noise = self.synth.as_ref().map_or(0.0, Synth::loudest_noise);
        self.pads.vibrate(vibration(noise, self.view.vibration));
        if self.view.look.flicker
            && let Some(shades) = self.app.picture()
        {
            self.painter.remember(shades);
        }
        true
    }

    /// After headphones are plugged in or removed, for example.
    fn replace_lost_speaker(&mut self) {
        if let Some(speaker) = &mut self.speaker
            && speaker.is_lost()
            && self.start.elapsed() >= self.next_try
        {
            self.next_try = self.start.elapsed() + Duration::from_secs(1);
            if let Ok(new) = Speaker::open() {
                if new.rate != speaker.rate {
                    self.synth = Some(Synth::new(self.console, new.rate));
                }
                *speaker = new;
            }
        }
    }

    fn draw(&mut self) -> Result<(), Box<dyn Error>> {
        let mut size = self.size();
        let now = self.now();
        let dark = self.is_dark_turn();
        let Some(screen) = &mut self.screen else {
            return Ok(());
        };
        if dark {
            return screen.darken();
        }
        let (menus, again) = self.menus.run(
            &screen.window,
            now,
            screen.largest_texture(),
            self.focused,
            |ui| self.app.menus(ui),
        );
        self.again = now.saturating_add(again);
        let look = self.app.view().look;
        // A picture of another size would not be the one of this console.
        let picture = self
            .app
            .picture()
            .filter(|shades| shades.len() == (size.0 * size.1) as usize);
        if let Some(shades) = picture {
            let scale =
                self.painter
                    .paint(shades, size.0 as usize, &look, self.steps, &mut self.pixels);
            size = (size.0 * scale, size.1 * scale);
            if self.view.calm {
                let since = now.saturating_sub(self.painted);
                self.calm.soften(&mut self.pixels, since.as_secs_f32());
            } else {
                self.calm.forget();
            }
            self.painted = now;
            self.steps = 0;
            screen.upload(size, &self.pixels);
        }
        if picture.is_some() && self.app.wants_photo() {
            let image = screen.capture(size, &self.pixels, self.view.exact, &look)?;
            self.app.photo(image);
        }
        let display = screen.draw(size, self.view.exact, &look, menus)?;
        let drawing = (self.start.elapsed() - now).saturating_sub(display);
        self.stages.add(Stage::Drawing, drawing);
        self.stages.add(Stage::Display, display);
        if let Some(reason) = screen.refused.take() {
            self.app.retroarch_refused(&reason);
            self.again = Duration::ZERO;
        }
        Ok(())
    }
}

/// The same image with no side longer than `largest`.
fn small(image: &Image, largest: u32) -> Image {
    let longest = image.width.max(image.height).max(1);
    let side = |side: u32| (side * largest / longest).clamp(1, side.max(1));
    let (width, height) = (side(image.width), side(image.height));
    let pixels = (0..width * height).flat_map(|place| {
        let x = place % width * image.width / width;
        let y = place / width * image.height / height;
        let at = ((y * image.width + x) * 4) as usize;
        image.pixels.get(at..at + 4).unwrap_or(&[0; 4]).to_vec()
    });
    Image {
        width,
        height,
        pixels: pixels.collect(),
    }
}

/// The window as it opens: it always takes the whole screen, with its title bar.
fn attributes(title: &str, icon: Option<&Image>) -> WindowAttributes {
    let drawn = |largest| {
        let image = small(icon?, largest);
        Icon::from_rgba(image.pixels, image.width, image.height).ok()
    };
    let attributes = Window::default_attributes()
        .with_title(title)
        .with_inner_size(RESTORED)
        .with_maximized(true)
        .with_window_icon(drawn(ICON));
    #[cfg(windows)]
    let attributes = {
        use winit::platform::windows::WindowAttributesExtWindows;
        attributes.with_taskbar_icon(drawn(TASKBAR))
    };
    attributes
}

fn set_fullscreen(window: &Window, view: &View) {
    let monitor = view
        .monitor
        .checked_sub(1)
        .and_then(|number| window.available_monitors().nth(number));
    window.set_fullscreen(view.fullscreen.then_some(Fullscreen::Borderless(monitor)));
}

impl ApplicationHandler for Player<'_> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.screen.is_none() {
            match self.open(events) {
                Ok(screen) => self.screen = Some(screen),
                Err(error) => self.stop(events, Err(error)),
            }
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {
        if self.screen.is_some() {
            // As late as possible before the frames, for the shortest delay.
            let start = self.now();
            self.pad_events();
            self.stages.add(Stage::Input, self.now() - start);
            self.run_due_frames();
            if let Some(times) = self.stages.take(self.now()) {
                self.app.times(times);
            }
            self.replace_lost_speaker();
            if self.now() >= self.again {
                self.again = Duration::MAX;
                self.redraw();
            }
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        self.follow(events);
        let next = self.pace.next().min(self.again).min(self.now() + PADS);
        events.set_control_flow(ControlFlow::WaitUntil(self.start + next));
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let pressed = |state: ElementState| state == ElementState::Pressed;
        if let WindowEvent::KeyboardInput { event, .. } = &event
            && let PhysicalKey::Code(key) = event.physical_key
            && let Key::Character(name) = event.key_without_modifiers()
            && event.state.is_pressed()
        {
            self.app.key_name(Input::Key(key), &name);
        }
        let input = match &event {
            WindowEvent::KeyboardInput { event, .. } if !event.repeat => match event.physical_key {
                PhysicalKey::Code(key) => Some((Input::Key(key), pressed(event.state))),
                PhysicalKey::Unidentified(_) => None,
            },
            WindowEvent::MouseInput { state, button, .. } => match button {
                MouseButton::Left => Some(Mouse::Left),
                MouseButton::Right => Some(Mouse::Right),
                MouseButton::Middle => Some(Mouse::Middle),
                MouseButton::Back => Some(Mouse::Back),
                MouseButton::Forward => Some(Mouse::Forward),
                MouseButton::Other(_) => None,
            }
            .map(|button| (Input::Mouse(button), pressed(*state))),
            WindowEvent::MouseWheel { delta, .. } => {
                let up = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(delta) => delta.y as f32,
                };
                (up != 0.0).then_some({
                    let turn = if up > 0.0 {
                        Mouse::WheelUp
                    } else {
                        Mouse::WheelDown
                    };
                    (Input::Mouse(turn), true)
                })
            }
            _ => None,
        };
        let used = input.is_some_and(|(input, pressed)| self.app.input("", input, pressed));
        if !used
            && let Some(screen) = &self.screen
            && (self.view.menu || !matches!(event, WindowEvent::KeyboardInput { .. }))
        {
            self.menus.window_event(&screen.window, &event);
            if self.view.menu
                && !matches!(event, WindowEvent::RedrawRequested | WindowEvent::Moved(_))
            {
                screen.window.request_redraw();
            }
        }
        match event {
            WindowEvent::CloseRequested => self.stop(events, Ok(())),
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.app.focused(focused);
            }
            WindowEvent::DroppedFile(file) => self.app.dropped(file),
            WindowEvent::Resized(size) => {
                if let Some(screen) = &mut self.screen {
                    screen.resize(size.width, size.height);
                }
                self.redraw();
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.draw() {
                    self.stop(events, Err(error));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_opens_as_large_as_the_screen_and_stays_large_when_restored() {
        let attributes = attributes("Cartshard", None);
        assert!(attributes.maximized);
        let restored = attributes.inner_size.unwrap().to_logical::<f64>(1.0);
        assert!(restored.width >= 1280.0 && restored.height >= 720.0);
        assert!(attributes.window_icon.is_none());
    }

    #[test]
    fn an_icon_keeps_its_shape_and_is_never_enlarged() {
        let image = |width: u32, height: u32| Image {
            width,
            height,
            pixels: (0..width * height)
                .flat_map(|at| [(at % width) as u8, 0, 0, 255])
                .collect(),
        };
        let icon = small(&image(200, 100), 64);
        assert_eq!((icon.width, icon.height), (64, 32));
        assert_eq!(icon.pixels.len(), 64 * 32 * 4);
        assert_eq!((icon.pixels[0], icon.pixels[63 * 4]), (0, 196));
        let icon = small(&image(16, 8), 64);
        assert_eq!((icon.width, icon.height), (16, 8));
        assert_eq!(small(&image(3000, 1), 64).height, 1);
    }
}
