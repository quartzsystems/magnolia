// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{
    io,
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    thread,
};

use super::State;

impl State {
    /// Starts a program as a client of this compositor.
    pub fn spawn(&self, command: &[String]) -> io::Result<()> {
        let [program, arguments @ ..] = command else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the command is empty",
            ));
        };
        let mut command = Command::new(program);
        command
            .args(arguments)
            .env("WAYLAND_DISPLAY", &self.socket_name)
            .env("XDG_CURRENT_DESKTOP", identity::IDENTITY.current_desktop())
            .env("XDG_SESSION_TYPE", "wayland")
            // There is no X server here. Without this, X11 programs would
            // open on the desktop that a nested compositor runs in.
            .env_remove("DISPLAY")
            .stdin(Stdio::null())
            .process_group(0);
        if let Some(socket) = &self.ipc_socket {
            command.env(identity::IDENTITY.ipc_socket_env(), socket);
        }
        let mut child = command.spawn()?;
        // Collect the exit status, or the process stays around as a zombie.
        thread::Builder::new()
            .name("reaper".to_owned())
            .spawn(move || child.wait())?;
        Ok(())
    }
}
