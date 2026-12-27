// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use smithay::{
    backend::renderer::{
        ImportAll, ImportMem, Renderer,
        element::{Kind, surface::render_elements_from_surface_tree},
    },
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{IsAlive, Logical, Point, Scale},
    wayland::compositor::with_states,
};

use super::elements::DesktopElement;

/// What follows the pointer around.
pub struct Cursor<'a> {
    pub status: &'a CursorImageStatus,
    /// Shown under the cursor during drag and drop.
    pub drag_icon: Option<&'a WlSurface>,
    /// Relative to the output.
    pub position: Point<f64, Logical>,
}

impl Cursor<'_> {
    /// Elements for a cursor that a client supplies as a surface, and for the
    /// drag icon. Named cursors are up to the backend.
    pub fn elements<R>(&self, renderer: &mut R, scale: Scale<f64>) -> Vec<DesktopElement<R>>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + 'static,
    {
        let mut elements = Vec::new();
        let mut add = |surface: &WlSurface, position: Point<f64, Logical>| {
            elements.extend(render_elements_from_surface_tree::<_, DesktopElement<R>>(
                renderer,
                surface,
                position.to_physical(scale).to_i32_round(),
                scale,
                1.0,
                Kind::Cursor,
            ));
        };
        if let CursorImageStatus::Surface(surface) = self.status
            && surface.alive()
        {
            add(surface, self.position - hotspot(surface).to_f64());
        }
        if let Some(icon) = self.drag_icon.filter(|icon| icon.alive()) {
            add(icon, self.position);
        }
        elements
    }
}

/// The point of the picture that is at the pointer's position.
fn hotspot(surface: &WlSurface) -> Point<i32, Logical> {
    with_states(surface, |states| {
        let attributes = states.data_map.get::<CursorImageSurfaceData>()?;
        Some(attributes.lock().ok()?.hotspot)
    })
    .unwrap_or_default()
}
