// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use smithay::backend::renderer::{
    ImportAll, ImportMem,
    element::{
        memory::MemoryRenderBufferRenderElement, render_elements, solid::SolidColorRenderElement,
        surface::WaylandSurfaceRenderElement,
    },
};

render_elements! {
    /// Anything the compositor draws.
    pub DesktopElement<R> where R: ImportAll + ImportMem;
    Surface = WaylandSurfaceRenderElement<R>,
    Solid = SolidColorRenderElement,
    Picture = MemoryRenderBufferRenderElement<R>,
}
