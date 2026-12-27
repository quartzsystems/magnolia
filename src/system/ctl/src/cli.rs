// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::path::{self, PathBuf};

use clap::{Parser, Subcommand};
use ipc::{Action, Request};

#[derive(Parser)]
#[command(name = env!("CARGO_BIN_NAME"), version = release::LONG_VERSION, about = about())]
pub struct Cli {
    /// Print the answer as JSON.
    #[arg(long, global = true)]
    pub json: bool,

    /// Socket to connect to, instead of the compositor this runs in.
    #[arg(long, global = true)]
    pub socket: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

fn about() -> String {
    format!("Control the {} compositor", identity::NAME)
}

#[derive(Subcommand)]
pub enum Command {
    /// Print the compositor's version.
    Version,
    /// List outputs.
    Outputs,
    /// List windows, front to back.
    Windows,
    /// List workspaces.
    Workspaces,
    /// Do something a key binding can do.
    #[command(subcommand)]
    Action(ActionCommand),
    /// Save a picture of the output as a PNG file.
    Screenshot { path: PathBuf },
    /// Show what is wrong with the config file.
    ConfigErrors,
    /// Stop the compositor.
    Quit,
}

#[derive(Subcommand)]
pub enum ActionCommand {
    /// Start a program inside the compositor.
    Spawn {
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
    /// Ask the focused window to close.
    CloseWindow,
    /// Raise and focus the next window.
    NextWindow,
    /// Read the config file again.
    ReloadConfig,
    /// Stop the compositor.
    Exit,
}

impl Command {
    pub fn into_request(self) -> std::io::Result<Request> {
        Ok(match self {
            Self::Version => Request::Version,
            Self::Outputs => Request::Outputs,
            Self::Windows => Request::Windows,
            Self::Workspaces => Request::Workspaces,
            Self::Action(action) => Request::Action(action.into()),
            Self::Screenshot { path } => Request::Screenshot {
                path: path::absolute(path)?,
            },
            Self::ConfigErrors => Request::ConfigErrors,
            Self::Quit => Request::Quit,
        })
    }
}

impl From<ActionCommand> for Action {
    fn from(command: ActionCommand) -> Self {
        match command {
            ActionCommand::Spawn { command } => Self::Spawn(command),
            ActionCommand::CloseWindow => Self::CloseWindow,
            ActionCommand::NextWindow => Self::NextWindow,
            ActionCommand::ReloadConfig => Self::ReloadConfig,
            ActionCommand::Exit => Self::Exit,
        }
    }
}
