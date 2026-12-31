// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026

//! Protect the user's WLED configuration when switching modes.

use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct SegmentSnapshot {
    pub host: String,
    pub segments: Value,
    pub taken_at: std::time::Instant,
}

impl SegmentSnapshot {
    pub fn capture(host: &str) -> Option<Self> {
        let body = http_get(host, "/json/state", Duration::from_millis(800))?;
        let v: Value = serde_json::from_str(&body).ok()?;
        let segments = v.get("seg")?.clone();
        Some(Self {
            host: host.to_string(),
            segments,
            taken_at: std::time::Instant::now(),
        })
    }

    pub fn restore(&self) -> bool {
        let payload = serde_json::json!({ "seg": self.segments });
        http_post_json(&self.host, "/json/state", &payload, Duration::from_millis(800)).is_some()
    }
}

pub(crate) fn http_get(host: &str, path: &str, timeout: Duration) -> Option<String> {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream, ToSocketAddrs};

    let addr = format!("{host}:80");
    let sock: SocketAddr = addr.to_socket_addrs().ok()?.next()?;
    let mut stream = TcpStream::connect_timeout(&sock, timeout).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    let req = format!("GET {path} HTTP/1.0\r\nHost: {host}\r\nAccept: */*\r\n\r\n");
    stream.write_all(req.as_bytes()).ok()?;
    let mut buf = Vec::with_capacity(8192);
    let mut chunk = [0u8; 4096];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.len() > 128 * 1024 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let i = text.find("\r\n\r\n")?;
    Some(text[i + 4..].to_string())
}

pub(crate) fn http_post_json(host: &str, path: &str, body: &Value, timeout: Duration) -> Option<String> {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream, ToSocketAddrs};

    let payload = body.to_string();
    let addr = format!("{host}:80");
    let sock: SocketAddr = addr.to_socket_addrs().ok()?.next()?;
    let mut stream = TcpStream::connect_timeout(&sock, timeout).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    let req = format!(
        "POST {path} HTTP/1.0\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{payload}",
        payload.len()
    );
    stream.write_all(req.as_bytes()).ok()?;
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 2048];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.len() > 64 * 1024 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let i = text.find("\r\n\r\n")?;
    Some(text[i + 4..].to_string())
}
