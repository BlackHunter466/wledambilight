// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Patrick Weppelmann

//! Persistent configuration: devices, zones and global settings.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    #[default]
    Ddp,
    Drgb,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeviceKind {
    #[default]
    Wled,
    OpenRgb,
    Razer,
    Govee,
    Nanoleaf,
}

impl DeviceKind {
    pub fn label(self) -> &'static str {
        match self {
            DeviceKind::Wled => "WLED",
            DeviceKind::OpenRgb => "OpenRGB",
            DeviceKind::Razer => "Razer Chroma",
            DeviceKind::Govee => "Govee",
            DeviceKind::Nanoleaf => "Nanoleaf",
        }
    }
}

/// Operating mode of the ambilight pipeline.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperatingMode {
    #[default]
    Screen,
    Audio,
    Hybrid,
}

impl OperatingMode {
    pub fn label(self) -> &'static str {
        match self {
            OperatingMode::Screen => "Screen",
            OperatingMode::Audio => "Audio",
            OperatingMode::Hybrid => "Hybrid",
        }
    }
    pub fn uses_screen(self) -> bool {
        matches!(self, OperatingMode::Screen | OperatingMode::Hybrid)
    }
    pub fn uses_audio(self) -> bool {
        matches!(self, OperatingMode::Audio | OperatingMode::Hybrid)
    }
}

fn default_audio_sync_target() -> String {
    "239.0.0.1:11988".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceCfg {
    pub id: String,
    pub name: String,
    pub host: String,
    pub led_count: u16,
    pub enabled: bool,
    pub protocol: Protocol,
    #[serde(default)]
    pub kind: DeviceKind,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub token: Option<String>,
    pub brightness: f32,
    pub reverse: bool,
    pub bgr: bool,
    #[serde(default)]
    pub max_fps: u32,
}

impl DeviceCfg {
    pub fn new(host: impl Into<String>, name: impl Into<String>, leds: u16) -> Self {
        let host = host.into();
        Self {
            id: host.clone(),
            name: name.into(),
            host,
            led_count: leds.max(1),
            enabled: true,
            protocol: Protocol::Ddp,
            brightness: 1.0,
            reverse: false,
            bgr: false,
            max_fps: 0,
            kind: DeviceKind::Wled,
            port: 0,
            target: String::new(),
            token: None,
        }
    }

    pub fn of_kind(
        kind: DeviceKind,
        id: impl Into<String>,
        host: impl Into<String>,
        name: impl Into<String>,
        leds: u16,
    ) -> Self {
        let mut d = Self::new(host, name, leds);
        d.id = id.into();
        d.kind = kind;
        d
    }

    pub fn connection_key(&self) -> String {
        format!(
            "{:?}|{}|{}|{:?}|{}|{}|{:?}",
            self.kind, self.host, self.port, self.protocol, self.target, self.led_count, self.token
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub name: String,
    pub device: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub count: u16,
    pub vertical: bool,
    #[serde(default)]
    pub reverse: bool,
    pub gain: f32,
    pub enabled: bool,
    pub offset: Option<u16>,
    pub color: [u8; 3],
}

impl Zone {
    pub fn preset(kind: ZonePreset, device: String, count: u16, color: [u8; 3]) -> Self {
        let (name, x, y, w, h, vertical) = match kind {
            ZonePreset::Top => ("Top", 0.0, 0.0, 1.0, 0.10, false),
            ZonePreset::Bottom => ("Bottom", 0.0, 0.90, 1.0, 0.10, false),
            ZonePreset::Left => ("Left", 0.0, 0.0, 0.10, 1.0, true),
            ZonePreset::Right => ("Right", 0.90, 0.0, 0.10, 1.0, true),
            ZonePreset::Full => ("Full", 0.0, 0.0, 1.0, 1.0, false),
            ZonePreset::Custom => ("Zone", 0.25, 0.25, 0.5, 0.25, false),
        };
        Self {
            name: name.to_string(),
            device,
            x,
            y,
            w,
            h,
            count: count.max(1),
            vertical,
            reverse: false,
            gain: 1.0,
            enabled: true,
            offset: None,
            color,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZonePreset {
    Top,
    Bottom,
    Left,
    Right,
    #[allow(dead_code)]
    Full,
    Custom,
}

impl ZonePreset {
    pub fn reversed_in_loop(self) -> bool {
        matches!(self, ZonePreset::Bottom | ZonePreset::Left)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub target_fps: u32,
    pub capture_width: u32,
    pub smoothing_ms: f32,
    pub spatial: f32,
    pub slew: f32,
    pub pause_when_focused: bool,
    pub gamma: f32,
    pub saturation: f32,
    pub brightness: f32,
    pub restore_token: Option<String>,
    pub test_image: bool,
    pub snap: bool,
    pub monitor: usize,
    pub language: String,
    pub theme: String,
    #[serde(default)]
    pub operating_mode: OperatingMode,
    #[serde(default = "default_audio_sync_target")]
    pub audio_sync_target: String,
    #[serde(default)]
    pub audio_effect: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            target_fps: 50,
            capture_width: 320,
            smoothing_ms: 180.0,
            spatial: 0.6,
            slew: 900.0,
            pause_when_focused: false,
            gamma: 1.0,
            saturation: 1.0,
            brightness: 1.0,
            restore_token: None,
            test_image: false,
            snap: true,
            monitor: 0,
            language: "auto".into(),
            theme: "Crosspoint".into(),
            operating_mode: OperatingMode::Screen,
            audio_sync_target: default_audio_sync_target(),
            audio_effect: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub devices: Vec<DeviceCfg>,
    pub zones: Vec<Zone>,
    pub settings: Settings,
}

static PATH_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

pub fn set_config_path(path: PathBuf) {
    let _ = PATH_OVERRIDE.set(path);
}

pub fn config_path() -> PathBuf {
    if let Some(p) = PATH_OVERRIDE.get() {
        return p.clone();
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("wled-ambilight")
        .join("config.json")
}

impl Config {
    pub fn load() -> Self {
        Self::load_path(&config_path())
    }

    pub fn load_path(path: &std::path::Path) -> Self {
        let backup = path.with_extension("json.bak");
        let mut cfg = Self::load_unchecked(path, &backup);
        cfg.sanitize();
        cfg
    }

    fn load_unchecked(path: &std::path::Path, backup: &std::path::Path) -> Self {
        match Self::read(path) {
            Ok(Some(cfg)) => cfg,
            Ok(None) => Config::default(),
            Err(e) => {
                eprintln!("config {} is broken ({e})", path.display());
                let broken = path.with_extension("json.broken");
                if std::fs::rename(path, &broken).is_ok() {
                    eprintln!("kept it as {}", broken.display());
                }
                match Self::read(backup) {
                    Ok(Some(cfg)) => {
                        eprintln!("using the backup {}", backup.display());
                        cfg
                    }
                    _ => Config::default(),
                }
            }
        }
    }

    fn read(path: &std::path::Path) -> Result<Option<Self>, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_json(&text).map(Some).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let mut v: serde_json::Value = serde_json::from_str(text)?;
        let mut flip_devices: Vec<String> = Vec::new();
        if let Some(zones) = v.get_mut("zones").and_then(|z| z.as_array_mut()) {
            for z in zones.iter_mut() {
                let flipped = z.get("flip_h").and_then(|b| b.as_bool()).unwrap_or(false)
                    || z.get("flip_v").and_then(|b| b.as_bool()).unwrap_or(false);
                if flipped {
                    if let Some(dev) = z.get("device").and_then(|d| d.as_str()) {
                        flip_devices.push(dev.to_string());
                    }
                }
                if let Some(o) = z.as_object_mut() {
                    o.remove("flip_h");
                    o.remove("flip_v");
                }
            }
        }
        if let Some(devices) = v.get_mut("devices").and_then(|d| d.as_array_mut()) {
            for d in devices {
                let id = d
                    .get("id")
                    .and_then(|i| i.as_str())
                    .unwrap_or("")
                    .to_string();
                if flip_devices.contains(&id) {
                    d["reverse"] = serde_json::Value::Bool(true);
                }
            }
        }
        serde_json::from_value(v)
    }

    pub fn save(&self) {
        let path = config_path();
        if let Err(e) = self.save_to(&path) {
            eprintln!("could not write {}: {e}", path.display());
        }
    }

    pub fn save_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
        }
        if path.exists() {
            let _ = std::fs::copy(path, path.with_extension("json.bak"));
        }
        std::fs::rename(&tmp, path)
    }

    pub fn sanitize(&mut self) {
        fn num(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                fallback
            }
        }
        let d = Settings::default();
        let s = &mut self.settings;
        s.target_fps = s.target_fps.clamp(1, 240);
        if s.capture_width != 0 {
            s.capture_width = s.capture_width.clamp(64, 3840);
        }
        s.smoothing_ms = num(s.smoothing_ms, 0.0, 10_000.0, d.smoothing_ms);
        s.spatial = num(s.spatial, 0.0, 1.0, d.spatial);
        s.slew = num(s.slew, 0.0, 100_000.0, d.slew);
        s.gamma = num(s.gamma, 0.1, 5.0, d.gamma);
        s.saturation = num(s.saturation, 0.0, 4.0, d.saturation);
        s.brightness = num(s.brightness, 0.0, 4.0, d.brightness);
        for dev in &mut self.devices {
            dev.led_count = dev.led_count.max(1);
            dev.brightness = num(dev.brightness, 0.0, 4.0, 1.0);
            dev.max_fps = dev.max_fps.min(240);
        }
        for z in &mut self.zones {
            z.count = z.count.max(1);
            z.gain = num(z.gain, 0.0, 10.0, 1.0);
            z.x = num(z.x, 0.0, 1.0, 0.0);
            z.y = num(z.y, 0.0, 1.0, 0.0);
            z.w = num(z.w, 0.0, 1.0, 1.0).min(1.0 - z.x);
            z.h = num(z.h, 0.0, 1.0, 1.0).min(1.0 - z.y);
        }
    }

    pub fn device(&self, id: &str) -> Option<&DeviceCfg> {
        self.devices.iter().find(|d| d.id == id)
    }

    pub fn zone_starts(&self) -> Vec<u32> {
        let mut used: std::collections::HashMap<&str, u32> = std::collections::HashMap::new();
        let mut out = Vec::with_capacity(self.zones.len());
        for z in &self.zones {
            let start = z
                .offset
                .map(u32::from)
                .unwrap_or_else(|| *used.get(z.device.as_str()).unwrap_or(&0));
            if z.enabled {
                used.insert(z.device.as_str(), start + z.count as u32);
            }
            out.push(start);
        }
        out
    }

    pub fn zone_ranges(&self) -> Vec<(u32, u32)> {
        self.zone_starts()
            .into_iter()
            .zip(&self.zones)
            .map(|(start, z)| (start, start + z.count as u32))
            .collect()
    }

    pub fn used_leds(&self, device_id: &str, skip: Option<usize>) -> u16 {
        let Some(dev) = self.device(device_id) else {
            return 0;
        };
        let n = dev.led_count as usize;
        let mut taken = vec![false; n];
        for (i, (start, end)) in self.zone_ranges().into_iter().enumerate() {
            let z = &self.zones[i];
            if !z.enabled || z.device != device_id || Some(i) == skip {
                continue;
            }
            for led in start..end.min(n as u32) {
                taken[led as usize] = true;
            }
        }
        taken.iter().filter(|t| **t).count() as u16
    }

    pub fn free_start(&self, device_id: &str, count: u16) -> Option<u16> {
        let dev = self.device(device_id)?;
        let n = dev.led_count as usize;
        let mut taken = vec![false; n];
        for (i, (start, end)) in self.zone_ranges().into_iter().enumerate() {
            let z = &self.zones[i];
            if !z.enabled || z.device != device_id {
                continue;
            }
            for led in start..end.min(n as u32) {
                taken[led as usize] = true;
            }
        }
        let want = count.max(1) as usize;
        for start in 0..n {
            if start + want > n {
                break;
            }
            if taken[start..start + want].iter().all(|t| !t) {
                return Some(start as u16);
            }
        }
        None
    }
}
