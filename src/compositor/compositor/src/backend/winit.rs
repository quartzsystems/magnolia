// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! A window on another desktop, for development.

use std::{fs, io, os::unix::fs::MetadataExt, path::Path};

use anyhow::{Context, anyhow};
use smithay::{
    backend::{
        allocator::dmabuf::Dmabuf,
        egl::EGLDevice,
        renderer::{
            ImportDma, ImportMemWl,
            damage::OutputDamageTracker,
            gles::{GlesRenderer, GlesTexture},
        },
        winit::{self, WinitEvent, WinitEventLoop, WinitGraphicsBackend},
    },
    input::pointer::{CursorIcon, CursorImageStatus},
    reexports::winit::{cursor::Cursor, dpi::LogicalSize, window::WindowAttributes},
    utils::Transform,
    wayland::dmabuf::DmabufFeedbackBuilder,
};
use tracing::{debug, info, warn};

use super::{Backend, Init};
use crate::{
    cli::OutputSize,
    render::{
        pipeline::{Frame, output_scene},
        screenshot::{self, ScreenshotError},
    },
    state::{State, outputs::new_output},
};

pub struct Winit {
    graphics: WinitGraphicsBackend<GlesRenderer>,
    damage: OutputDamageTracker,
    /// We asked for the next redraw event. One we did not ask for means that
    /// the host lost the window's contents.
    redraw_requested: bool,
    /// There has been a frame, so the buffers have an age.
    drawn: bool,
    /// How many frames old the buffer is that comes next. Only known until a
    /// frame is submitted, and EGL can only tell right after that.
    buffer_age: Option<usize>,
    /// The cursor the host shows. `None` means hidden.
    host_cursor: Option<CursorIcon>,
}

pub fn init(size: Option<OutputSize>) -> anyhow::Result<Init> {
    let size = size.unwrap_or(OutputSize {
        width: 1280,
        height: 800,
    });
    let attributes = WindowAttributes::default()
        .with_surface_size(LogicalSize::new(size.width, size.height))
        .with_title(identity::NAME);
    let (graphics, events) = winit::init_from_attributes::<GlesRenderer>(attributes)
        // The error cannot be passed on as it is, because it is not `Send`.
        .map_err(|e| anyhow!("cannot open a window on the current desktop: {e}"))?;

    // OpenGL's first row is the bottom one.
    let output = new_output("nested", graphics.window_size(), Transform::Flipped180);
    let winit = Winit {
        damage: OutputDamageTracker::from_output(&output),
        graphics,
        redraw_requested: false,
        drawn: false,
        buffer_age: None,
        host_cursor: Some(CursorIcon::Default),
    };
    Ok(Init {
        backend: Backend::Winit(Box::new(winit)),
        output,
        events: Some(events),
    })
}

/// Tells clients which buffers the GPU accepts and starts handling events.
pub fn start(state: &mut State, events: WinitEventLoop) -> anyhow::Result<()> {
    advertise_buffers(state);
    state
        .loop_handle
        .insert_source(events, |event, (), state| state.winit_event(event))
        .map_err(|e| io::Error::other(e.error))
        .context("cannot watch the window")?;
    Ok(())
}

fn advertise_buffers(state: &mut State) {
    let Backend::Winit(winit) = &mut state.backend else {
        return;
    };
    let renderer = winit.graphics.renderer();
    state.protocols.shm.update_formats(renderer.shm_formats());

    let formats = renderer.dmabuf_formats();
    let device = EGLDevice::device_for_display(renderer.egl_context().display())
        .and_then(|device| device.render_device_path())
        .ok()
        .and_then(|path| fs::metadata(path).ok())
        .map(|node| node.rdev());
    let Some(device) = device else {
        // Clients could not tell which device to allocate on. This is normal
        // with software rendering.
        info!("no GPU device, clients will use shared memory");
        return;
    };
    match DmabufFeedbackBuilder::new(device, formats).build() {
        Ok(feedback) => {
            state
                .protocols
                .dmabuf
                .create_global_with_default_feedback::<State>(&state.display, &feedback);
        }
        Err(e) => warn!("cannot offer GPU buffers: {e}"),
    }
}

impl State {
    fn winit_event(&mut self, event: WinitEvent) {
        match event {
            WinitEvent::Resized { size, scale_factor } => self.resize_output(size, scale_factor),
            WinitEvent::Input(event) => self.input_event(event),
            WinitEvent::Focus(true) => {}
            WinitEvent::Focus(false) => self.release_all_keys(),
            WinitEvent::Redraw => self.draw_frame(),
            WinitEvent::CloseRequested => self.loop_signal.stop(),
        }
    }
}

impl Winit {
    pub fn request_redraw(&mut self) {
        self.redraw_requested = true;
        self.graphics.window().request_redraw();
    }

    pub fn can_import(&mut self, dmabuf: &Dmabuf) -> bool {
        match self.graphics.renderer().import_dmabuf(dmabuf, None) {
            Ok(_) => true,
            Err(e) => {
                debug!("cannot use a client's buffer: {e}");
                false
            }
        }
    }

    pub fn draw(&mut self, frame: &Frame<'_>) -> anyhow::Result<()> {
        self.update_host_cursor(frame.cursor.status);

        let requested = std::mem::take(&mut self.redraw_requested);
        let contents_kept = requested && self.drawn;
        let age = if contents_kept {
            *self
                .buffer_age
                .get_or_insert_with(|| self.graphics.buffer_age().unwrap_or(0))
        } else {
            0
        };
        let damage = {
            let (renderer, mut framebuffer) = self.graphics.bind()?;
            let scene = output_scene(renderer, frame);
            self.damage
                .render_output(
                    renderer,
                    &mut framebuffer,
                    age,
                    scene.elements(),
                    frame.clear_color,
                )?
                .damage
                .cloned()
        };
        if let Some(damage) = damage {
            self.graphics.submit(Some(&damage))?;
            self.drawn = true;
            self.buffer_age = None;
        }
        Ok(())
    }

    pub fn screenshot(
        &mut self,
        frame: &Frame<'_>,
        path: &Path,
    ) -> Result<(u32, u32), ScreenshotError> {
        // Drawing elsewhere loses track of the window's buffers.
        self.drawn = false;
        screenshot::save::<_, GlesTexture>(self.graphics.renderer(), frame, path)
    }

    /// Cursors with a name are drawn by the host. We draw the ones that
    /// clients supply as a picture, and hide the host's meanwhile.
    fn update_host_cursor(&mut self, status: &CursorImageStatus) {
        let wanted = match status {
            CursorImageStatus::Named(icon) => Some(*icon),
            CursorImageStatus::Hidden | CursorImageStatus::Surface(_) => None,
        };
        if wanted == self.host_cursor {
            return;
        }
        let window = self.graphics.window();
        if let Some(icon) = wanted {
            window.set_cursor(Cursor::Icon(icon));
        }
        window.set_cursor_visible(wanted.is_some());
        self.host_cursor = wanted;
    }
}
