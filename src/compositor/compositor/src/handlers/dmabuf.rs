// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use smithay::{
    backend::allocator::dmabuf::Dmabuf,
    reexports::{
        calloop::Interest,
        wayland_server::{Resource, protocol::wl_surface::WlSurface},
    },
    wayland::{
        compositor::{
            BufferAssignment, CompositorHandler, SurfaceAttributes, add_blocker,
            add_pre_commit_hook, with_states,
        },
        dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier, get_dmabuf},
    },
};
use tracing::debug;

use crate::state::State;

impl DmabufHandler for State {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.protocols.dmabuf
    }

    fn dmabuf_imported(
        &mut self,
        _global: &DmabufGlobal,
        dmabuf: Dmabuf,
        notifier: ImportNotifier,
    ) {
        if self.backend.can_import(&dmabuf) {
            if let Err(e) = notifier.successful::<Self>() {
                debug!("client left while its buffer was imported: {e}");
            }
        } else {
            notifier.failed();
        }
    }
}

/// Holds back a surface's new contents until the GPU has finished drawing
/// them. Otherwise one slow client would delay the whole desktop.
//
// Adapted from Smithay's anvil/src/shell/mod.rs.
pub fn wait_for_gpu_buffers(surface: &WlSurface) {
    add_pre_commit_hook::<State, _>(surface, |state, _, surface| {
        let dmabuf = with_states(surface, |states| {
            let mut attributes = states.cached_state.get::<SurfaceAttributes>();
            match &attributes.pending().buffer {
                Some(BufferAssignment::NewBuffer(buffer)) => get_dmabuf(buffer).cloned().ok(),
                _ => None,
            }
        });
        let Some((client, dmabuf)) = surface.client().zip(dmabuf) else {
            return;
        };
        // Fails if the buffer is ready already.
        let Ok((blocker, source)) = dmabuf.generate_blocker(Interest::READ) else {
            return;
        };
        let watched = state.loop_handle.insert_source(source, move |_, _, state| {
            let display = state.display.clone();
            state
                .client_compositor_state(&client)
                .blocker_cleared(state, &display);
            Ok(())
        });
        if watched.is_ok() {
            add_blocker(surface, blocker);
        }
    });
}
