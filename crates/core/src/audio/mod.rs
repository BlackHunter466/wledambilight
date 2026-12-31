// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026

//! Audio capture and WLED Sound Sync V2.
//! Windows: WASAPI loopback → analyze → UDP. Other OS: silence (Windows-only feature).

pub mod analyze;
pub mod sound_sync;

#[cfg(target_os = "windows")]
pub mod capture_windows;

use analyze::Analyzer;
use sound_sync::SoundSyncSender;

#[derive(Debug, Clone, Default)]
pub struct AudioSnapshot {
    pub volume_raw: f32,
    pub volume_smth: f32,
    pub sample_peak: f32,
    pub fft_magnitude: [f32; 16],
    pub major_peak: f32,
    pub running: bool,
}

pub struct AudioEngine {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
    snapshot: std::sync::Arc<std::sync::Mutex<AudioSnapshot>>,
}

impl AudioEngine {
    pub fn start(target: &str) -> anyhow::Result<Self> {
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let snapshot = std::sync::Arc::new(std::sync::Mutex::new(AudioSnapshot::default()));
        let stop_t = stop.clone();
        let snap_t = snapshot.clone();
        let target = target.to_string();

        let join = std::thread::Builder::new()
            .name("audio-sync".into())
            .spawn(move || {
                if let Err(e) = run_loop(&target, stop_t, snap_t) {
                    eprintln!("audio-sync: {e:#}");
                }
            })?;

        Ok(Self {
            stop,
            join: Some(join),
            snapshot,
        })
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        self.snapshot.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(h) = self.join.take() {
            let _ = h.join();
        }
    }
}

fn run_loop(
    target: &str,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    snapshot: std::sync::Arc<std::sync::Mutex<AudioSnapshot>>,
) -> anyhow::Result<()> {
    let mut sender = SoundSyncSender::connect(target)?;
    let mut analyzer = Analyzer::default();
    let interval = std::time::Duration::from_millis(20);

    #[cfg(target_os = "windows")]
    let capture = match capture_windows::WasapiLoopback::start() {
        Ok(c) => {
            eprintln!("audio-sync: WASAPI loopback started → {target}");
            Some(c)
        }
        Err(e) => {
            eprintln!("audio-sync: WASAPI failed ({e:#}); sending silence");
            None
        }
    };

    #[cfg(not(target_os = "windows"))]
    {
        eprintln!("audio-sync: WASAPI is Windows-only; silence → {target}");
    }

    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
        let t0 = std::time::Instant::now();
        let packet = {
            #[cfg(target_os = "windows")]
            {
                if let Some(ref cap) = capture {
                    let (samples, rate) = cap.read(2048);
                    let rate = if rate == 0 { 44100 } else { rate };
                    analyzer.process_mono(&samples, rate)
                } else {
                    analyzer.silence()
                }
            }
            #[cfg(not(target_os = "windows"))]
            {
                analyzer.silence()
            }
        };
        let _ = sender.send(&packet);
        if let Ok(mut g) = snapshot.lock() {
            g.volume_raw = packet.sample_raw;
            g.volume_smth = packet.sample_smth;
            g.sample_peak = packet.sample_peak;
            g.fft_magnitude = packet.fft_magnitude;
            g.major_peak = packet.FFT_MajorPeak;
            g.running = true;
        }
        let elapsed = t0.elapsed();
        if elapsed < interval {
            std::thread::sleep(interval - elapsed);
        }
    }
    if let Ok(mut g) = snapshot.lock() {
        g.running = false;
    }
    Ok(())
}
