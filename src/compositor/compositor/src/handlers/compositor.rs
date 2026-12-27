// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::sync::LazyLock;

use smithay::{
    backend::renderer::utils::on_commit_buffer_handler,
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    reexports::wayland_server::{Client, protocol::wl_surface::WlSurface},
    wayland::compositor::{
        CompositorClientState, CompositorHandler, CompositorState, SurfaceAttributes, get_parent,
        is_sync_subsurface, with_states,
    },
};

use super::dmabuf::wait_for_gpu_buffers;
use crate::state::{State, clients::ClientState};

impl CompositorHandler for State {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.protocols.compositor
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        // Every client gets a `ClientState` when it connects.
        static UNKNOWN: LazyLock<CompositorClientState> =
            LazyLock::new(CompositorClientState::default);
        ClientState::of(client).map_or(&UNKNOWN, |state| &state.compositor)
    }

    fn new_surface(&mut self, surface: &WlSurface) {
        wait_for_gpu_buffers(surface);
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);

        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
            if let Some(window) = self.window_for_surface(&root) {
                window.on_commit();
            }
        }
        self.popups.commit(surface);
        self.popup_committed(surface);
        self.window_committed(surface);
        if matches!(&self.cursor, CursorImageStatus::Surface(cursor) if cursor == surface) {
            move_hotspot(surface);
        }
        self.queue_redraw();
    }
}

/// Keeps the hotspot at the same place when a client moves its cursor
/// surface's contents.
fn move_hotspot(surface: &WlSurface) {
    with_states(surface, |states| {
        let delta = states
            .cached_state
            .get::<SurfaceAttributes>()
            .current()
            .buffer_delta
            .take();
        let attributes = states.data_map.get::<CursorImageSurfaceData>();
        if let (Some(delta), Some(Ok(mut attributes))) = (delta, attributes.map(|a| a.lock())) {
            attributes.hotspot -= delta;
        }
    });
}
