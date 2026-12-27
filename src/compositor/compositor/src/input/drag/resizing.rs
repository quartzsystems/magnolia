// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use layout::{Edges, Limits, Mode, Rect, Tile, Zone, resize, resize_shared};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State as ToplevelFlag;

use crate::{shell::window::WindowId, state::State};

pub struct Resizing {
    edges: Edges,
    /// How things were at the start. Every step is calculated from here, so
    /// that rounding and limits do not add up.
    start: Start,
    /// The distance of the last step.
    done: (i32, i32),
}

#[derive(Clone)]
enum Start {
    Floating(Rect, Limits),
    Snapped(Vec<Tile<WindowId>>),
}

/// The new places for one step.
pub enum Step {
    Floating(Rect),
    Snapped {
        tiles: Vec<Tile<WindowId>>,
        edges: Edges,
        by: (i32, i32),
    },
}

impl Resizing {
    pub fn new(state: &mut State, id: WindowId, edges: Edges) -> Option<Self> {
        let window = state.stack.get(id).filter(|w| w.is_resizable())?;
        let start = match window.placement.mode() {
            Mode::Floating => Start::Floating(
                window.placement.floating(),
                state.limits(window, Mode::Floating),
            ),
            Mode::Snapped(zone) if zone != Zone::Maximize => Start::Snapped(state.tiles()),
            Mode::Snapped(_) | Mode::Fullscreen => return None,
        };
        let window = state.stack.get_mut(id)?;
        window.resized_by = edges;
        // Goes out together with the first new size.
        if let Some(toplevel) = window.window.toplevel() {
            toplevel.with_pending_state(|state| state.states.set(ToplevelFlag::Resizing));
        }
        Some(Self {
            edges,
            start,
            done: (0, 0),
        })
    }

    /// What to do for this distance, unless it has been done.
    pub fn step(&mut self, by: (i32, i32)) -> Option<Step> {
        if by == self.done {
            return None;
        }
        self.done = by;
        Some(match &self.start {
            Start::Floating(rect, limits) => Step::Floating(resize(*rect, self.edges, by, *limits)),
            Start::Snapped(tiles) => Step::Snapped {
                tiles: tiles.clone(),
                edges: self.edges,
                by,
            },
        })
    }

    /// Tells the client that nobody is holding its edge anymore.
    pub fn release(&self, state: &mut State, id: WindowId) {
        let Some(window) = state.stack.get(id) else {
            return;
        };
        if let Some(toplevel) = window.window.toplevel() {
            toplevel.with_pending_state(|state| state.states.unset(ToplevelFlag::Resizing));
            if !window.hung {
                toplevel.send_pending_configure();
            }
        }
    }
}

impl State {
    pub fn resize_step(&mut self, id: WindowId, step: &Step) {
        match step {
            Step::Floating(rect) => {
                let mut rect = *rect;
                // The title bar must not disappear at the top.
                if let Some(area) = self.work_area()
                    && rect.y < area.y
                {
                    rect = rect.with_edge(layout::Edge::Top, area.y);
                }
                if let Some(window) = self.stack.get_mut(id) {
                    window.placement.set_floating(rect);
                }
                self.apply(&[id]);
            }
            Step::Snapped { tiles, edges, by } => {
                let Some(area) = self.work_area() else {
                    return;
                };
                let gap = self.snap_gap(area);
                let mut tiles = tiles.clone();
                let mut changed: Vec<WindowId> = vec![id];
                for edge in edges.iter() {
                    let by = if edge.is_vertical() { by.0 } else { by.1 };
                    for (id, rect) in resize_shared(&tiles, id, edge, by, area, gap) {
                        if let Some(tile) = tiles.iter_mut().find(|tile| tile.id == id) {
                            tile.rect = rect;
                        }
                        if !changed.contains(&id) {
                            changed.push(id);
                        }
                    }
                }
                let changes: Vec<(WindowId, Rect)> = tiles
                    .iter()
                    .filter(|tile| changed.contains(&tile.id))
                    .map(|tile| (tile.id, tile.rect))
                    .collect();
                self.set_tiles(&changes);
            }
        }
    }
}
