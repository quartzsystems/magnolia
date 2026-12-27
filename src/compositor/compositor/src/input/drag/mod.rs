// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Moving and resizing windows with the pointer.
//!
//! While this goes on, no client gets pointer events.

mod moving;
mod resizing;

use layout::Edges;
use smithay::{
    backend::input::InputTime,
    input::pointer::{CursorIcon, CursorImageStatus, MotionEvent},
    utils::{Logical, Point, SERIAL_COUNTER},
};

use self::{moving::Moving, resizing::Resizing};
use crate::{
    shell::{hit::resize_cursor, window::WindowId},
    state::State,
};

pub struct Drag {
    pub window: WindowId,
    /// Where the pointer was at the start, and where it is now.
    start: Point<f64, Logical>,
    current: Point<f64, Logical>,
    kind: Kind,
}

enum Kind {
    Move(Moving),
    Resize(Resizing),
}

impl Drag {
    /// How far the pointer has moved.
    fn distance(&self) -> (i32, i32) {
        let by: Point<i32, Logical> = (self.current - self.start).to_i32_round();
        (by.x, by.y)
    }
}

impl State {
    pub fn start_move(&mut self, window: WindowId) {
        let Some(moving) = Moving::new(self, window) else {
            return;
        };
        self.start_drag(window, Kind::Move(moving), CursorIcon::Grabbing);
    }

    pub fn start_resize(&mut self, window: WindowId, edges: Edges) {
        let Some(resizing) = Resizing::new(self, window, edges) else {
            return;
        };
        self.start_drag(window, Kind::Resize(resizing), resize_cursor(edges));
    }

    fn start_drag(&mut self, window: WindowId, kind: Kind, cursor: CursorIcon) {
        let pointer = self.pointer.clone();
        let location = pointer.current_location();
        // The client may have asked for this with the button held down.
        if pointer.is_grabbed() {
            pointer.unset_grab(self, SERIAL_COUNTER.next_serial(), InputTime::now());
        }
        self.drag = Some(Drag {
            window,
            start: location,
            current: location,
            kind,
        });
        self.move_pointer_over_nothing(location, InputTime::now());
        self.frame_cursor = Some(CursorImageStatus::Named(cursor));
        self.queue_redraw();
    }

    pub fn drag_to(&mut self, location: Point<f64, Logical>, time: InputTime) {
        self.move_pointer_over_nothing(location, time);
        if let Some(drag) = &mut self.drag {
            drag.current = location;
        }
        self.continue_drag();
    }

    /// Takes the drag further. A resize waits here until the clients have
    /// kept up with the previous step.
    pub fn continue_drag(&mut self) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        let (window, by, to) = (drag.window, drag.distance(), drag.current.to_i32_round());
        // The rest needs to see that there is a drag.
        match &mut drag.kind {
            Kind::Move(moving) => {
                moving.step(self, window, by, to);
                self.drag = Some(drag);
            }
            Kind::Resize(resizing) => {
                let step = if self.is_changing(window) {
                    None
                } else {
                    resizing.step(by)
                };
                self.drag = Some(drag);
                if let Some(step) = step {
                    self.resize_step(window, &step);
                }
            }
        }
    }

    /// Ends a drag when the button is released.
    pub fn finish_drag(&mut self) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        let (window, by) = (drag.window, drag.distance());
        match &mut drag.kind {
            Kind::Move(moving) => moving.finish(self, window),
            Kind::Resize(resizing) => {
                // This last step is not skipped, even if clients are behind.
                resizing.release(self, window);
                if let Some(step) = resizing.step(by) {
                    self.resize_step(window, &step);
                }
            }
        }
        self.drag_ended();
    }

    /// Ends a drag without its result, for example because the window is gone.
    pub fn cancel_drag(&mut self) {
        if let Some(drag) = self.drag.take() {
            if let Kind::Resize(resizing) = &drag.kind {
                resizing.release(self, drag.window);
            }
            self.drag_ended();
        }
    }

    fn drag_ended(&mut self) {
        self.preview = None;
        self.frame_cursor = None;
        self.queue_redraw();
    }

    fn move_pointer_over_nothing(&mut self, location: Point<f64, Logical>, time: InputTime) {
        let motion = MotionEvent {
            location,
            serial: SERIAL_COUNTER.next_serial(),
            time,
        };
        let pointer = self.pointer.clone();
        pointer.motion(self, None, &motion);
        pointer.frame(self);
    }
}
