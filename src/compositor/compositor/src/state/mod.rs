// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Everything the compositor knows, in one place.

mod actions;
pub mod clients;
pub mod outputs;
mod spawn;

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use anyhow::Context;
use config::Store;
use smithay::{
    desktop::{PopupManager, Space, Window},
    input::{SeatState, keyboard::KeyboardHandle},
    output::Output,
    reexports::{
        calloop::{EventLoop, LoopHandle, LoopSignal},
        wayland_server::{Display, DisplayHandle},
    },
    utils::{Clock, Monotonic},
    wayland::{
        compositor::CompositorState,
        output::OutputManagerState,
        selection::data_device::DataDeviceState,
        shell::xdg::{XdgShellState, decoration::XdgDecorationState},
        shm::ShmState,
        viewporter::ViewporterState,
    },
};
use tracing::warn;

use crate::{backend::Backend, input::keyboard};

pub struct State {
    pub display: DisplayHandle,
    pub loop_handle: LoopHandle<'static, State>,
    pub loop_signal: LoopSignal,
    pub clock: Clock<Monotonic>,
    pub config: Store,

    pub backend: Backend,
    pub redraw_queued: bool,
    pub last_frame: Instant,

    pub protocols: Protocols,
    pub keyboard: KeyboardHandle<State>,

    /// Windows on screen.
    pub space: Space<Window>,
    /// Windows that have nothing to show yet, or no longer.
    pub unmapped: Vec<Window>,
    pub popups: PopupManager,

    /// Name for `WAYLAND_DISPLAY`. Empty until the socket exists.
    pub socket_name: String,
    /// Control socket, removed on exit.
    pub ipc_socket: Option<PathBuf>,
    pub ipc_connections: usize,
}

/// Smithay's side of each protocol.
pub struct Protocols {
    pub compositor: CompositorState,
    pub xdg_shell: XdgShellState,
    pub shm: ShmState,
    pub seat: SeatState<State>,
    pub data_device: DataDeviceState,
    _decoration: XdgDecorationState,
    _output_manager: OutputManagerState,
    _viewporter: ViewporterState,
}

impl State {
    pub fn new(
        event_loop: &EventLoop<'static, State>,
        display: &Display<State>,
        backend: Backend,
        config_file: PathBuf,
    ) -> anyhow::Result<Self> {
        let handle = display.handle();
        let config = Store::open(config_file, keyboard::check);
        if let Some(error) = config.error() {
            warn!("using the default config: {error}");
        }

        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(&handle, "seat0");
        let settings = &config.current().input.keyboard;
        let keyboard = seat
            .add_keyboard(
                keyboard::xkb_config(settings),
                settings.repeat_delay,
                settings.repeat_rate,
            )
            .context("cannot load a keyboard layout")?;
        seat.add_pointer();

        Ok(Self {
            protocols: Protocols {
                compositor: CompositorState::new::<Self>(&handle),
                xdg_shell: XdgShellState::new::<Self>(&handle),
                shm: ShmState::new::<Self>(&handle, []),
                seat: seat_state,
                data_device: DataDeviceState::new::<Self>(&handle),
                _decoration: XdgDecorationState::new::<Self>(&handle),
                _output_manager: OutputManagerState::new_with_xdg_output::<Self>(&handle),
                _viewporter: ViewporterState::new::<Self>(&handle),
            },
            display: handle,
            loop_handle: event_loop.handle(),
            loop_signal: event_loop.get_signal(),
            clock: Clock::new(),
            config,
            backend,
            redraw_queued: false,
            last_frame: Instant::now(),
            keyboard,
            space: Space::default(),
            unmapped: Vec::new(),
            popups: PopupManager::default(),
            socket_name: String::new(),
            ipc_socket: None,
            ipc_connections: 0,
        })
    }

    /// Runs after every round of events.
    pub fn after_dispatch(&mut self) {
        self.space.refresh();
        self.popups.cleanup();
        if let Err(e) = self.display.flush_clients() {
            warn!("cannot send events to clients: {e}");
        }
    }

    pub fn send_frame_callbacks(&self, output: &Output) {
        let now: Duration = self.clock.now().into();
        for window in self.space.elements() {
            window.send_frame(output, now, Some(Duration::ZERO), |_, _| {
                Some(output.clone())
            });
        }
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(socket) = &self.ipc_socket {
            let _ = std::fs::remove_file(socket);
        }
    }
}
