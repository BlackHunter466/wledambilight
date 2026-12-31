// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026

//! Lightweight time-domain analysis for Sound Sync packets.

use super::sound_sync::AudioSyncPacket;

#[derive(Debug, Default)]
pub struct Analyzer {
    smth: f32,
    peak: f32,
    peak_decay: f32,
}

impl Analyzer {
    pub fn process_mono(&mut self, samples: &[f32]) -> AudioSyncPacket {
        let mut sum = 0.0f32;
        let mut peak = 0.0f32;
        for &s in samples {
            let a = s.abs();
            sum += a;
            if a > peak {
                peak = a;
            }
        }
        let n = samples.len().max(1) as f32;
        let raw = (sum / n).clamp(0.0, 1.0);
        self.smth = self.smth * 0.85 + raw * 0.15;
        if peak >= self.peak {
            self.peak = peak;
            self.peak_decay = 0.0;
        } else {
            self.peak_decay += 0.02;
            self.peak = (self.peak * (1.0 - self.peak_decay * 0.1)).max(peak);
        }

        let mut bands = [0.0f32; 16];
        for (i, b) in bands.iter_mut().enumerate() {
            let w = 1.0 - (i as f32 / 16.0) * 0.7;
            *b = (self.smth * w).clamp(0.0, 1.0);
        }

        AudioSyncPacket {
            header: *super::sound_sync::UDP_SYNC_HEADER_V2,
            sample_raw: raw,
            sample_smth: self.smth,
            sample_peak: self.peak.clamp(0.0, 1.0),
            fft_magnitude: bands,
            FFT_MajorPeak: if self.smth > 0.02 { 200.0 } else { 0.0 },
        }
    }

    pub fn silence(&mut self) -> AudioSyncPacket {
        self.process_mono(&[])
    }
}
