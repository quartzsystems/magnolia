// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use crate::{Edges, Rect, Size};

/// The sizes a window can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub min: Size,
    pub max: Size,
}

/// Moves some edges of a window. The opposite ones stay where they are.
pub fn resize(window: Rect, edges: Edges, by: (i32, i32), limits: Limits) -> Rect {
    let mut rect = window;
    for edge in edges.iter() {
        let (by, min, max) = if edge.is_vertical() {
            (by.0, limits.min.width, limits.max.width)
        } else {
            (by.1, limits.min.height, limits.max.height)
        };
        let min = min.max(1);
        let extent = window
            .extent(edge)
            .saturating_add(by.saturating_mul(edge.outward()))
            .min(max)
            .max(min);
        rect = rect.with_edge(edge, window.edge(edge.opposite()) + extent * edge.outward());
    }
    rect
}
