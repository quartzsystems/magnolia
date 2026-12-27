// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use config::Color;
use cosmic_text::Weight;
use layout::{Insets, Rect};
use smithay::{
    backend::renderer::{
        Color32F, ImportAll, ImportMem, Renderer,
        element::{
            Id, Kind,
            memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
            solid::SolidColorRenderElement,
        },
        utils::CommitCounter,
    },
    utils::{Logical, Physical, Point, Rectangle, Scale, Size},
};
use tracing::warn;

use super::{
    canvas::{Canvas, Rgb},
    elements::DesktopElement,
    text::TextPainter,
};
use crate::shell::{
    decoration::{BUTTONS, Button, buttons, title_bar},
    stack::{Managed, Shown},
};

const FONT_SIZE: f64 = 15.0;
const ACTIVE_BAR: Rgb = [58, 50, 66];
const INACTIVE_BAR: Rgb = [40, 37, 45];
const ACTIVE_TEXT: Rgb = [244, 240, 248];
const INACTIVE_TEXT: Rgb = [160, 154, 168];
/// The circles behind the symbols, until they are glass.
const BUTTON: Rgb = [88, 78, 98];
const BUTTON_HOVERED: Rgb = [122, 110, 134];
const BUTTON_INACTIVE: Rgb = [54, 50, 60];
/// Readable on the accent color.
const ON_ACCENT: Rgb = [0x2a, 0x10, 0x20];

/// The pictures of a window's frame.
#[derive(Default)]
pub struct Decoration {
    title: Option<(TitleBar, MemoryRenderBuffer)>,
    border: Option<Fill<4>>,
    backdrop: Option<Fill<1>>,
}

/// Everything a title bar's picture depends on.
#[derive(Debug, Clone, PartialEq)]
struct TitleBar {
    size: Size<i32, Logical>,
    scale: f64,
    title: String,
    active: bool,
    hovered: Option<Button>,
    accent: Color,
}

/// Rectangles of one color that keep their identity between frames.
struct Fill<const N: usize> {
    ids: [Id; N],
    color: Rgb,
    commit: CommitCounter,
}

impl<const N: usize> Fill<N> {
    fn new(color: Rgb) -> Self {
        Self {
            ids: std::array::from_fn(|_| Id::new()),
            color,
            commit: CommitCounter::default(),
        }
    }

    fn set_color(&mut self, color: Rgb) {
        if self.color != color {
            self.color = color;
            self.commit.increment();
        }
    }

    fn elements(
        &self,
        rects: [Rect; N],
        alpha: f32,
        scale: Scale<f64>,
    ) -> impl Iterator<Item = SolidColorRenderElement> {
        let [r, g, b] = self.color.map(|c| f32::from(c) / 255.0);
        let color = Color32F::new(r, g, b, 1.0) * alpha;
        self.ids.iter().zip(rects).map(move |(id, rect)| {
            SolidColorRenderElement::new(
                id.clone(),
                to_physical(rect, scale),
                self.commit,
                color,
                Kind::Unspecified,
            )
        })
    }
}

/// Rounds the edges and not the size, so that neighbours always touch.
fn to_physical(rect: Rect, scale: Scale<f64>) -> Rectangle<i32, Physical> {
    let corner = |x, y| -> Point<i32, Physical> {
        Point::<i32, Logical>::from((x, y)).to_physical_precise_round(scale)
    };
    Rectangle::from_extremities(corner(rect.x, rect.y), corner(rect.right(), rect.bottom()))
}

/// The four sides around a rectangle, inside of it.
fn sides(rect: Rect, width: i32) -> [Rect; 4] {
    let inner_height = (rect.height - 2 * width).max(0);
    [
        Rect::new(rect.x, rect.y, rect.width, width),
        Rect::new(rect.x, rect.bottom() - width, rect.width, width),
        Rect::new(rect.x, rect.y + width, width, inner_height),
        Rect::new(rect.right() - width, rect.y + width, width, inner_height),
    ]
}

fn rgb(color: Color) -> Rgb {
    [color.r, color.g, color.b]
}

/// How a window's frame should look right now.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub active: bool,
    pub hovered: Option<Button>,
    pub accent: Color,
    pub scale: f64,
}

impl Decoration {
    /// Draws what has changed since the last frame.
    pub fn update(&mut self, text: &mut TextPainter, shown: Shown, title: &str, look: Look) {
        let bar = title_bar(shown.frame, shown.insets);
        if bar.width == 0 || bar.height == 0 {
            self.title = None;
        } else {
            let wanted = TitleBar {
                size: (bar.width, bar.height).into(),
                scale: look.scale,
                title: title.to_owned(),
                active: look.active,
                hovered: look.hovered,
                accent: look.accent,
            };
            if self
                .title
                .as_ref()
                .is_none_or(|(drawn, _)| *drawn != wanted)
            {
                let picture = wanted.draw(text);
                self.title = Some((wanted, picture));
            }
        }

        let color = if look.active {
            rgb(look.accent)
        } else {
            [84, 78, 92]
        };
        self.border
            .get_or_insert_with(|| Fill::new(color))
            .set_color(color);
        self.backdrop.get_or_insert_with(|| Fill::new(INACTIVE_BAR));
    }

    /// The frame, which goes right behind the client's surfaces.
    pub fn elements<R>(
        &self,
        renderer: &mut R,
        managed: &Managed,
        origin: Point<i32, Logical>,
        scale: Scale<f64>,
    ) -> Vec<DesktopElement<R>>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Send + Clone + 'static,
    {
        let Shown { frame, insets } = managed.shown;
        if insets == Insets::default() {
            return Vec::new();
        }
        let frame = frame.moved(-origin.x, -origin.y);
        let mut elements = Vec::new();
        if let Some((drawn, picture)) = &self.title {
            let bar = title_bar(frame, insets);
            let location = to_physical(bar, scale).loc.to_f64();
            let element = MemoryRenderBufferRenderElement::from_buffer(
                renderer,
                location,
                picture,
                None,
                None,
                Some(drawn.size),
                Kind::Unspecified,
            );
            match element {
                Ok(element) => elements.push(element.into()),
                Err(e) => warn!("cannot draw a title bar: {e}"),
            }
        }
        if let Some(border) = self.border.as_ref().filter(|_| insets.left > 0) {
            let sides = border.elements(sides(frame, insets.left), 1.0, scale);
            elements.extend(sides.map(DesktopElement::from));
        }
        // A client can be smaller than its place, for example a terminal that
        // only grows by whole letters.
        let content = frame.shrunk(insets);
        let drawn = managed.drawn_size();
        if (drawn.width < content.width || drawn.height < content.height)
            && let Some(backdrop) = &self.backdrop
        {
            elements.extend(
                backdrop
                    .elements([content], 1.0, scale)
                    .map(DesktopElement::from),
            );
        }
        elements
    }
}

impl TitleBar {
    fn draw(&self, text: &mut TextPainter) -> MemoryRenderBuffer {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "never negative, and at most a few thousand"
        )]
        let pixels = |n: i32| (f64::from(n.max(0)) * self.scale).round() as usize;
        let mut canvas = Canvas::new(pixels(self.size.w), pixels(self.size.h));
        let (bar, ink) = if self.active {
            (ACTIVE_BAR, ACTIVE_TEXT)
        } else {
            (INACTIVE_BAR, INACTIVE_TEXT)
        };
        canvas.fill(0..canvas.width(), bar, u8::MAX);

        let area = Rect::new(0, 0, self.size.w, self.size.h);
        let (mut left, mut right) = (0, canvas.width());
        for (button, rect) in buttons(area) {
            let columns = pixels(rect.x)..pixels(rect.right());
            match BUTTONS.side {
                crate::shell::decoration::Side::Left => left = left.max(columns.end),
                crate::shell::decoration::Side::Right => right = right.min(columns.start),
            }
            self.draw_button(&mut canvas, button, rect);
        }
        let margin = pixels(10);
        #[expect(clippy::cast_possible_truncation, reason = "a small font size")]
        let font_size = (FONT_SIZE * self.scale) as f32;
        text.draw_centered(
            &mut canvas,
            &self.title,
            (font_size, Weight::EXTRA_BOLD),
            left + margin..right.saturating_sub(margin),
            ink,
        );
        canvas.into_buffer()
    }

    /// A flat circle with a line symbol. Windows without the focus only show
    /// the circles.
    fn draw_button(&self, canvas: &mut Canvas, button: Button, rect: Rect) {
        let center = |start: i32, size: i32| f64::from(2 * start + size) / 2.0 * self.scale;
        let (x, y) = (center(rect.x, rect.width), center(rect.y, rect.height));
        let hovered = self.hovered == Some(button);
        let (circle, ink) = match button {
            Button::Close if hovered => (rgb(self.accent), ON_ACCENT),
            _ if hovered => (BUTTON_HOVERED, ACTIVE_TEXT),
            _ if self.active => (BUTTON, ACTIVE_TEXT),
            _ => (BUTTON_INACTIVE, ACTIVE_TEXT),
        };
        // A line without a length is a dot.
        let diameter = f64::from(BUTTONS.diameter.min(rect.height)) * self.scale;
        canvas.line((x, y), (x, y), diameter, circle);
        if !self.active {
            return;
        }
        let half = f64::from(BUTTONS.symbol) / 2.0 * self.scale;
        let (left, right, top, bottom) = (x - half, x + half, y - half, y + half);
        let lines: &[[(f64, f64); 2]] = match button {
            Button::Close => &[
                [(left, top), (right, bottom)],
                [(left, bottom), (right, top)],
            ],
            Button::Maximize => &[
                [(left, top), (right, top)],
                [(right, top), (right, bottom)],
                [(right, bottom), (left, bottom)],
                [(left, bottom), (left, top)],
            ],
            Button::Minimize => &[[(left, y), (right, y)]],
        };
        for [from, to] in lines {
            canvas.line(*from, *to, 1.4 * self.scale, ink);
        }
    }
}

/// Shows where a dragged window will snap to.
pub struct Preview {
    fill: Fill<1>,
    border: Fill<4>,
}

impl Preview {
    pub fn new() -> Self {
        Self {
            fill: Fill::new([0; 3]),
            border: Fill::new([0; 3]),
        }
    }

    pub fn set_color(&mut self, color: Color) {
        self.fill.set_color(rgb(color));
        self.border.set_color(rgb(color));
    }

    pub fn elements(
        &self,
        rect: Rect,
        scale: Scale<f64>,
    ) -> impl Iterator<Item = SolidColorRenderElement> {
        let border = self.border.elements(sides(rect, 2), 0.9, scale);
        border.chain(self.fill.elements([rect], 0.25, scale))
    }
}
