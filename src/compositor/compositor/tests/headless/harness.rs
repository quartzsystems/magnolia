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

use ipc::{Client, Request, Response, Window};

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
