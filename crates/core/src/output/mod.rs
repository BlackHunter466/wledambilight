// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Patrick Weppelmann

//! Device outputs: one per configured device.
//!
//! WLED is plain UDP and is sent inline from the pipeline thread. Every other
//! kind talks TCP/HTTP or needs a handshake, so it runs in its own thread
//! ([`Threaded`]): the pipeline only drops the newest frame into a slot and
//! never waits for a slow or unreachable device. Lost connections are
//! re-established automatically with a back-off.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::config::{DeviceCfg, DeviceKind};

pub mod govee;
pub mod nanoleaf;
pub mod openrgb;
pub mod razer;
pub mod wled;

/// Connection state shown on the device card.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Status {
    #[default]
    Connecting,
    Ok,
    Error(String),
}

pub trait Output: Send {
    fn send(&mut self, colors: &[[u8; 3]]);
    fn status(&self) -> Status {
        Status::Ok
    }
    fn begin_shutdown(&mut self) {}
    fn shutdown(&mut self, _wait: Duration) {}
}

/// Open the output for a device.
pub fn open(dev: &DeviceCfg) -> Box<dyn Output> {
    match dev.kind {
        DeviceKind::Wled => Box::new(WledOutput(crate::wled::Sender::new(
            &dev.host,
            dev.protocol,
        ))),
        DeviceKind::OpenRgb => Box::new(Threaded::spawn(openrgb::Driver::new(dev))),
        DeviceKind::Razer => Box::new(Threaded::spawn(razer::Driver::new(dev))),
        DeviceKind::Govee => Box::new(Threaded::spawn(govee::Driver::new(dev))),
        DeviceKind::Nanoleaf => Box::new(Threaded::spawn(nanoleaf::Driver::new(dev))),
    }
}

struct WledOutput(crate::wled::Sender);

impl Output for WledOutput {
    fn send(&mut self, colors: &[[u8; 3]]) {
        self.0.send(colors);
    }
    fn status(&self) -> Status {
        self.0.status()
    }
}

pub trait Driver: Send + 'static {
    fn connect(&mut self) -> Result<(), String>;
    fn write(&mut self, colors: &[[u8; 3]]) -> Result<(), String>;
    fn keepalive(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn close(&mut self) {}
}

struct Slot {
    frame: Option<Vec<[u8; 3]>>,
    stop: bool,
}

pub struct Threaded {
    slot: Arc<(Mutex<Slot>, Condvar)>,
    status: Arc<Mutex<Status>>,
    stopped: Arc<AtomicBool>,
}

impl Threaded {
    pub fn spawn<D: Driver>(mut driver: D) -> Self {
        let slot = Arc::new((
            Mutex::new(Slot {
                frame: None,
                stop: false,
            }),
            Condvar::new(),
        ));
        let status = Arc::new(Mutex::new(Status::Connecting));
        let stopped = Arc::new(AtomicBool::new(false));
        let (s, st, done) = (slot.clone(), status.clone(), stopped.clone());
        let _ = std::thread::Builder::new()
            .name("output".into())
            .spawn(move || {
                run(&mut driver, &s, &st);
                done.store(true, Ordering::Relaxed);
            });
        Self {
            slot,
            status,
            stopped,
        }
    }
}

fn run<D: Driver>(driver: &mut D, slot: &(Mutex<Slot>, Condvar), status: &Mutex<Status>) {
    let set = |s: Status| *status.lock().unwrap() = s;
    let mut connected = false;
    let mut backoff = Duration::from_millis(500);
    let mut last_keepalive = Instant::now();
    loop {
        if !connected {
            if slot.0.lock().unwrap().stop {
                break;
            }
            match driver.connect() {
                Ok(()) => {
                    connected = true;
                    backoff = Duration::from_millis(500);
                    last_keepalive = Instant::now();
                    set(Status::Ok);
                }
                Err(e) => {
                    set(Status::Error(e));
                    let g = slot.0.lock().unwrap();
                    let (g, _) = slot.1.wait_timeout_while(g, backoff, |s| !s.stop).unwrap();
                    if g.stop {
                        break;
                    }
                    backoff = (backoff * 2).min(Duration::from_secs(10));
                    continue;
                }
            }
        }
        let frame = {
            let g = slot.0.lock().unwrap();
            let (mut g, _) = slot
                .1
                .wait_timeout_while(g, Duration::from_secs(1), |s| s.frame.is_none() && !s.stop)
                .unwrap();
            if g.stop {
                break;
            }
            g.frame.take()
        };
        let result = match frame {
            Some(colors) => driver.write(&colors),
            None => Ok(()),
        };
        let result = result.and_then(|_| {
            if last_keepalive.elapsed() >= Duration::from_secs(1) {
                last_keepalive = Instant::now();
                driver.keepalive()
            } else {
                Ok(())
            }
        });
        if let Err(e) = result {
            connected = false;
            set(Status::Error(e));
        }
    }
    if connected {
        driver.close();
    }
}

impl Output for Threaded {
    fn send(&mut self, colors: &[[u8; 3]]) {
        let mut g = self.slot.0.lock().unwrap();
        g.frame = Some(colors.to_vec());
        self.slot.1.notify_one();
    }

    fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }

    fn begin_shutdown(&mut self) {
        let mut g = self.slot.0.lock().unwrap();
        g.stop = true;
        self.slot.1.notify_all();
    }

    fn shutdown(&mut self, wait: Duration) {
        self.begin_shutdown();
        let deadline = Instant::now() + wait;
        while !self.stopped.load(Ordering::Relaxed) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Threaded {
    fn drop(&mut self) {
        if !self.stopped.load(Ordering::Relaxed) {
            let mut g = self.slot.0.lock().unwrap();
            g.stop = true;
            self.slot.1.notify_all();
        }
    }
}

pub fn resample(src: &[[u8; 3]], n: usize) -> Vec<[u8; 3]> {
    if n == 0 {
        return Vec::new();
    }
    if src.is_empty() {
        return vec![[0; 3]; n];
    }
    if src.len() == n {
        return src.to_vec();
    }
    (0..n)
        .map(|i| src[((i * 2 + 1) * src.len() / (n * 2)).min(src.len() - 1)])
        .collect()
}

pub fn http_agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .proxy(None)
        .http_status_as_error(false)
        .build()
        .into()
}

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}
