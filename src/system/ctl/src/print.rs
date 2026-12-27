// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use ipc::{Rect, Response};

/// Prints an answer for people.
pub fn response(response: &Response) {
    match response {
        Response::Version(version) => println!("{version}"),
        Response::Outputs(outputs) => {
            for o in outputs {
                let hz = f64::from(o.refresh) / 1000.0;
                println!("{}: {}, {hz} Hz, scale {}", o.name, rect(&o.rect), o.scale);
            }
        }
        Response::Windows(windows) => {
            for w in windows {
                let focused = if w.focused { " (focused)" } else { "" };
                println!(
                    "{}: {:?} [{}], {}{focused}",
                    w.id,
                    w.title,
                    w.app_id,
                    rect(&w.rect)
                );
            }
        }
        Response::Workspaces(workspaces) => {
            for w in workspaces {
                let active = if w.active { " (active)" } else { "" };
                println!("{}: {} windows{active}", w.id, w.windows);
            }
        }
        Response::Screenshot {
            path,
            width,
            height,
        } => println!("saved {width}x{height} to {}", path.display()),
        Response::ConfigErrors(errors) => {
            for error in errors {
                println!("{error}");
            }
        }
        Response::Done => {}
        // Handled by the caller.
        Response::Error(message) => eprintln!("error: {message}"),
    }
}

fn rect(r: &Rect) -> String {
    format!("{}x{} at {},{}", r.width, r.height, r.x, r.y)
}
