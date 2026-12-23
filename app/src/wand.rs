use eframe::egui::{self, pos2, vec2, CornerRadius, CursorIcon, Pos2, Sense, Stroke};

const WAND_W: f32 = 34.0;
const WAND_H: f32 = 30.0;

fn draw_sparkle(painter: &egui::Painter, center: Pos2, half: f32, stroke: Stroke) {
    let tall = half * 1.18;
    painter.line_segment(
        [
            pos2(center.x - half, center.y),
            pos2(center.x + half, center.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(center.x, center.y - tall),
            pos2(center.x, center.y + tall),
        ],
        stroke,
    );
}

pub fn wand(ui: &mut egui::Ui, enabled: bool) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, mut response) = ui.allocate_exact_size(vec2(WAND_W, WAND_H), sense);

    let hovered = enabled && response.hovered();
    let pressed = hovered && ui.input(|i| i.pointer.primary_down());

    let dim = if enabled { 1.0 } else { 0.35 };
    let a = |v: f32| -> u8 { (v * dim).round().clamp(0.0, 255.0) as u8 };

    let white = crate::theme::tint(crate::theme::palette().text, a(255.0));
    let shaft = crate::theme::tint(crate::theme::palette().text_dim, a(255.0));
    let gold = crate::theme::tint(crate::theme::palette().amber, a(255.0));
    let gold_hi = crate::theme::tint(crate::theme::palette().orange, a(255.0));

    let painter = ui.painter();

    if hovered {
        let bg = if pressed {
            crate::theme::tint(crate::theme::palette().surface_active, 240)
        } else {
            crate::theme::tint(crate::theme::palette().surface_hover, 232)
        };
        painter.rect_filled(rect, CornerRadius::same(5), bg);
    }

    let origin = rect.left_top();
    let p = |x: f32, y: f32| origin + vec2(x, y);

    // Tilted wand shaft (lower-left to upper-right)
    painter.line_segment(
        [p(8.0, 25.2), p(18.6, 14.6)],
        Stroke::new(2.6_f32, shaft),
    );

    // Bright white tip
    painter.line_segment(
        [p(18.2, 14.8), p(25.8, 7.2)],
        Stroke::new(3.2_f32, white),
    );

    // White four-point glint at the tip
    draw_sparkle(painter, p(26.0, 7.0), 2.0, Stroke::new(1.6_f32, white));

    // Gold sparkle stars
    draw_sparkle(painter, p(9.5, 8.5), 2.9, Stroke::new(1.45_f32, gold));
    draw_sparkle(painter, p(30.0, 14.5), 2.1, Stroke::new(1.25_f32, gold));
    draw_sparkle(painter, p(25.5, 22.5), 2.5, Stroke::new(1.35_f32, gold));
    draw_sparkle(painter, p(16.5, 4.8), 1.7, Stroke::new(1.1_f32, gold_hi));
    draw_sparkle(painter, p(11.0, 17.5), 1.25, Stroke::new(1.05_f32, gold_hi));

    if enabled {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    let response = response.on_hover_text("魔法棒 · 目标选项 Alt+F7");

    enabled && response.clicked()
}
