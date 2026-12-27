// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use ::ipc::Action;
use smithay::desktop::Window;
use tracing::{info, warn};

use super::{State, check_config};
use crate::input::{bindings::Bindings, keyboard};

impl State {
    /// Does what a key binding or an IPC request asks for.
    pub fn run_action(&mut self, action: &Action) -> Result<(), String> {
        match action {
            Action::None => Ok(()),
            Action::Spawn(command) => self
                .spawn(command)
                .map_err(|e| format!("cannot start {command:?}: {e}")),
            Action::CloseWindow => {
                if let Some(toplevel) = self.focused_window().as_ref().and_then(Window::toplevel) {
                    toplevel.send_close();
                }
                Ok(())
            }
            Action::NextWindow => {
                let back = self.space.elements().next().cloned();
                self.focus_window(back.as_ref());
                Ok(())
            }
            Action::ReloadConfig => self.reload_config(),
            Action::Exit => {
                self.loop_signal.stop();
                Ok(())
            }
        }
    }

    fn reload_config(&mut self) -> Result<(), String> {
        let mod_key = self.backend.mod_key();
        if !self.config.reload(|config| check_config(config, mod_key)) {
            let error = self
                .config
                .error()
                .map(ToString::to_string)
                .unwrap_or_default();
            warn!("keeping the running config: {error}");
            return Err(error);
        }
        info!("config reloaded");
        self.bindings = Bindings::new(self.config.current(), mod_key).map_err(|e| e.to_string())?;
        let settings = self.config.current().input.keyboard.clone();
        let keyboard = self.keyboard.clone();
        keyboard.change_repeat_info(settings.repeat_rate, settings.repeat_delay);
        keyboard
            .set_xkb_config(self, keyboard::xkb_config(&settings))
            .map_err(|e| format!("cannot change the keyboard layout: {e}"))
    }

    /// Starts the programs listed in the config.
    pub fn run_startup(&mut self) {
        for command in self.config.current().startup.clone() {
            if let Err(e) = self.spawn(&command) {
                warn!("cannot start {command:?}: {e}");
            }
        }
    }
}
