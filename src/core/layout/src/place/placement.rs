// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use crate::{Rect, Zone};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Where and how large the user or the client wants it.
    Floating,
    Snapped(Zone),
    Fullscreen,
}

/// Where a window is, and where it goes back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    floating: Rect,
    snapped: Option<(Zone, Rect)>,
    fullscreen: bool,
}

impl Placement {
    pub const fn new(floating: Rect) -> Self {
        Self {
            floating,
            snapped: None,
            fullscreen: false,
        }
    }

    pub const fn mode(&self) -> Mode {
        match (self.fullscreen, self.snapped) {
            (true, _) => Mode::Fullscreen,
            (false, Some((zone, _))) => Mode::Snapped(zone),
            (false, None) => Mode::Floating,
        }
    }

    /// The zone, also while it is hidden by fullscreen.
    pub fn zone(&self) -> Option<Zone> {
        self.snapped.map(|(zone, _)| zone)
    }

    pub fn rect(&self, output: Rect) -> Rect {
        match self.snapped {
            _ if self.fullscreen => output,
            Some((_, rect)) => rect,
            None => self.floating,
        }
    }

    /// Where it goes when it is no longer snapped or fullscreen.
    pub const fn floating(&self) -> Rect {
        self.floating
    }

    pub const fn set_floating(&mut self, rect: Rect) {
        self.floating = rect;
    }

    /// Puts it in a zone, which also ends fullscreen.
    pub const fn snap(&mut self, zone: Zone, rect: Rect) {
        self.snapped = Some((zone, rect));
        self.fullscreen = false;
    }

    /// Changes the size of a snapped window that stays snapped.
    pub const fn set_snapped_rect(&mut self, rect: Rect) {
        if let Some((_, old)) = &mut self.snapped {
            *old = rect;
        }
    }

    pub const fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    /// Goes back one step: from fullscreen to what was before, from a zone to
    /// floating. Returns whether there was anything to go back from.
    pub const fn restore(&mut self) -> bool {
        if self.fullscreen {
            self.fullscreen = false;
            true
        } else {
            self.snapped.take().is_some()
        }
    }
}
