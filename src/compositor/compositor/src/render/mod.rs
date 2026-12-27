// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Turning the desktop into pixels, for any Smithay renderer.

pub mod cursor;
pub mod elements;
pub mod pipeline;
pub mod screenshot;

use smithay::backend::renderer::Color32F;

/// Shown where there is no window, until there is a wallpaper.
pub const CLEAR_COLOR: Color32F = Color32F::new(0.12, 0.11, 0.14, 1.0);
