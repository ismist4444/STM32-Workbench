use eframe::egui;

const W: f32 = 460.0;
const H: f32 = 390.0;
const PITCH: f32 = 18.0;
const PAD_LEN: f32 = 18.0;
const PAD_W: f32 = 8.8;

#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy)]
enum HAlign {
    Left,
    Center,
    Right,
}

struct PinGeom {
    index: usize,
    side: Side,
    pad: egui::Rect,
    label_pos: egui::Pos2,
    label_rect: egui::Rect,
    leader: [egui::Pos2; 2],
}

fn draw_text_fitted(
    painter: &egui::Painter,
    text: &str,
    anchor: egui::Pos2,
    align: HAlign,
    family: egui::FontFamily,
    max_width: f32,
    preferred_size: f32,
    min_size: f32,
    color: egui::Color32,
    underline: Option<egui::Color32>,
) {
    let mut galley = painter.layout_no_wrap(
        text.to_owned(),
        egui::FontId::new(preferred_size, family.clone()),
        color,
    );
    let mut size = galley.size();

    if size.x > max_width && size.x > 0.0 {
        let new_size = (preferred_size * max_width / size.x).max(min_size);
        galley = painter.layout_no_wrap(
            text.to_owned(),
            egui::FontId::new(new_size, family),
            color,
        );
        size = galley.size();
    }

    let top_left = match align {
        HAlign::Left => egui::pos2(anchor.x, anchor.y - size.y * 0.5),
        HAlign::Center => egui::pos2(anchor.x - size.x * 0.5, anchor.y - size.y * 0.5),
        HAlign::Right => egui::pos2(anchor.x - size.x, anchor.y - size.y * 0.5),
    };

    painter.galley(top_left, galley, color);

    if let Some(uc) = underline {
        let y = anchor.y + size.y * 0.5 + 0.8;
        painter.line_segment(
            [
                egui::pos2(top_left.x, y),
                egui::pos2(top_left.x + size.x, y),
            ],
            egui::Stroke::new(1.0_f32, uc),
        );
    }
}

pub fn package(
    ui: &mut egui::Ui,
    chip: &str,
    selected: &mut usize,
    modes: &[u8; 48],
) -> bool {
    let (_, rect) = ui.allocate_space(egui::vec2(W, H));
    let center = rect.center();

    let body = egui::Rect::from_center_size(center, egui::vec2(224.0, 224.0));

    let bg = crate::theme::palette().canvas;
    let border = crate::theme::palette().border;
    let body_fill = crate::theme::palette().panel_alt;
    let body_edge = crate::theme::palette().border;
    let inner_edge = crate::theme::palette().border_soft;

    let chip_text = crate::theme::palette().text;
    let lq_text = crate::theme::palette().muted;

    let pad_fill = crate::theme::palette().surface;
    let pad_stroke = crate::theme::palette().border;
    let pad_num = crate::theme::palette().muted;
    let text_col = crate::theme::palette().text;

    let green_fill = crate::theme::palette().green;
    let green_stroke = crate::theme::palette().green;
    let green_text = crate::theme::palette().green;
    let green_num = crate::theme::palette().canvas;

    let locked_fill = crate::theme::palette().panel_alt;
    let locked_stroke = crate::theme::palette().border;
    let locked_num = crate::theme::palette().muted;
    let locked_text = crate::theme::palette().muted;

    let locked_green_fill = crate::theme::palette().surface;
    let locked_green_stroke = crate::theme::palette().border;
    let locked_green_num = crate::theme::palette().muted;
    let locked_green_text = crate::theme::palette().muted;

    let teal = crate::theme::palette().accent;
    let teal_text = crate::theme::palette().accent_light;
    let teal_glow = crate::theme::tint(crate::theme::palette().accent, 36);

    let mut geoms: Vec<PinGeom> = Vec::with_capacity(48);

    for i in 0..12usize {
        let fi = i as f32;

        let cy_left = body.top() + 13.0 + fi * PITCH;
        geoms.push(PinGeom {
            index: i,
            side: Side::Left,
            pad: egui::Rect::from_center_size(
                egui::pos2(body.left() - PAD_LEN * 0.5, cy_left),
                egui::vec2(PAD_LEN, PAD_W),
            ),
            label_pos: egui::pos2(body.left() - 26.0, cy_left),
            label_rect: egui::Rect::from_min_max(
                egui::pos2(body.left() - 100.0, cy_left - 6.0),
                egui::pos2(body.left() - 24.0, cy_left + 6.0),
            ),
            leader: [
                egui::pos2(body.left() - PAD_LEN, cy_left),
                egui::pos2(body.left() - 24.0, cy_left),
            ],
        });

        let cx_bottom = body.left() + 13.0 + fi * PITCH;
        let by = if i % 2 == 0 {
            body.bottom() + 36.0
        } else {
            body.bottom() + 54.0
        };
        geoms.push(PinGeom {
            index: 12 + i,
            side: Side::Bottom,
            pad: egui::Rect::from_center_size(
                egui::pos2(cx_bottom, body.bottom() + PAD_LEN * 0.5),
                egui::vec2(PAD_W, PAD_LEN),
            ),
            label_pos: egui::pos2(cx_bottom, by),
            label_rect: egui::Rect::from_center_size(
                egui::pos2(cx_bottom, by),
                egui::vec2(35.0, 15.0),
            ),
            leader: [
                egui::pos2(cx_bottom, body.bottom() + PAD_LEN),
                egui::pos2(cx_bottom, by - 6.0),
            ],
        });

        let cy_right = body.bottom() - 13.0 - fi * PITCH;
        geoms.push(PinGeom {
            index: 24 + i,
            side: Side::Right,
            pad: egui::Rect::from_center_size(
                egui::pos2(body.right() + PAD_LEN * 0.5, cy_right),
                egui::vec2(PAD_LEN, PAD_W),
            ),
            label_pos: egui::pos2(body.right() + 26.0, cy_right),
            label_rect: egui::Rect::from_min_max(
                egui::pos2(body.right() + 24.0, cy_right - 6.0),
                egui::pos2(body.right() + 100.0, cy_right + 6.0),
            ),
            leader: [
                egui::pos2(body.right() + PAD_LEN, cy_right),
                egui::pos2(body.right() + 24.0, cy_right),
            ],
        });

        let cx_top = body.right() - 13.0 - fi * PITCH;
        let ty = if i % 2 == 0 {
            body.top() - 36.0
        } else {
            body.top() - 54.0
        };
        geoms.push(PinGeom {
            index: 36 + i,
            side: Side::Top,
            pad: egui::Rect::from_center_size(
                egui::pos2(cx_top, body.top() - PAD_LEN * 0.5),
                egui::vec2(PAD_W, PAD_LEN),
            ),
            label_pos: egui::pos2(cx_top, ty),
            label_rect: egui::Rect::from_center_size(
                egui::pos2(cx_top, ty),
                egui::vec2(35.0, 15.0),
            ),
            leader: [
                egui::pos2(cx_top, body.top() - PAD_LEN),
                egui::pos2(cx_top, ty + 6.0),
            ],
        });
    }

    let mut clicked: Option<usize> = None;
    let mut any_hover = false;

    for g in &geoms {
        let pad_resp = ui.interact(
            g.pad.expand(2.0),
            ui.id().with(("lqfp_pad", g.index)),
            egui::Sense::click(),
        );
        let label_resp = ui.interact(
            g.label_rect,
            ui.id().with(("lqfp_label", g.index)),
            egui::Sense::click(),
        );

        if pad_resp.clicked() || label_resp.clicked() {
            clicked = Some(g.index);
        }
        if pad_resp.hovered() || label_resp.hovered() {
            any_hover = true;
        }

        let name = crate::pins::NAMES[g.index];
        let tip = format!("Pin {}  |  {}", g.index + 1, name);

        let _ = pad_resp.on_hover_ui(|ui| {
            ui.label(egui::RichText::new(tip.as_str()).strong());
        });
        let _ = label_resp.on_hover_ui(|ui| {
            ui.label(egui::RichText::new(tip.as_str()).strong());
        });
    }

    if let Some(i) = clicked {
        *selected = i;
    }
    if any_hover {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, egui::CornerRadius::same(16), bg);
    painter.circle_filled(
        center,
        154.0,
        egui::Color32::from_rgba_unmultiplied(3, 14, 13, 18),
    );
    painter.circle_filled(
        center,
        113.0,
        egui::Color32::from_rgba_unmultiplied(2, 9, 8, 12),
    );
    painter.rect_stroke(
        rect.shrink(0.5),
        egui::CornerRadius::same(16),
        egui::Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );

    painter.rect_filled(
        body.expand(6.0),
        egui::CornerRadius::same(20),
        egui::Color32::from_rgba_unmultiplied(0, 0, 0, 85),
    );
    painter.rect_filled(body, egui::CornerRadius::same(16), body_fill);
    painter.rect_stroke(
        body,
        egui::CornerRadius::same(16),
        egui::Stroke::new(1.2_f32, body_edge),
        egui::StrokeKind::Inside,
    );
    painter.rect_stroke(
        body.shrink(5.0),
        egui::CornerRadius::same(12),
        egui::Stroke::new(1.0_f32, inner_edge),
        egui::StrokeKind::Inside,
    );
    painter.line_segment(
        [
            egui::pos2(body.left() + 20.0, body.top() + 2.0),
            egui::pos2(body.right() - 20.0, body.top() + 2.0),
        ],
        egui::Stroke::new(
            1.0_f32,
            egui::Color32::from_rgba_unmultiplied(180, 220, 230, 18),
        ),
    );

    draw_text_fitted(
        &painter,
        chip,
        egui::pos2(center.x, center.y - 13.0),
        HAlign::Center,
        egui::FontFamily::Proportional,
        124.0,
        18.0,
        7.0,
        chip_text,
        None,
    );

    painter.line_segment(
        [
            egui::pos2(center.x - 20.0, center.y + 3.5),
            egui::pos2(center.x + 20.0, center.y + 3.5),
        ],
        egui::Stroke::new(1.0_f32, crate::theme::palette().border),
    );

    draw_text_fitted(
        &painter,
        "LQFP48",
        egui::pos2(center.x, center.y + 16.0),
        HAlign::Center,
        egui::FontFamily::Monospace,
        100.0,
        11.5,
        8.0,
        lq_text,
        None,
    );

    let dot = egui::pos2(body.left() + 17.0, body.top() + 17.0);
    painter.circle_filled(
        dot,
        7.0,
        egui::Color32::from_rgba_unmultiplied(255, 181, 86, 30),
    );
    painter.circle_filled(dot, 3.6, crate::theme::palette().amber);
    painter.circle_filled(
        egui::pos2(dot.x - 1.0, dot.y - 1.0),
        1.2,
        egui::Color32::from_rgba_unmultiplied(255, 247, 224, 220),
    );

    for g in &geoms {
        let idx = g.index;
        let name = crate::pins::NAMES[idx];
        let is_selected = *selected == idx;
        let locked = crate::pins::locked(idx);
        let configured = modes[idx] != 0;

        let fill = if locked {
            if configured {
                locked_green_fill
            } else {
                locked_fill
            }
        } else if configured {
            green_fill
        } else {
            pad_fill
        };

        let stroke_col = if locked {
            if configured {
                locked_green_stroke
            } else {
                locked_stroke
            }
        } else if configured {
            green_stroke
        } else {
            pad_stroke
        };

        let num_col = if locked {
            if configured {
                locked_green_num
            } else {
                locked_num
            }
        } else if configured {
            green_num
        } else if is_selected {
            crate::theme::palette().text
        } else {
            pad_num
        };

        let label_col = if is_selected {
            teal_text
        } else if locked {
            if configured {
                locked_green_text
            } else {
                locked_text
            }
        } else if configured {
            green_text
        } else {
            text_col
        };

        let trace_col = if is_selected {
            crate::theme::tint(crate::theme::palette().accent, 160)
        } else if locked {
            if configured {
                crate::theme::palette().surface_active
            } else {
                crate::theme::palette().surface
            }
        } else if configured {
            egui::Color32::from_rgba_unmultiplied(74, 176, 133, 130)
        } else {
            crate::theme::palette().border
        };

        painter.line_segment(g.leader, egui::Stroke::new(1.0_f32, trace_col));

        if is_selected {
            painter.rect_filled(g.pad.expand(2.0), egui::CornerRadius::same(5), teal_glow);
        }

        painter.rect_filled(g.pad, egui::CornerRadius::same(2), fill);
        painter.rect_stroke(
            g.pad,
            egui::CornerRadius::same(2),
            egui::Stroke::new(1.0_f32, stroke_col),
            egui::StrokeKind::Inside,
        );

        if is_selected {
            painter.rect_stroke(
                g.pad.expand(0.8),
                egui::CornerRadius::same(3),
                egui::Stroke::new(1.8_f32, teal),
                egui::StrokeKind::Inside,
            );
        }

        draw_text_fitted(
            &painter,
            &(idx + 1).to_string(),
            g.pad.center(),
            HAlign::Center,
            egui::FontFamily::Monospace,
            10.0,
            8.0,
            4.2,
            num_col,
            None,
        );

        match g.side {
            Side::Left => draw_text_fitted(
                &painter,
                name,
                g.label_pos,
                HAlign::Right,
                egui::FontFamily::Monospace,
                74.0,
                13.0,
                4.0,
                label_col,
                if is_selected { Some(teal) } else { None },
            ),
            Side::Right => draw_text_fitted(
                &painter,
                name,
                g.label_pos,
                HAlign::Left,
                egui::FontFamily::Monospace,
                74.0,
                13.0,
                4.0,
                label_col,
                if is_selected { Some(teal) } else { None },
            ),
            Side::Top | Side::Bottom => draw_text_fitted(
                &painter,
                name,
                g.label_pos,
                HAlign::Center,
                egui::FontFamily::Monospace,
                34.0,
                12.0,
                3.5,
                label_col,
                if is_selected { Some(teal) } else { None },
            ),
        }
    }

    clicked.is_some()
}
