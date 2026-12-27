// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::{Edge, Rect, Size};

/// A part of the work area that a window can fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Zone {
    LeftHalf,
    RightHalf,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftThird,
    CenterThird,
    RightThird,
    LeftTwoThirds,
    RightTwoThirds,
    /// All of it, without gaps.
    Maximize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{name}` is not one of {expected}")]
pub struct UnknownName {
    name: String,
    expected: String,
}

/// Cells `from..to` out of `of` equal ones.
#[derive(Clone, Copy)]
struct Span {
    from: i32,
    to: i32,
    of: i32,
}

const fn span(from: i32, to: i32, of: i32) -> Span {
    Span { from, to, of }
}

impl Zone {
    pub const ALL: [Self; 12] = [
        Self::LeftHalf,
        Self::RightHalf,
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
        Self::LeftThird,
        Self::CenterThird,
        Self::RightThird,
        Self::LeftTwoThirds,
        Self::RightTwoThirds,
        Self::Maximize,
    ];

    /// Sets of zones that together fill the work area.
    pub const LAYOUTS: [&[Self]; 6] = [
        &[Self::LeftHalf, Self::RightHalf],
        &[
            Self::TopLeft,
            Self::TopRight,
            Self::BottomLeft,
            Self::BottomRight,
        ],
        &[Self::LeftThird, Self::CenterThird, Self::RightThird],
        &[Self::LeftTwoThirds, Self::RightThird],
        &[Self::LeftThird, Self::RightTwoThirds],
        &[Self::Maximize],
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::LeftHalf => "left-half",
            Self::RightHalf => "right-half",
            Self::TopLeft => "top-left",
            Self::TopRight => "top-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomRight => "bottom-right",
            Self::LeftThird => "left-third",
            Self::CenterThird => "center-third",
            Self::RightThird => "right-third",
            Self::LeftTwoThirds => "left-two-thirds",
            Self::RightTwoThirds => "right-two-thirds",
            Self::Maximize => "maximize",
        }
    }

    /// Its columns and rows.
    const fn spans(self) -> (Span, Span) {
        const ALL: Span = span(0, 1, 1);
        const FIRST: Span = span(0, 1, 2);
        const SECOND: Span = span(1, 2, 2);
        match self {
            Self::LeftHalf => (FIRST, ALL),
            Self::RightHalf => (SECOND, ALL),
            Self::TopLeft => (FIRST, FIRST),
            Self::TopRight => (SECOND, FIRST),
            Self::BottomLeft => (FIRST, SECOND),
            Self::BottomRight => (SECOND, SECOND),
            Self::LeftThird => (span(0, 1, 3), ALL),
            Self::CenterThird => (span(1, 2, 3), ALL),
            Self::RightThird => (span(2, 3, 3), ALL),
            Self::LeftTwoThirds => (span(0, 2, 3), ALL),
            Self::RightTwoThirds => (span(1, 3, 3), ALL),
            Self::Maximize => (ALL, ALL),
        }
    }

    /// The zone's place in a work area, with `gap` around and between zones.
    pub fn rect(self, area: Rect, gap: i32) -> Rect {
        let gap = match self {
            Self::Maximize => 0,
            _ => effective_gap(area, gap),
        };
        let (columns, rows) = self.spans();
        let (x, width) = columns.place(area.x, area.width, gap);
        let (y, height) = rows.place(area.y, area.height, gap);
        Rect::new(x, y, width, height)
    }

    /// Half, third, two-thirds, and again, on the left side.
    pub const fn next_left(current: Option<Self>) -> Self {
        match current {
            Some(Self::LeftHalf) => Self::LeftThird,
            Some(Self::LeftThird) => Self::LeftTwoThirds,
            _ => Self::LeftHalf,
        }
    }

    /// Half, third, two-thirds, and again, on the right side.
    pub const fn next_right(current: Option<Self>) -> Self {
        match current {
            Some(Self::RightHalf) => Self::RightThird,
            Some(Self::RightThird) => Self::RightTwoThirds,
            _ => Self::RightHalf,
        }
    }

    /// The quarter on the given side. The other side is the one the window is
    /// already on.
    pub const fn quarter(direction: Direction, window: Rect, area: Rect) -> Self {
        // Twice the center, which avoids rounding.
        let left = window.x.saturating_add(window.right()) <= area.x.saturating_add(area.right());
        let top = window.y.saturating_add(window.bottom()) <= area.y.saturating_add(area.bottom());
        let (left, top) = match direction {
            Direction::Left => (true, top),
            Direction::Right => (false, top),
            Direction::Up => (left, true),
            Direction::Down => (left, false),
        };
        match (left, top) {
            (true, true) => Self::TopLeft,
            (false, true) => Self::TopRight,
            (true, false) => Self::BottomLeft,
            (false, false) => Self::BottomRight,
        }
    }
}

impl Span {
    /// Where the span starts and how long it is, in a range split into cells.
    /// The remainder of the division is spread over the cells, so that they
    /// always fill the range.
    fn place(self, start: i32, length: i32, gap: i32) -> (i32, i32) {
        let cells = i64::from(length - (self.of + 1) * gap).max(0);
        let before = |cell: i32| {
            let size = cells * i64::from(cell) / i64::from(self.of);
            i32::try_from(size).unwrap_or(length)
        };
        let from = start + gap + before(self.from) + self.from * gap;
        let to = start + gap + before(self.to) + (self.to - 1) * gap;
        (from, (to - from).max(1))
    }
}

/// The gap that is used in an area. A tiny area gets smaller gaps, so that
/// something is left for the windows.
pub fn effective_gap(area: Rect, gap: i32) -> i32 {
    gap.min(area.width.min(area.height) / 8).max(0)
}

/// The zone's place next to windows that are already snapped, front to back.
///
/// If a neighbour's shared edge was moved, the new window meets it there.
pub fn snap_beside(zone: Zone, area: Rect, gap: i32, others: &[(Zone, Rect)], min: Size) -> Rect {
    let usual = zone.rect(area, gap);
    if zone == Zone::Maximize {
        return usual;
    }
    let gap = effective_gap(area, gap);
    let mut rect = usual;
    for edge in Edge::ALL {
        let neighbour = others.iter().find(|(other, _)| {
            *other != Zone::Maximize && faces(usual, edge, other.rect(area, gap), gap)
        });
        if let Some((_, neighbour)) = neighbour {
            let position = neighbour.edge(edge.opposite()) - edge.outward() * gap;
            let moved = rect.with_edge(edge, position);
            let min = if edge.is_vertical() {
                min.width
            } else {
                min.height
            };
            if moved.extent(edge) >= min.max(1) {
                rect = moved;
            }
        }
    }
    rect
}

/// Whether `other` is right beside this edge, with only the gap between.
pub(crate) fn faces(rect: Rect, edge: Edge, other: Rect, gap: i32) -> bool {
    other.edge(edge.opposite()) == rect.edge(edge) + edge.outward() * gap
        && rect.overlaps_along(other, !edge.is_vertical())
}

impl fmt::Display for Zone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Zone {
    type Err = UnknownName;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|zone| zone.name() == s)
            .ok_or_else(|| UnknownName {
                name: s.to_owned(),
                expected: Self::ALL.map(Self::name).join(", "),
            })
    }
}
