// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use layout::{Direction, Edge, Zone};
use serde::{Deserialize, Serialize};

/// Something the compositor can be told to do, by a key binding or over IPC.
///
/// Written the same way in the config file and in IPC messages: actions
/// without an argument are a string, the others a one-entry table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    /// Do nothing. Bind a key to this to remove a default binding.
    None,
    /// Start a program: the command followed by its arguments.
    Spawn(Vec<String>),
    /// Ask the focused window to close.
    CloseWindow,
    /// Focus the window on this workspace that was not used for the longest
    /// time, and restore it if it is minimized.
    NextWindow,
    /// Focus a window by its id, wherever it is.
    FocusWindow(u64),

    /// Put the focused window in a zone.
    Snap(Zone),
    /// Snap to the left half, then third, then two-thirds.
    SnapLeft,
    /// Snap to the right half, then third, then two-thirds.
    SnapRight,
    /// Snap to the quarter on this side.
    SnapQuarter(Direction),
    /// Fill the work area.
    MaximizeWindow,
    /// Go back to the size from before fullscreen or snapping. If there is
    /// none, minimize.
    RestoreOrMinimizeWindow,
    /// Hide the focused window until it is focused again.
    MinimizeWindow,
    /// Cover the whole output, or stop doing so.
    ToggleFullscreen,
    /// Move an edge of the focused window by some pixels, right and down
    /// being positive. Snapped neighbours follow.
    ResizeWindow { edge: Edge, by: i32 },

    /// Show a workspace, counted from 1.
    Workspace(u32),
    /// Move the focused window to a workspace, without following it.
    MoveToWorkspace(u32),

    /// Read the config file again.
    ReloadConfig,
    /// Stop the compositor.
    Exit,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_have_a_stable_encoding() {
        let encoded = [
            (Action::CloseWindow, r#""close-window""#),
            (Action::Spawn(vec!["foot".into()]), r#"{"spawn":["foot"]}"#),
            (Action::Snap(Zone::LeftHalf), r#"{"snap":"left-half"}"#),
            (
                Action::SnapQuarter(Direction::Up),
                r#"{"snap-quarter":"up"}"#,
            ),
            (
                Action::ResizeWindow {
                    edge: Edge::Right,
                    by: -5,
                },
                r#"{"resize-window":{"edge":"right","by":-5}}"#,
            ),
            (Action::Workspace(2), r#"{"workspace":2}"#),
        ];
        for (action, json) in encoded {
            assert_eq!(serde_json::to_string(&action).unwrap(), json);
            assert_eq!(serde_json::from_str::<Action>(json).unwrap(), action);
        }
    }
}
