// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use ::ipc::Action;
use layout::{Mode, Zone};
use tracing::{info, warn};

use super::{State, check_config};
use crate::{
    input::{bindings::Bindings, keyboard},
    shell::window::WindowId,
};

impl State {
    /// Does what a key binding or an IPC request asks for.
    pub fn run_action(&mut self, action: &Action) -> Result<(), String> {
        match action {
            Action::None => Ok(()),
            Action::Spawn(command) => self
                .spawn(command)
                .map_err(|e| format!("cannot start {command:?}: {e}")),
            Action::NextWindow => {
                self.focus_next_window();
                Ok(())
            }
            Action::FocusWindow(id) => {
                let id = WindowId(*id);
                if self.stack.get(id).is_none() {
                    return Err(format!("there is no window {}", id.0));
                }
                self.focus_window(Some(id));
                Ok(())
            }
            Action::Workspace(workspace) => self.show_workspace(*workspace),
            Action::ReloadConfig => self.reload_config(),
            Action::Exit => {
                self.loop_signal.stop();
                Ok(())
            }
            // The others are about the focused window. Without one there is
            // nothing to do.
            _ => match self.focused_window() {
                Some(id) => self.run_window_action(action, id),
                None => Ok(()),
            },
        }
    }

    fn run_window_action(&mut self, action: &Action, id: WindowId) -> Result<(), String> {
        match action {
            Action::CloseWindow => self.close_window(id),
            Action::Snap(zone) => self.snap_window(id, *zone),
            Action::SnapLeft => self.snap_next(id, Zone::next_left),
            Action::SnapRight => self.snap_next(id, Zone::next_right),
            Action::SnapQuarter(direction) => self.snap_quarter(id, *direction),
            Action::MaximizeWindow => self.snap_window(id, Zone::Maximize),
            Action::RestoreOrMinimizeWindow => {
                if !self.restore_window(id) {
                    self.minimize_window(id);
                }
            }
            Action::MinimizeWindow => self.minimize_window(id),
            Action::ToggleFullscreen => {
                let fullscreen = self
                    .stack
                    .get(id)
                    .is_some_and(|w| w.placement.mode() == Mode::Fullscreen);
                self.set_fullscreen(id, !fullscreen);
            }
            Action::ResizeWindow { edge, by } => self.resize_window(id, *edge, *by),
            Action::MoveToWorkspace(workspace) => {
                return self.move_to_workspace(id, *workspace);
            }
            Action::None
            | Action::Spawn(_)
            | Action::NextWindow
            | Action::FocusWindow(_)
            | Action::ReloadConfig
            | Action::Workspace(_)
            | Action::Exit => {}
        }
        Ok(())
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
        self.cancel_drag();
        self.drop_extra_workspaces();
        self.arrange_all();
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
