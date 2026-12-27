// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Starts a compositor in its own runtime directory.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::{Duration, Instant},
};

use ipc::{Action, Client, Input, Rect, Request, Response, Window};

const TIMEOUT: Duration = Duration::from_secs(20);

pub struct Compositor {
    process: Child,
    pub dir: PathBuf,
    pub socket: PathBuf,
}

impl Compositor {
    pub fn start() -> Self {
        Self::start_with_config("")
    }

    pub fn start_with_config(config: &str) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let dir = env::temp_dir().join(format!(
            "compositor-test-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.toml"), config).unwrap();

        let process = Command::new(env!("CARGO_BIN_EXE_magnolia-compositor"))
            .args(["--backend", "headless", "--size", "640x480", "--config"])
            .arg(dir.join("config.toml"))
            .env("XDG_RUNTIME_DIR", &dir)
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::null())
            .spawn()
            .unwrap();
        let mut compositor = Self {
            process,
            socket: PathBuf::new(),
            dir,
        };
        // The control socket is the last thing to appear.
        compositor.socket = wait_for("the control socket", || find_socket(&compositor.dir));
        compositor
    }

    pub fn connect(&self) -> Client {
        Client::connect(&self.socket).unwrap()
    }

    pub fn request(&self, request: &Request) -> Response {
        self.connect().request(request).unwrap()
    }

    pub fn windows(&self) -> Vec<Window> {
        match self.request(&Request::Windows) {
            Response::Windows(windows) => windows,
            other => panic!("unexpected answer: {other:?}"),
        }
    }

    /// Waits until there are `count` windows.
    pub fn wait_for_windows(&self, count: usize) -> Vec<Window> {
        wait_for(&format!("{count} windows"), || {
            Some(self.windows()).filter(|w| w.len() == count)
        })
    }

    pub fn action(&self, action: Action) {
        assert_eq!(self.request(&Request::Action(action)), Response::Done);
    }

    pub fn window(&self, title: &str) -> Window {
        let mut windows = self.windows().into_iter();
        windows.find(|w| w.title == title).unwrap()
    }

    /// Does something to a window by its title.
    pub fn act_on(&self, title: &str, action: Action) {
        self.action(Action::FocusWindow(self.window(title).id));
        self.action(action);
    }

    /// Waits until a window is exactly here.
    pub fn wait_for_rect(&self, title: &str, rect: Rect) {
        let start = Instant::now();
        while self.window(title).rect != rect {
            let now = self.window(title);
            assert!(start.elapsed() < TIMEOUT, "expected {rect:?}, got {now:?}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn input(&self, input: Input) {
        assert_eq!(self.request(&Request::Input(input)), Response::Done);
    }

    pub fn point_at(&self, x: i32, y: i32) {
        self.input(Input::PointerMove { x, y });
    }

    pub fn press(&self, pressed: bool) {
        const BTN_LEFT: u32 = 0x110;
        self.input(Input::PointerButton {
            button: BTN_LEFT,
            pressed,
        });
    }

    pub fn click(&self, x: i32, y: i32) {
        self.point_at(x, y);
        self.press(true);
        self.press(false);
    }

    /// Drags in a few steps, and keeps the button down.
    pub fn drag(&self, from: (i32, i32), to: (i32, i32)) {
        self.point_at(from.0, from.1);
        self.press(true);
        for step in 1..=8 {
            let between = |a: i32, b: i32| a + (b - a) * step / 8;
            self.point_at(between(from.0, to.0), between(from.1, to.1));
        }
    }

    pub fn drag_and_drop(&self, from: (i32, i32), to: (i32, i32)) {
        self.drag(from, to);
        self.press(false);
    }

    pub fn key(&self, key: u32, pressed: bool) {
        self.input(Input::Key { key, pressed });
    }

    /// Presses keys in order and releases them in reverse.
    pub fn press_keys(&self, keys: &[u32]) {
        for key in keys {
            self.key(*key, true);
        }
        for key in keys.iter().rev() {
            self.key(*key, false);
        }
    }

    pub fn screenshot(&self) -> Picture {
        let path = self.dir.join("screenshot.png");
        match self.request(&Request::Screenshot { path: path.clone() }) {
            Response::Screenshot { .. } => Picture::load(&path),
            other => panic!("unexpected answer: {other:?}"),
        }
    }

    pub fn wayland_display(&self) -> String {
        let name = self.socket.file_stem().unwrap().to_str().unwrap();
        name.split_once('-').unwrap().1.to_owned()
    }

    /// Waits for the compositor to exit by itself.
    pub fn wait_for_exit(&mut self) -> bool {
        wait_for("the compositor to exit", || {
            self.process.try_wait().unwrap()
        })
        .success()
    }
}

impl Drop for Compositor {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn find_socket(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|e| e == "sock"))
        // It exists slightly before it accepts connections.
        .filter(|path| Client::connect(path).is_ok())
}

pub fn wait_for<T>(what: &str, mut check: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = check() {
            return value;
        }
        assert!(start.elapsed() < TIMEOUT, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pixels: Vec<u8>,
}

impl Picture {
    fn load(path: &Path) -> Self {
        let file = std::io::BufReader::new(fs::File::open(path).unwrap());
        let mut reader = png::Decoder::new(file).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        Self {
            width: info.width,
            height: info.height,
            pixels,
        }
    }

    pub fn pixel(&self, x: i32, y: i32) -> [u8; 3] {
        let index =
            (usize::try_from(y).unwrap() * self.width as usize + usize::try_from(x).unwrap()) * 4;
        self.pixels[index..index + 3].try_into().unwrap()
    }
}
