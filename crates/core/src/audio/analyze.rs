// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026

//! Time- and frequency-domain analysis for WLED Sound Sync V2.

use super::sound_sync::AudioSyncPacket;

const BANDS: usize = 16;

#[derive(Debug, Default)]
pub struct Analyzer {
    smth: f32,
    peak: f32,
    peak_decay: f32,
    band_smth: [f32; BANDS],
}

impl Analyzer {
    pub fn process_mono(&mut self, samples: &[f32], sample_rate: u32) -> AudioSyncPacket {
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
        if raw > self.smth {
            self.smth = self.smth * 0.6 + raw * 0.4;
        } else {
            self.smth = self.smth * 0.92 + raw * 0.08;
        }
        if peak >= self.peak {
            self.peak = peak;
            self.peak_decay = 0.0;
        } else {
            self.peak_decay += 0.02;
            self.peak = (self.peak * (1.0 - self.peak_decay * 0.08)).max(peak);
        }
        let (bands, major) = if samples.len() >= 64 && sample_rate > 0 {
            self.compute_bands(samples, sample_rate)
        } else {
            let mut soft = [0.0f32; BANDS];
            for (i, b) in soft.iter_mut().enumerate() {
                let w = 1.0 - (i as f32 / BANDS as f32) * 0.7;
                *b = (self.smth * w).clamp(0.0, 1.0);
            }
            (soft, if self.smth > 0.02 { 200.0 } else { 0.0 })
        };
        for i in 0..BANDS {
            if bands[i] > self.band_smth[i] {
                self.band_smth[i] = self.band_smth[i] * 0.5 + bands[i] * 0.5;
            } else {
                self.band_smth[i] = self.band_smth[i] * 0.85 + bands[i] * 0.15;
            }
        }
        AudioSyncPacket {
            header: *super::sound_sync::UDP_SYNC_HEADER_V2,
            sample_raw: raw,
            sample_smth: self.smth.clamp(0.0, 1.0),
            sample_peak: self.peak.clamp(0.0, 1.0),
            fft_magnitude: self.band_smth,
            FFT_MajorPeak: major,
        }
    }

    pub fn silence(&mut self) -> AudioSyncPacket {
        self.process_mono(&[], 0)
    }

    fn compute_bands(&self, samples: &[f32], sample_rate: u32) -> ([f32; BANDS], f32) {
        let n = samples.len().min(2048);
        let window = &samples[samples.len() - n..];
        let sr = sample_rate as f32;
        let mut windowed = vec![0.0f32; n];
        for (i, &s) in window.iter().enumerate() {
            let w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (n.saturating_sub(1) as f32)).cos();
            windowed[i] = s * w;
        }
        let f_min = 40.0f32;
        let f_max = (sr * 0.45).max(f_min * 2.0);
        let mut bands = [0.0f32; BANDS];
        let mut max_mag = 0.0f32;
        let mut major_hz = 0.0f32;
        for (b, band) in bands.iter_mut().enumerate() {
            let t = b as f32 / (BANDS as f32 - 1.0).max(1.0);
            let freq = f_min * (f_max / f_min).powf(t);
            let mag = goertzel(&windowed, freq, sr);
            *band = mag;
            if mag > max_mag {
                max_mag = mag;
                major_hz = freq;
            }
        }
        if max_mag > 1e-6 {
            for b in bands.iter_mut() {
                *b = (*b / max_mag).clamp(0.0, 1.0);
            }
        }
        (bands, major_hz)
    }
}

fn goertzel(samples: &[f32], freq: f32, sample_rate: f32) -> f32 {
    let n = samples.len() as f32;
    if n < 4.0 || sample_rate <= 0.0 {
        return 0.0;
    }
    let k = (0.5 + n * freq / sample_rate).floor();
    let w = 2.0 * std::f32::consts::PI * k / n;
    let cosine = w.cos();
    let coeff = 2.0 * cosine;
    let mut s0 = 0.0f32;
    let mut s1 = 0.0f32;
    let mut s2 = 0.0f32;
    for &x in samples {
        s0 = x + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let real = s1 - s2 * cosine;
    let imag = s2 * w.sin();
    (real * real + imag * imag).sqrt() / n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silence_is_near_zero() {
        let mut a = Analyzer::default();
        assert!(a.silence().sample_raw < 0.01);
    }
    #[test]
    fn sine_has_energy() {
        let mut a = Analyzer::default();
        let sr = 44100u32;
        let samples: Vec<f32> = (0..1024)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * (i as f32 / sr as f32)).sin() * 0.5)
            .collect();
        let p = a.process_mono(&samples, sr);
        assert!(p.sample_smth > 0.05);
        assert!(p.FFT_MajorPeak > 0.0);
    }
}
