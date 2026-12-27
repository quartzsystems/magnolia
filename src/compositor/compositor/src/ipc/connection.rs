// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{
    io::{self, ErrorKind, Read, Write},
    os::unix::net::UnixStream,
};

use ::ipc::{MAX_REQUEST_LEN, Request, Response};
use tracing::{debug, error};

use crate::state::State;

/// One client of the control socket.
#[derive(Default)]
pub struct Connection {
    incoming: Vec<u8>,
    outgoing: Vec<u8>,
    /// Close once `outgoing` is sent.
    closing: bool,
}

impl Connection {
    /// Answers requests until reading or writing would block. Returns whether
    /// to keep the connection.
    pub fn advance(&mut self, stream: &UnixStream, state: &mut State) -> bool {
        match self.try_advance(stream, state) {
            Ok(()) => false,
            Err(e) if e.kind() == ErrorKind::WouldBlock => true,
            Err(e) => {
                debug!("control connection failed: {e}");
                false
            }
        }
    }

    /// Returns `Ok` when the connection is finished.
    fn try_advance(&mut self, mut stream: &UnixStream, state: &mut State) -> io::Result<()> {
        loop {
            // Answers go out before the next request is looked at, so a client
            // that never reads cannot make us collect answers for it.
            while !self.outgoing.is_empty() {
                let sent = match stream.write(&self.outgoing) {
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    sent => sent?,
                };
                self.outgoing.drain(..sent.min(self.outgoing.len()));
            }
            if self.closing {
                return Ok(());
            }

            if let Some(end) = self.incoming.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = self.incoming.drain(..=end).collect();
                if !line.trim_ascii().is_empty() {
                    self.answer(&line, state);
                }
                continue;
            }
            if self.incoming.len() > MAX_REQUEST_LEN {
                self.respond(&Response::Error("the request is too long".to_owned()));
                self.closing = true;
                continue;
            }

            let mut chunk = [0; 4096];
            match stream.read(&mut chunk) {
                Ok(0) => return Ok(()),
                Ok(n) => self.incoming.extend(chunk.iter().take(n)),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }

    fn answer(&mut self, line: &[u8], state: &mut State) {
        let response = match serde_json::from_slice::<Request>(line) {
            Ok(request) => state.handle_request(request),
            Err(e) => Response::Error(format!("not a valid request: {e}")),
        };
        self.respond(&response);
    }

    fn respond(&mut self, response: &Response) {
        match serde_json::to_writer(&mut self.outgoing, response) {
            Ok(()) => self.outgoing.push(b'\n'),
            Err(e) => {
                error!("cannot encode an answer: {e}");
                self.closing = true;
            }
        }
    }
}
