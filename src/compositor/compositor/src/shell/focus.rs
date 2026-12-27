// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use smithay::{
    backend::input::InputTime,
    desktop::find_popup_root_surface,
    utils::{IsAlive, SERIAL_COUNTER},
};

use super::window::WindowId;
use crate::state::State;

impl State {
    /// Brings a window to the front and gives it the keyboard, showing it
    /// first if it is minimized or on another workspace. `None` takes the
    /// focus from every window.
    pub fn focus_window(&mut self, id: Option<WindowId>) {
        if let Some(id) = id {
            self.reveal(id);
            self.stack.raise(id);
            self.stack.note_focus(id);
        }
        let mut surface = None;
        for managed in self.stack.iter() {
            let focused = Some(managed.id) == id;
            managed.window.set_activated(focused);
            if let Some(toplevel) = managed.window.toplevel() {
                if !managed.hung {
                    toplevel.send_pending_configure();
                }
                if focused {
                    surface = Some(toplevel.wl_surface().clone());
                }
            }
        }
        let keyboard = self.keyboard.clone();
        keyboard.set_focus(self, surface, SERIAL_COUNTER.next_serial());
        self.windows_changed();
    }

    fn reveal(&mut self, id: WindowId) {
        for member in self.stack.family(id) {
            if let Some(window) = self.stack.get_mut(member) {
                window.minimized = false;
            }
        }
        if let Some(window) = self.stack.get(id)
            && window.workspace != self.workspace
        {
            self.workspace = window.workspace;
        }
    }

    /// Focuses the visible window that had the focus last, if there is one.
    pub fn focus_recent_window(&mut self) {
        let recent = self
            .stack
            .visible(self.workspace)
            .max_by_key(|window| window.last_focus)
            .map(|window| window.id);
        self.focus_window(recent);
    }

    /// Focuses the window on this workspace that was not used for the longest
    /// time. Repeating this goes through all of them, also minimized ones.
    pub fn focus_next_window(&mut self) {
        let focused = self.focused_window();
        let next = self
            .stack
            .iter()
            .filter(|w| w.workspace == self.workspace && Some(w.id) != focused)
            .min_by_key(|window| window.last_focus)
            .map(|window| window.id);
        if next.is_some() {
            self.focus_window(next);
        }
    }

    /// The window with the keyboard, itself or through one of its menus.
    pub fn focused_window(&self) -> Option<WindowId> {
        let surface = self.keyboard.current_focus()?;
        let root = self
            .popups
            .find_popup(&surface)
            .and_then(|popup| find_popup_root_surface(&popup).ok());
        self.stack.find(&root.unwrap_or(surface))
    }

    /// Hands the input on after a client has closed its own menu: to the menu
    /// that opened it, or back to the window. Smithay would only do so at the
    /// next key press.
    pub fn follow_popup_grab(&mut self) {
        let Some(grab) = self.popup_grab.take() else {
            return;
        };
        let keyboard = self.keyboard.clone();
        let pointer = self.pointer.clone();
        let ended = grab.has_ended();
        if ended {
            if keyboard.has_grab(grab.serial()) {
                keyboard.unset_grab(self);
            }
            if pointer.has_grab(grab.serial()) {
                pointer.unset_grab(self, SERIAL_COUNTER.next_serial(), InputTime::now());
                self.refresh_pointer_focus();
            }
        }
        let next = grab.current_grab().filter(IsAlive::alive);
        let lost = keyboard.current_focus().is_none_or(|s| !s.alive());
        if lost && next.is_some() {
            keyboard.set_focus(self, next, SERIAL_COUNTER.next_serial());
        }
        if !ended {
            self.popup_grab = Some(grab);
        }
    }
}
