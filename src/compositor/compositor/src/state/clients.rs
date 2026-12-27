// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{os::fd::OwnedFd, sync::Arc};

use anyhow::Context;
use smithay::{
    reexports::{
        calloop::{Interest, Mode, PostAction, generic::Generic},
        wayland_server::{
            Client, Display,
            backend::{ClientData, ClientId, DisconnectReason},
        },
    },
    wayland::{compositor::CompositorClientState, socket::ListeningSocketSource},
};
use tracing::{debug, error, warn};

use super::State;

/// What the compositor remembers about each client.
#[derive(Default)]
pub struct ClientState {
    pub compositor: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client: ClientId) {}

    fn disconnected(&self, client: ClientId, reason: DisconnectReason) {
        debug!(?client, ?reason, "client disconnected");
    }
}

impl ClientState {
    pub fn of(client: &Client) -> Option<&Self> {
        client.get_data::<Self>()
    }
}

/// Opens the first free `wayland-N` socket and starts serving clients.
pub fn listen(state: &mut State, mut display: Display<State>) -> anyhow::Result<()> {
    let socket = ListeningSocketSource::new_auto().context("cannot open a Wayland socket")?;
    state.socket_name = socket.socket_name().to_string_lossy().into_owned();
    state
        .loop_handle
        .insert_source(socket, |stream, (), state| {
            let client = Arc::new(ClientState::default());
            if let Err(e) = state.display.insert_client(stream, client) {
                warn!("cannot accept a client: {e}");
            }
        })
        .map_err(|e| e.error)
        .context("cannot watch the Wayland socket")?;

    let events: OwnedFd = display
        .backend()
        .poll_fd()
        .try_clone_to_owned()
        .context("cannot watch client connections")?;
    state
        .loop_handle
        .insert_source(
            Generic::new(events, Interest::READ, Mode::Level),
            move |_, _, state| {
                if let Err(e) = display.dispatch_clients(state) {
                    error!("cannot process client requests: {e}");
                }
                Ok(PostAction::Continue)
            },
        )
        .map_err(|e| e.error)
        .context("cannot watch client connections")?;
    Ok(())
}
