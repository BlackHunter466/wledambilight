// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026

//! Operating-mode transitions for Screen / Audio / Hybrid.
//!
//! Keeps the existing Screen (DDP) path intact. Audio starts Sound Sync and
//! asks WLED to receive; Hybrid is prepared but the screen-colour layer still
//! needs a verified WLED-side effect (see ADR 0005).

use crate::audio::AudioEngine;
use crate::config::{Config, DeviceKind, OperatingMode};
use crate::output::wled::{audio_control, session::SegmentSnapshot};

/// Owns mode-specific resources and applies transitions when the config changes.
pub struct ModeController {
    mode: OperatingMode,
    audio: Option<AudioEngine>,
    /// Segment backups keyed by WLED host, taken before leaving Screen.
    backups: Vec<SegmentSnapshot>,
}

impl ModeController {
    pub fn new() -> Self {
        Self {
            mode: OperatingMode::Screen,
            audio: None,
            backups: Vec::new(),
        }
    }

    pub fn current(&self) -> OperatingMode {
        self.mode
    }

    /// Apply config changes. Safe to call every pipeline tick; only acts on change.
    pub fn sync(&mut self, cfg: &Config) {
        let want = cfg.settings.operating_mode;
        if want == self.mode {
            if want.uses_audio() && self.audio.is_none() {
                self.start_audio(cfg);
            }
            return;
        }

        match self.mode {
            OperatingMode::Screen => {}
            OperatingMode::Audio | OperatingMode::Hybrid => {
                self.stop_audio();
                self.restore_segments();
                for host in wled_hosts(cfg) {
                    let _ = audio_control::leave_audio_mode(&host);
                }
            }
        }

        match want {
            OperatingMode::Screen => {}
            OperatingMode::Audio => {
                self.backup_segments(cfg);
                for host in wled_hosts(cfg) {
                    let _ = audio_control::enter_audio_mode(&host, &cfg.settings.audio_effect);
                }
                self.start_audio(cfg);
            }
            OperatingMode::Hybrid => {
                self.backup_segments(cfg);
                for host in wled_hosts(cfg) {
                    let _ = audio_control::enter_audio_mode(&host, &cfg.settings.audio_effect);
                }
                self.start_audio(cfg);
                eprintln!(
                    "mode: Hybrid active – screen layer needs a verified WLED effect; \
                     audio layer is running via Sound Sync"
                );
            }
        }

        self.mode = want;
    }

    pub fn should_send_screen(&self) -> bool {
        self.mode == OperatingMode::Screen
    }

    pub fn audio_snapshot(&self) -> crate::audio::AudioSnapshot {
        self.audio
            .as_ref()
            .map(|a| a.snapshot())
            .unwrap_or_default()
    }

    fn start_audio(&mut self, cfg: &Config) {
        if self.audio.is_some() {
            return;
        }
        let target = cfg.settings.audio_sync_target.trim();
        let target = if target.is_empty() {
            "239.0.0.1:11988"
        } else {
            target
        };
        match AudioEngine::start(target) {
            Ok(engine) => self.audio = Some(engine),
            Err(e) => eprintln!("mode: audio engine failed to start: {e}"),
        }
    }

    fn stop_audio(&mut self) {
        self.audio = None;
    }

    fn backup_segments(&mut self, cfg: &Config) {
        self.backups.clear();
        for host in wled_hosts(cfg) {
            if let Some(snap) = SegmentSnapshot::capture(&host) {
                self.backups.push(snap);
            }
        }
    }

    fn restore_segments(&mut self) {
        for snap in self.backups.drain(..) {
            if !snap.restore() {
                eprintln!("mode: could not restore segments on {}", snap.host);
            }
        }
    }
}

impl Default for ModeController {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ModeController {
    fn drop(&mut self) {
        self.stop_audio();
        self.restore_segments();
    }
}

fn wled_hosts(cfg: &Config) -> Vec<String> {
    cfg.devices
        .iter()
        .filter(|d| d.enabled && d.kind == DeviceKind::Wled)
        .map(|d| d.host.clone())
        .collect()
}
