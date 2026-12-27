// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Runs the real compositor without a display and checks it from outside.

// Clippy only exempts the test functions themselves, not their helpers.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod client;
mod config;
mod control;
mod dragging;
mod harness;
mod snapping;
mod windows;
