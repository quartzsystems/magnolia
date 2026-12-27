// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use config::Modifiers;
use cosmic_text::Weight;
use ipc::Action;
use smithay::{
    backend::renderer::{
        ImportAll, ImportMem, Renderer,
        element::{
            Kind,
            memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
        },
    },
    output::Output,
    utils::{Logical, Size},
};
use tracing::warn;

use super::{canvas::Canvas, elements::DesktopElement, text::TextPainter};
use crate::{backend::Backend, state::State};

const TEXT: &str = "Alt+Enter opens a terminal";
/// Width and height.
const SIZE: (i32, i32) = (480, 40);
const FONT_SIZE: f32 = 18.0;

/// A line of text on the empty desktop.
pub struct Hint {
    picture: MemoryRenderBuffer,
    /// The output scale it was drawn for.
    scale: f64,
}

impl Hint {
    fn new(text: &mut TextPainter, scale: f64) -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a small constant times a scale between 1 and 8"
        )]
        let pixels = |n: i32| (f64::from(n) * scale).round() as usize;
        #[expect(clippy::cast_possible_truncation, reason = "a small font size")]
        let font_size = (f64::from(FONT_SIZE) * scale) as f32;
        let mut canvas = Canvas::new(pixels(SIZE.0), pixels(SIZE.1));
        let width = canvas.width();
        text.draw_centered(
            &mut canvas,
            TEXT,
            (font_size, Weight::NORMAL),
            0..width,
            [235, 228, 245],
        );
        Self {
            picture: canvas.into_buffer(),
            scale,
        }
    }

    pub fn element<R>(&self, renderer: &mut R, output: &Output) -> Option<DesktopElement<R>>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Send + Clone + 'static,
    {
        let area = output.current_mode()?.size;
        let logical = Size::<i32, Logical>::from(SIZE);
        let size = logical.to_physical_precise_round::<_, i32>(self.scale);
        let location = ((area.w - size.w) / 2, (area.h - size.h) / 2);
        let element = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            (f64::from(location.0), f64::from(location.1)),
            &self.picture,
            None,
            None,
            Some(logical),
            Kind::Unspecified,
        );
        element
            .map(DesktopElement::from)
            .inspect_err(|e| warn!("cannot draw the hint: {e}"))
            .ok()
    }
}

impl State {
    /// Prepares the hint, if this is a nested window and the hint is true.
    pub fn update_hint(&mut self, output: &Output) {
        let terminal = config::Chord {
            modifiers: Modifiers {
                mod_: true,
                ..Modifiers::default()
            },
            key: "Return".to_owned(),
        };
        let bound = self.config.current().bindings.0.get(&terminal);
        if !matches!(self.backend, Backend::Winit(_)) || !matches!(bound, Some(Action::Spawn(_))) {
            self.hint = None;
            return;
        }
        let scale = output.current_scale().fractional_scale();
        #[expect(clippy::float_cmp, reason = "it is the same value or a new one")]
        let current = self.hint.as_ref().is_some_and(|hint| hint.scale == scale);
        if !current {
            let text = self.text.get_or_insert_with(TextPainter::new);
            self.hint = Some(Hint::new(text, scale));
        }
    }
}
