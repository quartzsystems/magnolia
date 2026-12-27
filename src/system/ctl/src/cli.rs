// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::path::{self, PathBuf};

use clap::{Parser, Subcommand, ValueEnum};
use ipc::{Action, Direction, Edge, Request, Zone};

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
    /// Focus the window used least recently, also if it is minimized.
    NextWindow,
    /// Focus a window by its id.
    FocusWindow { id: u64 },
    /// Put the focused window in a zone, such as `left-half` or `top-right`.
    Snap { zone: Zone },
    /// Snap to the left half, then third, then two-thirds.
    SnapLeft,
    /// Snap to the right half, then third, then two-thirds.
    SnapRight,
    /// Snap to the quarter on one side.
    SnapQuarter { side: SideArg },
    /// Fill the work area.
    MaximizeWindow,
    /// Leave fullscreen or a zone, otherwise minimize.
    RestoreOrMinimizeWindow,
    /// Hide the focused window.
    MinimizeWindow,
    /// Cover the whole output, or stop doing so.
    ToggleFullscreen,
    /// Move an edge of the focused window. Right and down are positive.
    ResizeWindow {
        edge: EdgeArg,
        #[arg(allow_negative_numbers = true)]
        by: i32,
    },
    /// Show a workspace.
    Workspace { id: u32 },
    /// Move the focused window to a workspace.
    MoveToWorkspace { id: u32 },
    /// Read the config file again.
    ReloadConfig,
    /// Stop the compositor.
    Exit,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum SideArg {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum EdgeArg {
    Left,
    Right,
    Top,
    Bottom,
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
            ActionCommand::FocusWindow { id } => Self::FocusWindow(id),
            ActionCommand::Snap { zone } => Self::Snap(zone),
            ActionCommand::SnapLeft => Self::SnapLeft,
            ActionCommand::SnapRight => Self::SnapRight,
            ActionCommand::SnapQuarter { side } => Self::SnapQuarter(match side {
                SideArg::Left => Direction::Left,
                SideArg::Right => Direction::Right,
                SideArg::Up => Direction::Up,
                SideArg::Down => Direction::Down,
            }),
            ActionCommand::MaximizeWindow => Self::MaximizeWindow,
            ActionCommand::RestoreOrMinimizeWindow => Self::RestoreOrMinimizeWindow,
            ActionCommand::MinimizeWindow => Self::MinimizeWindow,
            ActionCommand::ToggleFullscreen => Self::ToggleFullscreen,
            ActionCommand::ResizeWindow { edge, by } => Self::ResizeWindow {
                edge: match edge {
                    EdgeArg::Left => Edge::Left,
                    EdgeArg::Right => Edge::Right,
                    EdgeArg::Top => Edge::Top,
                    EdgeArg::Bottom => Edge::Bottom,
                },
                by,
            },
            ActionCommand::Workspace { id } => Self::Workspace(id),
            ActionCommand::MoveToWorkspace { id } => Self::MoveToWorkspace(id),
            ActionCommand::ReloadConfig => Self::ReloadConfig,
            ActionCommand::Exit => Self::Exit,
        }
    }
}
