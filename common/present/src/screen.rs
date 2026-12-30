//! The window as the graphics card sees it: the picture, then the menus above it.
//!
//! The way of a frame: shade numbers, coloured by `picture` on the processor, sent as one small texture, changed by a RetroArch
//! preset when one is chosen, then enlarged by `enlarge.wgsl`. The menus are drawn last, in the same pass.
//!
//! `wgpu` chooses Vulkan, Direct3D 12 or OpenGL. The environment variable `WGPU_BACKEND` can force one, to look for the cause of
//! a problem.

use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

use crate::enlarger::{Enlarger, Image, begin, wait};
use crate::picture::{Look, place};
use crate::retroarch::{Filter, WANTED};

/// The surface of the window, with what draws on it.
pub struct Screen {
    /// The name of the graphics card and of its driver.
    pub card: String,
    instance: wgpu::Instance,
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    enlarger: Enlarger,
    /// Draws screenshots, whose format is not always the one of the window.
    camera: Enlarger,
    /// Between the picture of the game and the two above.
    filter: Option<Filter>,
    /// Why the last filter cannot be used.
    pub refused: Option<String>,
    menus: egui_wgpu::Renderer,
}

/// What the menus want to draw.
pub struct Menus {
    pub textures: egui::TexturesDelta,
    pub shapes: Vec<egui::ClippedPrimitive>,
    pub pixels_per_point: f32,
}

impl Screen {
    pub fn new(window: Arc<Window>, display: OwnedDisplayHandle) -> Result<Self, Box<dyn Error>> {
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(display)),
        );
        let surface = instance.create_surface(window.clone())?;
        let adapter = wait(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        let (device, queue) = wait(adapter.request_device(&wgpu::DeviceDescriptor {
            // OpenGL offers less. The largest window is still the one the card allows.
            required_limits:
                wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            required_features: adapter.features() & WANTED,
            ..Default::default()
        }))?;
        let info = adapter.get_info();
        let (backend, driver) = (
            info.backend,
            format!("{} {}", info.driver, info.driver_info),
        );
        let card = format!("{} ({backend}, {})", info.name, driver.trim());
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("the graphics card cannot draw in this window")?;
        // The shaders give the final values themselves, and the menus are mixed the way they were designed.
        config.format = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|format| {
                matches!(
                    format,
                    wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm
                )
            })
            .ok_or("the graphics card offers no usual colour format")?;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);
        Ok(Self {
            enlarger: Enlarger::new(&device, config.format),
            camera: Enlarger::new(&device, wgpu::TextureFormat::Rgba8Unorm),
            filter: None,
            refused: None,
            menus: egui_wgpu::Renderer::new(&device, config.format, Default::default()),
            card,
            instance,
            window,
            surface,
            config,
            device,
            queue,
        })
    }

    pub fn largest_texture(&self) -> usize {
        self.device.limits().max_texture_dimension_2d as usize
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            (self.config.width, self.config.height) = (width, height);
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// Without waiting, the delay is shorter but the picture can be cut in two.
    pub fn wait_for_screen(&mut self, wait: bool) {
        let mode = if wait {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        if mode != self.config.present_mode {
            self.config.present_mode = mode;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn upload(&mut self, size: (u32, u32), pixels: &[u8]) {
        match &mut self.filter {
            Some(filter) => filter.upload(&self.device, &self.queue, size, pixels),
            None => self
                .enlarger
                .upload(&self.device, &self.queue, size, pixels),
        }
    }

    /// Uses a RetroArch preset from now on, or none.
    pub fn set_retroarch(&mut self, preset: Option<&Path>) {
        self.filter = None;
        match preset.map(|preset| Filter::open(preset, &self.device, &self.queue)) {
            Some(Ok(filter)) => self.filter = Some(filter),
            Some(Err(error)) => self.refused = Some(error.to_string()),
            None => {}
        }
    }

    /// Gives the picture to an enlarger through the RetroArch preset, and what it still has to do itself.
    fn filtered(&mut self, size: (u32, u32), look: &Look, camera: bool) -> Look {
        let Some(filter) = &mut self.filter else {
            return *look;
        };
        match filter.draw(&self.device, &self.queue, size) {
            Ok(Some(picture)) => {
                let enlarger = if camera {
                    &mut self.camera
                } else {
                    &mut self.enlarger
                };
                enlarger.show(&self.device, picture);
                look.without_filters()
            }
            Ok(None) => *look,
            Err(error) => {
                self.refused = Some(error.to_string());
                self.filter = None;
                *look
            }
        }
    }

    /// Where the next picture goes. `None` when the window cannot show it now.
    fn next(&mut self) -> Result<Option<wgpu::SurfaceTexture>, Box<dyn Error>> {
        use wgpu::CurrentSurfaceTexture::{
            Lost, Occluded, Outdated, Suboptimal, Success, Timeout, Validation,
        };
        Ok(match self.surface.get_current_texture() {
            Success(frame) | Suboptimal(frame) => Some(frame),
            // The next picture will do.
            Timeout | Occluded | Validation => None,
            Outdated => {
                self.surface.configure(&self.device, &self.config);
                self.window.request_redraw();
                None
            }
            Lost => {
                self.surface = self.instance.create_surface(self.window.clone())?;
                self.surface.configure(&self.device, &self.config);
                self.window.request_redraw();
                None
            }
        })
    }

    /// Shows nothing for one picture of the screen.
    pub fn darken(&mut self) -> Result<(), Box<dyn Error>> {
        if let Some(frame) = self.next()? {
            let mut encoder = self.device.create_command_encoder(&Default::default());
            // It starts with a black window.
            drop(begin(
                &mut encoder,
                &frame.texture.create_view(&Default::default()),
            ));
            self.queue.submit([encoder.finish()]);
            self.window.pre_present_notify();
            self.queue.present(frame);
        }
        Ok(())
    }

    /// Gives the time spent waiting for the screen and giving it the picture.
    pub fn draw(
        &mut self,
        size: (u32, u32),
        exact: bool,
        look: &Look,
        menus: Menus,
    ) -> Result<Duration, Box<dyn Error>> {
        // Even without a picture, the textures must reach the card: they are sent only once.
        for (id, changes) in &menus.textures.set {
            for change in changes {
                self.menus
                    .update_texture(&self.device, &self.queue, *id, change);
            }
        }
        let start = Instant::now();
        let next = self.next()?;
        let mut display = start.elapsed();
        if let Some(frame) = next {
            let window = (frame.texture.width(), frame.texture.height());
            let descriptor = egui_wgpu::ScreenDescriptor {
                size_in_pixels: window.into(),
                pixels_per_point: menus.pixels_per_point,
            };
            let mut encoder = self.device.create_command_encoder(&Default::default());
            self.menus.update_buffers(
                &self.device,
                &self.queue,
                &mut encoder,
                &menus.shapes,
                &descriptor,
            );
            let area = place(window, size, exact);
            let look = &self.filtered((area.width, area.height), look, false);
            {
                let view = frame.texture.create_view(&Default::default());
                let mut pass = begin(&mut encoder, &view).forget_lifetime();
                self.enlarger.draw(&self.queue, &mut pass, area, look);
                pass.set_viewport(0.0, 0.0, window.0 as f32, window.1 as f32, 0.0, 1.0);
                self.menus.render(&mut pass, &menus.shapes, &descriptor);
            }
            self.queue.submit([encoder.finish()]);
            self.window.pre_present_notify();
            let start = Instant::now();
            self.queue.present(frame);
            display += start.elapsed();
        }
        for id in &menus.textures.free {
            self.menus.free_texture(id);
        }
        Ok(display)
    }

    /// The picture as the window shows it, without the menus.
    pub fn capture(
        &mut self,
        size: (u32, u32),
        pixels: &[u8],
        exact: bool,
        look: &Look,
    ) -> Result<Image, Box<dyn Error>> {
        let area = place((self.config.width, self.config.height), size, exact);
        let target = (area.width.max(1), area.height.max(1));
        self.camera.upload(&self.device, &self.queue, size, pixels);
        let look = &self.filtered(target, look, true);
        self.camera.capture(&self.device, &self.queue, target, look)
    }
}
