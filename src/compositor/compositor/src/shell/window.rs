// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::sync::atomic::{AtomicU64, Ordering};

use smithay::{
    backend::renderer::utils::with_renderer_surface_state,
    desktop::{Window, WindowSurfaceType},
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point},
    wayland::{
        compositor::with_states,
        shell::xdg::{ToplevelSurface, XdgToplevelSurfaceData},
    },
};

use crate::state::State;

/// How far a new window moves away from one that is already in its place.
const CASCADE_STEP: i32 = 32;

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

impl State {
    /// Starts tracking a window. It is shown once it has something to show.
    pub fn add_window(&mut self, toplevel: ToplevelSurface) {
        let window = Window::new_wayland_window(toplevel);
        window.user_data().insert_if_missing(WindowId::next);
        self.unmapped.push(window);
    }

    pub fn remove_window(&mut self, surface: &WlSurface) {
        self.unmapped.retain(|w| !w.is_surface(surface));
        let mapped = self.space.elements().find(|w| w.is_surface(surface));
        if let Some(window) = mapped.cloned() {
            self.hide_window(&window);
        }
    }

    /// Finds a window by its main surface, shown or not.
    pub fn window_for_surface(&self, surface: &WlSurface) -> Option<Window> {
        self.space
            .elements()
            .chain(&self.unmapped)
            .find(|w| w.is_surface(surface))
            .cloned()
    }

    /// Shows, hides or configures a window after its main surface changed.
    pub fn window_committed(&mut self, surface: &WlSurface) {
        let waiting = self.unmapped.iter().position(|w| w.is_surface(surface));
        if let Some(index) = waiting {
            let configured = self
                .unmapped
                .get(index)
                .and_then(Window::toplevel)
                .is_none_or(|toplevel| {
                    let configured = toplevel.is_initial_configure_sent();
                    if !configured {
                        toplevel.send_configure();
                    }
                    configured
                });
            if configured && has_buffer(surface) {
                let window = self.unmapped.remove(index);
                self.show_window(window);
            }
        } else if !has_buffer(surface) {
            let mapped = self.space.elements().find(|w| w.is_surface(surface));
            if let Some(window) = mapped.cloned() {
                self.hide_window(&window);
                self.unmapped.push(window);
            }
        }
    }

    fn show_window(&mut self, window: Window) {
        let location = self.place(&window);
        self.space.map_element(window.clone(), location, true);
        self.focus_window(Some(&window));
    }

    fn hide_window(&mut self, window: &Window) {
        self.space.unmap_elem(window);
        self.focus_front_window();
    }

    /// Centers a new window, then moves it until it does not exactly cover
    /// the corner of another.
    fn place(&self, window: &Window) -> Point<i32, Logical> {
        let Some(area) = self.output().and_then(|o| self.space.output_geometry(&o)) else {
            return Point::default();
        };
        let size = window.geometry().size;
        // A window larger than the output still gets a reachable top left.
        let mut location = Point::from((
            area.loc.x + ((area.size.w - size.w) / 2).max(0),
            area.loc.y + ((area.size.h - size.h) / 2).max(0),
        ));
        for _ in 0..self.space.elements().len() {
            let taken = self
                .space
                .elements()
                .any(|w| self.space.element_location(w) == Some(location));
            if !taken {
                break;
            }
            location += Point::from((CASCADE_STEP, CASCADE_STEP));
        }
        location
    }

    /// The surface at a position, and where that surface starts.
    pub fn surface_under(
        &self,
        position: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        let (window, origin) = self.space.element_under(position)?;
        let (surface, offset) =
            window.surface_under(position - origin.to_f64(), WindowSurfaceType::ALL)?;
        Some((surface, (origin + offset).to_f64()))
    }
}
