// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Patrick Weppelmann

//! The pipeline runs in its own thread: capture -> sample -> WLED.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::capture::{CaptureOptions, CaptureStatus, ScreenCapture, SharedFrame};
use crate::config::Config;
use crate::engine::Engine;
use crate::mode::ModeController;

#[derive(Clone)]
pub struct Stats {
    pub status: CaptureStatus,
    pub screen: (u32, u32),
    pub dims: (u32, u32),
    pub fps_in: f32,
    pub fps_out: f32,
    pub sample_us: u128,
    pub devices: std::collections::HashMap<String, crate::output::Status>,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            status: CaptureStatus::Idle,
            screen: (0, 0),
            dims: (320, 180),
            fps_in: 0.0,
            fps_out: 0.0,
            sample_us: 0,
            devices: Default::default(),
        }
    }
}

pub struct Shared {
    cfg: Mutex<Config>,
    cfg_version: AtomicU64,
    pub last: Mutex<Vec<Vec<[u8; 3]>>>,
    pub frame: Mutex<SharedFrame>,
    pub stats: Mutex<Stats>,
    pub paused: Arc<AtomicBool>,
    restart: AtomicU64,
}

impl Shared {
    pub fn set_config(&self, cfg: &Config) {
        let mut c = self.cfg.lock().unwrap();
        let token = c.settings.restore_token.take();
        *c = cfg.clone();
        c.settings.restore_token = token;
        c.sanitize();
        self.cfg_version.fetch_add(1, Ordering::Release);
    }
    pub fn clear_restore_token(&self) {
        let snapshot = {
            let mut c = self.cfg.lock().unwrap();
            c.settings.restore_token = None;
            self.cfg_version.fetch_add(1, Ordering::Release);
            c.clone()
        };
        snapshot.save();
    }
    pub fn restore_token(&self) -> Option<String> {
        self.cfg.lock().unwrap().settings.restore_token.clone()
    }
    pub fn config(&self) -> Config {
        self.cfg.lock().unwrap().clone()
    }
    pub fn request_restart(&self) {
        self.restart.fetch_add(1, Ordering::Relaxed);
    }
    pub fn stats(&self) -> Stats {
        self.stats.lock().unwrap().clone()
    }
    fn store_token(&self, token: String) -> bool {
        let mut c = self.cfg.lock().unwrap();
        if c.settings.restore_token.as_ref() != Some(&token) {
            c.settings.restore_token = Some(token);
            self.cfg_version.fetch_add(1, Ordering::Release);
            true
        } else {
            false
        }
    }
}

pub struct Pipeline {
    pub shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        self.shutdown(Duration::from_secs(2));
    }
}

impl Shared {
    pub fn new(cfg: &Config) -> Arc<Self> {
        Arc::new(Shared {
            cfg: Mutex::new(cfg.clone()),
            cfg_version: AtomicU64::new(1),
            last: Mutex::new(Vec::new()),
            frame: Mutex::new(SharedFrame::black(320, 180)),
            stats: Mutex::new(Stats::default()),
            paused: Arc::new(AtomicBool::new(false)),
            restart: AtomicU64::new(0),
        })
    }
}

impl Pipeline {
    pub fn start(cfg: &Config) -> Self {
        let shared = Shared::new(cfg);
        let stop = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let sh = shared.clone();
        let sp = stop.clone();
        let done = finished.clone();
        let spawned = std::thread::Builder::new()
            .name("pipeline".into())
            .spawn(move || {
                run(sh, sp);
                done.store(true, Ordering::Release);
            });
        if let Err(e) = spawned {
            eprintln!("could not start the pipeline thread: {e}");
            finished.store(true, Ordering::Release);
            shared.stats.lock().unwrap().status =
                CaptureStatus::Error(format!("pipeline thread: {e}"));
        }
        Self {
            shared,
            stop,
            finished,
        }
    }

    pub fn shutdown(&self, wait: Duration) {
        self.stop.store(true, Ordering::Relaxed);
        let deadline = Instant::now() + wait;
        while !self.finished.load(Ordering::Acquire) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn capture_key(cfg: &Config) -> (u32, usize, u32) {
    let width = if cfg!(target_os = "linux") {
        0
    } else {
        cfg.settings.capture_width
    };
    let fps = if cfg!(target_os = "linux") {
        0
    } else {
        cfg.settings.target_fps
    };
    (width, cfg.settings.monitor, fps)
}

fn run(shared: Arc<Shared>, stop: Arc<AtomicBool>) {
    let mut screen: Option<ScreenCapture> = None;
    let mut test: Option<ScreenCapture> = None;
    let mut capture_cfg = (0u32, 0usize, 0u32);
    let mut restart_seen = 0u64;
    let mut cfg = shared.config();
    let mut cfg_seen = shared.cfg_version.load(Ordering::Acquire);
    let mut engine = Engine::new(&cfg, 320, 180);
    let mut modes = ModeController::new();
    modes.sync(&cfg);
    let mut last = Instant::now();
    let mut next_tick = Instant::now();
    let mut last_seq = 0u64;
    let mut fps_in = (Instant::now(), 0u32);

    while !stop.load(Ordering::Relaxed) {
        let v = shared.cfg_version.load(Ordering::Acquire);
        if v != cfg_seen {
            cfg = shared.config();
            cfg_seen = v;
            modes.sync(&cfg);
        }

        let fps = cfg.settings.target_fps.clamp(1, 240) as f32;
        let mult = (120.0 / fps).ceil().max(1.0);
        let tick_hz = (fps * mult).min(240.0);

        let now = Instant::now();
        if now < next_tick {
            std::thread::sleep(next_tick - now);
            continue;
        }

        let test_mode = cfg.settings.test_image;
        if test_mode {
            if test.is_none() {
                test = Some(ScreenCapture::start(CaptureOptions {
                    width: cfg.settings.capture_width,
                    fps: cfg.settings.target_fps,
                    monitor: 0,
                    restore_token: None,
                    test_image: true,
                }));
            }
        } else {
            if let Some(old) = test.take() {
                old.stop();
            }
            let restart = shared.restart.load(Ordering::Relaxed);
            let key = capture_key(&cfg);
            if screen.is_none() || key != capture_cfg || restart != restart_seen {
                restart_seen = restart;
                capture_cfg = key;
                if let Some(old) = screen.take() {
                    old.stop();
                }
                screen = Some(ScreenCapture::start(CaptureOptions {
                    width: cfg.settings.capture_width,
                    fps: cfg.settings.target_fps,
                    monitor: cfg.settings.monitor,
                    restore_token: cfg.settings.restore_token.clone(),
                    test_image: false,
                }));
            }
        }

        let active = if test_mode {
            test.as_ref()
        } else {
            screen.as_ref()
        };
        if let Some(c) = active {
            c.set_width(cfg.settings.capture_width);
        }
        let frame = active.map(|c| c.frame());
        if !test_mode {
            if let Some(c) = screen.as_ref() {
                if let Some(t) = c.restore_token() {
                    if shared.store_token(t) {
                        shared.config().save();
                    }
                }
            }
        }

        let now = Instant::now();
        let dt = (now - last).as_secs_f32();
        last = now;
        next_tick = now + Duration::from_secs_f32(1.0 / tick_hz);

        engine.paused = shared.paused.load(Ordering::Relaxed);
        engine.tick(&cfg, frame.as_ref(), dt);

        if let Some(f) = frame.as_ref() {
            if f.seq != last_seq {
                last_seq = f.seq;
                fps_in.1 += 1;
            }
        }
        let el = fps_in.0.elapsed().as_secs_f32();
        let fps_in_now = if el >= 1.0 {
            let v = fps_in.1 as f32 / el;
            fps_in = (Instant::now(), 0);
            Some(v)
        } else {
            None
        };

        if let Some(f) = frame {
            let mut g = shared.frame.lock().unwrap();
            if g.seq != f.seq || g.w != f.w {
                *g = f;
            }
        }
        if let Ok(mut l) = shared.last.lock() {
            l.clone_from(&engine.last);
        }
        if let Ok(mut st) = shared.stats.lock() {
            if let Some(c) = active {
                st.status = c.status();
                let scr = c.screen();
                if scr.0 > 0 {
                    st.screen = scr;
                }
                if let CaptureStatus::Running { w, h } = st.status {
                    st.dims = (w, h);
                }
            }
            if let Some(v) = fps_in_now {
                st.fps_in = v;
            }
            st.fps_out = engine.send_fps;
            st.devices = engine.statuses();
            st.sample_us = engine.last_sample_us;
        }
    }
    drop(modes);
    engine.shutdown();
    if let Some(c) = screen.take() {
        c.stop();
    }
    if let Some(c) = test.take() {
        c.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mode_switch_must_not_recreate_the_screen_capture() {
        let mut cfg = Config::default();
        let before = capture_key(&cfg);
        cfg.settings.test_image = true;
        assert_eq!(capture_key(&cfg), before);
        cfg.settings.test_image = false;
        assert_eq!(capture_key(&cfg), before);
    }
}
