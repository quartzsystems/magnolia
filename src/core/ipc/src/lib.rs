// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The protocol between the compositor and the tools that control it.
//!
//! Both sides exchange one JSON object or string per line over a Unix socket:
//! the client sends a [`Request`], the compositor answers with a [`Response`].

mod action;
mod client;
mod message;

pub use action::Action;
pub use client::{Client, ClientError};
pub use layout::{Direction, Edge, Rect, Zone};
pub use message::{Input, MAX_REQUEST_LEN, Output, Request, Response, Window, Workspace};
