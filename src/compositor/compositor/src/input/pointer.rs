// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::time::{Duration, Instant};

use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputTime,
        PointerAxisEvent, PointerButtonEvent,
    },
    input::pointer::{AxisFrame, ButtonEvent, CursorImageStatus, MotionEvent},
    utils::{Logical, Point, SERIAL_COUNTER},
};

use crate::{
    shell::{
        decoration::Button,
        hit::{Hit, Part, resize_cursor},
        window::WindowId,
    },
    state::State,
};

/// The left button's number in Linux's `input-event-codes.h`.
const BTN_LEFT: u32 = 0x110;
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(400);
/// How far apart the two clicks of a double click can be.
const DOUBLE_CLICK_DISTANCE: f64 = 6.0;

/// How far one notch of a mouse wheel scrolls, in logical pixels.
const WHEEL_STEP: f64 = 15.0;
/// What the protocol counts for one notch.
const V120: f64 = 120.0;

/// A click on a title bar that another can follow.
#[derive(Debug, Clone, Copy)]
pub struct TitleClick {
    window: WindowId,
    time: Instant,
    position: Point<f64, Logical>,
}

impl TitleClick {
    fn is_second_after(&self, first: &Self) -> bool {
        let moved = self.position - first.position;
        self.window == first.window
            && self.time.duration_since(first.time) <= DOUBLE_CLICK_TIME
            && moved.x.hypot(moved.y) <= DOUBLE_CLICK_DISTANCE
    }
}

impl State {
    pub fn pointer_moved<B: InputBackend>(&mut self, event: &B::PointerMotionAbsoluteEvent) {
        let Some(area) = self.output().and_then(|o| self.space.output_geometry(&o)) else {
            return;
        };
        let location = event.position_transformed(area.size) + area.loc.to_f64();
        self.pointer_to(location, event.time());
    }

    /// Moves the pointer, and whatever it drags.
    pub fn pointer_to(&mut self, location: Point<f64, Logical>, time: InputTime) {
        if self.drag.is_some() {
            self.drag_to(location, time);
        } else {
            self.move_pointer(location, time);
        }
        // The cursor may be drawn by us.
        self.queue_redraw();
    }

    fn move_pointer(&mut self, location: Point<f64, Logical>, time: InputTime) {
        let hit = self.hit(location);
        self.point_at_frame(hit.as_ref());
        let under = hit.and_then(|hit| match hit.part {
            Part::Surface(surface, origin) => Some((surface, origin)),
            _ => None,
        });
        let motion = MotionEvent {
            location,
            serial: SERIAL_COUNTER.next_serial(),
            time,
        };
        let pointer = self.pointer.clone();
        pointer.motion(self, under, &motion);
        pointer.frame(self);
    }

    /// Picks the cursor and highlights a button when the pointer is on a
    /// window's frame.
    fn point_at_frame(&mut self, hit: Option<&Hit>) {
        // A client that has the pointer keeps it, also outside of its window.
        let hit = hit.filter(|_| !self.pointer.is_grabbed());
        let cursor = match hit.map(|hit| &hit.part) {
            None | Some(Part::Surface(..)) => None,
            Some(Part::Edges(edges)) => Some(CursorImageStatus::Named(resize_cursor(*edges))),
            Some(Part::TitleBar | Part::Button(_) | Part::Nothing) => {
                Some(CursorImageStatus::default_named())
            }
        };
        let hovered = hit.and_then(|hit| match hit.part {
            Part::Button(button) => Some((hit.window, button)),
            _ => None,
        });
        if hovered != self.hovered || cursor != self.frame_cursor {
            self.hovered = hovered;
            self.frame_cursor = cursor;
            self.queue_redraw();
        }
    }

    /// Follows what has come under a resting pointer.
    pub fn refresh_pointer_focus(&mut self) {
        if self.pointer.is_grabbed() || self.drag.is_some() {
            return;
        }
        let location = self.pointer.current_location();
        let hit = self.hit(location);
        self.point_at_frame(hit.as_ref());
        let under = hit.and_then(|hit| match hit.part {
            Part::Surface(surface, _) => Some(surface),
            _ => None,
        });
        if under != self.pointer.current_focus() {
            self.move_pointer(location, InputTime::now());
        }
    }

    pub fn pointer_button<B: InputBackend>(&mut self, event: &B::PointerButtonEvent) {
        self.button(event.button_code(), event.state(), event.time());
    }

    pub fn button(&mut self, code: u32, state: ButtonState, time: InputTime) {
        let pointer = self.pointer.clone();
        // While something is dragged or a menu is open, a click belongs to
        // that and does not change the focus.
        if state == ButtonState::Pressed && !pointer.is_grabbed() {
            if self.drag.is_some() {
                return;
            }
            let hit = self.hit(pointer.current_location());
            self.focus_window(hit.as_ref().map(|hit| hit.window));
            if let Some(hit) = hit
                && self.press_frame(&hit, code)
            {
                return;
            }
        }
        if state == ButtonState::Released && code == BTN_LEFT {
            let dragged = self.drag.is_some();
            self.finish_drag();
            let pressed = self.pressed.take();
            if let Some((window, button)) = pressed.filter(|_| pressed == self.hovered) {
                self.press_title_button(window, button);
            }
            if dragged || pressed.is_some() {
                self.queue_redraw();
            }
        }
        let button = ButtonEvent {
            button: code,
            state,
            serial: SERIAL_COUNTER.next_serial(),
            time,
        };
        pointer.button(self, &button);
        pointer.frame(self);
    }

    /// Handles a button press that is for us and not for the client. Returns
    /// whether it was.
    fn press_frame(&mut self, hit: &Hit, code: u32) -> bool {
        let id = hit.window;
        if code != BTN_LEFT {
            return !matches!(hit.part, Part::Surface(..));
        }
        let previous = self.last_title_click.take();
        if self.mod_is_held() {
            self.start_move(id);
            return true;
        }
        match &hit.part {
            Part::Surface(..) => return false,
            Part::Nothing => {}
            Part::Edges(edges) => self.start_resize(id, *edges),
            Part::Button(button) => self.pressed = Some((id, *button)),
            Part::TitleBar => {
                let click = TitleClick {
                    window: id,
                    time: Instant::now(),
                    position: self.pointer.current_location(),
                };
                if previous.is_some_and(|previous| click.is_second_after(&previous)) {
                    self.toggle_maximized(id);
                } else {
                    self.last_title_click = Some(click);
                    self.start_move(id);
                }
            }
        }
        true
    }

    fn press_title_button(&mut self, id: WindowId, button: Button) {
        match button {
            Button::Close => self.close_window(id),
            Button::Maximize => self.toggle_maximized(id),
            Button::Minimize => self.minimize_window(id),
        }
    }

    pub fn pointer_axis<B: InputBackend>(&mut self, event: &B::PointerAxisEvent) {
        let mut frame = AxisFrame::new(event.time()).source(event.source());
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let notches = event.amount_v120(axis);
            let amount = event
                .amount(axis)
                .or_else(|| notches.map(|n| n / V120 * WHEEL_STEP))
                .unwrap_or(0.0);
            if amount != 0.0 {
                frame = frame
                    .relative_direction(axis, event.relative_direction(axis))
                    .value(axis, amount);
                if let Some(notches) = notches {
                    #[expect(clippy::cast_possible_truncation, reason = "far below i32::MAX")]
                    let notches = notches.round() as i32;
                    frame = frame.v120(axis, notches);
                }
            } else if event.source() == AxisSource::Finger && event.amount(axis) == Some(0.0) {
                // The fingers were lifted.
                frame = frame.stop(axis);
            }
        }
        let pointer = self.pointer.clone();
        pointer.axis(self, frame);
        pointer.frame(self);
    }
}
