// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The compositor's configuration file.
//!
//! Every setting has a default, so a missing file or key is fine. Anything the
//! file does contain has to be valid: unknown keys and out-of-range values are
//! errors that name the line.

mod error;
mod schema;
mod store;

pub use error::ConfigError;
pub use schema::{
    Config,
    bindings::{Bindings, Chord, ChordError, Modifiers},
    input::{Input, Keyboard, Pointer},
    windows::{Color, Effects, Windows},
};
pub use store::Store;
