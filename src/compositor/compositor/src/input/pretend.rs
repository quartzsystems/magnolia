// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use ::ipc::Input;
use smithay::{
    backend::input::{ButtonState, InputTime, KeyState},
    input::keyboard::Keycode,
};

use crate::{backend::Backend, state::State};

/// XKB numbers keys differently from Linux, for historical reasons.
const XKB_OFFSET: u32 = 8;

impl State {
    /// Handles input that a test sends instead of a device.
    pub fn pretend_input(&mut self, input: Input) -> Result<(), String> {
        if !matches!(self.backend, Backend::Headless(_)) {
            return Err("input is only accepted by the headless backend".to_owned());
        }
        let time = InputTime::now();
        match input {
            Input::PointerMove { x, y } => {
                self.pointer_to((f64::from(x), f64::from(y)).into(), time);
            }
            Input::PointerButton { button, pressed } => {
                let state = if pressed {
                    ButtonState::Pressed
                } else {
                    ButtonState::Released
                };
                self.button(button, state, time);
            }
            Input::Key { key, pressed } => {
                let state = if pressed {
                    KeyState::Pressed
                } else {
                    KeyState::Released
                };
                let code = Keycode::new(key.saturating_add(XKB_OFFSET));
                self.key(code, state, time);
            }
        }
        Ok(())
    }
}
