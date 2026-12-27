// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::path::{Path, PathBuf};

/// A name and id. Use [`crate::IDENTITY`]; other values exist for tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identity<'a> {
    pub name: &'a str,
    pub id: &'a str,
}

impl Identity<'_> {
    /// `<config home>/<id>/config.toml`.
    pub fn config_file(&self, config_home: &Path) -> PathBuf {
        config_home.join(self.id).join("config.toml")
    }

    /// `<runtime dir>/<id>-<wayland display>.sock`, one per running compositor.
    pub fn ipc_socket(&self, runtime_dir: &Path, wayland_display: &str) -> PathBuf {
        runtime_dir.join(format!("{}-{wayland_display}.sock", self.id))
    }

    /// Variable that tells clients where the IPC socket is.
    pub fn ipc_socket_env(&self) -> String {
        format!("{}_SOCKET", self.id.to_ascii_uppercase())
    }

    /// Variable that sets the log filter.
    pub fn log_env(&self) -> String {
        format!("{}_LOG", self.id.to_ascii_uppercase())
    }

    /// Value for `XDG_CURRENT_DESKTOP`.
    pub fn current_desktop(&self) -> String {
        self.name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn derived(identity: Identity<'_>) -> Vec<String> {
        vec![
            identity
                .config_file(Path::new("/cfg"))
                .display()
                .to_string(),
            identity
                .ipc_socket(Path::new("/run"), "wayland-1")
                .display()
                .to_string(),
            identity.ipc_socket_env(),
            identity.log_env(),
            identity.current_desktop(),
        ]
    }

    #[test]
    fn every_derived_value_follows_the_identity() {
        let ours = derived(crate::IDENTITY);
        let other = derived(Identity {
            name: "Zinnia",
            id: "zinnia",
        });
        assert_eq!(
            other,
            [
                "/cfg/zinnia/config.toml",
                "/run/zinnia-wayland-1.sock",
                "ZINNIA_SOCKET",
                "ZINNIA_LOG",
                "Zinnia",
            ]
        );
        for (a, b) in ours.iter().zip(&other) {
            assert_ne!(a, b);
            assert!(a.to_lowercase().contains(crate::ID));
        }
    }
}
