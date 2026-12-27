// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use layout::{Edges, Insets, Limits, Mode, Placement, Rect, Size};
use smithay::{
    desktop::Window,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    wayland::{compositor::with_states, shell::xdg::SurfaceCachedState},
};

use super::window::{WindowExt, WindowId};
use crate::render::decoration::Decoration;

/// No window is larger than this, whatever a client asks for.
const MAX_SIZE: i32 = 16384;
/// Room for a few letters, so that a window cannot be lost by shrinking it.
const MIN_CONTENT: Size = Size {
    width: 120,
    height: 40,
};

/// What is on screen right now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Shown {
    /// The window with its frame.
    pub frame: Rect,
    pub insets: Insets,
}

impl Shown {
    pub fn content(self) -> Rect {
        self.frame.shrunk(self.insets)
    }
}

/// A window that has something to show.
pub struct Managed {
    pub id: WindowId,
    pub window: Window,
    /// Set for dialogs.
    pub parent: Option<WindowId>,
    pub workspace: u32,
    pub minimized: bool,
    /// Where the window should be.
    pub placement: Placement,
    /// Where it is. This follows `placement` once the client has drawn itself
    /// in the new size.
    pub shown: Shown,
    /// Whether it gets our title bar and border.
    pub decorated: bool,
    /// The edges that are being dragged. If the client picks another size
    /// than it was given, the opposite edges stay in place.
    pub resized_by: Edges,
    /// The client did not react in time. It is not waited for until it does
    /// something again.
    pub hung: bool,
    /// Larger for windows that had the focus more recently.
    pub last_focus: u64,
    pub decoration: Decoration,
}

impl Managed {
    pub fn is_on(&self, workspace: u32) -> bool {
        self.workspace == workspace && !self.minimized
    }

    /// The size of what the client drew, without its shadows.
    pub fn drawn_size(&self) -> Size {
        let size = self.window.geometry().size;
        Size {
            width: size.w,
            height: size.h,
        }
    }

    /// The sizes that the whole window can have with this frame.
    pub fn limits(&self, insets: Insets) -> Limits {
        let (min, max) = self.client_limits();
        let or = |size: i32, other: i32| if size > 0 { size.min(MAX_SIZE) } else { other };
        let max = Size {
            width: or(max.width, MAX_SIZE),
            height: or(max.height, MAX_SIZE),
        };
        // Ours must not contradict the client's.
        let min = Size {
            width: min
                .width
                .clamp(0, MAX_SIZE)
                .max(MIN_CONTENT.width.min(max.width)),
            height: min
                .height
                .clamp(0, MAX_SIZE)
                .max(MIN_CONTENT.height.min(max.height)),
        };
        Limits {
            min: min.grown(insets),
            max: max.grown(insets),
        }
    }

    /// Whether the client lets anybody else pick its size.
    pub fn is_resizable(&self) -> bool {
        let (min, max) = self.client_limits();
        !(min == max && min.width > 0 && min.height > 0)
    }

    /// The smallest and largest size the client asked for, 0 for any.
    fn client_limits(&self) -> (Size, Size) {
        let Some(toplevel) = self.window.toplevel() else {
            return (Size::default(), Size::default());
        };
        with_states(toplevel.wl_surface(), |states| {
            let mut cached = states.cached_state.get::<SurfaceCachedState>();
            let state = cached.current();
            let size = |s: smithay::utils::Size<i32, smithay::utils::Logical>| Size {
                width: s.w,
                height: s.h,
            };
            (size(state.min_size), size(state.max_size))
        })
    }
}

/// Every window with contents, on all workspaces.
#[derive(Default)]
pub struct Stack {
    /// Back to front. A dialog is always somewhere in front of its parent.
    windows: Vec<Managed>,
    focus_count: u64,
}

impl Stack {
    /// Back to front.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Managed> {
        self.windows.iter()
    }

    pub fn iter_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Managed> {
        self.windows.iter_mut()
    }

    /// What is visible on a workspace, front to back.
    pub fn visible(&self, workspace: u32) -> impl Iterator<Item = &Managed> {
        self.iter().rev().filter(move |w| w.is_on(workspace))
    }

    pub fn get(&self, id: WindowId) -> Option<&Managed> {
        self.windows.iter().find(|w| w.id == id)
    }

    pub fn get_mut(&mut self, id: WindowId) -> Option<&mut Managed> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    /// Finds a window by its main surface.
    pub fn find(&self, surface: &WlSurface) -> Option<WindowId> {
        let found = self.windows.iter().find(|w| w.window.is_surface(surface));
        found.map(|w| w.id)
    }

    pub fn push(&mut self, window: Managed) {
        self.windows.push(window);
    }

    pub fn remove(&mut self, id: WindowId) -> Option<Managed> {
        let index = self.windows.iter().position(|w| w.id == id)?;
        Some(self.windows.remove(index))
    }

    /// The window and all its dialogs, or for a dialog everything that
    /// belongs to the same main window. Back to front.
    pub fn family(&self, id: WindowId) -> Vec<WindowId> {
        let root = self.ancestors(id).last().unwrap_or(id);
        self.with_dialogs(root)
    }

    fn with_dialogs(&self, id: WindowId) -> Vec<WindowId> {
        self.windows
            .iter()
            .map(|w| w.id)
            .filter(|w| *w == id || self.ancestors(*w).any(|a| a == id))
            .collect()
    }

    /// The parent, its parent, and so on. Clients can make a circle out of
    /// their windows, so this ends after as many steps as there are windows.
    fn ancestors(&self, id: WindowId) -> impl Iterator<Item = WindowId> {
        let parent = |id: &WindowId| {
            let parent = self.get(*id)?.parent?;
            self.get(parent).map(|w| w.id)
        };
        std::iter::successors(parent(&id), parent).take(self.windows.len())
    }

    /// Brings a window to the front, together with its family. Its own
    /// dialogs stay in front of it.
    pub fn raise(&mut self, id: WindowId) {
        let family = self.family(id);
        let front = self.with_dialogs(id);
        // Sorting keeps the order of equal ones.
        self.windows.sort_by_key(|w| {
            if front.contains(&w.id) {
                2
            } else {
                i32::from(family.contains(&w.id))
            }
        });
    }

    pub fn note_focus(&mut self, id: WindowId) {
        self.focus_count += 1;
        let count = self.focus_count;
        if let Some(window) = self.get_mut(id) {
            window.last_focus = count;
        }
    }

    /// Snapped windows that are visible on a workspace, front to back.
    pub fn snapped(&self, workspace: u32) -> impl Iterator<Item = &Managed> {
        self.visible(workspace).filter(
            |w| matches!(w.placement.mode(), Mode::Snapped(zone) if zone != layout::Zone::Maximize),
        )
    }
}
