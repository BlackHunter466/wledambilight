// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026

//! WLED-specific helpers beyond the plain DDP/DRGB realtime path:
//! Sound Sync control, segment session backup, and Hybrid layer setup
//! for WLED 16.1+.

pub mod audio_control;
pub mod layer_control;
pub mod session;
