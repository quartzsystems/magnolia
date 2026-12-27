// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::ops::Range;

use cosmic_text::{
    Align, Attrs, Buffer, Color, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Metrics,
    Shaping, SwashCache, Weight, Wrap,
};

use super::canvas::{Canvas, Rgb};

/// No single line on screen has room for more characters.
const MAX_CHARS: usize = 512;

/// The first of these that is installed is used. Without any of them, letters
/// come from whatever font has them.
const FONTS: [&str; 6] = [
    "Manrope",
    "Noto Sans",
    "Ubuntu Sans",
    "DejaVu Sans",
    "Liberation Sans",
    "Cantarell",
];

/// Draws text with the system's fonts. Without any fonts it draws nothing.
pub struct TextPainter {
    fonts: FontSystem,
    glyphs: SwashCache,
}

impl TextPainter {
    /// Finds the installed fonts, which takes a moment.
    pub fn new() -> Self {
        let mut fonts = FontSystem::new();
        let installed = FONTS.iter().find(|name| {
            let mut faces = fonts.db().faces();
            faces.any(|face| face.families.iter().any(|(family, _)| family == *name))
        });
        if let Some(name) = installed {
            fonts.db_mut().set_sans_serif_family(*name);
        }
        Self {
            fonts,
            glyphs: SwashCache::new(),
        }
    }

    /// Draws one line in the middle of the canvas, or in the middle of the
    /// given columns. Text that does not fit ends in an ellipsis.
    pub fn draw_centered(
        &mut self,
        canvas: &mut Canvas,
        text: &str,
        (font_size, weight): (f32, Weight),
        columns: Range<usize>,
        color: Rgb,
    ) {
        // Titles come from clients, so they can contain anything.
        let line: String = text
            .chars()
            .take(MAX_CHARS)
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        if self.fonts.db().is_empty() || columns.is_empty() || line.trim().is_empty() {
            return;
        }
        #[expect(clippy::cast_precision_loss, reason = "sizes on screen are small")]
        let (width, height) = (columns.len() as f32, canvas.height() as f32);
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(font_size.max(1.0), height));
        buffer.set_wrap(Wrap::None);
        buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        buffer.set_size(Some(width), Some(height));
        buffer.set_text(
            &line,
            &Attrs::new().family(Family::SansSerif).weight(weight),
            Shaping::Advanced,
            Some(Align::Center),
        );

        let left = i32::try_from(columns.start).unwrap_or(i32::MAX);
        let [r, g, b] = color;
        buffer.draw(
            &mut self.fonts,
            &mut self.glyphs,
            Color::rgb(r, g, b),
            |x, y, w, h, color| {
                for dy in 0..h.cast_signed() {
                    for dx in 0..w.cast_signed() {
                        let rgb = [color.r(), color.g(), color.b()];
                        canvas.blend(left + x + dx, y + dy, rgb, color.a());
                    }
                }
            },
        );
    }
}
