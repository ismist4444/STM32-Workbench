use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke};

struct Pin {
    name: String,
    events: Vec<(u32, u8)>,
}

pub fn timeline(ui: &mut egui::Ui, lines: &str, duration: u32) {
    let avail = ui.available_width();
    let width = if avail.is_finite() {
        avail.clamp(1.0, 700.0)
    } else {
        700.0
    };

    let mut pins: Vec<Pin> = Vec::new();

    for line in lines.lines() {
        let mut parts = line.split_whitespace();
        let Some(tag) = parts.next() else {
            continue;
        };
        if tag != "EDGE" {
            continue;
        }

        let Some(time_tok) = parts.next() else {
            continue;
        };
        let Ok(time) = time_tok.parse::<u32>() else {
            continue;
        };

        let Some(pin_name) = parts.next() else {
            continue;
        };
        let Some(level_tok) = parts.next() else {
            continue;
        };
        let level = match level_tok {
            "0" => 0u8,
            "1" => 1u8,
            _ => continue,
        };

        if let Some(idx) = pins.iter().position(|p| p.name.as_str() == pin_name) {
            pins[idx].events.push((time, level));
        } else if pins.len() < 8 {
            pins.push(Pin {
                name: pin_name.to_owned(),
                events: vec![(time, level)],
            });
        }
    }

    for pin in &mut pins {
        pin.events.sort_by_key(|(t, _)| *t);

        let mut merged: Vec<(u32, u8)> = Vec::with_capacity(pin.events.len());
        for (t, lvl) in pin.events.drain(..) {
            if let Some(last) = merged.last_mut() {
                if last.0 == t {
                    last.1 = lvl;
                    continue;
                }
            }
            merged.push((t, lvl));
        }
        pin.events = merged;
    }

    if pins.is_empty() {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 86.0), Sense::hover());
        let painter = ui.painter();

        painter.rect_filled(rect, CornerRadius::same(8), crate::theme::palette().panel);

        let title_size = if width < 260.0 { 13.0 } else { 15.0 };
        let sub_size = if width < 300.0 { 9.5 } else { 10.5 };

        painter.text(
            rect.center() - egui::vec2(0.0, 9.0),
            Align2::CENTER_CENTER,
            "暂无波形数据",
            FontId::proportional(title_size),
            crate::theme::palette().text,
        );
        painter.text(
            rect.center() + egui::vec2(0.0, 10.0),
            Align2::CENTER_CENTER,
            "当前时间范围内未记录 GPIO 电平变化",
            FontId::monospace(sub_size),
            crate::theme::palette().muted,
        );
        return;
    }

    let rows = pins.len().min(8);
    let pad = 12.0;
    let row_h = if rows<=2 {64.0} else {38.0};
    let header_h = 38.0;
    let footer_h = 31.0;
    let height = header_h + rows as f32 * row_h + footer_h;

    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let hover_pos = if response.hovered() {
        ui.ctx().pointer_hover_pos()
    } else {
        None
    };
    let painter = ui.painter();

    painter.rect_filled(rect, CornerRadius::same(8), crate::theme::palette().panel);

    let span = duration.max(1);

    let max_chars = pins
        .iter()
        .take(rows)
        .map(|p| p.name.chars().count())
        .max()
        .unwrap_or(4);
    let label_cap = ((width - pad * 2.0) * 0.30).max(32.0).min(88.0);
    let label_w = (max_chars as f32 * 6.9 + 10.0)
        .clamp(44.0, 88.0)
        .min(label_cap);

    let label_right = rect.left() + pad + label_w;
    let plot_left = label_right + 10.0;
    let plot_right = (rect.right() - pad).max(plot_left + 1.0);
    let plot_w = (plot_right - plot_left).max(1.0);
    let rows_top = rect.top() + header_h;
    let rows_bottom = rows_top + rows as f32 * row_h;

    let header_y = rect.top() + 18.0;
    painter.circle_filled(
        egui::pos2(rect.left() + pad + 3.0, header_y),
        2.6,
        crate::theme::palette().accent,
    );
    painter.text(
        egui::pos2(rect.left() + pad + 12.0, header_y),
        Align2::LEFT_CENTER,
        "GPIO 逻辑波形",
        FontId::proportional(13.0),
        crate::theme::palette().text_dim,
    );
    painter.text(
        egui::pos2(rect.right() - pad, header_y),
        Align2::RIGHT_CENTER,
        format!("{} ms · {} CH", span, rows),
        FontId::proportional(13.0),
        crate::theme::palette().muted,
    );
    painter.line_segment(
        [
            egui::pos2(rect.left() + pad, rows_top - 5.0),
            egui::pos2(rect.right() - pad, rows_top - 5.0),
        ],
        Stroke::new(0.5_f32, crate::theme::palette().border),
    );

    let plot_bg = Rect::from_min_max(
        egui::pos2(plot_left, rows_top),
        egui::pos2(plot_right, rows_bottom),
    );
    painter.rect_filled(plot_bg, CornerRadius::same(3), crate::theme::palette().canvas);

    let mut hover_info: Option<(f32, u32, usize, Option<u8>)> = None;
    let mut hover_row: Option<usize> = None;

    if let Some(pos) = hover_pos {
        if plot_left <= pos.x
            && pos.x <= plot_right
            && rows_top <= pos.y
            && pos.y < rows_bottom
        {
            let t_f = ((pos.x - plot_left) / plot_w * span as f32)
                .clamp(0.0, span as f32);
            let t_floor = (t_f.floor() as u32).min(span);
            let row = ((pos.y - rows_top) / row_h).floor() as usize;
            if row < rows {
                let lvl = level_at(&pins[row].events, t_floor);
                hover_info = Some((t_f, t_floor, row, lvl));
                hover_row = Some(row);
            }
        }
    }

    for i in 0..rows {
        let y0 = rows_top + i as f32 * row_h;
        let y1 = y0 + row_h;
        let row_rect = Rect::from_min_max(
            egui::pos2(plot_left, y0),
            egui::pos2(plot_right, y1),
        );

        if i % 2 == 1 {
            painter.rect_filled(
                row_rect,
                CornerRadius::same(0),
                crate::theme::tint(crate::theme::palette().text, 4),
            );
        }
        if hover_row == Some(i) {
            painter.rect_filled(
                row_rect,
                CornerRadius::same(0),
                crate::theme::tint(crate::theme::palette().accent, 16),
            );
        }

        painter.line_segment(
            [
                egui::pos2(plot_left, y1),
                egui::pos2(plot_right, y1),
            ],
            Stroke::new(0.6_f32, crate::theme::palette().border_soft),
        );
    }

    let step = nice_step(span);
    let mut grid_ticks = Vec::new();
    let mut t = 0u32;
    loop {
        grid_ticks.push(t);
        match t.checked_add(step) {
            Some(next) if next <= span => t = next,
            _ => break,
        }
    }
    if grid_ticks.last().copied().unwrap_or(0) != span {
        grid_ticks.push(span);
    }

    let grid_color = crate::theme::palette().border;
    let axis_color = crate::theme::palette().surface_active;

    for &gt in &grid_ticks {
        let x = x_pos(gt, plot_left, plot_w, span);
        painter.line_segment(
            [
                egui::pos2(x, rows_top),
                egui::pos2(x, rows_bottom),
            ],
            Stroke::new(0.65_f32, grid_color),
        );
        painter.line_segment(
            [
                egui::pos2(x, rows_bottom),
                egui::pos2(x, rows_bottom + 3.0),
            ],
            Stroke::new(0.8_f32, axis_color),
        );
    }

    painter.line_segment(
        [
            egui::pos2(plot_left, rows_bottom),
            egui::pos2(plot_right, rows_bottom),
        ],
        Stroke::new(0.8_f32, axis_color),
    );

    let min_gap = 44.0;
    let mut filtered_ticks: Vec<u32> = Vec::new();

    for &lt in &grid_ticks {
        if let Some(&prev) = filtered_ticks.last() {
            let gap = (lt - prev) as f32 / span as f32 * plot_w;
            if gap < min_gap {
                if lt == span {
                    while let Some(&prev2) = filtered_ticks.last() {
                        let gap2 = (lt - prev2) as f32 / span as f32 * plot_w;
                        if gap2 < min_gap {
                            filtered_ticks.pop();
                        } else {
                            break;
                        }
                    }
                } else {
                    continue;
                }
            }
        }
        filtered_ticks.push(lt);
    }

    let axis_text = crate::theme::palette().text_dim;

    for &lt in &filtered_ticks {
        let is_end = lt == span;
        let txt = if is_end {
            format!("{} ms", lt)
        } else {
            lt.to_string()
        };

        let (x, align) = if lt == 0 {
            (plot_left, Align2::LEFT_TOP)
        } else if is_end {
            (plot_right, Align2::RIGHT_TOP)
        } else {
            (x_pos(lt, plot_left, plot_w, span), Align2::CENTER_TOP)
        };

        painter.text(
            egui::pos2(x, rows_bottom + 6.0),
            align,
            txt,
            FontId::monospace(12.0),
            axis_text,
        );
    }

    let teal = crate::theme::palette().accent;
    let unknown = crate::theme::palette().muted;
    let max_label_chars = ((label_w - 6.0) / 6.7).floor().max(1.0) as usize;

    for (i, pin) in pins.iter().take(rows).enumerate() {
        let row_center = rows_top + (i as f32 + 0.5) * row_h;

        let label_color = if hover_row == Some(i) {
            crate::theme::palette().accent_light
        } else {
            crate::theme::palette().text
        };

        painter.text(
            egui::pos2(label_right, row_center),
            Align2::RIGHT_CENTER,
            elide(&pin.name, max_label_chars),
            FontId::monospace(13.0),
            label_color,
        );

        let amp = (row_h * 0.22).clamp(7.0, 15.0);
        let y_high = row_center - amp;
        let y_low = row_center + amp;
        let y_mid = row_center;
        let y_for = |lvl: u8| if lvl == 1 { y_high } else { y_low };

        let vis_count = pin.events.partition_point(|(et, _)| *et <= span);
        let vis = &pin.events[..vis_count];

        if vis.is_empty() {
            draw_unknown_dashed(painter, plot_left, plot_right, y_mid, unknown);
        } else {
            let first = vis[0];
            let x0 = x_pos(first.0, plot_left, plot_w, span);

            if x0 > plot_left + 0.5 {
                draw_unknown_dashed(painter, plot_left, x0, y_mid, unknown);
            }

            trace_line(
                painter,
                egui::pos2(x0, y_mid),
                egui::pos2(x0, y_for(first.1)),
                crate::theme::tint(crate::theme::palette().accent, 170),
                22,
            );

            let mut cur_lvl = first.1;
            let mut seg_x = x0;

            for &(et, lvl) in &vis[1..] {
                let ex = x_pos(et, plot_left, plot_w, span);

                trace_line(
                    painter,
                    egui::pos2(seg_x, y_for(cur_lvl)),
                    egui::pos2(ex, y_for(cur_lvl)),
                    teal,
                    30,
                );

                if lvl != cur_lvl {
                    trace_line(
                        painter,
                        egui::pos2(ex, y_for(cur_lvl)),
                        egui::pos2(ex, y_for(lvl)),
                        teal,
                        30,
                    );
                }

                cur_lvl = lvl;
                seg_x = ex;
            }

            trace_line(
                painter,
                egui::pos2(seg_x, y_for(cur_lvl)),
                egui::pos2(plot_right, y_for(cur_lvl)),
                teal,
                30,
            );
        }
    }

    if let Some((t_f, t_floor, row, lvl)) = hover_info {
        if let Some(pos) = hover_pos {
            let cx = pos.x.clamp(plot_left, plot_right);

            painter.line_segment(
                [
                    egui::pos2(cx, rows_top),
                    egui::pos2(cx, rows_bottom),
                ],
                Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(226, 232, 240, 55),
                ),
            );

            let row_center = rows_top + (row as f32 + 0.5) * row_h;
            let amp = (row_h * 0.22).clamp(7.0, 15.0);
            let y = match lvl {
                Some(1) => row_center - amp,
                Some(0) => row_center + amp,
                _ => row_center,
            };

            painter.circle_filled(
                egui::pos2(cx, y),
                4.8,
                crate::theme::tint(crate::theme::palette().accent, 60),
            );
            painter.circle_filled(
                egui::pos2(cx, y),
                2.2,
                if lvl.is_some() { teal } else { unknown },
            );
        }

        let pin_name = pins[row].name.clone();
        let t_txt = fmt_time(t_f, t_floor, span);

        response.on_hover_ui(move |ui| {
            ui.set_min_width(148.0);
            ui.label(egui::RichText::new(pin_name).monospace().strong());
            ui.label(egui::RichText::new(format!("时间  {}", t_txt)).monospace());
            match lvl {
                Some(1) => {
                    ui.label(egui::RichText::new("电平  1 (高)").monospace());
                }
                Some(0) => {
                    ui.label(egui::RichText::new("电平  0 (低)").monospace());
                }
                _ => {
                    ui.label(egui::RichText::new("电平  未知").monospace());
                }
            }
        });
    }
}

fn nice_step(span: u32) -> u32 {
    let dur = span.max(1) as f64;
    let raw = (dur / 5.0).max(1.0);
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;

    let mult = if norm <= 1.0 {
        1.0
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 5.0 {
        5.0
    } else {
        10.0
    };

    ((mult * mag).round() as u32).max(1)
}

fn x_pos(t: u32, left: f32, width: f32, span: u32) -> f32 {
    left + (t as f32 / span as f32) * width
}

fn level_at(events: &[(u32, u8)], t: u32) -> Option<u8> {
    let idx = events.partition_point(|(et, _)| *et <= t);
    if idx == 0 {
        None
    } else {
        Some(events[idx - 1].1)
    }
}

fn draw_unknown_dashed(
    painter: &egui::Painter,
    x0: f32,
    x1: f32,
    y: f32,
    color: Color32,
) {
    if x1 <= x0 + 0.5 {
        return;
    }

    let stroke = Stroke::new(1.1_f32, color);
    let mut x = x0;
    while x < x1 {
        let xe = (x + 4.0).min(x1);
        painter.line_segment([Pos2::new(x, y), Pos2::new(xe, y)], stroke);
        x += 7.0;
    }
}

fn trace_line(
    painter: &egui::Painter,
    a: Pos2,
    b: Pos2,
    core_color: Color32,
    glow_alpha: u8,
) {
    if (a.x - b.x).abs() < 0.05 && (a.y - b.y).abs() < 0.05 {
        return;
    }

    painter.line_segment(
        [a, b],
        Stroke::new(
            3.4_f32,
            crate::theme::tint(crate::theme::palette().accent, glow_alpha),
        ),
    );
    painter.line_segment([a, b], Stroke::new(1.4_f32, core_color));
}

fn elide(s: &str, max_chars: usize) -> String {
    let max_chars = max_chars.max(1);
    let count = s.chars().count();
    if count <= max_chars {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn fmt_time(t_f: f32, t_floor: u32, span: u32) -> String {
    if span <= 10 {
        format!("{:.2} ms", t_f)
    } else if span <= 100 {
        format!("{:.1} ms", t_f)
    } else {
        format!("{} ms", t_floor)
    }
}
