// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::{fs::PermissionsExt, net::UnixStream},
};

use ipc::{Request, Response};

use crate::harness::Compositor;

#[test]
fn answers_every_request() {
    let mut compositor = Compositor::start();
    let mode = fs::metadata(&compositor.socket)
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);

    // One connection for all of them.
    let mut client = compositor.connect();
    let mut ask = |request| client.request(&request).unwrap();

    assert_eq!(
        ask(Request::Version),
        Response::Version(release::LONG_VERSION.into())
    );
    let Response::Outputs(outputs) = ask(Request::Outputs) else {
        panic!("no outputs");
    };
    assert_eq!(outputs.len(), 1);
    assert_eq!((outputs[0].rect.width, outputs[0].rect.height), (640, 480));
    assert_eq!(outputs[0].refresh, 60_000);
    assert_eq!(ask(Request::Windows), Response::Windows(vec![]));
    let Response::Workspaces(workspaces) = ask(Request::Workspaces) else {
        panic!("no workspaces");
    };
    assert!(workspaces[0].active);
    assert_eq!(ask(Request::ConfigErrors), Response::ConfigErrors(vec![]));
    assert_eq!(ask(Request::Quit), Response::Done);
    assert!(compositor.wait_for_exit());
    assert!(!compositor.socket.exists());
}

#[test]
fn refuses_nonsense_and_carries_on() {
    let compositor = Compositor::start();
    let mut stream = BufReader::new(UnixStream::connect(&compositor.socket).unwrap());
    let mut answer = |request: &str| {
        stream.get_mut().write_all(request.as_bytes()).unwrap();
        let mut line = String::new();
        stream.read_line(&mut line).unwrap();
        serde_json::from_str::<Response>(&line).unwrap()
    };
    assert!(matches!(answer("not json\n"), Response::Error(_)));
    assert!(matches!(
        answer("\"no-such-request\"\n"),
        Response::Error(_)
    ));
    assert!(matches!(answer("\n\"windows\"\n"), Response::Windows(_)));

    let relative = Request::Screenshot {
        path: "a.png".into(),
    };
    assert!(matches!(compositor.request(&relative), Response::Error(_)));
    let missing = Request::Screenshot {
        path: "/nowhere/a.png".into(),
    };
    assert!(matches!(compositor.request(&missing), Response::Error(_)));
}
