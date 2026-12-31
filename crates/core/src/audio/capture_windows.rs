// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026

//! WASAPI loopback capture (Windows only).
//!
//! Captures the default playback device, converts to mono f32, and feeds
//! samples into a simple 16-band analysis that matches WLED's expectations
//! closely enough for native AudioReactive effects.
//!
//! Full FFT implementation lands in M1; this file provides the capture
//! skeleton and the public surface the AudioEngine will call.

#![cfg(target_os = "windows")]

use super::sound_sync::AudioSyncPacket;

/// Result of one analysis window.
#[derive(Debug, Clone, Default)]
pub struct AnalysisFrame {
    pub sample_raw: f32,
    pub sample_smth: f32,
    pub sample_peak: f32,
    pub fft_magnitude: [f32; 16],
    pub major_peak: f32,
}

impl AnalysisFrame {
    pub fn to_packet(&self) -> AudioSyncPacket {
        AudioSyncPacket {
            header: *super::sound_sync::UDP_SYNC_HEADER_V2,
            sample_raw: self.sample_raw,
            sample_smth: self.sample_smth,
            sample_peak: self.sample_peak,
            fft_magnitude: self.fft_magnitude,
            FFT_MajorPeak: self.major_peak,
        }
    }
}

/// Placeholder: real WASAPI loopback will be implemented with `windows` crates.
///
/// The contract is:
/// 1. Open default render device in loopback mode.
/// 2. Read ~20 ms of PCM.
/// 3. Downmix to mono, window, FFT into 16 WLED bands.
/// 4. Apply fast-rise / slow-fall smoothing identical to WLED's.
pub fn capture_once() -> anyhow::Result<AnalysisFrame> {
    Ok(AnalysisFrame::default())
}
