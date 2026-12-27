// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use super::zone::faces;
use crate::{Edge, Rect, Size};

/// A snapped window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile<I> {
    pub id: I,
    pub rect: Rect,
    /// It is not made smaller than this.
    pub min: Size,
}

/// Moves an edge of a snapped window by some pixels, right and down being
/// positive, together with every edge it is shared with.
///
/// Edges are shared if there is only the gap between them. Sharing goes on:
/// a tall window on the left and two short ones on the right all follow.
/// Returns the windows that take part, with their new places. The edge stops
/// where a window would get too small or leave the area.
pub fn resize_shared<I: Copy + PartialEq>(
    tiles: &[Tile<I>],
    id: I,
    edge: Edge,
    by: i32,
    area: Rect,
    gap: i32,
) -> Vec<(I, Rect)> {
    let Some(first) = tiles.iter().find(|tile| tile.id == id) else {
        return Vec::new();
    };
    // Windows on this side of the edge, and those on the other side.
    let mut near = vec![first];
    let mut far: Vec<&Tile<I>> = Vec::new();
    loop {
        let found = near.len() + far.len();
        grow(&mut far, tiles, &near, edge, gap);
        grow(&mut near, tiles, &far, edge.opposite(), gap);
        if near.len() + far.len() == found {
            break;
        }
    }

    // Counted outwards from the first window.
    let mut outward = by.saturating_mul(edge.outward());
    let spare = |tile: &&Tile<I>| {
        let min = if edge.is_vertical() {
            tile.min.width
        } else {
            tile.min.height
        };
        (tile.rect.extent(edge) - min.max(1)).max(0)
    };
    let room = (area.edge(edge) - first.rect.edge(edge)) * edge.outward();
    let most = far.iter().map(spare).min().unwrap_or(i32::MAX);
    outward = outward.min(most).min(room.max(0));
    let least = near.iter().map(spare).min().unwrap_or(0);
    outward = outward.max(-least);

    let by = outward * edge.outward();
    let move_edge = |tile: &&Tile<I>, edge: Edge| {
        let rect = tile.rect.with_edge(edge, tile.rect.edge(edge) + by);
        (tile.id, rect)
    };
    let near = near.iter().map(|tile| move_edge(tile, edge));
    let far = far.iter().map(|tile| move_edge(tile, edge.opposite()));
    near.chain(far).collect()
}

/// Adds every tile that `edge` of one of the `from` tiles faces.
fn grow<'a, I: PartialEq>(
    to: &mut Vec<&'a Tile<I>>,
    tiles: &'a [Tile<I>],
    from: &[&'a Tile<I>],
    edge: Edge,
    gap: i32,
) {
    for tile in tiles {
        if !to.iter().any(|t| t.id == tile.id)
            && !from.iter().any(|t| t.id == tile.id)
            && from.iter().any(|t| faces(t.rect, edge, tile.rect, gap))
        {
            to.push(tile);
        }
    }
}
