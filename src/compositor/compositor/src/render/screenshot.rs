// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{
    fs::{File, OpenOptions},
    io::{self, BufWriter},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{Bind, ExportMem, Offscreen, Renderer, TextureMapping, element::RenderElement},
    },
    output::Output,
    reexports::rustix::fs::OFlags,
    utils::{Buffer, Physical, Rectangle, Size},
};

use super::{CLEAR_COLOR, pipeline::capture};

#[derive(Debug, thiserror::Error)]
pub enum ScreenshotError {
    #[error("there is no output")]
    NoOutput,
    #[error("the path must be absolute")]
    RelativePath,
    #[error("not a regular file")]
    NotAFile,
    #[error("cannot draw the picture: {0}")]
    Render(String),
    #[error("cannot write the file: {0}")]
    Write(#[from] io::Error),
    #[error("cannot encode the picture: {0}")]
    Encode(#[from] png::EncodingError),
}

/// Draws the elements into a new picture and saves it. Returns its size.
pub fn save<R, T, E>(
    renderer: &mut R,
    elements: &[E],
    output: &Output,
    path: &Path,
) -> Result<(u32, u32), ScreenshotError>
where
    R: Renderer + Offscreen<T> + ExportMem,
    R::TextureId: Clone + 'static,
    E: RenderElement<R>,
{
    let size = output
        .current_mode()
        .map(|mode| mode.size)
        .ok_or(ScreenshotError::NoOutput)?;
    let scale = output.current_scale().fractional_scale().into();
    let mut texture = capture(renderer, elements, size, scale, CLEAR_COLOR)
        .map_err(|e| ScreenshotError::Render(e.to_string()))?;
    let pixels = read_pixels(renderer, &mut texture, size)
        .map_err(|e| ScreenshotError::Render(e.to_string()))?;

    let (width, height) = (size.w.unsigned_abs(), size.h.unsigned_abs());
    let mut encoder = png::Encoder::new(BufWriter::new(create(path)?), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&pixels)?;
    writer.finish()?;
    Ok((width, height))
}

/// Reads a texture back as RGBA bytes, top row first.
pub fn read_pixels<R, T>(
    renderer: &mut R,
    texture: &mut T,
    size: Size<i32, Physical>,
) -> Result<Vec<u8>, R::Error>
where
    R: Renderer + Bind<T> + ExportMem,
{
    let region = Rectangle::from_size(Size::<i32, Buffer>::from((size.w, size.h)));
    let framebuffer = renderer.bind(texture)?;
    let mapping = renderer.copy_framebuffer(&framebuffer, region, Fourcc::Abgr8888)?;
    let flipped = mapping.flipped();
    let bytes = renderer.map_texture(&mapping)?;
    if flipped {
        let row = usize::try_from(size.w).unwrap_or(0).max(1) * 4;
        Ok(bytes.chunks_exact(row).rev().flatten().copied().collect())
    } else {
        Ok(bytes.to_vec())
    }
}

/// Opens the file without ever blocking, even if the path is a pipe that
/// nobody reads.
fn create(path: &Path) -> Result<File, ScreenshotError> {
    if !path.is_absolute() {
        return Err(ScreenshotError::RelativePath);
    }
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .custom_flags(OFlags::NONBLOCK.bits().cast_signed())
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(ScreenshotError::NotAFile);
    }
    Ok(file)
}
