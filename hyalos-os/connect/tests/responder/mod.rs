//! A plain-HTTP responder on `127.0.0.1` for the connector tests (design.md §6 of
//! `docs/plans/hyalos-kernel-connectors`). It records every request it receives, its request line,
//! headers and body, and gives each the one answer it was started with.

#![allow(dead_code)]

use std::{
    io::{BufRead as _, BufReader, Read as _, Write as _},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

/// What the responder answers.
#[derive(Clone)]
pub enum Answer {
    /// This status line's code and reason, and this body.
    Status(&'static str, String),
    /// A `302` to another address.
    Redirect,
    /// A `200` whose body is valid JSON with an `id` but longer than 1 MiB.
    Huge,
    /// Nothing, ever.
    Never,
    /// The answer of the first route whose prefix starts the request line, such as
    /// `"GET /v1/vulns/<id> "`, or a `404` when none does.
    Routes(Vec<(String, Answer)>),
}

pub struct Responder {
    pub origin: String,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Responder {
    pub fn start(answer: Answer) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (log, answer) = (Arc::clone(&log), answer.clone());
                thread::spawn(move || serve(stream, &log, &answer));
            }
        });
        Responder { origin, seen }
    }

    /// Every request received so far, each as its head and body.
    pub fn requests(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

fn serve(stream: TcpStream, log: &Mutex<Vec<String>>, answer: &Answer) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut head = String::new();
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap();
        }
        let end = line == "\r\n";
        head.push_str(&line);
        if end {
            break;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    head.push_str(&String::from_utf8_lossy(&body));
    let missing = Answer::Status("404 Not Found", "{}".into());
    let answer = match answer {
        Answer::Routes(routes) => routes
            .iter()
            .find(|(prefix, _)| head.starts_with(prefix.as_str()))
            .map_or(&missing, |(_, answer)| answer),
        answer => answer,
    };
    log.lock().unwrap().push(head);
    let reply = match answer {
        Answer::Status(status, body) => reply(status, body),
        Answer::Redirect => {
            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n"
                .into()
        }
        Answer::Huge => reply(
            "200 OK",
            &format!(r#"{{"id":"1234","pad":"{}"}}"#, "x".repeat(1 << 20)),
        ),
        Answer::Never | Answer::Routes(_) => {
            thread::sleep(Duration::from_secs(3600));
            return;
        }
    };
    let _ = (&stream).write_all(reply.as_bytes());
}

fn reply(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}
