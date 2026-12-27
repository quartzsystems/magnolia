// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Parsing, error messages and reloading.

// Clippy only exempts the test functions themselves, not their helpers.
#![allow(clippy::unwrap_used)]

use std::{fs, path::PathBuf};

use config::{Config, ConfigError, Effects, Store};
use ipc::Action;

fn error(text: &str) -> String {
    Config::parse(text).unwrap_err().to_string()
}

#[test]
fn empty_file_is_the_default() {
    assert_eq!(Config::parse("").unwrap(), Config::default());
}

#[test]
fn round_trips() {
    let mut config = Config::default();
    config.input.keyboard.layout = "us,de".into();
    config.input.keyboard.repeat_rate = 40;
    config.input.pointer.acceleration = -0.25;
    config.windows.snap_gap = 0;
    config.windows.accent_color = "#00ff7f".parse().unwrap();
    config.windows.effects = Effects::Off;
    config.startup = vec![vec!["foot".into(), "--server".into()]];
    config.bindings.0.insert(
        "Ctrl+Alt+Shift+Super+F5".parse().unwrap(),
        Action::Spawn(vec!["foot".into()]),
    );
    for config in [Config::default(), config] {
        let text = toml::to_string(&config).unwrap();
        assert_eq!(Config::parse(&text).unwrap(), config, "{text}");
    }
}

#[test]
fn bindings_extend_the_defaults() {
    let config = Config::parse("[bindings]\n\"mod+enter\" = \"none\"\n").unwrap();
    let get = |chord: &str| config.bindings.0.get(&chord.parse().unwrap()).cloned();
    assert_eq!(get("Mod+Return"), Some(Action::None));
    assert_eq!(get("Mod+Q"), Some(Action::CloseWindow));
}

#[test]
fn bad_configs_say_what_is_wrong() {
    let report: String = [
        "[windows]\nsnap_gap = 4\nboder_width = 2\n",
        "\n[window]\nsnap_gap = 4\n",
        "[input.keyboard]\nrepeat_rat = 4\n",
        "[windows]\nborder_width = 900\n",
        "[windows]\nborder_width = \"wide\"\n",
        "[windows]\naccent_color = \"pink\"\n",
        "[windows]\neffects = \"onn\"\n",
        "[input.pointer]\nacceleration = 3\n",
        "[bindings]\n\"Mod+Q\" = \"close-windw\"\n",
        "[bindings]\n\n\"Hyper+Q\" = \"close-window\"\n",
        "[bindings]\n\"Mod+\" = \"close-window\"\n",
        "[windows\nsnap_gap = 4\n",
    ]
    .iter()
    .map(|text| format!("{text}=> {}\n\n", error(text)))
    .collect();
    insta::assert_snapshot!(report);
}

struct TempFile(PathBuf);

impl TempFile {
    fn new(name: &str) -> Self {
        Self(std::env::temp_dir().join(format!("config-{}-{name}.toml", std::process::id())))
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn broken_file_at_startup_uses_defaults() {
    let file = TempFile::new("startup");
    fs::write(&file.0, "nonsense = 1").unwrap();
    let store = Store::open(file.0.clone(), |_| Ok(()));
    assert_eq!(store.current(), &Config::default());
    assert_eq!(store.error().unwrap().path.as_ref(), Some(&file.0));
}

#[test]
fn broken_reload_keeps_the_running_config() {
    let file = TempFile::new("reload");
    let mut store = Store::open(file.0.clone(), |_| Ok(()));
    assert!(store.error().is_none(), "a missing file is not an error");

    fs::write(&file.0, "[windows]\nsnap_gap = 20\n").unwrap();
    assert!(store.reload(|_| Ok(())));
    assert_eq!(store.current().windows.snap_gap, 20);

    fs::write(&file.0, "[windows]\nsnap_gap = -1\n").unwrap();
    assert!(!store.reload(|_| Ok(())));
    assert_eq!(store.current().windows.snap_gap, 20);
    assert_eq!(store.error().unwrap().line, Some(2));

    fs::write(&file.0, "[windows]\nsnap_gap = 5\n").unwrap();
    assert!(!store.reload(|_| Err(ConfigError::general("no"))));
    assert_eq!(store.current().windows.snap_gap, 20);

    assert!(store.reload(|_| Ok(())));
    assert!(store.error().is_none());
    assert_eq!(store.current().windows.snap_gap, 5);
}
