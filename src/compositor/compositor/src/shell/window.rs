// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::sync::atomic::{AtomicU64, Ordering};

use layout::{Edges, Placement, Rect, Zone};
use smithay::{
    backend::renderer::utils::with_renderer_surface_state,
    desktop::Window,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    wayland::{
        compositor::with_states,
        shell::xdg::{ToplevelSurface, XdgToplevelSurfaceData},
    },
};

use super::{
    decoration,
    stack::{Managed, Shown},
};
use crate::{render::decoration::Decoration, state::State};

/// Identifies a window for as long as the compositor runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowId(pub u64);

impl WindowId {
    pub fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

pub trait WindowExt {
    fn window_id(&self) -> Option<WindowId>;
    fn is_surface(&self, surface: &WlSurface) -> bool;
    fn title_and_app_id(&self) -> (String, String);
}

impl WindowExt for Window {
    fn window_id(&self) -> Option<WindowId> {
        self.user_data().get::<WindowId>().copied()
    }

    fn is_surface(&self, surface: &WlSurface) -> bool {
        self.toplevel().is_some_and(|t| t.wl_surface() == surface)
    }

    fn title_and_app_id(&self) -> (String, String) {
        self.toplevel()
            .and_then(|toplevel| {
                with_states(toplevel.wl_surface(), |states| {
                    let data = states.data_map.get::<XdgToplevelSurfaceData>()?;
                    let data = data.lock().ok()?;
                    Some((
                        data.title.clone().unwrap_or_default(),
                        data.app_id.clone().unwrap_or_default(),
                    ))
                })
            })
            .unwrap_or_default()
    }
}

fn has_buffer(surface: &WlSurface) -> bool {
    with_renderer_surface_state(surface, |state| state.buffer().is_some()).unwrap_or(false)
}

/// A window that has nothing to show yet, or no longer.
pub struct Unmapped {
    pub window: Window,
    /// What the client asked for before it was shown.
    pub maximize: bool,
    pub fullscreen: bool,
}

impl From<Window> for Unmapped {
    fn from(window: Window) -> Self {
        Self {
            window,
            maximize: false,
            fullscreen: false,
        }
    }
}

impl State {
    /// Starts tracking a window. It is shown once it has something to show.
    pub fn add_window(&mut self, toplevel: ToplevelSurface) {
        let window = Window::new_wayland_window(toplevel);
        window.user_data().insert_if_missing(WindowId::next);
        self.unmapped.push(window.into());
    }

    pub fn remove_window(&mut self, surface: &WlSurface) {
        self.unmapped.retain(|w| !w.window.is_surface(surface));
        if let Some(id) = self.stack.find(surface) {
            self.hide_window(id);
        }
    }

    /// Finds a window by its main surface, shown or not.
    pub fn window_for_surface(&self, surface: &WlSurface) -> Option<Window> {
        let shown = self.stack.iter().map(|w| &w.window);
        shown
            .chain(self.unmapped.iter().map(|w| &w.window))
            .find(|w| w.is_surface(surface))
            .cloned()
    }

    /// A window that is not shown yet, by its main surface.
    pub fn unmapped_window(&mut self, surface: &WlSurface) -> Option<&mut Unmapped> {
        self.unmapped
            .iter_mut()
            .find(|w| w.window.is_surface(surface))
    }

    /// Shows, hides or configures a window after its main surface changed.
    pub fn window_committed(&mut self, surface: &WlSurface) {
        let waiting = self
            .unmapped
            .iter()
            .position(|w| w.window.is_surface(surface));
        if let Some(index) = waiting {
            let toplevel = self.unmapped.get(index).and_then(|w| w.window.toplevel());
            let configured = toplevel.is_none_or(|toplevel| {
                let configured = toplevel.is_initial_configure_sent();
                if !configured {
                    let area = self.work_area();
                    toplevel.with_pending_state(|state| {
                        state.bounds = area.map(|a| (a.width, a.height).into());
                    });
                    toplevel.send_configure();
                }
                configured
            });
            if configured && has_buffer(surface) {
                let window = self.unmapped.remove(index);
                self.show_window(window);
            }
        } else if let Some(id) = self.stack.find(surface) {
            if has_buffer(surface) {
                self.window_updated(id);
            } else if let Some(window) = self.hide_window(id) {
                self.unmapped.push(window.into());
            }
        }
    }

    fn show_window(&mut self, unmapped: Unmapped) {
        let window = unmapped.window;
        let Some(id) = window.window_id() else {
            return;
        };
        let parent = self.parent_of(&window);
        let workspace = parent
            .and_then(|parent| self.stack.get(parent))
            .map_or(self.workspace, |parent| parent.workspace);
        self.stack.push(Managed {
            id,
            window,
            parent,
            workspace,
            minimized: false,
            placement: Placement::new(Rect::default()),
            shown: Shown::default(),
            decorated: false,
            resized_by: Edges::default(),
            hung: false,
            last_focus: 0,
            decoration: Decoration::default(),
        });
        // This finds out about the size and the title bar.
        self.window_updated(id);
        let place = self.place(id);
        self.move_window(id, place);
        if workspace == self.workspace {
            self.focus_window(Some(id));
        }
        if unmapped.maximize {
            self.snap_window(id, Zone::Maximize);
        }
        if unmapped.fullscreen {
            self.set_fullscreen(id, true);
        }
    }

    /// Stops showing a window and focuses another if it had the focus.
    fn hide_window(&mut self, id: WindowId) -> Option<Window> {
        let had_focus = self
            .stack
            .iter()
            .max_by_key(|w| w.last_focus)
            .is_some_and(|w| w.id == id)
            || self.focused_window().is_none_or(|focused| focused == id);
        self.forget_changes(id);
        if self.drag.as_ref().is_some_and(|drag| drag.window == id) {
            self.cancel_drag();
        }
        let removed = self.stack.remove(id)?;
        self.space.unmap_elem(&removed.window);
        self.windows_changed();
        if had_focus {
            let parent = removed.parent.and_then(|parent| self.stack.get(parent));
            match parent.filter(|w| w.is_on(self.workspace)).map(|w| w.id) {
                Some(parent) => self.focus_window(Some(parent)),
                None => self.focus_recent_window(),
            }
        }
        Some(removed.window)
    }

    fn parent_of(&self, window: &Window) -> Option<WindowId> {
        self.stack.find(&window.toplevel()?.parent()?)
    }

    /// Follows a client that turns a window into a dialog of another.
    pub fn parent_changed(&mut self, surface: &WlSurface) {
        let Some(id) = self.stack.find(surface) else {
            return;
        };
        let parent = self
            .stack
            .get(id)
            .and_then(|managed| self.parent_of(&managed.window))
            .filter(|parent| *parent != id);
        if let Some(managed) = self.stack.get_mut(id) {
            managed.parent = parent;
        }
        if parent.is_some() {
            self.stack.raise(id);
            self.windows_changed();
        }
    }

    /// Where a new window goes: in the middle of its parent or of the work
    /// area, but not exactly on top of another.
    fn place(&self, id: WindowId) -> Rect {
        let (Some(window), Some(area)) = (self.stack.get(id), self.work_area()) else {
            return Rect::default();
        };
        let size = window.shown.frame.size();
        let part = decoration::reachable_part(&self.config.current().windows);
        if let Some(parent) = window.parent.and_then(|parent| self.stack.get(parent)) {
            let parent = parent.placement.rect(area);
            let place = Rect {
                x: parent.x + (parent.width - size.width) / 2,
                y: parent.y + (parent.height - size.height) / 2,
                ..window.shown.frame
            };
            return layout::keep_reachable(place, area, part);
        }
        let taken: Vec<Rect> = self
            .stack
            .iter()
            .filter(|w| w.workspace == window.workspace && w.id != id)
            .map(|w| w.placement.rect(area))
            .collect();
        layout::place_new(area, size, &taken)
    }
}
