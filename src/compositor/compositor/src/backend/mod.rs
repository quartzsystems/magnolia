// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Where the picture goes and where input comes from.
//!
//! Everything else in the compositor is the same for every backend.

mod headless;

use std::{path::Path, time::Duration};

use smithay::{
    output::Output,
    reexports::calloop::timer::{TimeoutAction, Timer},
};
use tracing::{error, warn};

use crate::{
    cli::{BackendKind, OutputSize},
    render::screenshot::ScreenshotError,
    state::State,
};

pub enum Backend {
    Headless(headless::Headless),
}

/// A backend and the output it shows.
pub struct Init {
    pub backend: Backend,
    pub output: Output,
}

pub fn init(kind: BackendKind, size: Option<OutputSize>) -> anyhow::Result<Init> {
    match kind {
        BackendKind::Headless => headless::init(size),
    }
}

impl Backend {
    /// Shortest time between two frames.
    fn frame_interval(&self) -> Duration {
        match self {
            Self::Headless(_) => Duration::from_micros(16_667),
        }
    }
}

impl State {
    /// Asks for a new frame. Any number of calls before that frame is drawn
    /// have the same effect as one.
    pub fn queue_redraw(&mut self) {
        if self.redraw_queued {
            return;
        }
        let since_last = self.last_frame.elapsed();
        let delay = self.backend.frame_interval().saturating_sub(since_last);
        let timer = Timer::from_duration(delay);
        let inserted = self.loop_handle.insert_source(timer, |_, _, state| {
            state.redraw();
            TimeoutAction::Drop
        });
        match inserted {
            Ok(_) => self.redraw_queued = true,
            Err(e) => error!("cannot schedule a frame: {e}"),
        }
    }

    fn redraw(&mut self) {
        match &self.backend {
            Backend::Headless(_) => self.draw_frame(),
        }
    }

    /// Draws a frame and tells clients they may prepare the next one.
    fn draw_frame(&mut self) {
        self.redraw_queued = false;
        self.last_frame = std::time::Instant::now();
        let Some(output) = self.output() else {
            return;
        };
        let drawn = match &mut self.backend {
            Backend::Headless(headless) => headless.draw(&self.space, &output),
        };
        if let Err(e) = drawn {
            warn!("cannot draw a frame: {e:#}");
        }
        self.send_frame_callbacks(&output);
    }

    /// Saves the current scene as a PNG file. Returns its size.
    pub fn screenshot(&mut self, path: &Path) -> Result<(u32, u32), ScreenshotError> {
        let output = self.output().ok_or(ScreenshotError::NoOutput)?;
        match &mut self.backend {
            Backend::Headless(headless) => headless.screenshot(&self.space, &output, path),
        }
    }
}
