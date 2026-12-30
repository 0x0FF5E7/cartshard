//! Enlarges the picture with the graphics card.
//!
//! `Look` in `enlarge.wgsl` and the numbers written by [`Enlarger::draw`] are the same structure: their order must stay equal.

use std::error::Error;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;

use crate::picture::{Area, Look};

/// The shader `enlarge.wgsl`, ready to draw one picture on one kind of target.
pub struct Enlarger {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    look: wgpu::Buffer,
    picture: Option<(wgpu::Texture, wgpu::BindGroup)>,
    /// The picture was made here, so it can be written again.
    own: bool,
}

/// Numbers of the structure `Look` in the shader, with its padding.
const LOOK: usize = 20;

/// A picture of four bytes per pixel.
pub struct Image {
    /// In pixels.
    pub width: u32,
    /// In pixels.
    pub height: u32,
    /// Red, green, blue and opacity, line after line.
    pub pixels: Vec<u8>,
}

impl Enlarger {
    /// `target` must not be an sRGB format: the shader already gives the final values.
    pub fn new(device: &wgpu::Device, target: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("enlarge.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("enlarge"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: None,
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: None,
                compilation_options: Default::default(),
                targets: &[Some(target.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            look: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("look"),
                size: (LOOK * 4) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            picture: None,
            own: false,
        }
    }

    /// Sends a picture of four bytes per pixel to the card.
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        pixels: &[u8],
    ) {
        let known = self.picture.as_ref().map(|(texture, _)| texture);
        let known = known.filter(|texture| self.own && is_of(texture, size));
        let picture = known.cloned().unwrap_or_else(|| {
            let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
            texture(device, size, wgpu::TextureFormat::Rgba8UnormSrgb, usage)
        });
        send(queue, &picture, pixels);
        self.show(device, &picture);
        self.own = true;
    }

    /// Takes a picture that is already on the card, in an sRGB format.
    pub fn show(&mut self, device: &wgpu::Device, picture: &wgpu::Texture) {
        self.own = false;
        if matches!(&self.picture, Some((known, _)) if known == picture) {
            return;
        }
        let view = picture.create_view(&Default::default());
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("picture"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                entry(0, wgpu::BindingResource::TextureView(&view)),
                entry(1, wgpu::BindingResource::Sampler(&self.sampler)),
                entry(2, self.look.as_entire_binding()),
            ],
        });
        self.picture = Some((picture.clone(), group));
    }

    /// Draws the picture in a part of the target. Nothing happens before the first picture.
    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        area: Area,
        look: &Look,
    ) {
        let Some((texture, group)) = &self.picture else {
            return;
        };
        if area.width == 0 || area.height == 0 {
            return;
        }
        let [x, y, width, height] =
            [area.x, area.y, area.width, area.height].map(|value| value as f32);
        let paper = look.theme[0].map(|value| {
            let value = f32::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        });
        let numbers: [f32; LOOK] = [
            texture.width() as f32,
            texture.height() as f32,
            width,
            height,
            paper[0],
            paper[1],
            paper[2],
            1.0,
            look.grid,
            look.brightness,
            look.contrast,
            look.saturation,
            look.gamma,
            look.warmth,
            look.shadow,
            look.lines,
            look.glow,
            look.curve,
            look.scale() as f32,
            0.0,
        ];
        queue.write_buffer(&self.look, 0, numbers.map(f32::to_le_bytes).as_flattened());
        pass.set_viewport(x, y, width, height, 0.0, 1.0);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// The enlarged picture as an image. The target format of the enlarger must be `Rgba8Unorm`.
    pub fn capture(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        (width, height): (u32, u32),
        look: &Look,
    ) -> Result<Image, Box<dyn Error>> {
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let line = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture"),
            size: u64::from(line) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = begin(&mut encoder, &target.create_view(&Default::default()));
            let area = Area {
                x: 0,
                y: 0,
                width,
                height,
            };
            self.draw(queue, &mut pass, area, look);
        }
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(line),
                    rows_per_image: None,
                },
            },
            target.size(),
        );
        queue.submit([encoder.finish()]);
        let (send, receive) = std::sync::mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = send.send(result);
        });
        device.poll(wgpu::PollType::wait_indefinitely())?;
        receive.recv()??;
        let bytes = buffer.get_mapped_range(..)?;
        let pixels = bytes
            .chunks(line as usize)
            .flat_map(|bytes| &bytes[..width as usize * 4])
            .copied()
            .collect();
        Ok(Image {
            width,
            height,
            pixels,
        })
    }
}

pub fn texture(
    device: &wgpu::Device,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("picture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

pub fn is_of(texture: &wgpu::Texture, size: (u32, u32)) -> bool {
    (texture.width(), texture.height()) == size
}

/// Writes a picture of four bytes per pixel in a texture of the same size.
pub fn send(queue: &wgpu::Queue, texture: &wgpu::Texture, pixels: &[u8]) {
    queue.write_texture(
        texture.as_image_copy(),
        pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(texture.width() * 4),
            rows_per_image: None,
        },
        texture.size(),
    );
}

/// Starts drawing on a black target.
pub fn begin<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("picture"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}

/// Waits for an answer of the graphics card.
pub fn wait<F: Future>(future: F) -> F::Output {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: std::sync::Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(std::sync::Arc::new(Unpark(std::thread::current())));
    let mut future = std::pin::pin!(future);
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut Context::from_waker(&waker)) {
            return output;
        }
        std::thread::park();
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const PLAIN: Look = Look::PLAIN;
    /// Two pixels by one.
    const PICTURE: [u8; 8] = [90, 80, 100, 255, 250, 20, 30, 255];

    /// One for all the tests, like in the player. Some Vulkan loaders crash when threads open and close several at once.
    pub fn gpu() -> &'static (wgpu::Device, wgpu::Queue) {
        static GPU: std::sync::OnceLock<(wgpu::Device, wgpu::Queue)> = std::sync::OnceLock::new();
        GPU.get_or_init(|| {
            let descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
            let instance = wgpu::Instance::new(descriptor);
            let adapter = wait(instance.request_adapter(&Default::default())).unwrap();
            wait(adapter.request_device(&Default::default())).unwrap()
        })
    }

    /// Pixels of an area of this size, without their opacity.
    fn draw(look: &Look, width: u32, height: u32) -> Vec<[u8; 3]> {
        let (device, queue) = gpu();
        let mut enlarger = Enlarger::new(device, wgpu::TextureFormat::Rgba8Unorm);
        enlarger.upload(device, queue, (2, 1), &PICTURE);
        let image = enlarger
            .capture(device, queue, (width, height), look)
            .unwrap();
        assert_eq!((image.width, image.height), (width, height));
        image.pixels.chunks(4).map(|p| [p[0], p[1], p[2]]).collect()
    }

    fn close(a: [u8; 3], b: [u8; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1)
    }

    #[test]
    fn a_whole_number_scale_keeps_every_colour() {
        let out = draw(&PLAIN, 14, 7);
        for (i, &pixel) in out.iter().enumerate() {
            let expected = if i % 14 < 7 {
                [90, 80, 100]
            } else {
                [250, 20, 30]
            };
            assert!(close(pixel, expected), "{i}: {pixel:?}");
        }
    }

    #[test]
    fn another_scale_mixes_only_the_pixel_on_the_edge() {
        let out = draw(&PLAIN, 9, 4);
        assert!(close(out[3], [90, 80, 100]) && close(out[5], [250, 20, 30]));
        assert!((100..245).contains(&out[4][0]), "{:?}", out[4]);
    }

    #[test]
    fn the_grid_draws_one_light_line_per_pixel_and_stays_away_from_small_pictures() {
        let look = Look { grid: 1.0, ..PLAIN };
        let out = draw(&look, 8, 4);
        // The second line of the screen, inside the picture pixels.
        let line = &out[8..16];
        assert!(line[0][1] > 150 && line[4][1] > 150, "{line:?}");
        for x in [1, 2, 3] {
            assert!(close(line[x], [90, 80, 100]), "{line:?}");
        }
        assert!(out[..8].iter().all(|pixel| pixel[1] > 150));
        assert_eq!(draw(&look, 4, 2), draw(&PLAIN, 4, 2));
    }

    #[test]
    fn each_picture_setting_goes_in_its_direction() {
        let first = |look: Look| draw(&look, 2, 1)[0].map(i32::from);
        let plain = first(PLAIN);
        let sum = |pixel: [i32; 3]| pixel.iter().sum::<i32>();
        assert!(
            sum(first(Look {
                brightness: 0.5,
                ..PLAIN
            })) > sum(plain) + 20
        );
        assert!(
            sum(first(Look {
                brightness: -0.5,
                ..PLAIN
            })) < sum(plain) - 20
        );
        assert!(
            sum(first(Look {
                gamma: 0.5,
                ..PLAIN
            })) > sum(plain) + 20
        );
        assert!(
            sum(first(Look {
                contrast: 0.5,
                ..PLAIN
            })) < sum(plain) - 10,
            "a dark colour gets darker"
        );
        let warm = first(Look {
            warmth: 1.0,
            ..PLAIN
        });
        assert!(warm[0] > plain[0] && warm[2] < plain[2]);
        let [r, g, b] = first(Look {
            saturation: -1.0,
            ..PLAIN
        });
        assert!((r - g).abs() <= 1 && (g - b).abs() <= 1);
    }

    #[test]
    fn a_wide_picture_is_captured_without_its_padding() {
        // 101 pixels are not a multiple of what the card copies.
        let out = draw(&PLAIN, 101, 3);
        assert!(close(out[0], [90, 80, 100]) && close(out[302], [250, 20, 30]));
    }

    #[test]
    fn a_dark_pixel_leaves_a_shadow_on_its_right_only() {
        let look = Look {
            shadow: 1.0,
            ..PLAIN
        };
        let [plain, shadow] = [PLAIN, look].map(|look| draw(&look, 32, 16));
        let line = |out: &[[u8; 3]]| out[8 * 32..9 * 32].to_vec();
        let (plain, shadow) = (line(&plain), line(&shadow));
        // The picture is dark, then light.
        assert!(close(shadow[2], plain[2]), "the dark side stays");
        assert!(shadow[17][0] < plain[17][0] - 10, "{shadow:?}");
        assert!(
            close(shadow[30], plain[30]),
            "far from the edge, nothing changes"
        );
    }

    #[test]
    fn scanlines_darken_between_the_lines_and_stay_away_from_small_pictures() {
        let look = Look {
            lines: 1.0,
            ..PLAIN
        };
        let [plain, lines] = [PLAIN, look].map(|look| draw(&look, 16, 8));
        let column = |out: &[[u8; 3]]| {
            (0..8)
                .map(|y| i32::from(out[y * 16 + 12][0]))
                .collect::<Vec<_>>()
        };
        let (plain, lines) = (column(&plain), column(&lines));
        assert!(
            lines[0] < plain[0] - 60 && lines[7] < plain[7] - 60,
            "{lines:?}"
        );
        assert!((lines[4] - plain[4]).abs() < 12, "{lines:?}");
        assert_eq!(draw(&look, 4, 2), draw(&PLAIN, 4, 2));
    }

    #[test]
    fn the_glow_lights_what_is_near_a_light_pixel() {
        let look = Look { glow: 1.0, ..PLAIN };
        let [plain, glow] = [PLAIN, look].map(|look| draw(&look, 32, 16));
        let at = 8 * 32 + 14;
        assert!(
            glow[at][0] > plain[at][0] + 5,
            "{:?} {:?}",
            plain[at],
            glow[at]
        );
        for (plain, glow) in plain.iter().zip(&glow) {
            assert!(
                (0..3).all(|i| glow[i] + 1 >= plain[i]),
                "nothing gets darker"
            );
        }
    }

    #[test]
    fn a_curved_screen_is_black_in_its_corners_and_keeps_its_middle() {
        let look = Look {
            curve: 1.0,
            ..PLAIN
        };
        let out = draw(&look, 64, 32);
        for corner in [0, 63, 31 * 64, 31 * 64 + 63] {
            assert!(close(out[corner], [0; 3]), "{:?}", out[corner]);
        }
        assert!(close(out[16 * 64 + 8], [90, 80, 100]));
        assert!(close(out[16 * 64 + 55], [250, 20, 30]));
    }
}
