// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use smithay::{
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    utils::{Physical, Size, Transform},
};

use super::State;

/// Refresh rate reported for outputs that have none of their own.
const REFRESH: i32 = 60_000;

/// Describes an output that is not a real monitor.
pub fn new_output(name: &str, size: Size<i32, Physical>, transform: Transform) -> Output {
    let output = Output::new(
        name.to_owned(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: identity::NAME.to_owned(),
            model: name.to_owned(),
            serial_number: "Unknown".to_owned(),
        },
    );
    let mode = Mode {
        size,
        refresh: REFRESH,
    };
    output.change_current_state(Some(mode), Some(transform), None, Some((0, 0).into()));
    output.set_preferred(mode);
    output
}

impl State {
    pub fn add_output(&mut self, output: Output) {
        output.create_global::<Self>(&self.display);
        self.space.map_output(&output, (0, 0));
        self.queue_redraw();
    }

    /// Follows the size and scale of the window that the output is shown in.
    pub fn resize_output(&mut self, size: Size<i32, Physical>, scale: f64) {
        let Some(output) = self.output().filter(|_| size.w > 0 && size.h > 0) else {
            return;
        };
        let mode = Mode {
            size,
            refresh: REFRESH,
        };
        let old_mode = output.current_mode();
        let old_scale = output.current_scale().fractional_scale();
        let scale = Scale::Fractional(scale.clamp(1.0, 8.0));
        output.change_current_state(Some(mode), None, Some(scale), None);
        output.set_preferred(mode);
        if let Some(old_mode) = old_mode.filter(|old| *old != mode) {
            output.delete_mode(old_mode);
        }
        if old_mode != Some(mode) || old_scale != scale.fractional_scale() {
            self.cancel_drag();
            self.arrange_all();
        }
        self.queue_redraw();
    }

    /// The output, if there is one. There is never more than one so far.
    pub fn output(&self) -> Option<Output> {
        self.space.outputs().next().cloned()
    }
}
