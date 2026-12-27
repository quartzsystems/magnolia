// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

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
    /// Raise and focus the window that was least recently in front.
    NextWindow,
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
        ];
        for (action, json) in encoded {
            assert_eq!(serde_json::to_string(&action).unwrap(), json);
            assert_eq!(serde_json::from_str::<Action>(json).unwrap(), action);
        }
    }
}
