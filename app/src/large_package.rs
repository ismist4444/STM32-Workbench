use eframe::egui::*;

fn col(i: usize, sel: usize, modes: &[u8], en: &[bool]) -> (Color32, Color32, Color32, &'static str) {
    if i == sel {
        (crate::theme::palette().accent, crate::theme::palette().accent_text, crate::theme::palette().accent_light, "已选")
    } else if modes[i]!=0 {
        (crate::theme::palette().green, crate::theme::palette().canvas, crate::theme::palette().green, "已配置")
    } else if !en[i] {
        (crate::theme::palette().surface, crate::theme::palette().muted, crate::theme::palette().border, "保留")
    } else {
        (crate::theme::palette().panel_alt, crate::theme::palette().text_dim, crate::theme::palette().border, "未配置")
    }
}

fn tip(i: usize, pins: &[&str], modes: &[u8], _en: &[bool], st: &str) -> String {
    let side = ["左侧", "下侧", "右侧", "上侧"][(i / (pins.len() / 4).max(1)).min(3)];
    format!("引脚 {} · {}\n{} · {} · {}", i + 1, pins.get(i).copied().unwrap_or(""), side, st, crate::pins::label(crate::pins::logical(pins[i]),modes[i]))
}

pub fn draw(ui: &mut Ui, chip: &str, pins: &[&str], selected: &mut usize, modes: &[u8], enabled: &[bool]) {
    let n = pins.len();
    let m = n / 4;
    if m == 0 { return; }
    let id = ui.id().with(("lqfp_side_state",n));
    let (mut side, last) = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(id, || ((*selected / m).min(3), *selected)));
    if *selected != last {
        *selected = (*selected).min(n - 1);
        side = (*selected / m).min(3);
    }
    Frame::new().fill(crate::theme::palette().canvas).inner_margin(Margin::same(8)).show(ui, |ui| {
        ui.set_width(444.0);
        ui.set_height(374.0);ui.spacing_mut().item_spacing.y=3.;ui.spacing_mut().button_padding=vec2(2.,1.);ui.spacing_mut().interact_size=vec2(32.,21.);
        let avail = ui.available_width();
        let (chip_rect, _) = ui.allocate_exact_size(vec2(avail, 198.0), Sense::hover());
        let body = Rect::from_center_size(chip_rect.center(), vec2(170.0, 170.0));
        let step = body.width() / m as f32;
        let thick = (step * 0.68).clamp(1.8, 6.0);
        let len = 13.0;
        let (l, t, r, b) = (body.left(), body.top(), body.right(), body.bottom());
        let p = ui.painter().clone();
        let uid = ui.id();
        p.rect_filled(body, CornerRadius::same(8), crate::theme::palette().panel_alt);
        p.rect_stroke(body, CornerRadius::same(8), Stroke::new(1.5_f32, crate::theme::palette().border), StrokeKind::Inside);
        p.circle_filled(pos2(l + 11.0, t + 11.0), 3.0, crate::theme::palette().text);
        p.text(body.center(), Align2::CENTER_CENTER, format!("{}\nLQFP{}", chip, n), FontId::proportional(12.5), crate::theme::palette().text);
        for i in 0..n {
            let k = i % m;
            let rect = match i / m {
                0 => {
                    let y = t + (k as f32 + 0.5) * step;
                    Rect::from_min_max(pos2(l - len, y - thick * 0.5), pos2(l - 1.0, y + thick * 0.5))
                }
                1 => {
                    let x = l + (k as f32 + 0.5) * step;
                    Rect::from_min_max(pos2(x - thick * 0.5, b + 1.0), pos2(x + thick * 0.5, b + len))
                }
                2 => {
                    let y = b - (k as f32 + 0.5) * step;
                    Rect::from_min_max(pos2(r + 1.0, y - thick * 0.5), pos2(r + len, y + thick * 0.5))
                }
                _ => {
                    let x = r - (k as f32 + 0.5) * step;
                    Rect::from_min_max(pos2(x - thick * 0.5, t - len), pos2(x + thick * 0.5, t - 1.0))
                }
            };
            let (fill, _, stroke, st) = col(i, *selected, modes, enabled);
            p.rect_filled(rect, CornerRadius::same(1), fill);
            p.rect_stroke(rect, CornerRadius::same(1), Stroke::new(0.8_f32, stroke), StrokeKind::Inside);
            let resp = ui.interact(rect, uid.with(("lqfp_pad", i)), Sense::click());
            if resp.clicked() { *selected = i; side = i / m; }
            resp.on_hover_text(tip(i, pins, modes, enabled, st));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let bw = (ui.available_width() - 12.0) / 4.0;
            for s in 0..4 {
                let active = s == side;
                let fill = if active { crate::theme::palette().accent } else { crate::theme::palette().accent_text };
                let text = RichText::new(format!("{} {}–{}", ["左侧", "下侧", "右侧", "上侧"][s], s * m + 1, (s + 1) * m))
                    .size(12.0).color(if active { crate::theme::palette().surface } else { crate::theme::palette().text_dim });
                let btn = Button::new(text).fill(fill).stroke(Stroke::new(1.0_f32, crate::theme::palette().border)).wrap_mode(TextWrapMode::Truncate);
                let response=ui.add_sized([bw,22.],btn);
                if response.clicked() { side = s; }
            }
        });
        let cw = (ui.available_width() - 18.0) / 6.0;
        Grid::new(uid.with(("lqfp_grid", side, n))).num_columns(6).spacing([3.0, 2.0]).show(ui, |ui| {
            for i in side * m..(side + 1) * m {
                let (fill, text, stroke, st) = col(i, *selected, modes, enabled);
                let label = RichText::new(format!("{} {}", i + 1, pins.get(i).copied().unwrap_or(""))).size(11.5).color(text);
                let btn = Button::new(label).fill(fill).stroke(Stroke::new(1.0_f32, stroke)).wrap_mode(TextWrapMode::Truncate);
                let resp = ui.add_sized([cw, 21.0], btn);
                if resp.clicked() { *selected = i; }
                resp.on_hover_text(tip(i, pins, modes, enabled, st));
                if (i - side * m + 1) % 6 == 0 { ui.end_row(); }
            }
        });
    });
    ui.ctx().data_mut(|d| d.insert_temp(id, (side, *selected)));
}
