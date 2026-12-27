// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::fs;

use ipc::{Action, Request, Response};

use crate::harness::{Compositor, wait_for};

fn errors(compositor: &Compositor) -> Vec<String> {
    match compositor.request(&Request::ConfigErrors) {
        Response::ConfigErrors(errors) => errors,
        other => panic!("unexpected answer: {other:?}"),
    }
}

#[test]
fn a_broken_config_is_reported_and_can_be_fixed() {
    let compositor = Compositor::start_with_config("[windows]\nsnap_gpa = 3\n");
    let found = errors(&compositor);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].contains("line 2") && found[0].contains("`snap_gap`"),
        "{found:?}"
    );

    let reload = Request::Action(Action::ReloadConfig);
    let file = compositor.dir.join("config.toml");
    fs::write(&file, "[input.keyboard]\nlayout = \"nowhere\"\n").unwrap();
    assert!(matches!(compositor.request(&reload), Response::Error(_)));
    assert!(errors(&compositor)[0].contains("nowhere"));

    fs::write(&file, "[input.keyboard]\nlayout = \"de\"\n").unwrap();
    assert_eq!(compositor.request(&reload), Response::Done);
    assert!(errors(&compositor).is_empty());
}

#[test]
fn starts_programs() {
    let compositor = Compositor::start_with_config(
        "startup = [[\"sh\", \"-c\", \"echo $WAYLAND_DISPLAY,$DISPLAY > $XDG_RUNTIME_DIR/env\"]]",
    );
    let text = wait_for("the startup program", || {
        fs::read_to_string(compositor.dir.join("env"))
            .ok()
            .filter(|text| text.ends_with('\n'))
    });
    assert_eq!(text.trim(), format!("{},", compositor.wayland_display()));

    let missing = Request::Action(Action::Spawn(vec!["/no/such/program".into()]));
    assert!(matches!(compositor.request(&missing), Response::Error(_)));
    let empty = Request::Action(Action::Spawn(vec![]));
    assert!(matches!(compositor.request(&empty), Response::Error(_)));
}
