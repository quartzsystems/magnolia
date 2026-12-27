// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use smithay::{
    backend::{allocator::Fourcc, renderer::element::memory::MemoryRenderBuffer},
    utils::Transform,
};

/// Opaque red, green and blue.
pub type Rgb = [u8; 3];

/// A small picture drawn by the CPU, such as a title bar.
pub struct Canvas {
    width: usize,
    height: usize,
    /// Blue, green, red, alpha; colors are multiplied by alpha.
    pixels: Vec<[u8; 4]>,
}

impl Canvas {
    /// A transparent canvas.
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0; 4]; width * height],
        }
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn width(&self) -> usize {
        self.width
    }

    /// Mixes a color into one pixel. Positions outside are ignored.
    pub fn blend(&mut self, x: i32, y: i32, [r, g, b]: Rgb, alpha: u8) {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return;
        };
        if x >= self.width {
            return;
        }
        let Some(pixel) = self.pixels.get_mut(y * self.width + x) else {
            return;
        };
        for (old, new) in pixel.iter_mut().zip([b, g, r, 255]) {
            *old = mix(*old, new, alpha);
        }
    }

    pub fn into_buffer(self) -> MemoryRenderBuffer {
        let size = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        MemoryRenderBuffer::from_slice(
            self.pixels.as_flattened(),
            Fourcc::Argb8888,
            (size(self.width), size(self.height)),
            1,
            Transform::Normal,
            None,
        )
    }
}

/// `new` over `old`.
fn mix(old: u8, new: u8, alpha: u8) -> u8 {
    let (old, new, alpha) = (u32::from(old), u32::from(new), u32::from(alpha));
    u8::try_from((new * alpha + old * (255 - alpha) + 127) / 255).unwrap_or(u8::MAX)
}
