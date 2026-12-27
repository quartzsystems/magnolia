// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use layout::{Direction, Edge, Mode, Zone, resize_shared};
use smithay::desktop::Window;

use super::window::WindowId;
use crate::state::State;

/// What can be done to a window, by a key, a button or its client.
impl State {
    pub fn close_window(&self, id: WindowId) {
        let window = self.stack.get(id).map(|w| &w.window);
        if let Some(toplevel) = window.and_then(Window::toplevel) {
            toplevel.send_close();
        }
    }

    /// Puts a window in a zone. Windows with a fixed size stay as they are.
    pub fn snap_window(&mut self, id: WindowId, zone: Zone) {
        let Some(rect) = self.zone_rect(id, zone) else {
            return;
        };
        let Some(window) = self.stack.get_mut(id).filter(|w| w.is_resizable()) else {
            return;
        };
        window.placement.snap(zone, rect);
        self.apply(&[id]);
    }

    pub fn snap_next(&mut self, id: WindowId, next: fn(Option<Zone>) -> Zone) {
        let current = self.stack.get(id).and_then(|w| match w.placement.mode() {
            Mode::Snapped(zone) => Some(zone),
            Mode::Floating | Mode::Fullscreen => None,
        });
        self.snap_window(id, next(current));
    }

    pub fn snap_quarter(&mut self, id: WindowId, direction: Direction) {
        if let Some(area) = self.work_area()
            && let Some(window) = self.stack.get(id)
        {
            let zone = Zone::quarter(direction, window.placement.rect(area), area);
            self.snap_window(id, zone);
        }
    }

    /// Goes back from fullscreen or from a zone. Returns whether the window
    /// was in either.
    pub fn restore_window(&mut self, id: WindowId) -> bool {
        let restored = self
            .stack
            .get_mut(id)
            .is_some_and(|w| w.placement.restore());
        if restored {
            // The output can have changed meanwhile.
            self.keep_window_reachable(id);
            self.apply(&[id]);
        }
        restored
    }

    fn keep_window_reachable(&mut self, id: WindowId) {
        let part = super::decoration::reachable_part(&self.config.current().windows);
        if let Some(area) = self.work_area()
            && let Some(window) = self.stack.get_mut(id)
        {
            let rect = layout::keep_reachable(window.placement.floating(), area, part);
            window.placement.set_floating(rect);
        }
    }

    pub fn toggle_maximized(&mut self, id: WindowId) {
        let maximized = self
            .stack
            .get(id)
            .is_some_and(|w| w.placement.mode() == Mode::Snapped(Zone::Maximize));
        if maximized {
            self.restore_window(id);
        } else {
            self.snap_window(id, Zone::Maximize);
        }
    }

    pub fn set_fullscreen(&mut self, id: WindowId, fullscreen: bool) {
        if let Some(window) = self.stack.get_mut(id) {
            window.placement.set_fullscreen(fullscreen);
            self.apply(&[id]);
        }
    }

    /// Hides a window and its dialogs, and moves on to another.
    pub fn minimize_window(&mut self, id: WindowId) {
        for member in self.stack.family(id) {
            if let Some(window) = self.stack.get_mut(member) {
                window.minimized = true;
            }
        }
        self.windows_changed();
        self.focus_recent_window();
    }

    /// Moves an edge of a window by some pixels.
    pub fn resize_window(&mut self, id: WindowId, edge: Edge, by: i32) {
        let Some(window) = self.stack.get(id).filter(|w| w.is_resizable()) else {
            return;
        };
        match window.placement.mode() {
            Mode::Floating => {
                let edges = layout::Edges {
                    left: edge == Edge::Left,
                    right: edge == Edge::Right,
                    top: edge == Edge::Top,
                    bottom: edge == Edge::Bottom,
                };
                let limits = self.limits(window, Mode::Floating);
                let old = window.placement.floating();
                let rect = layout::resize(old, edges, (by, by), limits);
                if let Some(window) = self.stack.get_mut(id) {
                    window.resized_by = edges;
                    window.placement.set_floating(rect);
                }
                self.apply(&[id]);
            }
            Mode::Snapped(zone) if zone != Zone::Maximize => {
                let Some(area) = self.work_area() else {
                    return;
                };
                let tiles = self.tiles();
                let changes = resize_shared(&tiles, id, edge, by, area, self.snap_gap(area));
                self.set_tiles(&changes);
            }
            Mode::Snapped(_) | Mode::Fullscreen => {}
        }
    }

    /// The snapped windows on screen, for resizing them together.
    pub fn tiles(&self) -> Vec<layout::Tile<WindowId>> {
        let Some(area) = self.work_area() else {
            return Vec::new();
        };
        self.stack
            .snapped(self.workspace)
            .map(|window| layout::Tile {
                id: window.id,
                rect: window.placement.rect(area),
                min: self.limits(window, window.placement.mode()).min,
            })
            .collect()
    }

    pub fn set_tiles(&mut self, changes: &[(WindowId, layout::Rect)]) {
        for (id, rect) in changes {
            if let Some(window) = self.stack.get_mut(*id) {
                window.placement.set_snapped_rect(*rect);
            }
        }
        let ids: Vec<WindowId> = changes.iter().map(|(id, _)| *id).collect();
        self.apply(&ids);
    }
}
