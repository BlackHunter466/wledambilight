// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026

//! Put a WLED controller into AudioReactive receive mode and pick an effect.
//!
//! Windows-only feature path: the app sends Sound Sync V2; WLED must be set to
//! *Receive* so native effects react. Configuration is done via JSON API so we
//! never touch filesystem presets permanently (see session restore).

use serde_json::{json, Value};
use std::time::Duration;

use super::session::{http_get, http_post_json};

/// Enable AudioReactive usermod receive mode and optionally select an effect.
pub fn enter_audio_mode(host: &str, effect_name: &str) -> Result<(), String> {
    let _ = http_post_json(
        host,
        "/json/cfg",
        &json!({
            "um": {
                "AudioReactive": {
                    "enabled": true,
                    "sync-mode": 1
                }
            }
        }),
        Duration::from_millis(1200),
    );

    if !effect_name.is_empty() {
        if let Some(fx) = find_effect_index(host, effect_name) {
            let body = json!({
                "on": true,
                "seg": [{ "id": 0, "fx": fx }]
            });
            http_post_json(host, "/json/state", &body, Duration::from_millis(800))
                .ok_or_else(|| format!("{host}: could not set effect"))?;
        }
    }

    Ok(())
}

pub fn leave_audio_mode(host: &str) -> Result<(), String> {
    let body = json!({ "seg": [{ "id": 0, "frz": false }] });
    let _ = http_post_json(host, "/json/state", &body, Duration::from_millis(800));
    Ok(())
}

pub fn find_effect_index(host: &str, name: &str) -> Option<u16> {
    let body = http_get(host, "/json/eff", Duration::from_millis(800))?;
    let v: Value = serde_json::from_str(&body).ok()?;
    let want = name.to_ascii_lowercase();
    v.as_array()?.iter().enumerate().find_map(|(i, e)| {
        let s = e.as_str()?.to_ascii_lowercase();
        if s == want || s.contains(&want) {
            Some(i as u16)
        } else {
            None
        }
    })
}

pub fn list_effects(host: &str) -> Option<Vec<String>> {
    let body = http_get(host, "/json/eff", Duration::from_millis(800))?;
    let v: Value = serde_json::from_str(&body).ok()?;
    v.as_array().map(|arr| {
        arr.iter()
            .filter_map(|e| e.as_str().map(|s| s.to_string()))
            .collect()
    })
}
