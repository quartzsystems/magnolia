// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::Action;

/// Longest accepted request line, in bytes.
pub const MAX_REQUEST_LEN: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Request {
    Version,
    Outputs,
    Windows,
    Workspaces,
    Action(Action),
    /// Save the whole output as a PNG file. The path must be absolute.
    Screenshot {
        path: PathBuf,
    },
    /// What is wrong with the config file, if anything.
    ConfigErrors,
    Quit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Response {
    Version(String),
    Outputs(Vec<Output>),
    /// Front to back.
    Windows(Vec<Window>),
    Workspaces(Vec<Workspace>),
    Screenshot {
        path: PathBuf,
        width: u32,
        height: u32,
    },
    ConfigErrors(Vec<String>),
    /// The request was carried out and has no result.
    Done,
    /// The request was refused or failed.
    Error(String),
}

/// A rectangle in the compositor's logical coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Output {
    pub name: String,
    pub rect: Rect,
    pub scale: f64,
    /// Refresh rate in millihertz.
    pub refresh: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    pub id: u64,
    pub title: String,
    pub app_id: String,
    pub rect: Rect,
    pub focused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    /// Counted from 1.
    pub id: u32,
    pub active: bool,
    /// How many windows are on it.
    pub windows: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_have_a_stable_encoding() {
        let requests = [
            (Request::ConfigErrors, r#""config-errors""#),
            (
                Request::Action(Action::CloseWindow),
                r#"{"action":"close-window"}"#,
            ),
            (
                Request::Screenshot {
                    path: "/tmp/a.png".into(),
                },
                r#"{"screenshot":{"path":"/tmp/a.png"}}"#,
            ),
        ];
        for (request, json) in requests {
            assert_eq!(serde_json::to_string(&request).unwrap(), json);
            assert_eq!(serde_json::from_str::<Request>(json).unwrap(), request);
        }
        assert_eq!(
            serde_json::to_string(&Response::Error("no".into())).unwrap(),
            r#"{"error":"no"}"#
        );
    }
}
