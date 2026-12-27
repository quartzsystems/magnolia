// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use crate::{Rect, Size};

/// How far a new window moves away from one that is already in its place.
const STEP: i32 = 32;
/// Gives up looking for a free place after this many.
const TRIES: i32 = 256;

/// The middle of an area. The top left corner is never outside of it.
pub fn centered(area: Rect, size: Size) -> Rect {
    Rect::new(
        area.x + ((area.width - size.width) / 2).max(0),
        area.y + ((area.height - size.height) / 2).max(0),
        size.width,
        size.height,
    )
}

/// Centers a new window, then moves it down and right until its corner is not
/// exactly on another window's. At the end of the area it starts over.
pub fn place_new(area: Rect, size: Size, taken: &[Rect]) -> Rect {
    let start = centered(area, size);
    // Half the area is always used, even if parts of the window end up
    // outside. Otherwise large windows would all be in the same place.
    let range_x = (area.width - size.width).max(area.width / 2).max(0) + 1;
    let range_y = (area.height - size.height).max(area.height / 2).max(0) + 1;
    let candidate = |n: i32| Rect {
        x: area.x + (start.x - area.x + n * STEP) % range_x,
        y: area.y + (start.y - area.y + n * STEP) % range_y,
        ..start
    };
    (0..TRIES)
        .map(candidate)
        .find(|place| !taken.iter().any(|t| (t.x, t.y) == (place.x, place.y)))
        .unwrap_or(start)
}
