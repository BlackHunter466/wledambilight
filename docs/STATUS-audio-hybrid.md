# Status: Audio- und Hybrid-Modi

**Branch:** `feat/audio-hybrid-modes`  
**Scope:** Windows-only Audio, WLED Firmware 16.1.0  
**Stand:** Scaffolding M0–M2 abgeschlossen (2026-12-31)

## Erledigt

| Bereich | Dateien | Status |
|---------|---------|--------|
| Modus-Enum | `config.rs` → `OperatingMode::{Screen,Audio,Hybrid}` | ✅ Default `Screen`, abwärtskompatibel |
| ModeController | `mode.rs` + `worker.rs` | ✅ Segment-Backup, Sync start/stop, Restore |
| Engine-Gate | `engine.rs` | ✅ Kein DDP/DRGB außerhalb von `Screen` |
| Sound Sync V2 | `audio/sound_sync.rs` | ✅ 44-Byte-Paket, Multi-/Unicast |
| AudioEngine | `audio/mod.rs` | ✅ Thread, Snapshot, Silence-Loop |
| WASAPI-Stub | `audio/capture_windows.rs` | ⚠️ Platzhalter (echtes Loopback folgt) |
| Session-Schutz | `output/wled/session.rs` | ✅ Snapshot/Restore Segmente |
| Hybrid Layout | `output/wled/layer_control.rs` | ✅ Überlappende Segmente + `bm` |
| Audio-Steuerung | `output/wled/audio_control.rs` | ✅ Receive + Effekt setzen |
| ADR | `docs/adr/0005-audio-hybrid-modes.md` | ✅ |

## Verhalten

- **Screen (Default):** unverändertes Ambilight über DDP/DRGB.
- **Audio:** DDP aus, Sound Sync an, WLED Receive + nativer AudioReactive-Effekt, Segmente gesichert.
- **Hybrid:** wie Audio + Segment-Layout vorbereitet; Screen-Layer erst nutzbar, wenn ein verifizierter WLED-Effekt RGB als Layer liefert (siehe ADR).

## Noch offen (nächste Meilensteine)

1. **WASAPI Loopback + FFT** – echte Samples statt Silence-Pakete (`capture_windows.rs`).
2. **UI** – Moduswahl und Audio-Ziel in `crates/fenster`.
3. **Hybrid Screen-Layer** – Effekt/Usermod auf WLED 16.1 nachweisen, dann Layer aktivieren.
4. **Regression** – Screen-Pfad unverändert halten (`cargo test` auf Windows).

## Testen

```bash
git checkout feat/audio-hybrid-modes
cargo test -p wled-ambilight-core
# Windows: App starten, in config.json optional:
#   "operating_mode": "audio",
#   "audio_sync_target": "239.0.0.1:11988"
```

Multicast ggf. durch WLAN blockiert → Unicast `IP:11988` des Controllers setzen.
