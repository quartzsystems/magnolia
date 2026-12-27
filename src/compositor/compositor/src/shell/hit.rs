// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use layout::{Edges, Insets, Mode, Rect, Zone};
use smithay::{
    desktop::WindowSurfaceType,
    input::pointer::CursorIcon,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point},
};

use super::{
    decoration::{self, Button},
    stack::Managed,
    window::WindowId,
};
use crate::state::State;

/// How far outside of a window its edges can still be grabbed.
const GRIP: i32 = 6;
/// How far from a corner both of its edges are grabbed.
const CORNER: i32 = 18;

/// What is under the pointer.
#[derive(Debug, Clone)]
pub struct Hit {
    pub window: WindowId,
    pub part: Part,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// A surface of the client, and where that surface starts.
    Surface(WlSurface, Point<f64, Logical>),
    TitleBar,
    Button(Button),
    Edges(Edges),
    /// Inside the window, but the client has nothing there.
    Nothing,
}

impl State {
    pub fn hit(&self, position: Point<f64, Logical>) -> Option<Hit> {
        self.stack
            .visible(self.workspace)
            .find_map(|window| hit_window(window, position))
    }
}

fn hit_window(managed: &Managed, position: Point<f64, Logical>) -> Option<Hit> {
    let hit = |part| {
        Some(Hit {
            window: managed.id,
            part,
        })
    };
    let origin = surface_origin(managed);
    // This includes menus, which can be outside of the window.
    if let Some((surface, offset)) = managed
        .window
        .surface_under(position - origin.to_f64(), WindowSurfaceType::ALL)
    {
        return hit(Part::Surface(surface, (origin + offset).to_f64()));
    }

    let at: Point<i32, Logical> = position.to_i32_floor();
    let shown = managed.shown;
    let mode = managed.placement.mode();
    if managed.is_resizable()
        && !matches!(mode, Mode::Fullscreen | Mode::Snapped(Zone::Maximize))
        && let Some(edges) = edges_at(shown.frame, shown.insets, at.x, at.y)
    {
        return hit(Part::Edges(edges));
    }
    if !shown.frame.contains(at.x, at.y) {
        return None;
    }
    let title = decoration::title_bar(shown.frame, shown.insets);
    if !title.contains(at.x, at.y) {
        return hit(Part::Nothing);
    }
    let button = decoration::buttons(title).find(|(_, rect)| rect.contains(at.x, at.y));
    hit(button.map_or(Part::TitleBar, |(button, _)| Part::Button(button)))
}

/// Where the main surface starts. A window's geometry leaves out client-side
/// shadows, so that is further up and left than the contents.
pub fn surface_origin(managed: &Managed) -> Point<i32, Logical> {
    let content = managed.shown.content();
    Point::from((content.x, content.y)) - managed.window.geometry().loc
}

/// The edges at a position on the border or just outside of it.
fn edges_at(frame: Rect, insets: Insets, x: i32, y: i32) -> Option<Edges> {
    // The border has the same width on all sides, also above the title bar.
    let border = insets.left;
    let around = |by: i32| {
        Rect::new(
            frame.x - by,
            frame.y - by,
            frame.width + 2 * by,
            frame.height + 2 * by,
        )
    };
    if !around(GRIP).contains(x, y) || around(-border).contains(x, y) {
        return None;
    }
    // Small windows keep a part of each edge that is not a corner.
    let corner_x = CORNER.min(frame.width / 4);
    let corner_y = CORNER.min(frame.height / 4);
    let on_side = x < frame.x + border || x >= frame.right() - border;
    let on_end = y < frame.y + border || y >= frame.bottom() - border;
    Some(Edges {
        left: x < frame.x + if on_end { corner_x } else { border },
        right: x >= frame.right() - if on_end { corner_x } else { border },
        top: y < frame.y + if on_side { corner_y } else { border },
        bottom: y >= frame.bottom() - if on_side { corner_y } else { border },
    })
}

/// The cursor for dragging these edges.
pub fn resize_cursor(edges: Edges) -> CursorIcon {
    match (edges.left, edges.right, edges.top, edges.bottom) {
        (true, _, true, _) => CursorIcon::NwResize,
        (true, _, _, true) => CursorIcon::SwResize,
        (true, ..) => CursorIcon::WResize,
        (_, true, true, _) => CursorIcon::NeResize,
        (_, true, _, true) => CursorIcon::SeResize,
        (_, true, ..) => CursorIcon::EResize,
        (_, _, true, _) => CursorIcon::NResize,
        _ => CursorIcon::SResize,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borders_and_corners_resize() {
        let frame = Rect::new(100, 100, 400, 300);
        let insets = Insets {
            left: 2,
            right: 2,
            top: 34,
            bottom: 2,
        };
        let names = |x, y| {
            let edges = edges_at(frame, insets, x, y)?;
            Some(resize_cursor(edges).name())
        };
        assert_eq!(names(95, 250), Some("w-resize"));
        assert_eq!(names(101, 250), Some("w-resize"));
        assert_eq!(names(102, 250), None);
        assert_eq!(names(93, 250), None);
        assert_eq!(names(499, 250), Some("e-resize"));
        assert_eq!(names(300, 97), Some("n-resize"));
        assert_eq!(names(300, 403), Some("s-resize"));
        assert_eq!(names(95, 95), Some("nw-resize"));
        assert_eq!(names(110, 399), Some("sw-resize"));
        assert_eq!(names(499, 390), Some("se-resize"));
        assert_eq!(names(490, 100), Some("ne-resize"));
        // The title bar itself does not resize.
        assert_eq!(names(300, 110), None);
    }
}
