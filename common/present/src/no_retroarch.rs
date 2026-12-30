//! In a program built without the RetroArch presets.
//!
//! It has the same functions as `retroarch.rs`, so `screen.rs` needs no condition. `Filter` has no value: the compiler knows that
//! `upload` and `draw` are never called.

use std::error::Error;
use std::path::Path;

pub const WANTED: wgpu::Features = wgpu::Features::empty();

pub enum Filter {}

impl Filter {
    pub fn open(_: &Path, _: &wgpu::Device, _: &wgpu::Queue) -> Result<Self, Box<dyn Error>> {
        Err("this program was built without them".into())
    }

    pub fn upload(&mut self, _: &wgpu::Device, _: &wgpu::Queue, _: (u32, u32), _: &[u8]) {
        match *self {}
    }

    pub fn draw(
        &mut self,
        _: &wgpu::Device,
        _: &wgpu::Queue,
        _: (u32, u32),
    ) -> Result<Option<&wgpu::Texture>, Box<dyn Error>> {
        match *self {}
    }
}
