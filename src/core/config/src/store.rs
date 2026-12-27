// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::{Config, ConfigError};

/// The running configuration and what is wrong with the file, if anything.
///
/// A broken file never replaces a working configuration: at startup the
/// defaults are used, on reload the running one is kept.
#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    current: Config,
    error: Option<ConfigError>,
}

impl Store {
    /// Reads `path`. `check` can reject a config that parsed.
    pub fn open(path: PathBuf, check: impl Fn(&Config) -> Result<(), ConfigError>) -> Self {
        let mut store = Self {
            path,
            current: Config::default(),
            error: None,
        };
        store.reload(check);
        store
    }

    /// Reads the file again. Returns whether it was accepted.
    pub fn reload(&mut self, check: impl Fn(&Config) -> Result<(), ConfigError>) -> bool {
        match read(&self.path).and_then(|config| check(&config).map(|()| config)) {
            Ok(config) => {
                self.current = config;
                self.error = None;
                true
            }
            Err(mut error) => {
                error.path = Some(self.path.clone());
                self.error = Some(error);
                false
            }
        }
    }

    pub fn current(&self) -> &Config {
        &self.current
    }

    /// The problem found the last time the file was read.
    pub fn error(&self) -> Option<&ConfigError> {
        self.error.as_ref()
    }
}

fn read(path: &Path) -> Result<Config, ConfigError> {
    match fs::read_to_string(path) {
        Ok(text) => Config::parse(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(ConfigError::general(format!("cannot read the file: {e}"))),
    }
}
