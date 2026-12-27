// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! A Wayland client that shows one window filled with a color.
//!
//! It has to be its own process, so that it can be killed. The test program
//! starts itself again and runs only the "test" below.

use std::{
    env, fs,
    io::Write,
    os::fd::AsFd,
    process::{Child, Command, Stdio},
};

use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer, wl_compositor::WlCompositor, wl_registry, wl_shm,
        wl_shm_pool::WlShmPool, wl_surface::WlSurface,
    },
};
use wayland_protocols::xdg::shell::client::{
    xdg_surface::{self, XdgSurface},
    xdg_toplevel::{self, XdgToplevel},
    xdg_wm_base::{self, XdgWmBase},
};

use crate::harness::Compositor;

const VARIABLE: &str = "TEST_CLIENT";

/// What the client process should do.
#[derive(Clone, Copy)]
pub struct Options {
    pub color: [u8; 3],
    pub width: i32,
    pub height: i32,
    pub title: &'static str,
}

pub struct TestClient(Child);

impl TestClient {
    pub fn start(compositor: &Compositor, options: Options) -> Self {
        let Options {
            color: [r, g, b],
            width,
            height,
            title,
        } = options;
        let child = Command::new(env::current_exe().unwrap())
            .args(["--exact", "client::client_process", "--nocapture"])
            .env(VARIABLE, format!("{r},{g},{b},{width},{height},{title}"))
            .env("XDG_RUNTIME_DIR", &compositor.dir)
            .env("WAYLAND_DISPLAY", compositor.wayland_display())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        Self(child)
    }

    /// Ends the process with SIGKILL.
    pub fn kill(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }

    pub fn exited(&mut self) -> Option<()> {
        self.0.try_wait().unwrap().map(|_| ())
    }
}

impl Drop for TestClient {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Not a test. Does nothing unless started by [`TestClient::start`].
#[test]
fn client_process() {
    let Ok(options) = env::var(VARIABLE) else {
        return;
    };
    let parts: Vec<&str> = options.splitn(6, ',').collect();
    let number = |i: usize| parts[i].parse::<i32>().unwrap();
    let color = [number(0), number(1), number(2)].map(|c| u8::try_from(c).unwrap());
    run(color, number(3), number(4), parts[5]);
}

struct App {
    surface: WlSurface,
    buffer: WlBuffer,
    closed: bool,
}

fn run(color: [u8; 3], width: i32, height: i32, title: &str) {
    let connection = Connection::connect_to_env().unwrap();
    let (globals, mut queue) = registry_queue_init::<App>(&connection).unwrap();
    let handle = queue.handle();
    let compositor: WlCompositor = globals.bind(&handle, 4..=6, ()).unwrap();
    let shm: wl_shm::WlShm = globals.bind(&handle, 1..=1, ()).unwrap();
    let shell: XdgWmBase = globals.bind(&handle, 1..=6, ()).unwrap();

    let buffer = solid_buffer(&shm, &handle, color, width, height);
    let surface = compositor.create_surface(&handle, ());
    let toplevel = shell
        .get_xdg_surface(&surface, &handle, ())
        .get_toplevel(&handle, ());
    toplevel.set_title(title.to_owned());
    toplevel.set_app_id("test-client".to_owned());
    surface.commit();

    let mut app = App {
        surface,
        buffer,
        closed: false,
    };
    while !app.closed {
        // Fails when the compositor goes away, which ends the test.
        if queue.blocking_dispatch(&mut app).is_err() {
            return;
        }
    }
}

fn solid_buffer(
    shm: &wl_shm::WlShm,
    handle: &QueueHandle<App>,
    [r, g, b]: [u8; 3],
    width: i32,
    height: i32,
) -> WlBuffer {
    let path = env::temp_dir().join(format!("test-client-{}", std::process::id()));
    let mut file = fs::File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    fs::remove_file(&path).unwrap();
    let count = usize::try_from(width * height).unwrap();
    file.write_all(&[b, g, r, 255].repeat(count)).unwrap();

    let pool = shm.create_pool(file.as_fd(), width * height * 4, handle, ());
    pool.create_buffer(
        0,
        width,
        height,
        width * 4,
        wl_shm::Format::Argb8888,
        handle,
        (),
    )
}

impl Dispatch<XdgSurface, ()> for App {
    fn event(
        app: &mut Self,
        xdg_surface: &XdgSurface,
        event: xdg_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            xdg_surface.ack_configure(serial);
            app.surface.attach(Some(&app.buffer), 0, 0);
            app.surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
            app.surface.commit();
        }
    }
}

impl Dispatch<XdgToplevel, ()> for App {
    fn event(
        app: &mut Self,
        _: &XdgToplevel,
        event: xdg_toplevel::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_toplevel::Event::Close = event {
            app.closed = true;
        }
    }
}

impl Dispatch<XdgWmBase, ()> for App {
    fn event(
        _: &mut Self,
        shell: &XdgWmBase,
        event: xdg_wm_base::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for App {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(App: WlCompositor);
delegate_noop!(App: WlShmPool);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: ignore WlBuffer);
delegate_noop!(App: ignore WlSurface);
