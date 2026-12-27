// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use smithay::{desktop::Window, utils::SERIAL_COUNTER};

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

    /// The window with the keyboard.
    pub fn focused_window(&self) -> Option<Window> {
        let surface = self.keyboard.current_focus()?;
        self.window_for_surface(&surface)
    }
}
