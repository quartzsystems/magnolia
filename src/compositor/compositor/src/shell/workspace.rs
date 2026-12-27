// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use super::window::WindowId;
use crate::state::State;

impl State {
    pub fn workspace_count(&self) -> u32 {
        u32::try_from(self.config.current().windows.workspaces).unwrap_or(1)
    }

    fn check_workspace(&self, workspace: u32) -> Result<(), String> {
        let count = self.workspace_count();
        if (1..=count).contains(&workspace) {
            Ok(())
        } else {
            Err(format!(
                "there is no workspace {workspace}, only 1 to {count}"
            ))
        }
    }

    pub fn show_workspace(&mut self, workspace: u32) -> Result<(), String> {
        self.check_workspace(workspace)?;
        if workspace != self.workspace {
            self.cancel_drag();
            self.workspace = workspace;
            self.windows_changed();
            self.focus_recent_window();
        }
        Ok(())
    }

    /// Moves a window and its dialogs, and stays on the current workspace.
    pub fn move_to_workspace(&mut self, id: WindowId, workspace: u32) -> Result<(), String> {
        self.check_workspace(workspace)?;
        if self.stack.get(id).is_none_or(|w| w.workspace == workspace) {
            return Ok(());
        }
        self.cancel_drag();
        for member in self.stack.family(id) {
            if let Some(window) = self.stack.get_mut(member) {
                window.workspace = workspace;
            }
        }
        self.windows_changed();
        self.focus_recent_window();
        Ok(())
    }

    /// Brings back windows from workspaces that no longer exist.
    pub fn drop_extra_workspaces(&mut self) {
        let count = self.workspace_count();
        for window in self.stack.iter_mut() {
            window.workspace = window.workspace.min(count);
        }
        self.workspace = self.workspace.min(count);
    }
}
