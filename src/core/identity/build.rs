// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Reads the root `identity.toml` and hands the name and id to the crate.

use std::{env, error::Error, fs, path::PathBuf};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    name: String,
    id: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    let file = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join("../../../identity.toml");
    println!("cargo:rerun-if-changed={}", file.display());

    let text =
        fs::read_to_string(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    let identity: Identity = toml::from_str(&text)?;

    // The id ends up in paths, socket names and environment variable names.
    let id = &identity.id;
    let valid = id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    if !valid {
        return Err(format!("id must be lowercase letters and digits, found {id:?}").into());
    }
    if identity.name.trim().is_empty() || identity.name.contains(char::is_control) {
        return Err("name must not be empty".into());
    }

    println!("cargo:rustc-env=IDENTITY_NAME={}", identity.name);
    println!("cargo:rustc-env=IDENTITY_ID={id}");
    Ok(())
}
