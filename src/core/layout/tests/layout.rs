// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Properties that hold for every work area, gap and window.

use layout::{
    Direction, Edge, Edges, Limits, Mode, Placement, Rect, Size, Tile, Zone, centered,
    effective_gap, keep_reachable, place_new, resize, resize_shared, snap_beside, unsnap_at,
    zone_at,
};
use proptest::prelude::*;

fn area() -> impl Strategy<Value = Rect> {
    (-3000..3000, -3000..3000, 1..5000, 1..5000).prop_map(|(x, y, w, h)| Rect::new(x, y, w, h))
}

/// Large enough to give every zone at least one pixel.
fn usable_area() -> impl Strategy<Value = Rect> {
    area().prop_filter("too small to split", |a| a.width >= 3 && a.height >= 2)
}

fn window() -> impl Strategy<Value = Rect> {
    (-9000..9000, -9000..9000, 1..6000, 1..6000).prop_map(|(x, y, w, h)| Rect::new(x, y, w, h))
}

fn zone() -> impl Strategy<Value = Zone> {
    prop::sample::select(Zone::ALL.to_vec())
}

fn layout() -> impl Strategy<Value = &'static [Zone]> {
    prop::sample::select(Zone::LAYOUTS.to_vec())
}

fn edge() -> impl Strategy<Value = Edge> {
    prop::sample::select(Edge::ALL.to_vec())
}

fn inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

fn pixels(rect: Rect) -> i64 {
    i64::from(rect.width) * i64::from(rect.height)
}

/// Adds the gap to the right and below, so that zones touch.
fn with_gap(rect: Rect, gap: i32) -> Rect {
    Rect::new(rect.x, rect.y, rect.width + gap, rect.height + gap)
}

fn none_overlap(rects: &[Rect]) -> bool {
    rects
        .iter()
        .enumerate()
        .all(|(i, a)| rects.iter().skip(i + 1).all(|b| !a.overlaps(*b)))
}

fn tiles(zones: &[Zone], area: Rect, gap: i32, min: i32) -> Vec<Tile<Zone>> {
    let tile = |zone: &Zone| Tile {
        id: *zone,
        rect: zone.rect(area, gap),
        min: Size {
            width: min,
            height: min,
        },
    };
    zones.iter().map(tile).collect()
}

proptest! {
    #[test]
    fn a_layout_exactly_fills_the_area(area in usable_area(), gap in 0..200, zones in layout()) {
        let gap = if zones == [Zone::Maximize] { 0 } else { effective_gap(area, gap) };
        let rects: Vec<Rect> = zones.iter().map(|z| with_gap(z.rect(area, gap), gap)).collect();
        prop_assert!(none_overlap(&rects));
        // Without the gap at the top and left, nothing is left over.
        let rest = Rect::new(area.x + gap, area.y + gap, area.width - gap, area.height - gap);
        prop_assert!(rects.iter().all(|r| inside(*r, rest)));
        prop_assert_eq!(rects.iter().copied().map(pixels).sum::<i64>(), pixels(rest));
    }

    #[test]
    fn sizes_are_always_positive(area in area(), gap in -10..100_000, zone in zone()) {
        let rect = zone.rect(area, gap);
        prop_assert!(rect.width > 0 && rect.height > 0);
    }

    #[test]
    fn a_tiny_area_shrinks_the_gaps(w in 3..60, h in 3..60, zone in zone()) {
        let area = Rect::new(0, 0, w, h);
        prop_assert!(effective_gap(area, 8) < 8);
        prop_assert!(inside(zone.rect(area, 8), area));
    }

    #[test]
    fn restoring_gives_back_the_previous_rectangle(
        before in window(), area in area(), first in zone(), second in zone(), full in any::<bool>(),
    ) {
        let mut placement = Placement::new(before);
        placement.snap(first, first.rect(area, 8));
        placement.snap(second, second.rect(area, 8));
        placement.set_fullscreen(full);
        if full {
            prop_assert_eq!(placement.rect(area), area);
            prop_assert!(placement.restore());
        }
        prop_assert_eq!(placement.mode(), Mode::Snapped(second));
        prop_assert_eq!(placement.rect(area), second.rect(area, 8));
        prop_assert!(placement.restore());
        prop_assert_eq!(placement.rect(area), before);
        prop_assert!(!placement.restore());
    }

    #[test]
    fn a_shared_edge_never_makes_windows_overlap(
        area in usable_area(), gap in 0..50, zones in layout(), pick in any::<prop::sample::Index>(),
        edge in edge(), by in -6000..6000, min in 1..200,
    ) {
        let gap = effective_gap(area, gap);
        let before = tiles(zones, area, gap, min);
        let id = *pick.get(zones);
        let changed = resize_shared(&before, id, edge, by, area, gap);
        let after: Vec<Rect> = before.iter().map(|tile| {
            changed.iter().find(|(id, _)| *id == tile.id).map_or(tile.rect, |(_, rect)| *rect)
        }).collect();
        prop_assert!(changed.iter().any(|(changed, _)| *changed == id));
        prop_assert!(none_overlap(&after));
        for (tile, after) in before.iter().zip(&after) {
            prop_assert!(inside(*after, area));
            // Not smaller than the minimum, unless it already was.
            prop_assert!(after.width >= tile.min.width.min(tile.rect.width));
            prop_assert!(after.height >= tile.min.height.min(tile.rect.height));
        }
        // The gap between neighbours stays, so moving the edge back works.
        if changed.len() > 1 {
            let moved: Vec<_> = before.iter().zip(&after)
                .map(|(tile, rect)| Tile { rect: *rect, ..*tile }).collect();
            let again = resize_shared(&moved, id, edge, 0, area, gap);
            prop_assert_eq!(again.len(), changed.len());
        }
    }

    #[test]
    fn a_new_neighbour_meets_a_moved_edge(area in usable_area(), gap in 0..50, by in -900..900) {
        let gap = effective_gap(area, gap);
        let min = Size { width: 1, height: 1 };
        let zones = [Zone::LeftHalf, Zone::RightHalf];
        let moved = resize_shared(&tiles(&zones, area, gap, 1), zones[0], Edge::Right, by, area, gap);
        let left = moved[0].1;
        for zone in [Zone::RightHalf, Zone::TopRight, Zone::BottomRight] {
            let rect = snap_beside(zone, area, gap, &[(Zone::LeftHalf, left)], min);
            prop_assert_eq!(rect.x, left.right() + gap);
            prop_assert_eq!(rect.right(), zone.rect(area, gap).right());
        }
        // Zones that do not touch it are not affected.
        let third = snap_beside(Zone::RightThird, area, gap, &[(Zone::LeftHalf, left)], min);
        prop_assert!(third == Zone::RightThird.rect(area, gap) || area.width < 20);
    }

    #[test]
    fn windows_stay_reachable(window in window(), area in area(), w in 1..200, h in 1..60) {
        let part = Size { width: w, height: h };
        let kept = keep_reachable(window, area, part);
        prop_assert_eq!(kept.size(), window.size());
        let title = Rect { height: h, ..kept };
        let seen = title.right().min(area.right()) - title.x.max(area.x);
        prop_assert!(seen >= w.min(window.width).min(area.width));
        prop_assert!(title.y >= area.y);
        prop_assert!(title.bottom() <= area.bottom() || title.y == area.y);
        // What is already reachable does not move.
        prop_assert_eq!(keep_reachable(kept, area, part), kept);
    }

    #[test]
    fn new_windows_start_inside_and_apart(area in area(), w in 1..6000, h in 1..6000, count in 0..12) {
        let size = Size { width: w, height: h };
        let mut placed: Vec<Rect> = Vec::new();
        for _ in 0..count {
            let place = place_new(area, size, &placed);
            prop_assert!(area.contains(place.x, place.y));
            prop_assert_eq!(place.size(), size);
            if area.width > 1000 && area.height > 1000 {
                prop_assert!(!placed.contains(&place));
            }
            placed.push(place);
        }
        if let Some(first) = placed.first() {
            prop_assert_eq!(*first, centered(area, size));
        }
    }

    #[test]
    fn resizing_keeps_the_opposite_edges(
        window in window(), dx in -9000..9000, dy in -9000..9000, left in any::<bool>(), top in any::<bool>(),
    ) {
        let edges = Edges { left, right: !left, top, bottom: !top };
        let limits = Limits {
            min: Size { width: 50, height: 40 },
            max: Size { width: 4000, height: 3000 },
        };
        let rect = resize(window, edges, (dx, dy), limits);
        prop_assert!((50..=4000).contains(&rect.width) && (40..=3000).contains(&rect.height));
        for edge in edges.iter() {
            prop_assert_eq!(rect.edge(edge.opposite()), window.edge(edge.opposite()));
        }
    }

    #[test]
    fn a_window_dragged_out_stays_under_the_pointer(
        snapped in window(), w in 1..3000, h in 1..3000, x in 0.0..1.0, y in 0..30_i32,
    ) {
        #[expect(clippy::cast_possible_truncation, reason = "smaller than the width")]
        let x = snapped.x + (f64::from(snapped.width) * x) as i32;
        let y = snapped.y + y.min(snapped.height - 1);
        let rect = unsnap_at(x, y, snapped, Size { width: w, height: h });
        prop_assert!(x >= rect.x && x <= rect.right());
        prop_assert!(y >= rect.y && y < rect.bottom());
    }

    #[test]
    fn only_edges_snap(area in area(), x in -9000..9000, y in -9000..9000) {
        let inner = Rect::new(area.x + 16, area.y + 16, area.width - 32, area.height - 32);
        prop_assert_eq!(zone_at(area, x, y, 16).is_none(), inner.contains(x, y));
    }
}

#[test]
fn edges_and_corners_give_the_expected_zones() {
    let area = Rect::new(0, 0, 1200, 900);
    let at = |x, y| zone_at(area, x, y, 16);
    assert_eq!(at(0, 450), Some(Zone::LeftHalf));
    assert_eq!(at(1199, 450), Some(Zone::RightHalf));
    assert_eq!(at(600, 0), Some(Zone::Maximize));
    assert_eq!(at(0, 100), Some(Zone::TopLeft));
    assert_eq!(at(1100, 5), Some(Zone::TopRight));
    assert_eq!(at(5, 899), Some(Zone::BottomLeft));
    assert_eq!(at(1199, 800), Some(Zone::BottomRight));
    assert_eq!(at(300, 899), Some(Zone::LeftThird));
    assert_eq!(at(600, 899), Some(Zone::CenterThird));
    assert_eq!(at(900, 899), Some(Zone::RightThird));
    assert_eq!(at(600, 450), None);
    // The pointer can leave a nested window during a drag.
    assert_eq!(at(-50, 450), Some(Zone::LeftHalf));
}

#[test]
fn keys_walk_through_the_zones() {
    let mut zone = None;
    let walk: Vec<Zone> = std::iter::repeat_with(|| {
        zone = Some(Zone::next_right(zone));
        zone.unwrap()
    })
    .take(4)
    .collect();
    let expected = [
        Zone::RightHalf,
        Zone::RightThird,
        Zone::RightTwoThirds,
        Zone::RightHalf,
    ];
    assert_eq!(walk, expected);
    assert_eq!(Zone::next_left(Some(Zone::RightHalf)), Zone::LeftHalf);

    let area = Rect::new(0, 0, 1000, 800);
    let quarter = |direction, zone: Zone| Zone::quarter(direction, zone.rect(area, 8), area);
    assert_eq!(quarter(Direction::Down, Zone::LeftHalf), Zone::BottomLeft);
    assert_eq!(
        quarter(Direction::Right, Zone::BottomLeft),
        Zone::BottomRight
    );
    assert_eq!(quarter(Direction::Up, Zone::BottomRight), Zone::TopRight);
    assert_eq!(quarter(Direction::Left, Zone::RightHalf), Zone::TopLeft);
}

#[test]
fn a_tall_window_moves_with_both_short_ones() {
    let area = Rect::new(0, 0, 1000, 800);
    let zones = [Zone::LeftHalf, Zone::TopRight, Zone::BottomRight];
    let all = tiles(&zones, area, 8, 100);
    let changed = resize_shared(&all, Zone::TopRight, Edge::Left, -100, area, 8);
    assert_eq!(changed.len(), 3);
    assert!(changed.contains(&(Zone::LeftHalf, Rect::new(8, 8, 388, 784))));
    // Between the two short ones, only those two move.
    let changed = resize_shared(&all, Zone::TopRight, Edge::Bottom, 50, area, 8);
    assert_eq!(changed.len(), 2);
}

#[test]
fn names_match_the_encoding() {
    for zone in Zone::ALL {
        assert_eq!(serde_json::to_string(&zone).unwrap(), format!("\"{zone}\""));
        assert_eq!(zone.name().parse(), Ok(zone));
    }
    assert!("middle".parse::<Zone>().is_err());
}
