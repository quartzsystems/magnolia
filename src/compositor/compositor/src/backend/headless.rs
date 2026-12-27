// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::path::Path;

use anyhow::Context;
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{Bind, Offscreen, damage::OutputDamageTracker, pixman::PixmanRenderer},
    },
    desktop::{Space, Window},
    output::Output,
    reexports::pixman::Image,
    utils::Transform,
};

use super::{Backend, Init};
use crate::{
    cli::OutputSize,
    render::{
        CLEAR_COLOR,
        pipeline::desktop_scene,
        screenshot::{self, ScreenshotError},
    },
    state::outputs::new_output,
};

/// Draws into memory with the CPU.
pub struct Headless {
    renderer: PixmanRenderer,
    target: Image<'static, 'static>,
    damage: OutputDamageTracker,
    /// Whether `target` holds the previous frame.
    drawn: bool,
}

pub fn init(size: Option<OutputSize>) -> anyhow::Result<Init> {
    let size = size.unwrap_or(OutputSize {
        width: 1920,
        height: 1080,
    });
    let size = (i32::from(size.width), i32::from(size.height));
    let output = new_output("headless", size.into(), Transform::Normal);

    let mut renderer = PixmanRenderer::new().context("cannot create the software renderer")?;
    let target = renderer
        .create_buffer(Fourcc::Xrgb8888, size.into())
        .context("cannot create the output's buffer")?;
    let headless = Headless {
        renderer,
        target,
        damage: OutputDamageTracker::from_output(&output),
        drawn: false,
    };
    Ok(Init {
        backend: Backend::Headless(headless),
        output,
    })
}

impl Headless {
    pub fn draw(&mut self, space: &Space<Window>, output: &Output) -> anyhow::Result<()> {
        let scene = desktop_scene(&mut self.renderer, space, output);
        let mut framebuffer = self.renderer.bind(&mut self.target)?;
        self.damage.render_output(
            &mut self.renderer,
            &mut framebuffer,
            usize::from(self.drawn),
            scene.elements(),
            CLEAR_COLOR,
        )?;
        self.drawn = true;
        Ok(())
    }

    pub fn screenshot(
        &mut self,
        space: &Space<Window>,
        output: &Output,
        path: &Path,
    ) -> Result<(u32, u32), ScreenshotError> {
        let scene = desktop_scene(&mut self.renderer, space, output);
        screenshot::save::<_, Image<'static, 'static>, _>(
            &mut self.renderer,
            scene.elements(),
            output,
            path,
        )
    }
}
