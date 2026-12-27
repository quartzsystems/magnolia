// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use smithay::{
    reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode,
    wayland::shell::xdg::{ToplevelSurface, decoration::XdgDecorationHandler},
};

use crate::state::State;

/// Windows get our title bar unless their client insists on its own.
impl XdgDecorationHandler for State {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        set_mode(&toplevel, Some(Mode::ServerSide));
    }

    fn request_mode(&mut self, toplevel: ToplevelSurface, mode: Mode) {
        set_mode(&toplevel, Some(mode));
    }

    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        set_mode(&toplevel, Some(Mode::ServerSide));
    }

    fn decoration_destroyed(&mut self, toplevel: ToplevelSurface) {
        set_mode(&toplevel, None);
    }
}

fn set_mode(toplevel: &ToplevelSurface, mode: Option<Mode>) {
    toplevel.with_pending_state(|state| state.decoration_mode = mode);
    // Before that, the mode is part of the first configure.
    if toplevel.is_initial_configure_sent() {
        toplevel.send_pending_configure();
    }
}
