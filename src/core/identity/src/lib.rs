// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The product's name and id, and every path or name derived from them.
//!
//! Both come from the root `identity.toml` at build time. Nothing else in the
//! source may spell out the name.

mod derived;

pub use derived::Identity;

/// Name shown to people.
pub const NAME: &str = env!("IDENTITY_NAME");

/// Lowercase id used in paths, sockets and variables.
pub const ID: &str = env!("IDENTITY_ID");

/// The identity this build was made with.
pub const IDENTITY: Identity<'static> = Identity { name: NAME, id: ID };
