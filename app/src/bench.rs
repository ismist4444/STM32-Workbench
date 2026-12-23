use eframe::egui::{self, Align2, Color32, FontId, Stroke, Vec2};

/// 虚拟 LED 回放条：解析记录中的 EDGE 事件并按时间回放。
pub fn playback(
    ui: &mut egui::Ui, log: &str, ms: u32, pin: &mut String,
    low: &mut bool, t: &mut f32, play: &mut bool,
) {
    let mut evs: Vec<(u32, String, bool)> = Vec::new();
    for ln in log.lines() {
        let mut it = ln.split_whitespace();
        if it.next() != Some("EDGE") { continue; }
        let (Some(tm), Some(p), Some(lv)) = (it.next(), it.next(), it.next()) else { continue; };
        if let (Ok(tm), Ok(lv)) = (tm.parse::<u32>(), lv.parse::<i32>()) {
            evs.push((tm, p.to_string(), lv != 0));
        }
    }
    evs.sort_by_key(|e| e.0);
    let mut pins: Vec<String> = Vec::new();
    for (_, p, _) in &evs {
        if !pins.iter().any(|x| x == p) { pins.push(p.clone()); }
    }
    if !pins.is_empty() && !pins.contains(&*pin) { *pin = pins.iter().find(|p|*p=="PC13").unwrap_or(&pins[0]).clone(); }
    let dur = ms as f32;
    let active = dur > 0.0 && !evs.is_empty();
    if !active { *play = false;pin.clear(); }
    if *play {
        *t += ui.input(|i| i.stable_dt) * 1000.0;
        if *t >= dur { *t %= dur; }
        ui.ctx().request_repaint();
    }
    *t = (*t).clamp(0.0, dur);
    ui.horizontal(|ui| {
        let (led, _) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
        let sel = if pin.is_empty() { "—" } else { pin.as_str() };
        egui::ComboBox::from_id_salt("bench_pin").width(62.0).selected_text(sel).show_ui(ui, |ui| {
            for p in &pins { ui.selectable_value(pin, p.clone(), p.as_str()); }
        });
        ui.checkbox(low, "低有效");
        if ui.add_enabled(active, egui::Button::new(if *play { "暂停" } else { "播放" })).clicked() {
            *play = !*play;
        }
        if dur > 0.0 {
            ui.add(egui::Slider::new(t, 0.0..=dur).show_value(false));
        }
        ui.monospace(format!("{:.0}/{} ms", *t, ms));
        *t = (*t).clamp(0.0, dur);
        let tt = *t;
        let mut lvl: Option<bool> = None;
        for (et, p, l) in &evs {
            if *et as f32 <= tt && p.as_str() == pin.as_str() { lvl = Some(*l); }
        }
        let on = lvl.map(|v| if *low { !v } else { v });
        let p = ui.painter();
        let c = led.center();
        match on {
            Some(true) => {
                for (r, a) in [(13.0, 36u8), (10.0, 72), (8.0, 130)] {
                    p.circle_filled(c, r, Color32::from_rgba_unmultiplied(0, 230, 200, a));
                }
                p.circle_filled(c, 6.0, Color32::from_rgb(40, 255, 220));
                p.circle_filled(c, 2.5, Color32::from_rgb(220, 255, 250));
            }
            Some(false) => {
                p.circle_filled(c, 7.0, Color32::from_rgb(16, 52, 54));
                p.circle_stroke(c, 7.0, Stroke::new(1.0_f32, Color32::from_rgb(0, 120, 112)));
            }
            None => {
                p.circle_filled(c, 7.0, Color32::from_rgb(38, 42, 46));
                p.circle_stroke(c, 7.0, Stroke::new(1.0_f32, Color32::from_gray(90)));
                p.text(c, Align2::CENTER_CENTER, "?", FontId::proportional(12.0), Color32::from_gray(170));
            }
        }
    });
}
