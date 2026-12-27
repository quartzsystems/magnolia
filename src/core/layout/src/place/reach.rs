// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use crate::{Rect, Size};

/// Moves a window so that a part of its title bar of at least the given size
/// can be reached.
pub fn keep_reachable(window: Rect, area: Rect, part: Size) -> Rect {
    let width = part.width.min(window.width).min(area.width);
    let (min_x, max_x) = (area.x - window.width + width, area.right() - width);
    let max_y = (area.bottom() - part.height).max(area.y);
    Rect {
        x: window.x.max(min_x).min(max_x),
        y: window.y.min(max_y).max(area.y),
        ..window
    }
}

/// Gives a window that is dragged out of its snapped place another size.
///
/// The pointer stays at the same height and, relative to the width, at the
/// same place of the title bar.
pub fn unsnap_at(x: i32, y: i32, snapped: Rect, size: Size) -> Rect {
    let share = f64::from(x - snapped.x) / f64::from(snapped.width.max(1));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a share of the width is not larger than the width"
    )]
    let before = (f64::from(size.width) * share.clamp(0.0, 1.0)).round() as i32;
    let above = (y - snapped.y).clamp(0, (size.height - 1).max(0));
    Rect::new(x - before, y - above, size.width, size.height)
}
