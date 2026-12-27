// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use super::zone::Zone;
use crate::Rect;

/// The zone that a window dragged to this position snaps to, if any.
///
/// The pointer has to be within `reach` of an edge, or beyond it. The sides
/// give halves, the top maximizes, the bottom gives thirds and the corners
/// quarters.
pub fn zone_at(area: Rect, x: i32, y: i32, reach: i32) -> Option<Zone> {
    let left = x < area.x + reach;
    let right = x >= area.right() - reach;
    let top = y < area.y + reach;
    let bottom = y >= area.bottom() - reach;
    if !(left || right || top || bottom) {
        return None;
    }

    // Along an edge, a corner is larger than `reach`, or it would be hard to
    // hit.
    let corner = (area.width.min(area.height) / 6).max(reach);
    let near_left = x < area.x + corner;
    let near_right = x >= area.right() - corner;
    let near_top = y < area.y + corner;
    let near_bottom = y >= area.bottom() - corner;

    let zone = if near_left && near_top {
        Zone::TopLeft
    } else if near_right && near_top {
        Zone::TopRight
    } else if near_left && near_bottom {
        Zone::BottomLeft
    } else if near_right && near_bottom {
        Zone::BottomRight
    } else if left {
        Zone::LeftHalf
    } else if right {
        Zone::RightHalf
    } else if top {
        Zone::Maximize
    } else if x < area.x + area.width / 3 {
        Zone::LeftThird
    } else if x < area.x + area.width / 3 * 2 {
        Zone::CenterThird
    } else {
        Zone::RightThird
    };
    Some(zone)
}
