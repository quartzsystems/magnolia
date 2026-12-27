// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Command line control for a running compositor.

use clap::Parser;

#[derive(Parser)]
#[command(name = env!("CARGO_BIN_NAME"), version = release::LONG_VERSION, about = about())]
struct Cli {}

fn about() -> String {
    format!("Control the {} compositor", identity::NAME)
}

fn main() {
    let Cli {} = Cli::parse();
}
