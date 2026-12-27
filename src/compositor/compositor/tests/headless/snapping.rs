// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Zones, restoring, workspaces and focus. The output is 640x480 with gaps of
//! 8 pixels, so quarters are 308x228.

use std::time::Instant;

use ipc::{Action, Direction, Edge, Rect, Request, Response, Zone};

use crate::{
    client::{Options, TestClient},
    harness::{Compositor, wait_for},
};

const fn client(title: &'static str, color: [u8; 3]) -> Options {
    Options {
        title,
        color,
        ..Options::DEFAULT
    }
}

const RED: Options = client("red", [255, 0, 0]);
const GREEN: Options = client("green", [0, 255, 0]);
const BLUE: Options = client("blue", [0, 0, 255]);
const WHITE: Options = client("white", [255, 255, 255]);

fn start(compositor: &Compositor, options: &[Options]) -> Vec<TestClient> {
    let first = compositor.windows().len();
    options
        .iter()
        .enumerate()
        .map(|(i, options)| {
            let client = TestClient::start(compositor, *options);
            compositor.wait_for_windows(first + i + 1);
            client
        })
        .collect()
}

fn windows_on(compositor: &Compositor, workspace: usize) -> usize {
    match compositor.request(&Request::Workspaces) {
        Response::Workspaces(all) => all[workspace - 1].windows,
        other => panic!("unexpected answer: {other:?}"),
    }
}

/// The whole of what this milestone is about.
#[test]
fn four_clients_in_quarters() {
    let compositor = Compositor::start();
    let mut clients = start(&compositor, &[RED, GREEN, BLUE, WHITE]);
    let blue_before = compositor.window("blue").rect;

    let quarters = [
        ("red", Zone::TopLeft, Rect::new(8, 8, 308, 228)),
        ("green", Zone::TopRight, Rect::new(324, 8, 308, 228)),
        ("blue", Zone::BottomLeft, Rect::new(8, 244, 308, 228)),
        ("white", Zone::BottomRight, Rect::new(324, 244, 308, 228)),
    ];
    for (title, zone, _) in quarters {
        compositor.act_on(title, Action::Snap(zone));
    }
    for (title, zone, rect) in quarters {
        compositor.wait_for_rect(title, rect);
        assert_eq!(compositor.window(title).zone, Some(zone));
    }
    // The clients have drawn themselves in these sizes.
    let picture = compositor.screenshot();
    for ((_, _, r), color) in quarters
        .iter()
        .zip([RED, GREEN, BLUE, WHITE].map(|o| o.color))
    {
        assert_eq!(picture.pixel(r.x, r.y), color);
        assert_eq!(picture.pixel(r.right() - 1, r.bottom() - 1), color);
        assert_ne!(picture.pixel(r.x - 1, r.y), color);
        assert_ne!(picture.pixel(r.right() - 1, r.bottom()), color);
    }

    // One shared edge moves, and the row below stays.
    let edge = Action::ResizeWindow {
        edge: Edge::Right,
        by: 50,
    };
    compositor.act_on("red", edge);
    compositor.wait_for_rect("red", Rect::new(8, 8, 358, 228));
    compositor.wait_for_rect("green", Rect::new(374, 8, 258, 228));
    assert_eq!(compositor.window("blue").rect, quarters[2].2);
    assert_eq!(compositor.window("white").rect, quarters[3].2);

    compositor.act_on("blue", Action::RestoreOrMinimizeWindow);
    compositor.wait_for_rect("blue", blue_before);
    assert_eq!(compositor.window("blue").zone, None);

    compositor.act_on("white", Action::MoveToWorkspace(2));
    let white = compositor.window("white");
    assert_eq!((white.workspace, white.focused), (2, false));
    assert_eq!(
        (windows_on(&compositor, 1), windows_on(&compositor, 2)),
        (3, 1)
    );
    assert_ne!(compositor.screenshot().pixel(600, 450), WHITE.color);

    compositor.act_on("green", Action::CloseWindow);
    wait_for("the green client to exit", || clients[1].exited());
    compositor.wait_for_windows(3);
    assert_eq!(compositor.window("red").rect, Rect::new(8, 8, 358, 228));
    assert_eq!(compositor.window("blue").rect, blue_before);
    assert_eq!(windows_on(&compositor, 1), 2);

    compositor.action(Action::Workspace(2));
    assert!(compositor.window("white").focused);
    assert_eq!(compositor.window("white").rect, quarters[3].2);
    let picture = compositor.screenshot();
    assert_eq!(picture.pixel(600, 450), WHITE.color);
    assert_ne!(picture.pixel(20, 20), RED.color);
}

#[test]
fn keys_snap_and_restore() {
    const SUPER: u32 = 125;
    const TAB: u32 = 15;
    const SHIFT: u32 = 42;
    const UP: u32 = 103;
    const LEFT: u32 = 105;
    const RIGHT: u32 = 106;
    const DOWN: u32 = 108;
    const F: u32 = 33;
    const ONE: u32 = 2;
    const TWO: u32 = 3;

    let compositor = Compositor::start();
    let _clients = start(&compositor, &[RED]);
    let before = compositor.window("red").rect;
    let half = Rect::new(8, 8, 308, 464);

    compositor.press_keys(&[SUPER, LEFT]);
    compositor.wait_for_rect("red", half);
    compositor.press_keys(&[SUPER, LEFT]);
    compositor.wait_for_rect("red", Rect::new(8, 8, 202, 464));
    compositor.press_keys(&[SUPER, LEFT]);
    compositor.wait_for_rect("red", Rect::new(8, 8, 413, 464));
    compositor.press_keys(&[SUPER, LEFT]);
    compositor.wait_for_rect("red", half);
    compositor.press_keys(&[SUPER, SHIFT, DOWN]);
    compositor.wait_for_rect("red", Rect::new(8, 244, 308, 228));
    compositor.press_keys(&[SUPER, SHIFT, RIGHT]);
    compositor.wait_for_rect("red", Rect::new(324, 244, 308, 228));

    compositor.press_keys(&[SUPER, UP]);
    compositor.wait_for_rect("red", Rect::new(0, 0, 640, 480));
    compositor.press_keys(&[SUPER, F]);
    assert!(compositor.window("red").fullscreen);
    compositor.press_keys(&[SUPER, DOWN]);
    let window = compositor.window("red");
    assert_eq!(
        (window.fullscreen, window.zone),
        (false, Some(Zone::Maximize))
    );
    compositor.press_keys(&[SUPER, DOWN]);
    compositor.wait_for_rect("red", before);
    compositor.press_keys(&[SUPER, DOWN]);
    assert!(compositor.window("red").minimized);

    compositor.press_keys(&[SUPER, TAB]);
    let window = compositor.window("red");
    assert_eq!((window.minimized, window.focused), (false, true));

    compositor.press_keys(&[SUPER, SHIFT, TWO]);
    compositor.press_keys(&[SUPER, TWO]);
    let window = compositor.window("red");
    assert_eq!((window.workspace, window.focused), (2, true));
    compositor.press_keys(&[SUPER, ONE]);
    assert!(!compositor.window("red").focused);
}

#[test]
fn next_window_goes_through_all_and_restores() {
    let compositor = Compositor::start();
    let _clients = start(&compositor, &[RED, GREEN, BLUE]);
    compositor.act_on("green", Action::MinimizeWindow);
    assert!(compositor.window("blue").focused);
    assert_ne!(compositor.screenshot().pixel(320, 240), GREEN.color);

    let mut seen = Vec::new();
    for _ in 0..3 {
        compositor.action(Action::NextWindow);
        let focused = compositor.windows().into_iter().find(|w| w.focused);
        seen.push(focused.unwrap().title);
    }
    seen.sort();
    assert_eq!(seen, ["blue", "green", "red"]);
    assert!(!compositor.window("green").minimized);
}

#[test]
fn a_frozen_client_does_not_hold_up_its_neighbour() {
    let compositor = Compositor::start();
    let clients = start(&compositor, &[RED, BLUE]);
    compositor.act_on("red", Action::Snap(Zone::LeftHalf));
    compositor.act_on("blue", Action::Snap(Zone::RightHalf));
    compositor.wait_for_rect("red", Rect::new(8, 8, 308, 464));
    compositor.wait_for_rect("blue", Rect::new(324, 8, 308, 464));

    clients[0].set_frozen(true);
    let widen = |by| Action::ResizeWindow {
        edge: Edge::Left,
        by,
    };
    compositor.act_on("blue", widen(-40));
    // At first everything stays, because both change together.
    assert_eq!(compositor.window("blue").rect.x, 324);
    let start = Instant::now();
    compositor.wait_for_rect("blue", Rect::new(284, 8, 348, 464));
    compositor.wait_for_rect("red", Rect::new(8, 8, 268, 464));
    assert!(start.elapsed().as_millis() < 2000);

    // It is not waited for again.
    compositor.act_on("blue", widen(-40));
    let start = Instant::now();
    compositor.wait_for_rect("blue", Rect::new(244, 8, 388, 464));
    assert!(start.elapsed().as_millis() < 150);

    // Once it is back, it learns its size.
    clients[0].set_frozen(false);
    wait_for("the client to catch up", || {
        let picture = compositor.screenshot();
        let (inside, outside) = (picture.pixel(235, 471), picture.pixel(240, 471));
        (inside == RED.color && outside != RED.color).then_some(())
    });
}

#[test]
fn dialogs_stay_with_their_parent() {
    let compositor = Compositor::start();
    let _clients = start(&compositor, &[BLUE]);
    let _parent = TestClient::start(
        &compositor,
        Options {
            dialog: true,
            ..RED
        },
    );
    let order = || -> Vec<String> {
        let windows = compositor.windows().into_iter();
        windows.map(|w| w.title).collect()
    };
    compositor.wait_for_windows(3);
    let (parent, dialog) = (compositor.window("red"), compositor.window("dialog"));
    assert_eq!(dialog.rect.x, parent.rect.x + 50);
    assert_eq!(order(), ["dialog", "red", "blue"]);

    compositor.action(Action::FocusWindow(compositor.window("blue").id));
    assert_eq!(order(), ["blue", "dialog", "red"]);
    compositor.action(Action::FocusWindow(parent.id));
    assert_eq!(order(), ["dialog", "red", "blue"]);

    compositor.action(Action::MinimizeWindow);
    assert!(compositor.window("dialog").minimized);
    assert!(compositor.window("blue").focused);
    compositor.act_on("dialog", Action::MoveToWorkspace(3));
    let (parent, dialog) = (compositor.window("red"), compositor.window("dialog"));
    assert_eq!((parent.workspace, dialog.workspace), (3, 3));
    assert!(!parent.minimized);
}

#[test]
fn a_fixed_size_is_respected() {
    let compositor = Compositor::start();
    let _client = TestClient::start(&compositor, Options { fixed: true, ..RED });
    compositor.wait_for_windows(1);
    let before = compositor.window("red");
    for action in [
        Action::Snap(Zone::LeftHalf),
        Action::MaximizeWindow,
        Action::SnapQuarter(Direction::Up),
        Action::ResizeWindow {
            edge: Edge::Right,
            by: 30,
        },
    ] {
        compositor.action(action);
        assert_eq!(compositor.window("red"), before);
    }
}

#[test]
fn refuses_what_does_not_exist() {
    let compositor = Compositor::start();
    let refused = |action| {
        let answer = compositor.request(&Request::Action(action));
        matches!(answer, Response::Error(_))
    };
    assert!(refused(Action::Workspace(5)));
    assert!(refused(Action::Workspace(0)));
    assert!(refused(Action::FocusWindow(99)));
    // Without a window, there is nothing to do.
    compositor.action(Action::MaximizeWindow);
    compositor.action(Action::NextWindow);
    compositor.action(Action::MoveToWorkspace(7));
}

#[test]
fn a_new_config_moves_snapped_windows() {
    let compositor = Compositor::start();
    let _clients = start(&compositor, &[RED]);
    compositor.action(Action::Snap(Zone::LeftHalf));
    compositor.wait_for_rect("red", Rect::new(8, 8, 308, 464));
    compositor.action(Action::MoveToWorkspace(4));
    let config = "[windows]\nsnap_gap = 0\nworkspaces = 2\n";
    std::fs::write(compositor.dir.join("config.toml"), config).unwrap();
    compositor.action(Action::ReloadConfig);
    compositor.wait_for_rect("red", Rect::new(0, 0, 320, 480));
    assert_eq!(compositor.window("red").workspace, 2);
}

/// A client can draw itself in another size at any time, here because it is
/// late.
#[test]
fn a_late_client_still_gets_its_size() {
    let compositor = Compositor::start();
    let clients = start(&compositor, &[RED]);
    let before = compositor.window("red").rect;
    let widen = Action::ResizeWindow {
        edge: Edge::Right,
        by: 50,
    };
    compositor.action(widen.clone());
    let wider = Rect {
        width: before.width + 50,
        ..before
    };
    compositor.wait_for_rect("red", wider);

    clients[0].set_frozen(true);
    compositor.action(widen);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(compositor.window("red").rect, wider);
    clients[0].set_frozen(false);
    let widest = Rect {
        width: before.width + 100,
        ..before
    };
    compositor.wait_for_rect("red", widest);
    // It keeps that size when something else changes.
    compositor.action(Action::Workspace(2));
    compositor.action(Action::Workspace(1));
    assert_eq!(compositor.window("red").rect, widest);
}
