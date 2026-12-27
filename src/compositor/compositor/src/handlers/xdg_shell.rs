// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use layout::{Edges, Mode, Zone};
use smithay::{
    desktop::{
        PopupKeyboardGrab, PopupKind, PopupPointerGrab, PopupUngrabStrategy,
        find_popup_root_surface, get_popup_toplevel_coords,
    },
    input::{Seat, pointer::Focus},
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel::ResizeEdge,
        wayland_server::{
            Resource,
            protocol::{wl_output::WlOutput, wl_seat::WlSeat, wl_surface::WlSurface},
        },
    },
    utils::{Point, Serial},
    wayland::shell::xdg::{
        PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
    },
};
use tracing::debug;

use crate::{shell::window::WindowId, state::State};

impl XdgShellHandler for State {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.protocols.xdg_shell
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        self.add_window(surface);
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        self.remove_window(surface.wl_surface());
    }

    fn parent_changed(&mut self, surface: ToplevelSurface) {
        self.parent_changed(surface.wl_surface());
    }

    fn title_changed(&mut self, _surface: ToplevelSurface) {
        self.queue_redraw();
    }

    fn move_request(&mut self, surface: ToplevelSurface, _seat: WlSeat, serial: Serial) {
        if let Some(id) = self.window_with_click(&surface, serial) {
            self.start_move(id);
        }
    }

    fn resize_request(
        &mut self,
        surface: ToplevelSurface,
        _seat: WlSeat,
        serial: Serial,
        edges: ResizeEdge,
    ) {
        if let Some(id) = self.window_with_click(&surface, serial) {
            let has = |edge: &[ResizeEdge]| edge.contains(&edges);
            use ResizeEdge::{
                Bottom, BottomLeft, BottomRight, Left, Right, Top, TopLeft, TopRight,
            };
            let edges = Edges {
                left: has(&[Left, TopLeft, BottomLeft]),
                right: has(&[Right, TopRight, BottomRight]),
                top: has(&[Top, TopLeft, TopRight]),
                bottom: has(&[Bottom, BottomLeft, BottomRight]),
            };
            if !edges.is_empty() {
                self.start_resize(id, edges);
            }
        }
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        self.client_wants(&surface, |state, id| state.snap_window(id, Zone::Maximize));
        if let Some(window) = self.unmapped_window(surface.wl_surface()) {
            window.maximize = true;
        }
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        self.client_wants(&surface, |state, id| {
            let mode = state.stack.get(id).map(|w| w.placement.mode());
            if mode == Some(Mode::Snapped(Zone::Maximize)) {
                state.restore_window(id);
            }
        });
        if let Some(window) = self.unmapped_window(surface.wl_surface()) {
            window.maximize = false;
        }
    }

    fn fullscreen_request(&mut self, surface: ToplevelSurface, _output: Option<WlOutput>) {
        self.client_wants(&surface, |state, id| state.set_fullscreen(id, true));
        if let Some(window) = self.unmapped_window(surface.wl_surface()) {
            window.fullscreen = true;
        }
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        self.client_wants(&surface, |state, id| state.set_fullscreen(id, false));
        if let Some(window) = self.unmapped_window(surface.wl_surface()) {
            window.fullscreen = false;
        }
    }

    fn minimize_request(&mut self, surface: ToplevelSurface) {
        if let Some(id) = self.stack.find(surface.wl_surface()) {
            self.minimize_window(id);
        }
    }

    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        self.fit_popup(&surface);
        if let Err(e) = self.popups.track_popup(PopupKind::Xdg(surface)) {
            debug!("popup is already gone: {e}");
        }
    }

    fn reposition_request(
        &mut self,
        surface: PopupSurface,
        positioner: PositionerState,
        token: u32,
    ) {
        surface.with_pending_state(|state| {
            state.geometry = positioner.get_geometry();
            state.positioner = positioner;
        });
        self.fit_popup(&surface);
        surface.send_repositioned(token);
    }

    fn popup_destroyed(&mut self, _surface: PopupSurface) {
        self.queue_redraw();
    }

    fn grab(&mut self, surface: PopupSurface, seat: WlSeat, serial: Serial) {
        if let Some(seat) = Seat::from_resource(&seat) {
            self.grab_popup(surface, &seat, serial);
        }
    }
}

impl State {
    /// Does what a client asks for its window. Clients are owed an answer
    /// even if nothing changes.
    fn client_wants(
        &mut self,
        surface: &ToplevelSurface,
        change: impl FnOnce(&mut Self, WindowId),
    ) {
        let Some(id) = self.stack.find(surface.wl_surface()) else {
            return;
        };
        let placement = |state: &Self| state.stack.get(id).map(|w| w.placement);
        let before = placement(self);
        change(self, id);
        if placement(self) == before {
            surface.send_configure();
        }
    }

    /// The window of a client that wants to be dragged, if the pointer really
    /// is held down on that client.
    fn window_with_click(&self, surface: &ToplevelSurface, serial: Serial) -> Option<WindowId> {
        if !self.pointer.has_grab(serial) {
            return None;
        }
        let (clicked, _) = self.pointer.grab_start_data()?.focus?;
        if !clicked.id().same_client_as(&surface.wl_surface().id()) {
            return None;
        }
        self.stack.find(surface.wl_surface())
    }

    /// Answers a popup's first commit, which asks for its size and position.
    pub fn popup_committed(&mut self, surface: &WlSurface) {
        let Some(PopupKind::Xdg(popup)) = self.popups.find_popup(surface) else {
            return;
        };
        if !popup.is_initial_configure_sent()
            && let Err(e) = popup.send_configure()
        {
            debug!("cannot configure a popup: {e}");
        }
    }

    /// Gives a menu all input until it is closed, which a click outside of it
    /// does.
    //
    // Adapted from Smithay's anvil/src/shell/xdg.rs.
    fn grab_popup(&mut self, popup: PopupSurface, seat: &Seat<Self>, serial: Serial) {
        let kind = PopupKind::Xdg(popup);
        let Ok(root) = find_popup_root_surface(&kind) else {
            return;
        };
        if self.window_for_surface(&root).is_none() {
            return;
        }
        let mut grab = match self.popups.grab_popup::<Self>(root, kind, seat, serial) {
            Ok(grab) => grab,
            Err(e) => {
                debug!("popup cannot take the input: {e}");
                return;
            }
        };

        // A menu may replace the click or the menu that opened it, but not
        // something unrelated.
        let previous = grab.previous_serial().unwrap_or(serial);
        let keyboard = self.keyboard.clone();
        let pointer = self.pointer.clone();
        let keyboard_busy =
            keyboard.is_grabbed() && !(keyboard.has_grab(serial) || keyboard.has_grab(previous));
        let pointer_busy =
            pointer.is_grabbed() && !(pointer.has_grab(serial) || pointer.has_grab(previous));
        if keyboard_busy || pointer_busy {
            grab.ungrab(PopupUngrabStrategy::All);
            return;
        }
        keyboard.set_focus(self, grab.current_grab(), serial);
        keyboard.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
        self.popup_grab = Some(grab);
    }

    /// Moves or shrinks a popup so that it stays on the output.
    fn fit_popup(&self, popup: &PopupSurface) {
        let kind = PopupKind::Xdg(popup.clone());
        let Ok(root) = find_popup_root_surface(&kind) else {
            return;
        };
        let window = self.stack.find(&root).and_then(|id| self.stack.get(id));
        let output_area = self.output().and_then(|o| self.space.output_geometry(&o));
        let (Some(window), Some(mut area)) = (window, output_area) else {
            return;
        };
        let content = window.shown.content();
        // Popups are positioned relative to their parent.
        area.loc -= get_popup_toplevel_coords(&kind) + Point::from((content.x, content.y));
        popup.with_pending_state(|state| {
            state.geometry = state.positioner.get_unconstrained_geometry(area);
        });
    }
}
