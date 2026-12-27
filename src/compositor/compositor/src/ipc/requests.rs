// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use ::ipc::{Output, Rect, Request, Response, Window, Workspace};
use layout::Mode;
use smithay::utils::{Logical, Rectangle};

use crate::{shell::window::WindowExt, state::State};

impl State {
    pub fn handle_request(&mut self, request: Request) -> Response {
        match request {
            Request::Version => Response::Version(release::LONG_VERSION.to_owned()),
            Request::Outputs => Response::Outputs(self.describe_outputs()),
            Request::Windows => Response::Windows(self.describe_windows()),
            Request::Workspaces => Response::Workspaces(self.describe_workspaces()),
            Request::Action(action) => match self.run_action(&action) {
                Ok(()) => Response::Done,
                Err(message) => Response::Error(message),
            },
            Request::Screenshot { path } => match self.screenshot(&path) {
                Ok((width, height)) => Response::Screenshot {
                    path,
                    width,
                    height,
                },
                Err(e) => Response::Error(e.to_string()),
            },
            Request::ConfigErrors => {
                let errors = self.config.error().map(ToString::to_string);
                Response::ConfigErrors(errors.into_iter().collect())
            }
            Request::Input(input) => match self.pretend_input(input) {
                Ok(()) => Response::Done,
                Err(message) => Response::Error(message),
            },
            Request::Quit => {
                self.loop_signal.stop();
                Response::Done
            }
        }
    }

    fn describe_outputs(&self) -> Vec<Output> {
        self.space
            .outputs()
            .filter_map(|output| {
                Some(Output {
                    name: output.name(),
                    rect: rect(self.space.output_geometry(output)?),
                    scale: output.current_scale().fractional_scale(),
                    refresh: output.current_mode()?.refresh,
                })
            })
            .collect()
    }

    fn describe_workspaces(&self) -> Vec<Workspace> {
        (1..=self.workspace_count())
            .map(|id| Workspace {
                id,
                active: id == self.workspace,
                windows: self.stack.iter().filter(|w| w.workspace == id).count(),
            })
            .collect()
    }

    fn describe_windows(&self) -> Vec<Window> {
        let focused = self.focused_window();
        self.stack
            .iter()
            .rev()
            .map(|managed| {
                let (title, app_id) = managed.window.title_and_app_id();
                Window {
                    id: managed.id.0,
                    title,
                    app_id,
                    rect: managed.shown.frame,
                    focused: focused == Some(managed.id),
                    workspace: managed.workspace,
                    minimized: managed.minimized,
                    fullscreen: managed.placement.mode() == Mode::Fullscreen,
                    zone: managed.placement.zone(),
                }
            })
            .collect()
    }
}

fn rect(r: Rectangle<i32, Logical>) -> Rect {
    Rect {
        x: r.loc.x,
        y: r.loc.y,
        width: r.size.w,
        height: r.size.h,
    }
}
