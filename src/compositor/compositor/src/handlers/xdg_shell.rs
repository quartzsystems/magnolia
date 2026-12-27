// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use smithay::{
    desktop::{
        PopupKeyboardGrab, PopupKind, PopupPointerGrab, PopupUngrabStrategy,
        find_popup_root_surface, get_popup_toplevel_coords,
    },
    input::{Seat, pointer::Focus},
    reexports::wayland_server::protocol::{wl_seat::WlSeat, wl_surface::WlSurface},
    utils::Serial,
    wayland::shell::xdg::{
        PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
    },
};
use tracing::debug;

use crate::state::State;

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
        let window = self.window_for_surface(&root);
        let window_area = window.and_then(|w| self.space.element_geometry(&w));
        let output_area = self.output().and_then(|o| self.space.output_geometry(&o));
        let (Some(window_area), Some(mut area)) = (window_area, output_area) else {
            return;
        };
        // Popups are positioned relative to their parent.
        area.loc -= get_popup_toplevel_coords(&kind) + window_area.loc;
        popup.with_pending_state(|state| {
            state.geometry = state.positioner.get_unconstrained_geometry(area);
        });
    }
}
