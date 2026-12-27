// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::ops::Range;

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

    /// Mixes a color into whole columns.
    pub fn fill(&mut self, columns: Range<usize>, [r, g, b]: Rgb, alpha: u8) {
        for row in self.pixels.chunks_exact_mut(self.width.max(1)) {
            for pixel in row.get_mut(columns.clone()).into_iter().flatten() {
                for (old, new) in pixel.iter_mut().zip([b, g, r, 255]) {
                    *old = mix(*old, new, alpha);
                }
            }
        }
    }

    /// Draws a line with round ends and soft edges.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "positions are close to the canvas, and coverage is 0 to 1"
    )]
    pub fn line(&mut self, from: (f64, f64), to: (f64, f64), width: f64, color: Rgb) {
        let reach = width / 2.0 + 1.0;
        let range =
            |a: f64, b: f64| (a.min(b) - reach).floor() as i32..(a.max(b) + reach).ceil() as i32;
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length_squared = (dx * dx + dy * dy).max(f64::EPSILON);
        for y in range(from.1, to.1) {
            for x in range(from.0, to.0) {
                // Distance from the pixel's center to the line.
                let (px, py) = (f64::from(x) + 0.5 - from.0, f64::from(y) + 0.5 - from.1);
                let along = ((px * dx + py * dy) / length_squared).clamp(0.0, 1.0);
                let distance = (px - along * dx).hypot(py - along * dy);
                let coverage = (width / 2.0 + 0.5 - distance).clamp(0.0, 1.0);
                self.blend(x, y, color, (coverage * 255.0).round() as u8);
            }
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
