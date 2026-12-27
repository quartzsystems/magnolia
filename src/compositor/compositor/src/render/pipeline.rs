// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The one way pictures are put together.
//!
//! The desktop is first turned into a [`Scene`]: a flat list of elements that
//! remembers which of them belong to which window. Any part of that list can be
//! drawn to the output or, with [`capture`], into a texture. Effects that need
//! to know what is behind a window draw [`Scene::below`] into a texture first.

use std::ops::Range;

use layout::Rect;
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Color32F, ImportAll, ImportMem, Offscreen, Renderer,
            damage::{Error as DamageError, OutputDamageTracker},
            element::{AsRenderElements, RenderElement},
        },
    },
    output::Output,
    utils::{Buffer, Physical, Scale, Size, Transform},
};

use super::{background::Hint, cursor::Cursor, decoration::Preview, elements::DesktopElement};
use crate::shell::{hit::surface_origin, stack::Managed, window::WindowId};

/// What there is to draw on an output.
pub struct Frame<'a> {
    /// Front to back.
    pub windows: Vec<&'a Managed>,
    /// The window being dragged, where it would snap to and what that looks
    /// like.
    pub preview: Option<(WindowId, Rect, &'a Preview)>,
    pub output: &'a Output,
    pub cursor: Cursor<'a>,
    pub clear_color: Color32F,
    pub hint: Option<&'a Hint>,
}

/// Elements from front to back, grouped by window.
#[derive(Debug)]
pub struct Scene<E> {
    elements: Vec<E>,
    windows: Vec<(WindowId, Range<usize>)>,
}

impl<E> Scene<E> {
    pub fn new() -> Self {
        Self {
            elements: Vec::new(),
            windows: Vec::new(),
        }
    }

    /// Adds elements that belong to no window behind everything added so far.
    pub fn push(&mut self, elements: impl IntoIterator<Item = E>) {
        self.elements.extend(elements);
    }

    /// Adds a window behind everything added so far.
    pub fn push_window(&mut self, id: WindowId, elements: impl IntoIterator<Item = E>) {
        let start = self.elements.len();
        self.elements.extend(elements);
        self.windows.push((id, start..self.elements.len()));
    }

    /// Everything, front to back.
    pub fn elements(&self) -> &[E] {
        &self.elements
    }

    /// Everything behind a window, without the window itself.
    ///
    /// Only tests use this until there is blur.
    #[cfg(test)]
    pub fn below(&self, window: WindowId) -> Option<&[E]> {
        let (_, range) = self.windows.iter().find(|(id, _)| *id == window)?;
        self.elements.get(range.end..)
    }
}

/// Everything on an output, including the cursor.
pub fn output_scene<R>(renderer: &mut R, frame: &Frame<'_>) -> Scene<DesktopElement<R>>
where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Send + Clone + 'static,
{
    let scale = Scale::from(frame.output.current_scale().fractional_scale());
    let mut scene = Scene::new();
    scene.push(frame.cursor.elements(renderer, scale));
    add_desktop(&mut scene, renderer, frame);
    scene
}

/// Everything on an output, without the cursor.
pub fn desktop_scene<R>(renderer: &mut R, frame: &Frame<'_>) -> Scene<DesktopElement<R>>
where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Send + Clone + 'static,
{
    let mut scene = Scene::new();
    add_desktop(&mut scene, renderer, frame);
    scene
}

fn add_desktop<R>(scene: &mut Scene<DesktopElement<R>>, renderer: &mut R, frame: &Frame<'_>)
where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Send + Clone + 'static,
{
    add_windows(scene, renderer, frame);
    scene.push(
        frame
            .hint
            .and_then(|hint| hint.element(renderer, frame.output)),
    );
}

fn add_windows<R>(scene: &mut Scene<DesktopElement<R>>, renderer: &mut R, frame: &Frame<'_>)
where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Send + Clone + 'static,
{
    let scale = Scale::from(frame.output.current_scale().fractional_scale());
    let output = frame.output.current_location();
    for managed in &frame.windows {
        let location = surface_origin(managed) - output;
        let mut elements: Vec<DesktopElement<R>> = managed.window.render_elements(
            renderer,
            location.to_physical_precise_round(scale),
            scale,
            1.0,
        );
        elements.extend(
            managed
                .decoration
                .elements(renderer, managed, output, scale),
        );
        scene.push_window(managed.id, elements);
        if let Some((window, rect, preview)) = frame.preview
            && window == managed.id
        {
            let rect = rect.moved(-output.x, -output.y);
            scene.push(preview.elements(rect, scale).map(DesktopElement::from));
        }
    }
}

/// Draws elements into a new texture of the given size.
pub fn capture<R, T, E>(
    renderer: &mut R,
    elements: &[E],
    size: Size<i32, Physical>,
    scale: Scale<f64>,
    background: Color32F,
) -> Result<T, DamageError<R::Error>>
where
    R: Renderer + Offscreen<T>,
    R::TextureId: Send + Clone + 'static,
    E: RenderElement<R>,
{
    let buffer_size: Size<i32, Buffer> = (size.w, size.h).into();
    let mut texture = renderer
        .create_buffer(Fourcc::Abgr8888, buffer_size)
        .map_err(DamageError::Rendering)?;
    let mut framebuffer = renderer
        .bind(&mut texture)
        .map_err(DamageError::Rendering)?;
    OutputDamageTracker::new(size, scale, Transform::Normal).render_output(
        renderer,
        &mut framebuffer,
        0,
        elements,
        background,
    )?;
    drop(framebuffer);
    Ok(texture)
}

#[cfg(test)]
mod tests {
    use smithay::{
        backend::renderer::{
            element::{Id, Kind, solid::SolidColorRenderElement},
            pixman::PixmanRenderer,
            utils::CommitCounter,
        },
        reexports::pixman::Image,
        utils::Rectangle,
    };

    use super::*;
    use crate::render::screenshot::read_pixels;

    const RED: Color32F = Color32F::new(1.0, 0.0, 0.0, 1.0);
    const BLUE: Color32F = Color32F::new(0.0, 0.0, 1.0, 1.0);
    const BLACK: Color32F = Color32F::new(0.0, 0.0, 0.0, 1.0);

    fn solid(x: i32, color: Color32F) -> SolidColorRenderElement {
        SolidColorRenderElement::new(
            Id::new(),
            Rectangle::new((x, 0).into(), (6, 4).into()),
            CommitCounter::default(),
            color,
            Kind::Unspecified,
        )
    }

    fn capture_pixels(elements: &[SolidColorRenderElement]) -> Vec<[u8; 4]> {
        let mut renderer = PixmanRenderer::new().unwrap();
        let size = Size::from((10, 4));
        let mut texture: Image<'static, 'static> =
            capture(&mut renderer, elements, size, 1.0.into(), BLACK).unwrap();
        let bytes = read_pixels(&mut renderer, &mut texture, size).unwrap();
        bytes.as_chunks::<4>().0.to_vec()
    }

    /// The pass that blur will need: what is behind a window, in a texture.
    #[test]
    fn captures_the_scene_below_a_window() {
        let (front, back) = (WindowId::next(), WindowId::next());
        let mut scene = Scene::new();
        scene.push_window(front, [solid(4, BLUE)]);
        scene.push_window(back, [solid(0, RED)]);

        let (red, blue, black) = ([255, 0, 0, 255], [0, 0, 255, 255], [0, 0, 0, 255]);

        // x = 5 is where both overlap.
        let all = capture_pixels(scene.elements());
        assert_eq!((all[0], all[5], all[9]), (red, blue, blue));

        let below_front = capture_pixels(scene.below(front).unwrap());
        assert_eq!(
            (below_front[0], below_front[5], below_front[9]),
            (red, red, black)
        );

        let below_back = capture_pixels(scene.below(back).unwrap());
        assert!(below_back.iter().all(|p| *p == black));
        assert!(scene.below(WindowId::next()).is_none());
    }
}
