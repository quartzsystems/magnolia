// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use layout::{Mode, Rect, Zone, keep_reachable, unsnap_at, zone_at};
use smithay::utils::{Logical, Point};

use crate::{
    shell::{decoration::reachable_part, window::WindowId},
    state::State,
};

/// How far the pointer moves before the window does, so that a click does not
/// move it.
const THRESHOLD: i32 = 4;
/// The same for a snapped window, which would lose its place.
const SNAPPED_THRESHOLD: i32 = 12;
/// How close to the edge of the work area the pointer has to be to snap.
const SNAP_REACH: i32 = 16;

pub struct Moving {
    /// Where the window was at the start, in its floating size.
    from: Rect,
    /// Where it goes back to if it is snapped and restored later.
    before: Rect,
    /// Whether it had to be taken out of a zone first.
    was_snapped: bool,
    moved: bool,
    zone: Option<Zone>,
}

impl Moving {
    pub fn new(state: &State, id: WindowId) -> Option<Self> {
        let window = state.stack.get(id)?;
        let mode = window.placement.mode();
        if mode == Mode::Fullscreen {
            return None;
        }
        let before = window.placement.floating();
        let was_snapped = mode != Mode::Floating;
        let from = if was_snapped {
            let pointer: Point<i32, Logical> = state.pointer.current_location().to_i32_round();
            unsnap_at(pointer.x, pointer.y, window.shown.frame, before.size())
        } else {
            before
        };
        Some(Self {
            from,
            before,
            was_snapped,
            moved: false,
            zone: None,
        })
    }

    /// Moves the window by a distance from the start, with the pointer at
    /// `to`.
    pub fn step(
        &mut self,
        state: &mut State,
        id: WindowId,
        by: (i32, i32),
        to: Point<i32, Logical>,
    ) {
        let Some(area) = state.work_area() else {
            return;
        };
        let part = reachable_part(&state.config.current().windows);
        let target = keep_reachable(self.from.moved(by.0, by.1), area, part);
        if self.moved {
            state.move_window(id, target);
        } else {
            let threshold = if self.was_snapped {
                SNAPPED_THRESHOLD
            } else {
                THRESHOLD
            };
            if by.0.abs().max(by.1.abs()) < threshold {
                return;
            }
            self.moved = true;
            // This was not the first half of a double click.
            state.last_title_click = None;
            if self.was_snapped {
                if let Some(window) = state.stack.get_mut(id) {
                    window.placement.restore();
                    window.placement.set_floating(target);
                }
                state.apply(&[id]);
            } else {
                state.move_window(id, target);
            }
        }

        let zone = zone_at(area, to.x, to.y, SNAP_REACH)
            .filter(|_| state.stack.get(id).is_some_and(|w| w.is_resizable()));
        if zone != self.zone {
            self.zone = zone;
            state.preview = zone.and_then(|zone| state.zone_rect(id, zone));
            state.queue_redraw();
        }
    }

    pub fn finish(&self, state: &mut State, id: WindowId) {
        if let Some(zone) = self.zone {
            if let Some(window) = state.stack.get_mut(id) {
                window.placement.set_floating(self.before);
            }
            state.snap_window(id, zone);
        }
    }
}
