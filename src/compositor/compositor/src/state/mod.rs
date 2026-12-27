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
use config::{Config, ConfigError, Store};
use layout::Rect;
use smithay::{
    desktop::{PopupGrab, PopupManager, Space, Window, utils::send_frames_surface_tree},
    input::{
        SeatState,
        keyboard::{KeyboardHandle, Keycode},
        pointer::{CursorImageStatus, PointerHandle},
    },
    output::Output,
    reexports::{
        calloop::{EventLoop, LoopHandle, LoopSignal},
        wayland_server::{Display, DisplayHandle, protocol::wl_surface::WlSurface},
    },
    utils::{Clock, IsAlive, Monotonic},
    wayland::{
        compositor::CompositorState,
        dmabuf::DmabufState,
        output::OutputManagerState,
        selection::data_device::DataDeviceState,
        shell::xdg::{XdgShellState, decoration::XdgDecorationState},
        shm::ShmState,
        viewporter::ViewporterState,
    },
};
use tracing::warn;

use crate::{
    backend::Backend,
    input::{
        bindings::{Bindings, ModKey},
        drag::Drag,
        keyboard::{self, xkb_config},
        pointer::TitleClick,
    },
    render::{background::Hint, decoration::Preview, text::TextPainter},
    shell::{
        Transaction,
        decoration::Button,
        stack::Stack,
        window::{Unmapped, WindowId},
    },
};

pub struct State {
    pub display: DisplayHandle,
    pub loop_handle: LoopHandle<'static, State>,
    pub loop_signal: LoopSignal,
    pub clock: Clock<Monotonic>,
    pub config: Store,

    pub backend: Backend,
    pub redraw_queued: bool,
    pub last_frame: Instant,

    pub text: Option<TextPainter>,
    /// Tells a new user what to do with an empty nested window.
    pub hint: Option<Hint>,

    pub protocols: Protocols,
    pub keyboard: KeyboardHandle<State>,
    pub pointer: PointerHandle<State>,
    pub bindings: Bindings,
    /// Keys that triggered an action and are still held.
    pub intercepted_keys: Vec<Keycode>,
    pub cursor: CursorImageStatus,
    /// Shown at the pointer during drag and drop.
    pub drag_icon: Option<WlSurface>,

    /// Shown instead of the client's while the pointer is on a window's frame
    /// or drags one.
    pub frame_cursor: Option<CursorImageStatus>,
    /// The title bar button under the pointer.
    pub hovered: Option<(WindowId, Button)>,
    /// The title bar button that is held down.
    pub pressed: Option<(WindowId, Button)>,
    pub last_title_click: Option<TitleClick>,
    /// A window that is being moved or resized.
    pub drag: Option<Drag>,
    /// Where the dragged window would snap to.
    pub preview: Option<Rect>,
    pub preview_picture: Preview,

    pub stack: Stack,
    /// The workspace on screen, counted from 1.
    pub workspace: u32,
    /// Changes that wait for clients.
    pub transactions: Vec<Transaction>,
    pub transaction_count: u64,
    /// Tells clients which output they are on. Follows `stack`.
    pub space: Space<Window>,
    pub unmapped: Vec<Unmapped>,
    pub popups: PopupManager,
    /// The open menu that has all input, if any.
    pub popup_grab: Option<PopupGrab<State>>,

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
    pub dmabuf: DmabufState,
    _decoration: XdgDecorationState,
    _output_manager: OutputManagerState,
    _viewporter: ViewporterState,
}

/// Finds mistakes in a config that parsing it does not reveal.
fn check_config(config: &Config, mod_key: ModKey) -> Result<(), ConfigError> {
    keyboard::check(config)?;
    Bindings::new(config, mod_key).map(|_| ())
}

impl State {
    pub fn new(
        event_loop: &EventLoop<'static, State>,
        display: &Display<State>,
        backend: Backend,
        config_file: PathBuf,
    ) -> anyhow::Result<Self> {
        let handle = display.handle();
        let mod_key = backend.mod_key();
        let config = Store::open(config_file, |config| check_config(config, mod_key));
        if let Some(error) = config.error() {
            warn!("using the default config: {error}");
        }

        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(&handle, "seat0");
        let settings = &config.current().input.keyboard;
        let keyboard = seat
            .add_keyboard(
                xkb_config(settings),
                settings.repeat_delay,
                settings.repeat_rate,
            )
            .context("cannot load a keyboard layout")?;
        let pointer = seat.add_pointer();
        let bindings = Bindings::new(config.current(), mod_key)?;

        Ok(Self {
            protocols: Protocols {
                compositor: CompositorState::new::<Self>(&handle),
                xdg_shell: XdgShellState::new::<Self>(&handle),
                shm: ShmState::new::<Self>(&handle, []),
                seat: seat_state,
                data_device: DataDeviceState::new::<Self>(&handle),
                dmabuf: DmabufState::new(),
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
            text: None,
            hint: None,
            last_frame: Instant::now(),
            keyboard,
            pointer,
            bindings,
            intercepted_keys: Vec::new(),
            cursor: CursorImageStatus::default_named(),
            drag_icon: None,
            frame_cursor: None,
            hovered: None,
            pressed: None,
            last_title_click: None,
            drag: None,
            preview: None,
            preview_picture: Preview::new(),
            stack: Stack::default(),
            workspace: 1,
            transactions: Vec::new(),
            transaction_count: 0,
            space: Space::default(),
            unmapped: Vec::new(),
            popups: PopupManager::default(),
            popup_grab: None,
            socket_name: String::new(),
            ipc_socket: None,
            ipc_connections: 0,
        })
    }

    /// Runs after every round of events.
    pub fn after_dispatch(&mut self) {
        self.space.refresh();
        self.popups.cleanup();
        self.follow_popup_grab();
        if let Err(e) = self.display.flush_clients() {
            warn!("cannot send events to clients: {e}");
        }
    }

    pub fn send_frame_callbacks(&self, output: &Output) {
        let now: Duration = self.clock.now().into();
        for managed in self.stack.visible(self.workspace) {
            managed
                .window
                .send_frame(output, now, Some(Duration::ZERO), |_, _| {
                    Some(output.clone())
                });
        }
        let cursor = match &self.cursor {
            CursorImageStatus::Surface(surface) => Some(surface),
            _ => None,
        };
        for surface in cursor.into_iter().chain(&self.drag_icon) {
            send_frames_surface_tree(surface, output, now, Some(Duration::ZERO), |_, _| {
                Some(output.clone())
            });
        }
    }

    /// Goes back to the normal cursor if the client that supplied one is gone.
    pub fn forget_dead_cursors(&mut self) {
        if matches!(&self.cursor, CursorImageStatus::Surface(s) if !s.alive()) {
            self.cursor = CursorImageStatus::default_named();
        }
        self.drag_icon.take_if(|icon| !icon.alive());
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(socket) = &self.ipc_socket {
            let _ = std::fs::remove_file(socket);
        }
    }
}
