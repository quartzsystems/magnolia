// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use serde::{Deserialize, Serialize};

use super::Edge;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// How much a frame takes away on each side.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Insets {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn size(self) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    /// The first column to the right of it.
    pub const fn right(self) -> i32 {
        self.x.saturating_add(self.width)
    }

    /// The first row below it.
    pub const fn bottom(self) -> i32 {
        self.y.saturating_add(self.height)
    }

    pub const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }

    pub const fn overlaps(self, other: Self) -> bool {
        self.overlaps_along(other, true) && self.overlaps_along(other, false)
    }

    /// Whether both cover some of the same columns, or of the same rows.
    pub(crate) const fn overlaps_along(self, other: Self, columns: bool) -> bool {
        if columns {
            self.x < other.right() && other.x < self.right()
        } else {
            self.y < other.bottom() && other.y < self.bottom()
        }
    }

    pub const fn edge(self, edge: Edge) -> i32 {
        match edge {
            Edge::Left => self.x,
            Edge::Right => self.right(),
            Edge::Top => self.y,
            Edge::Bottom => self.bottom(),
        }
    }

    /// Moves one edge and leaves the other three where they are.
    #[must_use]
    pub const fn with_edge(mut self, edge: Edge, position: i32) -> Self {
        match edge {
            Edge::Left => {
                self.width = self.right().saturating_sub(position);
                self.x = position;
            }
            Edge::Right => self.width = position.saturating_sub(self.x),
            Edge::Top => {
                self.height = self.bottom().saturating_sub(position);
                self.y = position;
            }
            Edge::Bottom => self.height = position.saturating_sub(self.y),
        }
        self
    }

    /// The width for a vertical edge, the height for a horizontal one.
    pub(crate) const fn extent(self, edge: Edge) -> i32 {
        if edge.is_vertical() {
            self.width
        } else {
            self.height
        }
    }

    #[must_use]
    pub const fn moved(mut self, x: i32, y: i32) -> Self {
        self.x = self.x.saturating_add(x);
        self.y = self.y.saturating_add(y);
        self
    }

    /// What is left inside of a frame. Never smaller than one pixel.
    #[must_use]
    pub fn shrunk(self, by: Insets) -> Self {
        Self {
            x: self.x.saturating_add(by.left),
            y: self.y.saturating_add(by.top),
            width: self.width.saturating_sub(by.left + by.right).max(1),
            height: self.height.saturating_sub(by.top + by.bottom).max(1),
        }
    }
}

impl Size {
    /// The size including a frame.
    #[must_use]
    pub const fn grown(self, by: Insets) -> Self {
        Self {
            width: self.width.saturating_add(by.left + by.right),
            height: self.height.saturating_add(by.top + by.bottom),
        }
    }
}
