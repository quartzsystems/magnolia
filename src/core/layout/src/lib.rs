// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Where windows go. Only arithmetic: no windows, no protocol, no drawing.
//!
//! All rectangles are whole windows including their frame, in logical pixels.

mod geometry;
mod place;
mod snap;

pub use geometry::{Edge, Edges, Insets, Rect, Size};
pub use place::{
    new::{centered, place_new},
    placement::{Mode, Placement},
    reach::{keep_reachable, unsnap_at},
    resize::{Limits, resize},
};
pub use snap::{
    detect::zone_at,
    group::{Tile, resize_shared},
    zone::{Direction, UnknownName, Zone, effective_gap, snap_beside},
};
