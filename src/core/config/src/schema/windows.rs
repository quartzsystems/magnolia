// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

use super::range;

/// Window appearance and behavior. Sizes are in logical pixels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Windows {
    /// Space around and between snapped windows.
    #[serde(deserialize_with = "range::int::<_, 0, 200>")]
    pub snap_gap: i32,
    #[serde(deserialize_with = "range::int::<_, 0, 32>")]
    pub border_width: i32,
    #[serde(deserialize_with = "range::int::<_, 16, 128>")]
    pub title_bar_height: i32,
    pub accent_color: Color,
    /// How many workspaces there are.
    #[serde(deserialize_with = "range::int::<_, 1, 32>")]
    pub workspaces: i32,
    pub effects: Effects,
}

impl Default for Windows {
    fn default() -> Self {
        Self {
            snap_gap: 8,
            border_width: 2,
            title_bar_height: 48,
            accent_color: Color {
                r: 0xf2,
                g: 0x7e,
                b: 0xa9,
            },
            workspaces: 4,
            effects: Effects::Auto,
        }
    }
}

/// Whether to draw blur and other costly effects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effects {
    /// On, except with software rendering.
    #[default]
    Auto,
    On,
    Off,
}

/// An opaque sRGB color, written `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

impl FromStr for Color {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.strip_prefix('#')
            .filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .map(|rgb| {
                let [_, r, g, b] = rgb.to_be_bytes();
                Self { r, g, b }
            })
            .ok_or_else(|| format!("`{s}` is not a color like `#f27ea9`"))
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(D::Error::custom)
    }
}
