//! RetroArch presets (`.slangp`). They hold shader code, so only the one that the user chose is loaded.
//!
//! `librashader` reads and compiles them. It is a large library with parts in C++, so this module only exists with the feature
//! `retroarch`; `no_retroarch.rs` takes its place without it. A preset is a file from someone else that runs on the graphics
//! card: every error must come back as a reason for the player, never as a crash.

use std::error::Error;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use librashader::presets::{ShaderFeatures, ShaderPreset};
use librashader::runtime::Viewport;
use librashader::runtime::wgpu::{FilterChain, WgpuOutputView};

use crate::enlarger::{is_of, send, texture};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// What the presets use when the card has it.
pub const WANTED: wgpu::Features = wgpu::Features::ADDRESS_MODE_CLAMP_TO_BORDER
    .union(wgpu::Features::FLOAT32_FILTERABLE)
    .union(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES);

/// Bytes of a preset: a list of names and numbers.
const LARGEST: u64 = 1 << 20;

/// A preset, ready to draw.
pub struct Filter {
    chain: FilterChain,
    input: Option<wgpu::Texture>,
    /// Where the preset draws, and the same picture as the enlarger reads it.
    output: Option<[wgpu::Texture; 2]>,
    /// Pictures of the game since the preset was opened.
    count: usize,
    /// The input changed since the output was drawn.
    new: bool,
}

impl Filter {
    pub fn open(preset: &Path, device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self> {
        if std::fs::metadata(preset)?.len() > LARGEST {
            return Err("the preset is too large".into());
        }
        let chain = checked(device, || {
            let preset = ShaderPreset::try_parse(preset, ShaderFeatures::NONE)?;
            Ok(FilterChain::load_from_preset(preset, device, queue, None)?)
        })?;
        Ok(Self {
            chain,
            input: None,
            output: None,
            count: 0,
            new: false,
        })
    }

    /// Sends a picture of four bytes per pixel to the card.
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        pixels: &[u8],
    ) {
        self.input.take_if(|input| !is_of(input, size));
        let input = self.input.get_or_insert_with(|| {
            // Presets work on the values as they are written in files. Some keep the last pictures.
            let usage = wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST;
            texture(device, size, wgpu::TextureFormat::Rgba8Unorm, usage)
        });
        send(queue, input, pixels);
        self.count += 1;
        self.new = true;
    }

    /// The picture through the preset, at this size. `None` before the first picture.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
    ) -> Result<Option<&wgpu::Texture>> {
        let Some(input) = self.input.as_ref().filter(|_| size.0 > 0 && size.1 > 0) else {
            return Ok(None);
        };
        self.new |= self
            .output
            .take_if(|[drawn, _]| !is_of(drawn, size))
            .is_some();
        let [drawn, shown] = self.output.get_or_insert_with(|| {
            use wgpu::{TextureFormat as Format, TextureUsages as Usage};
            let drawn = Usage::RENDER_ATTACHMENT | Usage::COPY_SRC;
            let shown = Usage::TEXTURE_BINDING | Usage::COPY_DST;
            [
                texture(device, size, Format::Rgba8Unorm, drawn),
                texture(device, size, Format::Rgba8UnormSrgb, shown),
            ]
        });
        if std::mem::take(&mut self.new) {
            let (chain, count) = (&mut self.chain, self.count);
            checked(device, || {
                let mut encoder = device.create_command_encoder(&Default::default());
                let viewport =
                    Viewport::new_render_target_sized_origin(WgpuOutputView::from(&*drawn), None)?;
                chain.frame(input, &viewport, &mut encoder, count, None)?;
                encoder.copy_texture_to_texture(
                    drawn.as_image_copy(),
                    shown.as_image_copy(),
                    drawn.size(),
                );
                queue.submit([encoder.finish()]);
                Ok(())
            })?;
        }
        Ok(Some(shown))
    }
}

/// Does something with the code of a preset, and gives what went wrong. The library builds its shaders in other threads, whose
/// errors the scopes of `wgpu` do not see, and it can panic on a damaged file.
fn checked<T>(device: &wgpu::Device, work: impl FnOnce() -> Result<T>) -> Result<T> {
    // The card has only one listener.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let refused = Arc::new(Mutex::new(None));
    let note = refused.clone();
    device.on_uncaptured_error(Arc::new(move |error| {
        if let Ok(mut refused) = note.lock() {
            refused.get_or_insert(error.to_string());
        }
    }));
    let result = catch_unwind(AssertUnwindSafe(work));
    // Anywhere else, an error of the card is a mistake of the program, as usual.
    device.on_uncaptured_error(Arc::new(|error| panic!("{error}")));
    let result = result.map_err(|_| "the preset cannot be used")??;
    match refused.lock().ok().and_then(|mut refused| refused.take()) {
        Some(error) => Err(error.into()),
        None => Ok(result),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enlarger::{Enlarger, tests::gpu};
    use crate::picture::Look;

    /// Turns every colour into its opposite.
    const SHADER: &str = "#version 450
layout(std140, set = 0, binding = 0) uniform UBO { mat4 MVP; } global;
#pragma stage vertex
layout(location = 0) in vec4 Position;
layout(location = 1) in vec2 TexCoord;
layout(location = 0) out vec2 vTexCoord;
void main() { gl_Position = global.MVP * Position; vTexCoord = TexCoord; }
#pragma stage fragment
layout(location = 0) in vec2 vTexCoord;
layout(location = 0) out vec4 FragColor;
layout(set = 0, binding = 2) uniform sampler2D Source;
void main() { FragColor = vec4(1.0 - texture(Source, vTexCoord).rgb, 1.0); }
";
    const PRESET: &str =
        "shaders = 1\nshader0 = opposite.slang\nfilter_linear0 = false\nscale_type0 = viewport\n";
    const PICTURE: [u8; 8] = [90, 80, 100, 255, 250, 20, 30, 255];

    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("cartshard-preset-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("opposite.slang"), SHADER).unwrap();
            std::fs::write(folder.join("opposite.slangp"), PRESET).unwrap();
            Self(folder)
        }

        fn preset(&self) -> std::path::PathBuf {
            self.0.join("opposite.slangp")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_preset_changes_the_picture() {
        let folder = Folder::new("draws");
        let (device, queue) = gpu();
        let mut filter = Filter::open(&folder.preset(), device, queue).unwrap();
        assert!(
            filter.draw(device, queue, (14, 7)).unwrap().is_none(),
            "no picture yet"
        );
        filter.upload(device, queue, (2, 1), &PICTURE);
        let output = filter.draw(device, queue, (14, 7)).unwrap().unwrap();
        assert_eq!((output.width(), output.height()), (14, 7));
        let mut enlarger = Enlarger::new(device, wgpu::TextureFormat::Rgba8Unorm);
        enlarger.show(device, output);
        let image = enlarger
            .capture(device, queue, (14, 7), &Look::PLAIN)
            .unwrap();
        for (place, pixel) in image.pixels.chunks(4).enumerate() {
            let expected = if place % 14 < 7 {
                [165, 175, 155]
            } else {
                [5, 235, 225]
            };
            for (value, expected) in pixel.iter().zip(expected) {
                assert!(value.abs_diff(expected) <= 1, "{place}: {pixel:?}");
            }
        }
    }

    #[test]
    fn a_wrong_preset_is_refused_with_a_reason() {
        let folder = Folder::new("wrong");
        let (device, queue) = gpu();
        let refused = |what: &str| {
            let result = Filter::open(&folder.preset(), device, queue);
            let error = result.err().unwrap_or_else(|| panic!("{what}"));
            assert!(!error.to_string().is_empty(), "{what}");
        };
        let shader = folder.0.join("opposite.slang");
        std::fs::write(&shader, SHADER.replace("1.0 - texture", "nothing")).unwrap();
        refused("an unknown function");
        let far = SHADER.replace("location = 0) out vec2", "location = 99) out vec2");
        let far = far.replace("location = 0) in vec2 vTex", "location = 99) in vec2 vTex");
        std::fs::write(&shader, far).unwrap();
        refused("more than the card can do");
        std::fs::write(&shader, "").unwrap();
        refused("an empty shader");
        std::fs::remove_file(&shader).unwrap();
        refused("no shader");
        std::fs::write(folder.preset(), "shaders = 99999999999\n").unwrap();
        refused("a number that lies");
        std::fs::write(folder.preset(), [0xFF; 64]).unwrap();
        refused("not a text");
        std::fs::remove_file(folder.preset()).unwrap();
        refused("no file");
    }

    #[test]
    fn damaged_shaders_are_refused_or_harmless() {
        let folder = Folder::new("damaged");
        let (device, queue) = gpu();
        let mut seed = 0x2545_F491_u32;
        let mut random = |below: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 12) as usize % below
        };
        for (file, text) in [("opposite.slang", SHADER), ("opposite.slangp", PRESET)] {
            for _ in 0..60 {
                let mut bytes = text.as_bytes().to_vec();
                for _ in 0..1 + random(3) {
                    let place = random(bytes.len());
                    bytes[place] = 32 + random(95) as u8;
                }
                std::fs::write(folder.0.join(file), bytes).unwrap();
                if let Ok(mut filter) = Filter::open(&folder.preset(), device, queue) {
                    filter.upload(device, queue, (2, 1), &PICTURE);
                    let _ = filter.draw(device, queue, (14, 7));
                }
            }
            std::fs::write(folder.0.join(file), text).unwrap();
        }
    }
}
