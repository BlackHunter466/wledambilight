// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026

//! Hybrid segment layering helpers for WLED 16+.
//! Blend mode JSON key is `bm` (numeric).

use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BlendMode {
    Top = 0,
    Bottom = 1,
    Add = 2,
    Subtract = 3,
    Difference = 4,
    Average = 5,
    Multiply = 6,
    Divide = 7,
    Lighten = 8,
    Darken = 9,
    Screen = 10,
    Overlay = 11,
    Stencil = 16,
}

impl BlendMode {
    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone)]
pub struct HybridLayout {
    pub led_count: u16,
    pub audio_fx: u16,
    pub blend: BlendMode,
}

impl HybridLayout {
    pub fn default_for(led_count: u16, audio_fx: u16) -> Self {
        Self {
            led_count,
            audio_fx,
            blend: BlendMode::Screen,
        }
    }

    pub fn to_seg_json(&self) -> Value {
        let n = self.led_count as u32;
        json!([
            {
                "id": 0,
                "start": 0,
                "stop": n,
                "on": true,
                "frz": false,
                "fx": 0,
                "bri": 255,
                "bm": BlendMode::Top.as_u8(),
            },
            {
                "id": 1,
                "start": 0,
                "stop": n,
                "on": true,
                "frz": false,
                "fx": self.audio_fx,
                "bri": 255,
                "bm": self.blend.as_u8(),
            }
        ])
    }

    pub fn to_state_json(&self) -> Value {
        json!({ "on": true, "seg": self.to_seg_json() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hybrid_json_has_two_overlapping_segments_and_bm() {
        let layout = HybridLayout::default_for(120, 42);
        let seg = layout.to_seg_json();
        let arr = seg.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[1]["fx"], 42);
        assert_eq!(arr[1]["bm"], BlendMode::Screen.as_u8());
    }
}
