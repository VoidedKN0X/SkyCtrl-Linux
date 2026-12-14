// SPDX-License-Identifier: GPL-3.0-only
//! Tests only: a tiny HTTP server on 127.0.0.1 that answers with hostile data (error codes, rate
//! limits, empty, truncated or invalid bodies, and recorded answers with fields made null, of the
//! wrong type, huge, very long or unicode), so every fetcher and parser can be checked to fail
//! gracefully instead of panicking.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use serde_json::Value;

/// What the server sends next: status, body, and whether to cut the body short.
#[derive(Clone)]
pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
    pub truncate: bool,
}

pub struct Mock {
    pub base: String,
    next: Arc<Mutex<Answer>>,
}

impl Mock {
    pub fn start() -> Mock {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        let next = Arc::new(Mutex::new(Answer { status: 200, body: b"{}".to_vec(), truncate: false }));
        let n = next.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let a = n.lock().unwrap().clone();
                std::thread::spawn(move || {
                    let mut buf = [0u8; 65536];
                    let mut req = Vec::new();
                    // Read the head (and any small body).
                    let _ = s.set_read_timeout(Some(std::time::Duration::from_millis(300)));
                    while let Ok(k) = s.read(&mut buf) {
                        if k == 0 {
                            break;
                        }
                        req.extend_from_slice(&buf[..k]);
                        if req.windows(4).any(|w| w == b"\r\n\r\n") {
                            break;
                        }
                    }
                    // FUZZ_RECORD=<dir>: fetch the real answer (the path starts with the real host)
                    // with curl, keep it there as a fixture and send it on.
                    let mut a = a;
                    if let Ok(dir) = std::env::var("FUZZ_RECORD") {
                        let head = String::from_utf8_lossy(&req).to_string();
                        if let Some(path) = head.split_whitespace().nth(1) {
                            let url = format!("https:/{path}");
                            let method = head.split_whitespace().next().unwrap_or("GET").to_string();
                            // The request's own headers that matter to the real service.
                            let mut args: Vec<String> = vec!["-s".into(), "-m".into(), "30".into(), "-X".into(), method];
                            for l in head.lines().skip(1) {
                                let k = l.split(':').next().unwrap_or("").to_ascii_lowercase();
                                if k.starts_with("x-") || k == "authorization" || k == "accept" || k == "user-agent" {
                                    args.push("-H".into());
                                    args.push(l.trim().to_string());
                                }
                            }
                            args.push(url.clone());
                            if let Ok(o) = std::process::Command::new("curl").args(&args).output() {
                                let name: String = path.split('?').next().unwrap_or("").chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
                                let _ = std::fs::write(format!("{dir}/{name}.json"), &o.stdout);
                                a = Answer { status: 200, body: o.stdout, truncate: false };
                            }
                        }
                    }
                    let len = if a.truncate { a.body.len() * 2 + 10 } else { a.body.len() };
                    let body = if a.truncate { &a.body[..a.body.len() / 2] } else { &a.body[..] };
                    let head = format!("HTTP/1.1 {} X\r\nContent-Type: application/json\r\nContent-Length: {len}\r\nRetry-After: 1\r\nConnection: close\r\n\r\n", a.status);
                    let _ = s.write_all(head.as_bytes());
                    let _ = s.write_all(body);
                    let _ = s.flush();
                });
            }
        });
        Mock { base, next }
    }

    pub fn answer(&self, status: u16, body: impl Into<Vec<u8>>, truncate: bool) {
        *self.next.lock().unwrap() = Answer { status, body: body.into(), truncate };
    }
}

/// Fixed hostile answers that every endpoint must survive.
pub fn plain_cases() -> Vec<(u16, Vec<u8>, bool)> {
    let mut v: Vec<(u16, Vec<u8>, bool)> = vec![];
    for st in [500u16, 502, 503, 401, 403, 404, 429, 204] {
        v.push((st, b"{\"reason\":\"x\",\"error\":true}".to_vec(), false));
        v.push((st, b"<html>oops</html>".to_vec(), false));
    }
    for b in ["", "{", "[", "null", "true", "0", "-1", "\"s\"", "{}", "[]", "[{}]", "[null]", "{\"a\":1e999}", "\u{feff}{}", "<?xml version=\"1.0\"?><x/>", "<feed></feed>"] {
        v.push((200, b.as_bytes().to_vec(), false));
    }
    v.push((200, vec![0xff, 0xfe, 0x00, 0x80], false));
    v.push((200, "[".repeat(5000).into_bytes(), false));
    v
}

/// A small deterministic random number generator (xorshift).
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next() % n }
    }
}

fn hostile_value(r: &mut Rng, old: &Value) -> Value {
    match r.below(14) {
        0 => Value::Null,
        1 => Value::from(""),
        2 => Value::from("ﺍﻟﻄﻘﺲ 🌧️ ".repeat(200)),
        3 => Value::from(-1),
        4 => Value::from(i64::MAX),
        5 => Value::from(i64::MIN),
        6 => Value::from(1e300),
        7 => Value::from(-0.0),
        8 => Value::Array(vec![]),
        9 => serde_json::json!({}),
        10 => Value::Bool(true),
        11 => match old {
            // A huge list: the first item repeated.
            Value::Array(a) if !a.is_empty() => Value::Array(std::iter::repeat_n(a[0].clone(), 3000).collect()),
            _ => Value::from("x"),
        },
        12 => match old {
            // Lists cut short (columns of different lengths).
            Value::Array(a) => Value::Array(a.iter().take(a.len() / 3).cloned().collect()),
            Value::String(s) => Value::from(s.chars().rev().collect::<String>()),
            _ => Value::from(u64::MAX),
        },
        _ => Value::from("2026-13-45T25:61:61Z"),
    }
}

/// `n` mutations of `v`: some of its values (anywhere in the tree) replaced by hostile ones; also
/// whole keys dropped.
pub fn mutate(v: &Value, r: &mut Rng, n: usize) -> Value {
    let mut out = v.clone();
    for _ in 0..n {
        let mut paths: Vec<Vec<PathPart>> = vec![];
        collect(&out, &mut vec![], &mut paths);
        if paths.is_empty() {
            break;
        }
        let p = paths[r.below(paths.len() as u64) as usize].clone();
        if let Some(slot) = at_mut(&mut out, &p) {
            if r.below(6) == 0 && !p.is_empty() {
                *slot = Value::Null;
            } else {
                let nv = hostile_value(r, slot);
                *slot = nv;
            }
        }
        // Sometimes drop a key altogether.
        if r.below(4) == 0 {
            if let Some((PathPart::Key(k), parent)) = p.split_last() {
                if let Some(Value::Object(m)) = at_mut(&mut out, parent) {
                    m.remove(k);
                }
            }
        }
    }
    out
}

#[derive(Clone)]
enum PathPart {
    Key(String),
    Idx(usize),
}

fn collect(v: &Value, cur: &mut Vec<PathPart>, out: &mut Vec<Vec<PathPart>>) {
    out.push(cur.clone());
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                cur.push(PathPart::Key(k.clone()));
                collect(x, cur, out);
                cur.pop();
            }
        }
        Value::Array(a) => {
            // Only a few items of long lists.
            for (i, x) in a.iter().enumerate().take(4) {
                cur.push(PathPart::Idx(i));
                collect(x, cur, out);
                cur.pop();
            }
        }
        _ => {}
    }
}

fn at_mut<'a>(v: &'a mut Value, p: &[PathPart]) -> Option<&'a mut Value> {
    let mut c = v;
    for part in p {
        c = match part {
            PathPart::Key(k) => c.get_mut(k.as_str())?,
            PathPart::Idx(i) => c.get_mut(*i)?,
        };
    }
    Some(c)
}
