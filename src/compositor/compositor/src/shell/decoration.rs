// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use config::Windows;
use layout::{Insets, Mode, Rect, Size, Zone};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Close,
    Maximize,
    Minimize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(dead_code, reason = "the final look may put the buttons on the left")]
pub enum Side {
    Left,
    Right,
}

/// Everything about the buttons in a title bar. The numbers are from
/// `docs/UI.md`.
#[derive(Debug, Clone, Copy)]
pub struct ButtonStyle {
    pub side: Side,
    /// From the corner inwards.
    pub order: [Button; 3],
    /// Width of the circle.
    pub diameter: i32,
    /// Between two circles.
    pub gap: i32,
    /// Between the corner's circle and the end of the title bar.
    pub margin: i32,
    /// Width and height of the area that can be clicked, around the circle.
    pub target: i32,
    /// Size of the symbol in the middle.
    pub symbol: i32,
}

pub const BUTTONS: ButtonStyle = ButtonStyle {
    side: Side::Right,
    order: [Button::Close, Button::Minimize, Button::Maximize],
    diameter: 24,
    gap: 9,
    margin: 16,
    target: 30,
    symbol: 9,
};

/// How much of a title bar always stays on the output: the buttons, and
/// enough next to them to drag the window by.
pub fn reachable_part(style: &Windows) -> Size {
    Size {
        width: BUTTONS.margin + 3 * (BUTTONS.diameter + BUTTONS.gap) + 60,
        height: style.title_bar_height + style.border_width,
    }
}

/// How much room our frame takes around a window's contents.
pub fn insets(style: &Windows, decorated: bool, mode: Mode) -> Insets {
    match mode {
        Mode::Fullscreen => Insets::default(),
        _ if !decorated => Insets::default(),
        // Its sides are at the edges of the screen.
        Mode::Snapped(Zone::Maximize) => Insets {
            top: style.title_bar_height,
            ..Insets::default()
        },
        Mode::Floating | Mode::Snapped(_) => Insets {
            left: style.border_width,
            right: style.border_width,
            top: style.border_width + style.title_bar_height,
            bottom: style.border_width,
        },
    }
}

/// The title bar of a frame, without the border. Empty if there is none.
pub fn title_bar(frame: Rect, insets: Insets) -> Rect {
    // The border has the same width on all sides.
    let border = insets.left;
    Rect::new(
        frame.x + border,
        frame.y + border,
        (frame.width - 2 * border).max(0),
        (insets.top - border).max(0),
    )
}

/// The buttons in a title bar with the areas that can be clicked, as many as
/// there is room for. The circles are in the middle of the areas.
pub fn buttons(title: Rect) -> impl Iterator<Item = (Button, Rect)> {
    let ButtonStyle {
        side,
        order,
        diameter,
        gap,
        margin,
        target,
        ..
    } = BUTTONS;
    let size = target.min(title.height);
    let y = title.y + (title.height - size) / 2;
    let mut from_corner = margin - (target - diameter) / 2;
    order
        .into_iter()
        .map(move |button| {
            let x = match side {
                Side::Left => title.x + from_corner,
                Side::Right => title.right() - from_corner - target,
            };
            from_corner += diameter + gap;
            (button, Rect::new(x, y, target, size))
        })
        .take_while(move |(_, rect)| rect.x >= title.x && rect.right() <= title.right())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_are_inside_the_title_bar() {
        let title = Rect::new(10, 20, 300, 48);
        let all: Vec<_> = buttons(title).collect();
        // The circle is 3 pixels further in, so 16 from the edge at 310.
        assert_eq!(all[0], (Button::Close, Rect::new(267, 29, 30, 30)));
        assert_eq!(all[1], (Button::Minimize, Rect::new(234, 29, 30, 30)));
        assert_eq!(all[2], (Button::Maximize, Rect::new(201, 29, 30, 30)));
        // A narrow window loses the inner ones first.
        assert_eq!(buttons(Rect::new(0, 0, 90, 48)).count(), 2);
        assert_eq!(buttons(Rect::new(0, 0, 40, 48)).count(), 0);
        // A low title bar does not let them stick out.
        assert!(buttons(Rect::new(0, 0, 300, 16)).all(|(_, r)| r.y == 0 && r.height == 16));
    }

    #[test]
    fn frames_depend_on_the_mode() {
        let style = Windows::default();
        let floating = insets(&style, true, Mode::Floating);
        assert_eq!((floating.left, floating.top), (2, 50));
        assert_eq!(insets(&style, true, Mode::Fullscreen), Insets::default());
        assert_eq!(insets(&style, false, Mode::Floating), Insets::default());
        let maximized = insets(&style, true, Mode::Snapped(Zone::Maximize));
        assert_eq!(
            title_bar(Rect::new(0, 0, 100, 100), maximized),
            Rect::new(0, 0, 100, 48)
        );
    }
}
