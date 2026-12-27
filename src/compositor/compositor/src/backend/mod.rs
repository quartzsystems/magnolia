// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Where the picture goes and where input comes from.
//!
//! Everything else in the compositor is the same for every backend.

mod headless;
pub mod winit;

use std::{path::Path, time::Duration};

use layout::Insets;
use smithay::{
    backend::{allocator::dmabuf::Dmabuf, renderer::Color32F, winit::WinitEventLoop},
    output::Output,
    reexports::calloop::timer::{TimeoutAction, Timer},
};
use tracing::{error, warn};

use crate::{
    cli::{BackendKind, OutputSize},
    input::bindings::ModKey,
    render::{
        CLEAR_COLOR, NESTED_CLEAR_COLOR, cursor::Cursor, decoration::Look, pipeline::Frame,
        screenshot::ScreenshotError, text::TextPainter,
    },
    shell::window::WindowExt,
    state::State,
};

pub enum Backend {
    Headless(Box<headless::Headless>),
    Winit(Box<winit::Winit>),
}

/// A backend and the output it shows.
pub struct Init {
    pub backend: Backend,
    pub output: Output,
    /// Only for a backend with a window.
    pub events: Option<WinitEventLoop>,
}

pub fn init(kind: BackendKind, size: Option<OutputSize>) -> anyhow::Result<Init> {
    match kind {
        BackendKind::Headless => headless::init(size),
        BackendKind::Winit => winit::init(size),
    }
}

impl Backend {
    /// Shortest time between two frames.
    fn frame_interval(&self) -> Duration {
        match self {
            Self::Headless(_) => Duration::from_micros(16_667),
            // The host sets the pace. This only stops us from spinning where
            // it does not, such as on X11.
            Self::Winit(_) => Duration::from_millis(5),
        }
    }

    pub fn mod_key(&self) -> ModKey {
        match self {
            Self::Headless(_) => ModKey::Super,
            Self::Winit(_) => ModKey::Alt,
        }
    }

    fn clear_color(&self) -> Color32F {
        match self {
            Self::Headless(_) => CLEAR_COLOR,
            Self::Winit(_) => NESTED_CLEAR_COLOR,
        }
    }

    /// Whether a client's GPU buffer can be shown.
    pub fn can_import(&mut self, dmabuf: &Dmabuf) -> bool {
        match self {
            Self::Headless(_) => false,
            Self::Winit(winit) => winit.can_import(dmabuf),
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
        match &mut self.backend {
            Backend::Headless(_) => self.draw_frame(),
            Backend::Winit(winit) => winit.request_redraw(),
        }
    }

    /// Draws a frame and tells clients they may prepare the next one.
    fn draw_frame(&mut self) {
        self.redraw_queued = false;
        self.last_frame = std::time::Instant::now();
        let Some(output) = self.output() else {
            return;
        };
        self.forget_dead_cursors();
        self.update_hint(&output);
        self.update_decorations(&output);
        let preview = self.preview.and_then(|rect| {
            let drag = self.drag.as_ref()?;
            Some((drag.window, rect, &self.preview_picture))
        });
        let frame = Frame {
            windows: self.stack.visible(self.workspace).collect(),
            preview,
            output: &output,
            cursor: Cursor {
                status: self.frame_cursor.as_ref().unwrap_or(&self.cursor),
                drag_icon: self.drag_icon.as_ref(),
                position: self.pointer.current_location(),
            },
            clear_color: self.backend.clear_color(),
            hint: self.hint.as_ref(),
        };
        let drawn = match &mut self.backend {
            Backend::Headless(headless) => headless.draw(&frame),
            Backend::Winit(winit) => winit.draw(&frame),
        };
        if let Err(e) = drawn {
            warn!("cannot draw a frame: {e:#}");
        }
        self.send_frame_callbacks(&output);
        self.refresh_pointer_focus();
    }

    /// Draws title bars that have changed.
    fn update_decorations(&mut self, output: &Output) {
        let focused = self.focused_window();
        let accent = self.config.current().windows.accent_color;
        self.preview_picture.set_color(accent);
        let scale = output.current_scale().fractional_scale();
        let text = &mut self.text;
        for managed in self.stack.iter_mut() {
            if !managed.is_on(self.workspace) || managed.shown.insets == Insets::default() {
                continue;
            }
            let hovered = self.hovered.filter(|(id, _)| *id == managed.id);
            let look = Look {
                active: focused == Some(managed.id),
                hovered: hovered.map(|(_, button)| button),
                accent,
                scale,
            };
            let (title, _) = managed.window.title_and_app_id();
            let text = text.get_or_insert_with(TextPainter::new);
            managed.decoration.update(text, managed.shown, &title, look);
        }
    }

    /// Saves the current scene as a PNG file. Returns its size.
    pub fn screenshot(&mut self, path: &Path) -> Result<(u32, u32), ScreenshotError> {
        let output = self.output().ok_or(ScreenshotError::NoOutput)?;
        self.update_hint(&output);
        self.update_decorations(&output);
        let preview = self.preview.and_then(|rect| {
            let drag = self.drag.as_ref()?;
            Some((drag.window, rect, &self.preview_picture))
        });
        let frame = Frame {
            windows: self.stack.visible(self.workspace).collect(),
            preview,
            output: &output,
            cursor: Cursor {
                status: self.frame_cursor.as_ref().unwrap_or(&self.cursor),
                drag_icon: self.drag_icon.as_ref(),
                position: self.pointer.current_location(),
            },
            clear_color: self.backend.clear_color(),
            hint: self.hint.as_ref(),
        };
        match &mut self.backend {
            Backend::Headless(headless) => headless.screenshot(&frame, path),
            Backend::Winit(winit) => winit.screenshot(&frame, path),
        }
    }
}
