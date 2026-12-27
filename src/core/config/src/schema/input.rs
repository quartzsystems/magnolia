// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use serde::{Deserialize, Serialize};

use super::range;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Input {
    pub keyboard: Keyboard,
    pub pointer: Pointer,
}

/// Keyboard layout, in XKB terms, and key repeat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Keyboard {
    /// For example `us` or `us,de`. Empty means the system default.
    pub layout: String,
    pub variant: String,
    pub model: String,
    /// For example `caps:escape`.
    pub options: String,
    /// Repeats per second. 0 turns repeat off.
    #[serde(deserialize_with = "range::int::<_, 0, 200>")]
    pub repeat_rate: i32,
    /// Milliseconds before a held key starts repeating.
    #[serde(deserialize_with = "range::int::<_, 50, 5000>")]
    pub repeat_delay: i32,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            layout: String::new(),
            variant: String::new(),
            model: String::new(),
            options: String::new(),
            repeat_rate: 25,
            repeat_delay: 400,
        }
    }
}

/// Only used when the compositor reads input devices itself. In a nested
/// window the host desktop has already applied its own acceleration.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pointer {
    /// -1.0 is slowest, 1.0 is fastest.
    #[serde(deserialize_with = "range::unit")]
    pub acceleration: f64,
}
