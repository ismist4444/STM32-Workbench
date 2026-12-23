use eframe::egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2,
};

pub fn picker(ui: &mut Ui, current: usize, rows: &[(&str, [Color32; 6])]) -> Option<usize> {
    let mut clicked = None;
    let v = ui.visuals().clone();
    ui.scope(|ui| {
        ui.set_width(248.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        for (i, (name, c)) in rows.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(248.0, 40.0), Sense::click());
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            let p = ui.painter_at(rect);
            let r = CornerRadius::same(6);
            if i == current {
                p.rect_filled(rect, r, v.selection.bg_fill.gamma_multiply(0.30));
            }
            if resp.hovered() {
                p.rect_filled(rect, r, v.widgets.hovered.weak_bg_fill);
                p.rect_stroke(rect, r, v.widgets.hovered.bg_stroke, StrokeKind::Inside);
            }
            let t = Rect::from_min_size(
                Pos2::new(rect.left() + 8.0, rect.center().y - 12.0),
                Vec2::new(36.0, 24.0),
            );
            p.rect_filled(t, CornerRadius::same(3), c[0]);
            p.rect_filled(
                Rect::from_min_max(
                    t.left_top() + Vec2::new(3.0, 3.0),
                    t.left_bottom() + Vec2::new(10.0, -3.0),
                ),
                CornerRadius::same(1),
                c[1],
            );
            let x = t.left() + 13.0;
            let bar = |y: f32, w: f32, col: Color32| {
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(x, t.top() + y), Vec2::new(w, 2.0)),
                    CornerRadius::same(1),
                    col,
                );
            };
            bar(4.0, 9.0, c[3]);
            bar(9.0, 16.0, c[4]);
            bar(13.0, 20.0, c[2]);
            bar(17.0, 12.0, c[5]);
            p.text(
                Pos2::new(t.right() + 8.0, rect.center().y),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(13.0),
                v.text_color(),
            );
            if i == current {
                let k = Pos2::new(rect.right() - 18.0, rect.center().y);
                p.add(Shape::line(
                    vec![
                        k + Vec2::new(-5.0, 0.5),
                        k + Vec2::new(-1.5, 4.0),
                        k + Vec2::new(5.0, -3.5),
                    ],
                    Stroke::new(1.8_f32, v.selection.stroke.color),
                ));
            }
            if resp.clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}
