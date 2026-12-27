// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use ipc::{Action, Request, Response};

use crate::{
    client::{Options, TestClient},
    harness::{Compositor, wait_for},
};

const RED: Options = Options {
    color: [255, 0, 0],
    width: 200,
    height: 100,
    title: "red",
    ..Options::DEFAULT
};
const BLUE: Options = Options {
    color: [0, 0, 255],
    width: 300,
    height: 150,
    title: "blue",
    ..Options::DEFAULT
};

#[test]
fn shows_a_client_and_survives_its_death() {
    let compositor = Compositor::start();
    let mut client = TestClient::start(&compositor, RED);

    let windows = compositor.wait_for_windows(1);
    let window = &windows[0];
    let rect = window.rect;
    assert_eq!(
        (window.title.as_str(), window.app_id.as_str()),
        ("red", "test-client")
    );
    assert!(window.focused);
    // Centered on the 640x480 output.
    assert_eq!(
        (rect.x, rect.y, rect.width, rect.height),
        (220, 190, 200, 100)
    );

    let picture = compositor.screenshot();
    assert_eq!((picture.width, picture.height), (640, 480));
    for y in 0..480 {
        for x in 0..640 {
            let inside = (rect.x..rect.x + rect.width).contains(&x)
                && (rect.y..rect.y + rect.height).contains(&y);
            assert_eq!(picture.pixel(x, y) == [255, 0, 0], inside, "at {x},{y}");
        }
    }

    client.kill();
    compositor.wait_for_windows(0);
    assert_ne!(compositor.screenshot().pixel(320, 240), [255, 0, 0]);

    // It still accepts clients.
    let _client = TestClient::start(&compositor, BLUE);
    assert_eq!(compositor.wait_for_windows(1)[0].title, "blue");
}

#[test]
fn cycles_and_closes_windows() {
    let compositor = Compositor::start();
    let mut red = TestClient::start(&compositor, RED);
    compositor.wait_for_windows(1);
    let mut blue = TestClient::start(&compositor, BLUE);
    let windows = compositor.wait_for_windows(2);
    assert_eq!(
        (windows[0].title.as_str(), windows[0].focused),
        ("blue", true)
    );
    assert_eq!(
        (windows[1].title.as_str(), windows[1].focused),
        ("red", false)
    );
    assert_eq!(compositor.screenshot().pixel(320, 240), [0, 0, 255]);

    let next = Request::Action(Action::NextWindow);
    assert_eq!(compositor.request(&next), Response::Done);
    let windows = compositor.windows();
    assert_eq!(
        (windows[0].title.as_str(), windows[0].focused),
        ("red", true)
    );
    assert_eq!(compositor.screenshot().pixel(320, 240), [255, 0, 0]);

    let close = Request::Action(Action::CloseWindow);
    assert_eq!(compositor.request(&close), Response::Done);
    wait_for("the red client to exit", || red.exited());
    let windows = compositor.wait_for_windows(1);
    assert_eq!(
        (windows[0].title.as_str(), windows[0].focused),
        ("blue", true)
    );
    assert!(blue.exited().is_none());
}

#[test]
fn a_second_window_does_not_hide_the_first() {
    let compositor = Compositor::start();
    let _first = TestClient::start(&compositor, RED);
    compositor.wait_for_windows(1);
    let _second = TestClient::start(&compositor, RED);
    let windows = compositor.wait_for_windows(2);
    assert_ne!(
        (windows[0].rect.x, windows[0].rect.y),
        (windows[1].rect.x, windows[1].rect.y)
    );
}
