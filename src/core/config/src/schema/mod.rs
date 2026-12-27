// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

pub mod bindings;
pub mod input;
mod range;
pub mod windows;

use serde::{Deserialize, Serialize};

use crate::ConfigError;
use bindings::Bindings;
use input::Input;
use windows::Windows;

/// The whole file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Programs started once the compositor is ready, each a command followed
    /// by its arguments.
    pub startup: Vec<Vec<String>>,
    pub input: Input,
    pub windows: Windows,
    pub bindings: Bindings,
}

impl Config {
    /// Parses the text of a config file.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        toml::from_str(text).map_err(|e| ConfigError::from_toml(text, &e))
    }
}
