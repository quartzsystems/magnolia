// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use smithay::{
    backend::input::InputTime,
    desktop::{Window, find_popup_root_surface},
    utils::{IsAlive, SERIAL_COUNTER},
};

use crate::state::State;

impl State {
    /// Brings a window to the front and gives it the keyboard. `None` takes
    /// the focus from every window.
    pub fn focus_window(&mut self, window: Option<&Window>) {
        match window {
            Some(window) => self.space.raise_element(window, true),
            None => {
                for window in self.space.elements() {
                    window.set_activated(false);
                }
            }
        }
        for toplevel in self.space.elements().filter_map(Window::toplevel) {
            toplevel.send_pending_configure();
        }

        let surface = window
            .and_then(Window::toplevel)
            .map(|toplevel| toplevel.wl_surface().clone());
        let keyboard = self.keyboard.clone();
        keyboard.set_focus(self, surface, SERIAL_COUNTER.next_serial());
        self.queue_redraw();
    }

    /// Focuses whichever window is in front, if there is one.
    pub fn focus_front_window(&mut self) {
        let front = self.space.elements().next_back().cloned();
        self.focus_window(front.as_ref());
    }

    /// The window with the keyboard, itself or through one of its menus.
    pub fn focused_window(&self) -> Option<Window> {
        let surface = self.keyboard.current_focus()?;
        let root = self
            .popups
            .find_popup(&surface)
            .and_then(|popup| find_popup_root_surface(&popup).ok());
        self.window_for_surface(&root.unwrap_or(surface))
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
