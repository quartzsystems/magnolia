// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{path::PathBuf, str::FromStr};

use clap::{Parser, ValueEnum};

#[derive(Parser)]
#[command(name = env!("CARGO_BIN_NAME"), version = release::LONG_VERSION, about = about())]
pub struct Cli {
    /// Where to show the desktop.
    #[arg(long, value_enum, default_value_t = BackendKind::Winit)]
    pub backend: BackendKind,

    /// Size of the output, or the initial size of the window.
    #[arg(long, value_name = "WIDTHxHEIGHT")]
    pub size: Option<OutputSize>,

    /// Config file to use instead of the one in the config directory.
    #[arg(long, value_name = "FILE")]
    pub config: Option<PathBuf>,
}

fn about() -> String {
    format!("The {} Wayland compositor", identity::NAME)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum BackendKind {
    /// A virtual output with software rendering.
    Headless,
    /// A window on the current desktop.
    Winit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputSize {
    pub width: u16,
    pub height: u16,
}

impl FromStr for OutputSize {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.split_once('x')
            .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
            .filter(|(w, h)| (1..=16384).contains(w) && (1..=16384).contains(h))
            .map(|(width, height)| Self { width, height })
            .ok_or_else(|| "expected a size like 1920x1080".to_owned())
    }
}
