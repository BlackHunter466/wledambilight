// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026

//! WASAPI loopback capture of the default Windows render device.

#![cfg(target_os = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use windows::core::GUID;
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator,
    MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

#[derive(Default)]
pub struct SampleRing {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

impl SampleRing {
    pub fn push_mono(&mut self, chunk: &[f32], max_keep: usize) {
        self.samples.extend_from_slice(chunk);
        if self.samples.len() > max_keep {
            let drop_n = self.samples.len() - max_keep;
            self.samples.drain(0..drop_n);
        }
    }
}

pub struct WasapiLoopback {
    stop: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
    ring: Arc<Mutex<SampleRing>>,
}

impl WasapiLoopback {
    pub fn start() -> anyhow::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let ring = Arc::new(Mutex::new(SampleRing::default()));
        let stop_t = stop.clone();
        let ring_t = ring.clone();
        let join = std::thread::Builder::new()
            .name("wasapi-loopback".into())
            .spawn(move || {
                if let Err(e) = run_capture(stop_t, ring_t) {
                    eprintln!("wasapi: {e:#}");
                }
            })?;
        Ok(Self { stop, join: Some(join), ring })
    }

    pub fn read(&self, max: usize) -> (Vec<f32>, u32) {
        let g = self.ring.lock().unwrap_or_else(|e| e.into_inner());
        let n = g.samples.len().min(max);
        let start = g.samples.len() - n;
        (g.samples[start..].to_vec(), g.sample_rate)
    }
}

impl Drop for WasapiLoopback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.join.take() {
            let _ = h.join();
        }
    }
}

fn run_capture(stop: Arc<AtomicBool>, ring: Arc<Mutex<SampleRing>>) -> anyhow::Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()?; }
    let result = (|| -> anyhow::Result<()> {
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device: IMMDevice = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let client: IAudioClient = device.Activate::<IAudioClient>(CLSCTX_ALL, None)?;
            let pwfx = client.GetMixFormat()?;
            let mix = &*pwfx;
            let sample_rate = mix.nSamplesPerSec;
            let channels = mix.nChannels as usize;
            let bits = mix.wBitsPerSample;
            let block = mix.nBlockAlign as usize;
            let is_float = is_ieee_float(mix);
            if let Ok(mut g) = ring.lock() {
                g.sample_rate = sample_rate;
            }
            let buffer_duration = 10_000_000i64 / 50;
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                buffer_duration,
                0,
                pwfx,
                None,
            )?;
            let event = CreateEventW(None, false, false, None)?;
            client.SetEventHandle(event)?;
            let capture: IAudioCaptureClient = client.GetService::<IAudioCaptureClient>()?;
            client.Start()?;
            let max_keep = (sample_rate as usize / 2).max(2048);
            while !stop.load(Ordering::Relaxed) {
                if WaitForSingleObject(event, 50) != WAIT_OBJECT_0 {
                    continue;
                }
                loop {
                    let mut packet_len: u32 = 0;
                    capture.GetNextPacketSize(&mut packet_len)?;
                    if packet_len == 0 {
                        break;
                    }
                    let mut data: *mut u8 = std::ptr::null_mut();
                    let mut frames: u32 = 0;
                    let mut flags: u32 = 0;
                    capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                    if !data.is_null() && frames > 0 {
                        let byte_len = frames as usize * block;
                        let slice = std::slice::from_raw_parts(data, byte_len);
                        let mono = downmix(slice, channels, bits, is_float, block);
                        if let Ok(mut g) = ring.lock() {
                            g.push_mono(&mono, max_keep);
                        }
                    }
                    capture.ReleaseBuffer(frames)?;
                }
            }
            client.Stop()?;
            let _ = CloseHandle(event);
            Ok(())
        }
    })();
    unsafe { CoUninitialize(); }
    result
}

fn is_ieee_float(fmt: &WAVEFORMATEX) -> bool {
    const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
    const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
    if fmt.wFormatTag == WAVE_FORMAT_IEEE_FLOAT {
        return true;
    }
    if fmt.wFormatTag == WAVE_FORMAT_EXTENSIBLE && fmt.cbSize >= 22 {
        let ext = unsafe { &*(fmt as *const WAVEFORMATEX as *const WAVEFORMATEXTENSIBLE) };
        const FLOAT_SUBTYPE: GUID = GUID {
            data1: 0x00000003,
            data2: 0x0000,
            data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
        };
        return ext.SubFormat == FLOAT_SUBTYPE;
    }
    false
}

fn downmix(bytes: &[u8], channels: usize, bits: u16, is_float: bool, block: usize) -> Vec<f32> {
    if channels == 0 || block == 0 {
        return Vec::new();
    }
    let frames = bytes.len() / block;
    let mut out = Vec::with_capacity(frames);
    if is_float && bits == 32 {
        for frame in 0..frames {
            let base = frame * block;
            let mut sum = 0.0f32;
            for ch in 0..channels {
                let off = base + ch * 4;
                if off + 4 <= bytes.len() {
                    sum += f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
                }
            }
            out.push((sum / channels as f32).clamp(-1.0, 1.0));
        }
        return out;
    }
    if bits == 16 {
        for frame in 0..frames {
            let base = frame * block;
            let mut sum = 0.0f32;
            for ch in 0..channels {
                let off = base + ch * 2;
                if off + 2 <= bytes.len() {
                    sum += i16::from_le_bytes([bytes[off], bytes[off + 1]]) as f32 / 32768.0;
                }
            }
            out.push((sum / channels as f32).clamp(-1.0, 1.0));
        }
        return out;
    }
    vec![0.0; frames]
}
