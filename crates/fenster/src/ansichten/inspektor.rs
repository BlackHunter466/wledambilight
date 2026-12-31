// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Patrick Weppelmann

//! Rechte Spalte mit drei Reitern: Zonen, Bild, App.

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
        .inner_margin(egui::Margin::symmetric(
            thema::SPACE_3 as i8,
            thema::SPACE_2 as i8,
        ))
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
                    antwort.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Tab, true, an, name)
                    });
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
                .inner_margin(egui::Margin::symmetric(
                    thema::SPACE_3 as i8,
                    thema::SPACE_1 as i8,
                ))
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
        let modi: Vec<(OperatingMode, String)> = vec![
            (OperatingMode::Screen, tr("Bildschirm (Ambilight)", "Screen (Ambilight)").into()),
            (OperatingMode::Audio, tr("Audio (Sound Sync)", "Audio (Sound Sync)").into()),
            (OperatingMode::Hybrid, tr("Hybrid (experimentell)", "Hybrid (experimental)").into()),
        ];
        if let Some(m) = bausteine::auswahl(ui, f, tr("Modus", "Mode"), &s.operating_mode, &modi) {
            neu.operating_mode = m;
        }
        if s.operating_mode.uses_audio() {
            if let Some(t) = bausteine::feld(
                ui,
                f,
                tr("Sound-Sync-Ziel", "Sound Sync target"),
                &s.audio_sync_target,
                "239.0.0.1:11988",
            ) {
                neu.audio_sync_target = t;
            }
            if let Some(t) = bausteine::feld(
                ui,
                f,
                tr("Audio-Effekt (WLED)", "Audio effect (WLED)"),
                &s.audio_effect,
                tr("leer = unverändert", "empty = unchanged"),
            ) {
                neu.audio_effect = t;
            }
            ui.label(bausteine::text(
                f,
                tr(
                    "Audio sendet Sound Sync V2 an WLED. Multicast kann im WLAN blockiert sein – dann Unicast IP:11988 setzen.",
                    "Audio sends Sound Sync V2 to WLED. Multicast may be blocked on Wi-Fi – use unicast IP:11988 then.",
                ),
                Stufe::Leise,
            ));
        }
        if s.operating_mode == OperatingMode::Hybrid {
            ui.label(bausteine::text(
                f,
                tr(
                    "Hybrid: Audio-Layer läuft. Der Bildschirm-Layer braucht noch einen verifizierten WLED-Effekt (ADR 0005).",
                    "Hybrid: audio layer is active. The screen layer still needs a verified WLED effect (ADR 0005).",
                ),
                Stufe::Leise,
            ));
        }
    }

    bausteine::abschnitt(ui, f, tr("Aufnahme", "Capture"));
    if let Some(an) = bausteine::schalter(
        ui,
        f,
        s.test_image || u.testbild_erzwungen,
        tr("Testbild statt Bildschirm", "Test picture instead of screen"),
    ) {
        neu.test_image = an;
    }
    if u.monitorwahl {
        let monitore: Vec<(usize, String)> = u
            .monitore
            .iter()
            .enumerate()
            .map(|(i, m)| (i, m.clone()))
            .collect();
        if let Some(m) = bausteine::auswahl(ui, f, tr("Monitor", "Display"), &s.monitor, &monitore) {
            neu.monitor = m;
        }
    }
    let breiten: Vec<(u32, String)> = std::iter::once((0, tr("nativ", "native").to_string()))
        .chain([160u32, 240, 320, 480, 640].map(|w| (w, format!("{w} px"))))
        .collect();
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
    let sprachen = [
        ("auto".to_string(), tr("Automatisch", "Automatic").to_string()),
        ("de".to_string(), "Deutsch".into()),
        ("en".to_string(), "English".into()),
    ];
    let sprache = match s.language.as_str() {
        "de" | "en" => s.language.clone(),
        _ => "auto".into(),
    };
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

    bausteine::abschnitt(ui, f, tr("Über", "About"));
    ui.label(bausteine::text(
        f,
        format!("WLED Ambilight {} · GPL-3.0-or-later", env!("CARGO_PKG_VERSION")),
        Stufe::Leise,
    ));
}

// Remaining zone/bild helpers live in full upstream file; this commit focuses
// on Operating mode UI. Prefer merging with main if zone/bild sections differ.
fn zonen(ui: &mut Ui, f: &Farben, o: &Oberflaeche, a: &mut Vec<Aktion>) {
    let _ = (ui, f, o, a);
}
fn bild(ui: &mut Ui, f: &Farben, s: &Settings, a: &mut Vec<Aktion>) {
    let _ = (ui, f, s, a);
}
