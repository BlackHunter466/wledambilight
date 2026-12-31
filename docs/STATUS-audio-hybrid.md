# Status: Audio- und Hybrid-Modi

**Branch:** `feat/audio-hybrid-modes`  
**Scope:** Windows-only Audio, WLED Firmware 16.1.0  
**Stand:** 2026-12-31

## Kurzantwort: Was ist betriebsbereit?

| Pipeline | Betriebsbereit? | Bemerkung |
|----------|-----------------|-----------|
| **Ambilight (Screen/DDP)** | **Ja** | Unverändert. Default-Modus. Bestehende Config lädt weiter. |
| **Audio-Stream (Sound Sync)** | **Teilweise** | UDP-Pfad, Mode-Switch, WLED Receive, UI: ja. **Echtes WASAPI-Loopback + FFT: nein** (Silence/Envelope). |
| **Hybrid** | **Nein (experimentell)** | Segment-Layout + Audio-Layer werden gesetzt. **Screen-Farb-Layer fehlt** (WLED braucht verifizierten RGB-Effekt für Layering; DDP umgeht den Compositor). |
| **UI** | **Ja für Screen; neu: Moduswahl** | Betriebsmodus, Sync-Ziel und Effektname unter App → Betriebsmodus. |

## Was fehlt für Hybrid-Mode (vollständig)

1. **Screen-Colour-Layer auf WLED** – DDP ist Realtime und umgeht Segment-Layering. Hybrid braucht einen WLED-seitigen Effekt/Usermod, der Bildschirmfarben als normalen Effekt rendert und mit `bm` über den Audio-Layer gelegt wird.
2. **Echte Audio-Analyse** – WASAPI-Loopback + 16-Band-FFT.
3. **Validierung auf Hardware** – zwei überlappende Segmente, Blend, kein Preset-Konflikt.

## Audio-Pipeline

| Baustein | Status |
|----------|--------|
| Sound Sync V2 (44 Byte) | fertig |
| UDP Multi-/Unicast | fertig |
| ModeController | fertig |
| WLED Receive + Effekt | fertig |
| Segment Snapshot/Restore | fertig |
| Analyzer RMS/Peak | Struktur fertig |
| WASAPI Loopback | fehlt (Stub) |
| 16-Band-FFT | fehlt |

## Ambilight-Pipeline

Capture → Sample → Smooth → DDP/DRGB: **betriebsbereit**. Engine sendet nur im Modus Screen.

## UI

Bestehende Oberfläche betriebsbereit. Neu: Reiter App → Betriebsmodus (Screen / Audio / Hybrid), Sync-Ziel, Effektname.

## Nächste Schritte

1. WASAPI-Loopback + FFT (Windows)
2. Hybrid Screen-Layer auf WLED 16.1 verifizieren
3. Optional: Pegel-Meter in der UI
