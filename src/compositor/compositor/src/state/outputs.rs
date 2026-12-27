// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use smithay::{
    output::{Mode, Output, PhysicalProperties, Subpixel},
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

    /// The output, if there is one. There is never more than one so far.
    pub fn output(&self) -> Option<Output> {
        self.space.outputs().next().cloned()
    }
}
