// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The Wayland compositor.

mod backend;
mod cli;
mod handlers;
mod input;
mod ipc;
mod render;
mod shell;
mod state;

use std::{
    env,
    io::{self, IsTerminal},
    path::PathBuf,
    process::ExitCode,
};

use anyhow::Context;
use clap::Parser;
use smithay::reexports::{calloop::EventLoop, wayland_server::Display};
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

use cli::Cli;
use state::State;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let filter = EnvFilter::try_from_env(identity::IDENTITY.log_env())
        .unwrap_or_else(|_| EnvFilter::new("info,smithay=warn,winit=warn,winit_x11=off"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(io::stderr)
        .with_ansi(io::stderr().is_terminal())
        .init();

    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> anyhow::Result<()> {
    let config_file = match cli.config {
        Some(path) => path,
        None => identity::IDENTITY.config_file(&config_home()?),
    };

    let mut event_loop = EventLoop::<State>::try_new().context("cannot create the event loop")?;
    let display = Display::<State>::new().context("cannot create the Wayland display")?;

    let backend = backend::init(cli.backend, cli.size)?;
    let mut state = State::new(&event_loop, &display, backend.backend, config_file)?;
    state.add_output(backend.output);
    if let Some(events) = backend.events {
        backend::winit::start(&mut state, events)?;
    }
    state::clients::listen(&mut state, display)?;
    ipc::server::listen(&mut state)?;
    info!(socket = %state.socket_name, "ready");
    state.run_startup();

    event_loop
        .run(None, &mut state, State::after_dispatch)
        .context("the event loop failed")
}

fn config_home() -> anyhow::Result<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".config")))
        .context("neither XDG_CONFIG_HOME nor HOME is set")
}
