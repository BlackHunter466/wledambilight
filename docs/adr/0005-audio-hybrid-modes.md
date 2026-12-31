# ADR 0005 – Audio- und Hybrid-Modi über native WLED-Effekte

**Status:** akzeptiert (Grundlage), Hybrid-Detail noch offen  
**Datum:** 2026-12-31  
**Kontext:** Erweiterung von WLED Ambilight um AudioReactive und späteren Hybrid-Betrieb, ohne die bestehende Screen-/DDP-Pipeline zu opfern. Zielplattform: **Windows only**. Ziel-Firmware: **WLED 16.1.0**.

## Entscheidung

1. **Drei Betriebsmodi als Enum** (`OperatingMode::{Screen, Audio, Hybrid}`), nicht als unabhängige Schalter. Der Standard bleibt `Screen`; alte `config.json`-Dateien laden ohne Anpassung weiter.
2. **Audio ausschließlich über native WLED-Effekte.** Die App liefert nur den Sound-Sync-V2-Datenstrom (UDP, Header `"00002"`, Multicast `239.0.0.1:11988` oder Unicast). Es entsteht keine eigene Effekt-Engine.
3. **Analyse nur für Sync-Daten.** WASAPI-Loopback (Windows) liefert Samples; daraus werden Pegel und 16 Frequenzbänder berechnet.
4. **Hybrid braucht einen separaten Bildschirm-Layer.** DDP ist Realtime und umgeht den Segment-Compositor. Für Hybrid wird ein WLED-seitiger Effekt/Usermod benötigt, der RGB-Daten als normalen Effekt rendert und mit Segment-Layering (WLED 16+) überblendet werden kann (`bm`-Feld).
5. **WLED-Konfiguration schützen.** Vor Moduswechseln werden Segmente gesichert und beim Verlassen wiederhergestellt.
6. **Effektliste dynamisch** über `/json/eff`.

## Konsequenzen

- `crates/core/src/audio/` – Capture, Sound-Sync, Snapshot
- `Settings.operating_mode`, `audio_sync_target`, `audio_effect`
- Hybrid (M3/M4) darf Screen nie destabilisieren
- Multicast-Fallback: Unicast an Controller-IP
