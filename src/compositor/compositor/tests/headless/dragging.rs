// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The pointer on title bars, borders and buttons. Title bars are 32 pixels
//! high and borders 2 wide.

use ipc::{Action, Rect, Zone};

use crate::{
    client::{Options, TestClient},
    harness::{Compositor, wait_for},
};

const RED: Options = Options {
    title: "red",
    color: [255, 0, 0],
    decorated: true,
    ..Options::DEFAULT
};
const BLUE: Options = Options {
    title: "blue",
    color: [0, 0, 255],
    ..RED
};
/// The window with its frame, centered on 640x480.
const PLACE: Rect = Rect::new(218, 172, 204, 136);
const LEFT_HALF: Rect = Rect::new(8, 8, 308, 464);
/// On the title bar, away from the buttons.
const GRAB: (i32, i32) = (250, 190);

fn start_red() -> (Compositor, TestClient) {
    let compositor = Compositor::start();
    let client = TestClient::start(&compositor, RED);
    compositor.wait_for_windows(1);
    compositor.wait_for_rect("red", PLACE);
    (compositor, client)
}

#[test]
fn draws_a_frame() {
    let (compositor, _client) = start_red();
    let picture = compositor.screenshot();
    // The accent color around it, the client inside.
    let accent = [0xf2, 0x7e, 0xa9];
    for (x, y) in [(218, 172), (421, 307), (300, 173), (219, 250)] {
        assert_eq!(picture.pixel(x, y), accent, "at {x},{y}");
    }
    assert_eq!(picture.pixel(220, 206), RED.color);
    assert_eq!(picture.pixel(419, 305), RED.color);
    let bar = picture.pixel(222, 176);
    assert!(bar != accent && bar != RED.color);
    // The symbols on the three buttons.
    for x in [400, 355, 320] {
        let mut row = (x - 10..x + 10).flat_map(|x| (185..195).map(move |y| (x, y)));
        assert!(
            row.any(|(x, y)| picture.pixel(x, y) != bar),
            "button at {x}"
        );
    }
}

#[test]
fn moves_by_the_title_bar() {
    let (compositor, _client) = start_red();
    compositor.drag_and_drop(GRAB, (GRAB.0 + 60, GRAB.1 - 40));
    compositor.wait_for_rect("red", PLACE.moved(60, -40));
    // A click without moving changes nothing.
    compositor.click(GRAB.0 + 60, GRAB.1 - 40);
    assert_eq!(compositor.window("red").rect, PLACE.moved(60, -40));
}

#[test]
fn moves_anywhere_with_the_modifier() {
    const SUPER: u32 = 125;
    let (compositor, _client) = start_red();
    compositor.key(SUPER, true);
    compositor.drag_and_drop((300, 280), (330, 300));
    compositor.key(SUPER, false);
    compositor.wait_for_rect("red", PLACE.moved(30, 20));
}

#[test]
fn the_title_bar_stays_reachable() {
    let (compositor, _client) = start_red();
    // To the bottom, but not onto the edge, where it would snap.
    compositor.drag_and_drop(GRAB, (250, 460));
    let rect = compositor.window("red").rect;
    assert!(rect.y + 34 <= 480, "{rect:?}");
    compositor.drag_and_drop((250, rect.y + 10), (20, 60));
    let rect = compositor.window("red").rect;
    assert!(rect.right() >= 180 && rect.y >= 0, "{rect:?}");
}

#[test]
fn dragging_to_an_edge_snaps_and_away_restores() {
    let (compositor, _client) = start_red();
    let empty = compositor.screenshot().pixel(100, 400);
    compositor.drag(GRAB, (2, 240));
    // The preview is there before the button is released.
    assert_ne!(compositor.screenshot().pixel(100, 400), empty);
    assert_eq!(compositor.window("red").zone, None);
    compositor.press(false);
    compositor.wait_for_rect("red", LEFT_HALF);
    assert_eq!(compositor.window("red").zone, Some(Zone::LeftHalf));

    // Restoring goes to where it was before the drag, not to the edge.
    compositor.action(Action::RestoreOrMinimizeWindow);
    compositor.wait_for_rect("red", PLACE);

    compositor.action(Action::Snap(Zone::LeftHalf));
    compositor.wait_for_rect("red", LEFT_HALF);
    // A small movement is not enough to unsnap.
    compositor.drag_and_drop((100, 25), (105, 25));
    assert_eq!(compositor.window("red").rect, LEFT_HALF);
    compositor.drag_and_drop((150, 25), (300, 200));
    let rect = wait_for("the old size", || {
        let rect = compositor.window("red").rect;
        (rect.size() == PLACE.size()).then_some(rect)
    });
    assert_eq!(compositor.window("red").zone, None);
    // The pointer is still on the title bar.
    assert!(rect.contains(300, 200) && 200 - rect.y < 34, "{rect:?}");
    assert_eq!(compositor.screenshot().pixel(20, 400), empty);
}

#[test]
fn corners_give_quarters_and_the_top_maximizes() {
    let (compositor, _client) = start_red();
    compositor.drag_and_drop(GRAB, (638, 2));
    compositor.wait_for_rect("red", Rect::new(324, 8, 308, 228));
    compositor.drag_and_drop((400, 20), (320, 1));
    compositor.wait_for_rect("red", Rect::new(0, 0, 640, 480));
}

#[test]
fn resizes_from_edges_and_corners() {
    let (compositor, _client) = start_red();
    compositor.drag_and_drop((423, 240), (473, 240));
    compositor.wait_for_rect("red", Rect::new(218, 172, 254, 136));
    compositor.drag_and_drop((217, 171), (197, 141));
    compositor.wait_for_rect("red", Rect::new(198, 142, 274, 166));
    // It does not get smaller than a useful size, nor does it move then.
    compositor.drag_and_drop((197, 240), (630, 240));
    compositor.wait_for_rect("red", Rect::new(348, 142, 124, 166));
}

#[test]
fn neighbours_resize_together() {
    let (compositor, _red) = start_red();
    let _blue = TestClient::start(&compositor, BLUE);
    compositor.wait_for_windows(2);
    compositor.act_on("red", Action::Snap(Zone::LeftHalf));
    compositor.act_on("blue", Action::Snap(Zone::RightHalf));
    compositor.wait_for_rect("red", LEFT_HALF);
    compositor.wait_for_rect("blue", Rect::new(324, 8, 308, 464));

    // In the gap between them.
    compositor.drag((320, 240), (380, 240));
    wait_for("both to follow", || {
        // Both from one answer, or they could be from different moments.
        let windows = compositor.windows();
        let rect = |title| windows.iter().find(|w| w.title == title).unwrap().rect;
        let (red, blue) = (rect("red"), rect("blue"));
        assert_eq!(blue.x - red.right(), 8, "they moved apart");
        (red.width == 368).then_some(())
    });
    compositor.press(false);
    compositor.wait_for_rect("blue", Rect::new(384, 8, 248, 464));

    // A new neighbour meets the moved edge.
    compositor.act_on("blue", Action::RestoreOrMinimizeWindow);
    compositor.action(Action::SnapRight);
    compositor.wait_for_rect("blue", Rect::new(384, 8, 248, 464));
}

#[test]
fn title_bar_buttons_work() {
    let (compositor, mut client) = start_red();
    let (close, maximize, minimize) = (400, 360, 320);
    compositor.click(maximize, 190);
    compositor.wait_for_rect("red", Rect::new(0, 0, 640, 480));
    compositor.click(580, 16);
    compositor.wait_for_rect("red", PLACE);
    compositor.click(minimize, 190);
    assert!(compositor.window("red").minimized);
    compositor.action(Action::NextWindow);
    assert!(!compositor.window("red").minimized);

    // Letting go somewhere else does nothing.
    compositor.point_at(close, 190);
    compositor.press(true);
    compositor.point_at(300, 100);
    compositor.press(false);
    assert_eq!(compositor.window("red").rect, PLACE);
    compositor.click(close, 190);
    wait_for("the client to exit", || client.exited());
}

#[test]
fn a_double_click_maximizes() {
    let (compositor, _client) = start_red();
    compositor.click(GRAB.0, GRAB.1);
    compositor.click(GRAB.0, GRAB.1);
    compositor.wait_for_rect("red", Rect::new(0, 0, 640, 480));
}

#[test]
fn clicking_raises_and_a_drag_survives_the_window() {
    let (compositor, mut red) = start_red();
    let _blue = TestClient::start(&compositor, BLUE);
    compositor.wait_for_windows(2);
    assert!(compositor.window("blue").focused);
    // A corner of red that blue leaves free.
    compositor.click(222, 180);
    assert!(compositor.window("red").focused);
    assert_eq!(compositor.windows()[0].title, "red");

    compositor.drag(GRAB, (2, 240));
    red.kill();
    compositor.wait_for_windows(1);
    compositor.point_at(300, 300);
    compositor.press(false);
    compositor.click(300, 300);
    assert!(compositor.window("blue").focused);
}
