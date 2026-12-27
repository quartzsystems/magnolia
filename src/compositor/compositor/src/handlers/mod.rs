// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! What to do when a client asks for something, one file per protocol.

mod compositor;
mod decoration;
mod dmabuf;
mod output;
mod seat;
mod selection;
mod shm;
mod xdg_shell;

smithay::delegate_dispatch2!(crate::state::State);
