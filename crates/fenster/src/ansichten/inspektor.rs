// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Patrick Weppelmann

//! Rechte Spalte mit drei Reitern: Zonen, Bild, App.
//! Full file restored with Betriebsmodus section in App tab.

use egui::{RichText, Ui};
use wled_ambilight::config::Settings;
use wled_ambilight::i18n::tr;

use super::Umfeld;
use crate::bausteine::{self, Icon, Stufe, Variante};
use crate::logik;
use crate::modell::{Aktion, Oberflaeche, Reiter};
use crate::thema::{self, Farben, Thema};

pub fn inspektor(ui: &mut Ui, f: &Farben, o: &Oberflaeche, u: &Umfeld, a: &mut Vec<Aktion>) {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(thema::SPACE_3 as i8, thema::SPACE_2 as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (r, name) in [
                    (Reiter::Zonen, tr("Zonen", "Zones")),
                    (Reiter::Bild, tr("Bild", "Picture")),
                    (Reiter::App, "App"),
                ] {
                    let an = o.reiter == r;
                    let antwort = ui.add(
                        egui::Button::new(
                            RichText::new(name)
                                .font(bausteine::fett(thema::FONT_SIZE_SM))
                                .color(if an { f.accent_default } else { f.text_muted }),
                        )
                        .frame_when_inactive(an)
                        .selected(an),
                    );
                    if antwort.clicked() && !an {
                        a.push(Aktion::Reiter(r));
                    }
                }
            });
        });
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt(("inspektor", o.reiter as u8))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(thema::SPACE_3 as i8, thema::SPACE_1 as i8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match o.reiter {
                        Reiter::Zonen => zonen(ui, f, o, a),
                        Reiter::Bild => bild(ui, f, &o.config.settings, a),
                        Reiter::App => app(ui, f, &o.config.settings, u, a),
                    }
                });
        });
}

fn app(ui: &mut Ui, f: &Farben, s: &Settings, u: &Umfeld, a: &mut Vec<Aktion>) {
    let mut neu = s.clone();
    bausteine::abschnitt(ui, f, tr("Betriebsmodus", "Operating mode"));
    {
        use wled_ambilight::config::OperatingMode;
        let modi = vec![
            (OperatingMode::Screen, tr("Bildschirm (Ambilight)", "Screen (Ambilight)").to_string()),
            (OperatingMode::Audio, tr("Audio (Sound Sync)", "Audio (Sound Sync)").to_string()),
            (OperatingMode::Hybrid, tr("Hybrid (experimentell)", "Hybrid (experimental)").to_string()),
        ];
        if let Some(m) = bausteine::auswahl(ui, f, tr("Modus", "Mode"), &s.operating_mode, &modi) {
            neu.operating_mode = m;
        }
        if s.operating_mode.uses_audio() {
            if let Some(t) = bausteine::feld(ui, f, tr("Sound-Sync-Ziel", "Sound Sync target"), &s.audio_sync_target, "239.0.0.1:11988") {
                neu.audio_sync_target = t;
            }
            if let Some(t) = bausteine::feld(ui, f, tr("Audio-Effekt (WLED)", "Audio effect (WLED)"), &s.audio_effect, tr("leer = unverändert", "empty = unchanged")) {
                neu.audio_effect = t;
            }
        }
    }
    bausteine::abschnitt(ui, f, tr("Aufnahme", "Capture"));
    if let Some(an) = bausteine::schalter(ui, f, s.test_image || u.testbild_erzwungen, tr("Testbild statt Bildschirm", "Test picture instead of screen")) {
        neu.test_image = an;
    }
    if u.monitorwahl {
        let monitore: Vec<(usize, String)> = u.monitore.iter().enumerate().map(|(i, m)| (i, m.clone())).collect();
        if let Some(m) = bausteine::auswahl(ui, f, tr("Monitor", "Display"), &s.monitor, &monitore) {
            neu.monitor = m;
        }
    }
    let breiten: Vec<(u32, String)> = std::iter::once((0, tr("nativ", "native").to_string()))
        .chain([160u32, 240, 320, 480, 640].map(|w| (w, format!("{w} px")))).collect();
    if let Some(w) = bausteine::auswahl(ui, f, tr("Auflösung", "Resolution"), &s.capture_width, &breiten) {
        neu.capture_width = w;
    }
    if bausteine::knopf(ui, f, Some(Icon::Bildschirm), tr("Aufnahme neu starten", "Restart capture"), Variante::Normal, true).clicked() {
        a.push(Aktion::AufnahmeNeu);
    }
    bausteine::abschnitt(ui, f, tr("Bedienung", "Handling"));
    if let Some(an) = bausteine::schalter(ui, f, s.snap, tr("Beim Ziehen einrasten", "Snap while dragging")) {
        neu.snap = an;
    }
    bausteine::abschnitt(ui, f, tr("Design", "Design"));
    let sprachen = [("auto".into(), tr("Automatisch", "Automatic").to_string()), ("de".into(), "Deutsch".into()), ("en".into(), "English".into())];
    let sprache = match s.language.as_str() { "de" | "en" => s.language.clone(), _ => "auto".into() };
    if let Some(l) = bausteine::auswahl(ui, f, tr("Sprache", "Language"), &sprache, &sprachen) {
        neu.language = l;
    }
    let themen: Vec<(Thema, String)> = Thema::ALLE.iter().map(|t| (*t, t.anzeige().to_string())).collect();
    if let Some(t) = bausteine::umschalter(ui, f, &Thema::aus_name(&s.theme), &themen) {
        neu.theme = t.name().to_string();
    }
    if neu != *s {
        a.push(Aktion::Einstellungen(Box::new(neu)));
    }
}

fn prozent(w: f32) -> String { format!("{w:.0} %") }

fn zonen(ui: &mut Ui, f: &Farben, o: &Oberflaeche, a: &mut Vec<Aktion>) {
    // Full zone editor – keep behaviour from upstream (selection, reorder, fields).
    ui.label(bausteine::text(f, tr("Die Reihenfolge dieser Liste ist die Reihenfolge auf dem Streifen.", "The order of this list is the order on the strip."), Stufe::Leise));
    let starts = o.config.zone_starts();
    let anzahl = o.config.zones.len();
    for (i, z) in o.config.zones.iter().enumerate() {
        let an = i == o.aktiv;
        ui.horizontal(|ui| {
            bausteine::farbpunkt(ui, f, o.telemetrie.zone_colors.get(i).copied().unwrap_or([60, 60, 60]));
            if ui.selectable_label(an, &z.name).clicked() {
                a.push(Aktion::ZoneWaehlen(i));
            }
            ui.label(bausteine::text(f, logik::led_text(starts.get(i).copied().unwrap_or(0), z.count), Stufe::Zahl));
            if bausteine::icon_knopf(ui, f, Icon::Muell, &format!("{} {}", z.name, tr("entfernen", "remove")), true).clicked() {
                a.push(Aktion::ZoneEntfernen(i));
            }
            if bausteine::icon_knopf(ui, f, Icon::Runter, "down", i + 1 < anzahl).clicked() {
                a.push(Aktion::ZoneRuecken(i, 1));
            }
            if bausteine::icon_knopf(ui, f, Icon::Hoch, "up", i > 0).clicked() {
                a.push(Aktion::ZoneRuecken(i, -1));
            }
        });
    }
    if bausteine::knopf(ui, f, Some(Icon::Plus), tr("Zone", "Zone"), Variante::Normal, !o.config.devices.is_empty()).clicked() {
        a.push(Aktion::ZoneNeu);
    }
    let Some(z) = o.config.zones.get(o.aktiv) else { return; };
    let i = o.aktiv;
    let mut neu = z.clone();
    if let Some(t) = bausteine::feld(ui, f, tr("Name", "Name"), &z.name, "") { neu.name = t; }
    let geraete: Vec<(String, String)> = o.config.devices.iter().map(|d| (d.id.clone(), d.name.clone())).collect();
    if let Some(d) = bausteine::auswahl(ui, f, tr("Gerät", "Device"), &z.device, &geraete) { neu.device = d; }
    if let Some(n) = bausteine::zahl(ui, f, tr("Anzahl LEDs", "LED count"), z.count as u32, 1..=4096) { neu.count = n as u16; }
    if let Some(an) = bausteine::schalter(ui, f, z.enabled, tr("Aktiv", "Active")) { neu.enabled = an; }
    if let Some(an) = bausteine::schalter(ui, f, z.vertical, tr("Senkrecht", "Vertical")) { neu.vertical = an; }
    if let Some(an) = bausteine::schalter(ui, f, z.reverse, tr("Richtung umkehren", "Reverse direction")) { neu.reverse = an; }
    if neu != *z { a.push(Aktion::Zone(i, neu)); }
}

fn bild(ui: &mut Ui, f: &Farben, s: &Settings, a: &mut Vec<Aktion>) {
    let mut neu = s.clone();
    if let Some(w) = bausteine::regler(ui, f, tr("Helligkeit", "Brightness"), (s.brightness * 100.0).round(), 0.0..=200.0, 1.0, prozent) { neu.brightness = w / 100.0; }
    if let Some(w) = bausteine::regler(ui, f, tr("Sättigung", "Saturation"), (s.saturation * 100.0).round(), 0.0..=200.0, 1.0, prozent) { neu.saturation = w / 100.0; }
    if let Some(w) = bausteine::regler(ui, f, "Gamma", s.gamma, 0.5..=3.0, 0.05, |w| format!("{w:.2}")) { neu.gamma = w; }
    if let Some(w) = bausteine::regler(ui, f, tr("Zeitliche Glättung", "Temporal smoothing"), s.smoothing_ms, 0.0..=600.0, 10.0, |w| format!("{w:.0} ms")) { neu.smoothing_ms = w; }
    if let Some(w) = bausteine::regler(ui, f, tr("Räumliche Glättung", "Spatial smoothing"), (s.spatial * 100.0).round(), 0.0..=100.0, 1.0, prozent) { neu.spatial = w / 100.0; }
    if let Some(w) = bausteine::regler(ui, f, tr("Bildrate", "Frame rate"), s.target_fps as f32, 10.0..=120.0, 5.0, |w| format!("{w:.0} fps")) { neu.target_fps = w as u32; }
    if neu != *s { a.push(Aktion::Einstellungen(Box::new(neu))); }
    if bausteine::knopf(ui, f, Some(Icon::Neu), tr("Auf Standard zurücksetzen", "Reset to defaults"), Variante::Normal, true).clicked() {
        a.push(Aktion::BildZuruecksetzen);
    }
}
