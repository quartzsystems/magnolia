// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputTime,
        PointerAxisEvent, PointerButtonEvent,
    },
    input::pointer::{AxisFrame, ButtonEvent, MotionEvent},
    utils::{Logical, Point, SERIAL_COUNTER},
};

use crate::state::State;

/// How far one notch of a mouse wheel scrolls, in logical pixels.
const WHEEL_STEP: f64 = 15.0;
/// What the protocol counts for one notch.
const V120: f64 = 120.0;

impl State {
    pub fn pointer_moved<B: InputBackend>(&mut self, event: &B::PointerMotionAbsoluteEvent) {
        let Some(area) = self.output().and_then(|o| self.space.output_geometry(&o)) else {
            return;
        };
        let location = event.position_transformed(area.size) + area.loc.to_f64();
        self.move_pointer(location, event.time());
        // The cursor may be drawn by us.
        self.queue_redraw();
    }

    fn move_pointer(&mut self, location: Point<f64, Logical>, time: InputTime) {
        let under = self.surface_under(location);
        let motion = MotionEvent {
            location,
            serial: SERIAL_COUNTER.next_serial(),
            time,
        };
        let pointer = self.pointer.clone();
        pointer.motion(self, under, &motion);
        pointer.frame(self);
    }

    /// Tells clients when something else has come under a resting pointer.
    pub fn refresh_pointer_focus(&mut self) {
        if self.pointer.is_grabbed() {
            return;
        }
        let location = self.pointer.current_location();
        let under = self.surface_under(location).map(|(surface, _)| surface);
        if under != self.pointer.current_focus() {
            self.move_pointer(location, InputTime::now());
        }
    }

    pub fn pointer_button<B: InputBackend>(&mut self, event: &B::PointerButtonEvent) {
        let pointer = self.pointer.clone();
        // While something is dragged or a menu is open, a click belongs to
        // that and does not change the focus.
        if event.state() == ButtonState::Pressed && !pointer.is_grabbed() {
            let clicked = self
                .space
                .element_under(pointer.current_location())
                .map(|(window, _)| window.clone());
            self.focus_window(clicked.as_ref());
        }
        let button = ButtonEvent {
            button: event.button_code(),
            state: event.state(),
            serial: SERIAL_COUNTER.next_serial(),
            time: event.time(),
        };
        pointer.button(self, &button);
        pointer.frame(self);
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
