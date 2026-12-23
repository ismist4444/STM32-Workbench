use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Sense, Stroke, StrokeKind, Vec2,
};

/// Two-line "Vibe / Coding" button (62×36, 12 pt).
/// Returns `true` when clicked.
pub fn button(ui: &mut egui::Ui, active: bool) -> bool {
    const SIZE: Vec2 = Vec2::new(62.0, 36.0);
    const FONT_SIZE: f32 = 12.0;
    const LINE_GAP: f32 = 15.0;

    let (rect, response) = ui.allocate_exact_size(SIZE, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();

    let accent = crate::theme::palette().accent; // teal
    let inactive = crate::theme::palette().muted; // muted light blue
    let inactive_hover = crate::theme::palette().text_dim;
    let pressed_text = if active {
        accent
    } else {
        crate::theme::palette().text
    };

    let radius = CornerRadius::same(8);
    let painter = ui.painter();

    let (bg, border, text) = if pressed {
        (
            crate::theme::tint(crate::theme::palette().text, 24),
            crate::theme::tint(crate::theme::palette().text, 36),
            pressed_text,
        )
    } else if active {
        if hovered {
            (
                crate::theme::tint(crate::theme::palette().accent, 34),
                crate::theme::tint(crate::theme::palette().accent, 140),
                accent,
            )
        } else {
            (
                crate::theme::tint(crate::theme::palette().accent, 18),
                crate::theme::tint(crate::theme::palette().accent, 70),
                accent,
            )
        }
    } else if hovered {
        (
            crate::theme::tint(crate::theme::palette().text, 12),
            crate::theme::tint(crate::theme::palette().text, 24),
            inactive_hover,
        )
    } else {
        (Color32::TRANSPARENT, Color32::TRANSPARENT, inactive)
    };

    painter.rect_filled(rect, radius, bg);
    if border != Color32::TRANSPARENT {
        painter.rect_stroke(rect, radius, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    }

    let font = FontId::proportional(FONT_SIZE);
    let cx = rect.center().x;
    let cy = rect.center().y;

    painter.text(
        egui::pos2(cx, cy - LINE_GAP * 0.5),
        Align2::CENTER_CENTER,
        "Vibe",
        font.clone(),
        text,
    );
    painter.text(
        egui::pos2(cx, cy + LINE_GAP * 0.5),
        Align2::CENTER_CENTER,
        "Coding",
        font,
        text,
    );

    response
        .on_hover_text("Vibe Coding · 工作区助手")
        .clicked()
}
