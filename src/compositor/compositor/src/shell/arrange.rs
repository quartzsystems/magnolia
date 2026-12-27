// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::time::Duration;

use layout::{Limits, Mode, Rect, Zone, effective_gap, keep_reachable, snap_beside};
use smithay::{
    reexports::{
        calloop::{
            RegistrationToken,
            timer::{TimeoutAction, Timer},
        },
        wayland_protocols::xdg::{
            decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as DecorationMode,
            shell::server::xdg_toplevel::State as ToplevelFlag,
        },
    },
    utils::Serial,
    wayland::shell::xdg::ToplevelStateSet,
};
use tracing::{debug, error};

use super::{
    decoration::{insets, reachable_part},
    stack::{Managed, Shown},
    window::WindowId,
};
use crate::state::State;

/// How long a client may take to draw itself in a new size. After that the
/// others go ahead without it.
const PATIENCE: Duration = Duration::from_millis(200);

/// Windows that change on screen together, once each of them is ready.
pub struct Transaction {
    id: u64,
    windows: Vec<WindowId>,
    /// Clients that have not answered yet, and the message to answer.
    waiting: Vec<(WindowId, Serial)>,
    timer: Option<RegistrationToken>,
}

impl State {
    /// The part of the output that windows may use. All of it, until there is
    /// a panel.
    pub fn work_area(&self) -> Option<Rect> {
        self.output_area()
    }

    pub fn output_area(&self) -> Option<Rect> {
        let area = self.space.output_geometry(&self.output()?)?;
        Some(Rect::new(area.loc.x, area.loc.y, area.size.w, area.size.h))
    }

    /// The space between snapped windows.
    pub fn snap_gap(&self, area: Rect) -> i32 {
        effective_gap(area, self.config.current().windows.snap_gap)
    }

    /// The sizes a window can have, including its frame, in some mode.
    pub fn limits(&self, window: &Managed, mode: Mode) -> Limits {
        let style = &self.config.current().windows;
        window.limits(insets(style, window.decorated, mode))
    }

    /// Where a window goes when it is put in a zone.
    pub fn zone_rect(&self, id: WindowId, zone: Zone) -> Option<Rect> {
        let area = self.work_area()?;
        let window = self.stack.get(id)?;
        let others: Vec<(Zone, Rect)> = self
            .stack
            .snapped(window.workspace)
            .filter(|other| other.id != id)
            .filter_map(|other| Some((other.placement.zone()?, other.placement.rect(area))))
            .collect();
        let min = self.limits(window, Mode::Snapped(zone)).min;
        let gap = self.config.current().windows.snap_gap;
        let rect = snap_beside(zone, area, gap, &others, min);
        Some(at_least(rect, min, area))
    }

    /// Carries out changes to `placement`: tells the clients their new size
    /// and shows all of the windows in it at the same moment.
    pub fn apply(&mut self, ids: &[WindowId]) {
        let Some(output) = self.output_area() else {
            return;
        };
        let style = self.config.current().windows.clone();
        let mut waiting = Vec::new();
        for id in ids {
            let asked_before = self.leave_transaction(*id);
            let Some(managed) = self.stack.get_mut(*id) else {
                continue;
            };
            let Some(toplevel) = managed.window.toplevel() else {
                continue;
            };
            let mode = managed.placement.mode();
            let frame = managed.placement.rect(output);
            let content = frame.shrunk(insets(&style, managed.decorated, mode));
            toplevel.with_pending_state(|state| {
                state.size = Some((content.width, content.height).into());
                set_mode_flags(&mut state.states, mode);
            });
            if managed.hung {
                // It gets the news when it is back.
                continue;
            }
            let serial = toplevel.send_pending_configure().or(asked_before);
            let resized = content.size() != managed.drawn_size();
            if let Some(serial) = serial
                && resized
                && managed.is_on(self.workspace)
            {
                waiting.push((*id, serial));
            }
        }

        if waiting.is_empty() {
            for id in ids {
                self.settle(*id);
            }
            self.windows_changed();
            return;
        }
        self.transaction_count += 1;
        let transaction = self.transaction_count;
        let timer = self
            .loop_handle
            .insert_source(Timer::from_duration(PATIENCE), move |_, _, state| {
                state.stop_waiting(transaction);
                TimeoutAction::Drop
            })
            .inspect_err(|e| error!("cannot start a timer: {e}"))
            .ok();
        let without_timer = timer.is_none();
        self.transactions.push(Transaction {
            id: transaction,
            windows: ids.to_vec(),
            waiting,
            timer,
        });
        if without_timer {
            self.stop_waiting(transaction);
        }
    }

    /// Whether a window's place on screen is about to change.
    pub fn is_changing(&self, id: WindowId) -> bool {
        self.transactions.iter().any(|t| t.windows.contains(&id))
    }

    /// Takes a window out of a change in progress, because it gets another or
    /// is gone. Returns the message its client still has to answer.
    fn leave_transaction(&mut self, id: WindowId) -> Option<Serial> {
        let index = self
            .transactions
            .iter()
            .position(|t| t.windows.contains(&id))?;
        let transaction = self.transactions.get_mut(index)?;
        transaction.windows.retain(|w| *w != id);
        let serial = transaction
            .waiting
            .iter()
            .find(|(w, _)| *w == id)
            .map(|(_, serial)| *serial);
        transaction.waiting.retain(|(w, _)| *w != id);
        if transaction.waiting.is_empty() {
            self.finish_transaction(index);
        }
        serial
    }

    pub fn forget_changes(&mut self, id: WindowId) {
        self.leave_transaction(id);
    }

    /// Goes ahead without the clients that are still missing.
    fn stop_waiting(&mut self, transaction: u64) {
        let index = self.transactions.iter().position(|t| t.id == transaction);
        let Some(index) = index else {
            return;
        };
        let mut late = Vec::new();
        if let Some(transaction) = self.transactions.get_mut(index) {
            late.append(&mut transaction.waiting);
            // It removes itself.
            transaction.timer = None;
        }
        for (id, _) in late {
            if let Some(window) = self.stack.get_mut(id) {
                debug!(id = id.0, "a client did not react to its new size in time");
                window.hung = true;
            }
        }
        self.finish_transaction(index);
        self.continue_drag();
    }

    /// Shows the windows of a change in their new places.
    fn finish_transaction(&mut self, index: usize) {
        if index >= self.transactions.len() {
            return;
        }
        let transaction = self.transactions.remove(index);
        if let Some(timer) = transaction.timer {
            self.loop_handle.remove(timer);
        }
        for id in transaction.windows {
            self.settle(id);
        }
        self.windows_changed();
    }

    /// Follows what a client has just drawn.
    pub fn window_updated(&mut self, id: WindowId) {
        let Some(managed) = self.stack.get_mut(id) else {
            return;
        };
        let Some(toplevel) = managed.window.toplevel() else {
            return;
        };
        let (answered, server_side) = toplevel.with_cached_state(|state| {
            let last = state.last_acked.as_ref();
            (
                last.map(|c| c.serial),
                last.and_then(|c| c.state.decoration_mode) == Some(DecorationMode::ServerSide),
            )
        });
        if std::mem::take(&mut managed.hung) {
            toplevel.send_pending_configure();
        }
        let redecorate = managed.decorated != server_side;
        managed.decorated = server_side;
        if redecorate && managed.placement.mode() != Mode::Floating {
            self.apply(&[id]);
            return;
        }

        let index = self
            .transactions
            .iter()
            .position(|t| t.windows.contains(&id));
        let Some(index) = index else {
            if self.settle(id) {
                self.accept_size(id);
                self.windows_changed();
            }
            return;
        };
        let ready = self.transactions.get_mut(index).is_some_and(|t| {
            t.waiting.retain(|(w, serial)| {
                *w != id || !answered.is_some_and(|answered| answered.is_no_older_than(serial))
            });
            t.waiting.is_empty()
        });
        if ready {
            self.finish_transaction(index);
            self.continue_drag();
        }
    }

    /// Remembers a size that the client gave itself, so that it is not told
    /// its old one the next time something else changes.
    fn accept_size(&self, id: WindowId) {
        let Some(managed) = self.stack.get(id) else {
            return;
        };
        if managed.placement.mode() == Mode::Floating
            && let Some(toplevel) = managed.window.toplevel()
        {
            // Not inside of the closure: both lock the surface.
            let size = managed.window.geometry().size;
            toplevel.with_pending_state(|state| {
                if state.size.is_some() {
                    state.size = Some(size);
                }
            });
        }
    }

    /// Shows a window where it should be. Returns whether that is new.
    fn settle(&mut self, id: WindowId) -> bool {
        let Some(output) = self.output_area() else {
            return false;
        };
        let dragged = self.drag.as_ref().is_some_and(|drag| drag.window == id);
        let style = &self.config.current().windows;
        let Some(managed) = self.stack.get_mut(id) else {
            return false;
        };
        let mode = managed.placement.mode();
        let insets = insets(style, managed.decorated, mode);
        let mut frame = managed.placement.rect(output);
        if mode == Mode::Floating {
            // The client has the last word about its size.
            let size = managed.drawn_size().grown(insets);
            if managed.resized_by.left {
                frame.x = frame.right() - size.width;
            }
            if managed.resized_by.top {
                frame.y = frame.bottom() - size.height;
            }
            (frame.width, frame.height) = (size.width, size.height);
            managed.placement.set_floating(frame);
            if !dragged {
                managed.resized_by = layout::Edges::default();
            }
        }
        let shown = Shown { frame, insets };
        let changed = shown != managed.shown;
        managed.shown = shown;
        changed
    }

    /// Moves a floating window without changing its size.
    pub fn move_window(&mut self, id: WindowId, rect: Rect) {
        if let Some(managed) = self.stack.get_mut(id) {
            managed.placement.set_floating(rect);
        }
        if !self.is_changing(id) && self.settle(id) {
            self.windows_changed();
        }
    }

    /// Fits all windows to a new work area or a new style.
    pub fn arrange_all(&mut self) {
        let Some(area) = self.work_area() else {
            return;
        };
        let style = self.config.current().windows.clone();
        let mut changes = Vec::new();
        for managed in self.stack.iter() {
            let snapped = managed.placement.zone().map(|zone| {
                let min = self.limits(managed, Mode::Snapped(zone)).min;
                at_least(zone.rect(area, style.snap_gap), min, area)
            });
            let floating =
                keep_reachable(managed.placement.floating(), area, reachable_part(&style));
            changes.push((managed.id, snapped, floating));
        }
        for (id, snapped, floating) in &changes {
            if let Some(managed) = self.stack.get_mut(*id) {
                managed.placement.set_floating(*floating);
                if let Some(rect) = snapped {
                    managed.placement.set_snapped_rect(*rect);
                }
            }
        }
        let ids: Vec<WindowId> = changes.iter().map(|(id, ..)| *id).collect();
        self.apply(&ids);
    }

    /// Has to be called after any change to what is shown where.
    pub fn windows_changed(&mut self) {
        // Mapping puts a window on top, so this also takes over the order.
        for managed in self.stack.iter() {
            if managed.is_on(self.workspace) {
                let content = managed.shown.content();
                self.space
                    .map_element(managed.window.clone(), (content.x, content.y), false);
            } else {
                self.space.unmap_elem(&managed.window);
            }
        }
        self.queue_redraw();
    }
}

/// Makes room for a window that cannot be as small as its zone. It stays in
/// the area if it can.
fn at_least(rect: Rect, min: layout::Size, area: Rect) -> Rect {
    let width = rect.width.max(min.width);
    let height = rect.height.max(min.height);
    Rect {
        x: rect.x.min(area.right() - width).max(area.x),
        y: rect.y.min(area.bottom() - height).max(area.y),
        width,
        height,
    }
}

/// Tells a client what it needs to know to draw fitting edges.
fn set_mode_flags(states: &mut ToplevelStateSet, mode: Mode) {
    let snapped = matches!(mode, Mode::Snapped(_));
    for (flag, on) in [
        (ToplevelFlag::Fullscreen, mode == Mode::Fullscreen),
        (
            ToplevelFlag::Maximized,
            mode == Mode::Snapped(Zone::Maximize),
        ),
        (ToplevelFlag::TiledLeft, snapped),
        (ToplevelFlag::TiledRight, snapped),
        (ToplevelFlag::TiledTop, snapped),
        (ToplevelFlag::TiledBottom, snapped),
    ] {
        if on {
            states.set(flag);
        } else {
            states.unset(flag);
        }
    }
}
