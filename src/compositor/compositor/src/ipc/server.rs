// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{
    env, fs,
    io::{self, ErrorKind},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
};

use anyhow::Context;
use smithay::reexports::calloop::{Interest, Mode, PostAction, generic::Generic};
use tracing::warn;

use super::connection::Connection;
use crate::state::State;

/// More than this many clients at once are turned away.
const MAX_CONNECTIONS: usize = 64;

/// Opens the control socket next to the Wayland socket.
pub fn listen(state: &mut State) -> anyhow::Result<()> {
    let runtime_dir = env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;
    let path = identity::IDENTITY.ipc_socket(&PathBuf::from(runtime_dir), &state.socket_name);
    let listener =
        bind(&path).with_context(|| format!("cannot open the socket {}", path.display()))?;
    state.ipc_socket = Some(path);

    state
        .loop_handle
        .insert_source(
            Generic::new(listener, Interest::READ, Mode::Level),
            |_, listener, state| {
                match listener.accept() {
                    Ok((stream, _)) => {
                        if let Err(e) = add_connection(state, stream) {
                            warn!("cannot accept a control connection: {e}");
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                    Err(e) => warn!("cannot accept a control connection: {e}"),
                }
                Ok(PostAction::Continue)
            },
        )
        .map_err(|e| e.error)
        .context("cannot watch the control socket")?;
    Ok(())
}

fn bind(path: &PathBuf) -> io::Result<UnixListener> {
    // The name belongs to our Wayland socket, which we hold the lock for, so
    // a file that is already here was left behind by a crash.
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

fn add_connection(state: &mut State, stream: UnixStream) -> io::Result<()> {
    if state.ipc_connections >= MAX_CONNECTIONS {
        return Err(io::Error::other("too many connections"));
    }
    stream.set_nonblocking(true)?;
    let mut connection = Connection::default();
    // Edge-triggered, because a connection is only sometimes interested in
    // being writable. `Connection` always continues until it would block.
    state
        .loop_handle
        .insert_source(
            Generic::new(stream, Interest::BOTH, Mode::Edge),
            move |_, stream, state| {
                if connection.advance(stream, state) {
                    Ok(PostAction::Continue)
                } else {
                    state.ipc_connections = state.ipc_connections.saturating_sub(1);
                    Ok(PostAction::Remove)
                }
            },
        )
        .map_err(|e| io::Error::other(e.error))?;
    state.ipc_connections += 1;
    Ok(())
}
