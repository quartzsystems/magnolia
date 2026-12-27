// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Keyboard and pointer.

pub mod bindings;
pub mod drag;
pub mod keyboard;
pub mod pointer;
mod pretend;

use smithay::backend::input::{InputBackend, InputEvent};

use crate::state::State;

impl State {
    pub fn input_event<B: InputBackend>(&mut self, event: InputEvent<B>) {
        match event {
            InputEvent::Keyboard { event } => self.key_event::<B>(&event),
            InputEvent::PointerMotionAbsolute { event } => self.pointer_moved::<B>(&event),
            InputEvent::PointerButton { event } => self.pointer_button::<B>(&event),
            InputEvent::PointerAxis { event } => self.pointer_axis::<B>(&event),
            // Touch, tablets and gestures come with real input devices.
            _ => {}
        }
    }
}
