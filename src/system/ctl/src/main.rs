// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Command line control for a running compositor.

mod cli;
mod print;

use std::{env, path::PathBuf, process::ExitCode};

use anyhow::{Context, bail};
use clap::Parser;
use ipc::{Client, Response};

use cli::Cli;

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> anyhow::Result<()> {
    let socket = match cli.socket {
        Some(socket) => socket,
        None => find_socket()?,
    };
    let request = cli.command.into_request()?;
    let response = Client::connect(&socket)
        .with_context(|| format!("no compositor at {}", socket.display()))?
        .request(&request)?;
    if let Response::Error(message) = response {
        bail!(message);
    }
    if cli.json {
        println!("{}", serde_json::to_string_pretty(&response)?);
    } else {
        print::response(&response);
    }
    Ok(())
}

/// The socket of the compositor this command runs in.
fn find_socket() -> anyhow::Result<PathBuf> {
    let variable = identity::IDENTITY.ipc_socket_env();
    if let Some(socket) = env::var_os(&variable) {
        return Ok(socket.into());
    }
    let runtime_dir = env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;
    let display = env::var("WAYLAND_DISPLAY")
        .with_context(|| format!("neither {variable} nor WAYLAND_DISPLAY is set"))?;
    Ok(identity::IDENTITY.ipc_socket(&PathBuf::from(runtime_dir), &display))
}
