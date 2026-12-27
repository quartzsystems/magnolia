// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Windows: which exist, where they are and which has the focus.
//!
//! [`stack::Stack`] knows every window and is the only place that decides
//! what is where. The `Space` in the state follows it and only tells clients
//! which output they are on.

mod arrange;
mod commands;
pub mod decoration;
pub mod focus;
pub mod hit;
pub mod stack;
pub mod window;
mod workspace;

pub use arrange::Transaction;
