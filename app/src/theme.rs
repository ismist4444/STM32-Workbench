//! Visual language for the STM32 Workbench: palette, typography and small custom-painted widgets.
//!
//! Design references (ideas only, no code copied):
//! - GitHub Dark / Tokyo Night colour hierarchy for dense developer tools
//! - shadcn/ui inspired layered surfaces, hairline borders and quiet accents
//! - VS Code / Zed style explorer, tab bar and status bar information hierarchy

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Margin, Painter, Pos2, Rect,
    Response, Sense, Stroke, StrokeKind, Ui,
};
use std::path::PathBuf;

// ── Palette ──────────────────────────────────────────────────────────────────
pub use crate::appearance::current as palette;

pub fn tint(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Hairline stroke helper (keeps float literals typed as `f32`).
pub fn stroke(width: f32, color: Color32) -> Stroke {
    Stroke::new(width, color)
}

// ── ST brand mark ────────────────────────────────────────────────────────────
pub fn app_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-v2/st-workbench-icon-128.png"))
        .expect("invalid embedded Workbench icon")
}

pub fn logo_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let icon = app_icon();
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize], &icon.rgba);
    ctx.load_texture("workbench-icon", image, egui::TextureOptions::LINEAR)
}

pub fn paint_logo(p: &Painter, rect: Rect, tex: &egui::TextureHandle) {
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    p.image(tex.id(), rect, uv, Color32::WHITE);
}

// ── Fonts & theme installation ───────────────────────────────────────────────
pub fn install_fonts(ctx: &egui::Context) {
    let mut dirs: Vec<PathBuf> = vec![PathBuf::from("C:/Windows/Fonts")];
    if let Some(w) = std::env::var_os("WINDIR") {
        dirs.insert(0, PathBuf::from(w).join("Fonts"));
    }
    let load = |names: &[&str]| -> Option<Vec<u8>> {
        for d in &dirs {
            for n in names {
                if let Ok(bytes) = std::fs::read(d.join(n)) {
                    return Some(bytes);
                }
            }
        }
        None
    };

    let mut fonts = egui::FontDefinitions::default();
    if let Some(bytes) = load(&["segoeui.ttf", "segoeuib.ttf"]) {
        fonts
            .font_data
            .insert("ui".to_owned(), egui::FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "ui".to_owned());
    }
    if let Some(bytes) = load(&["CascadiaMono.ttf", "CascadiaCode.ttf", "consola.ttf"]) {
        fonts
            .font_data
            .insert("mono".to_owned(), egui::FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "mono".to_owned());
    }
    let yahei=["msyh.ttc","msyh.ttf","Deng.ttf","simhei.ttf","simsun.ttc"];
    let deng=["Deng.ttf","msyh.ttc","msyh.ttf","simhei.ttf","simsun.ttc"];
    let prefer_deng=crate::reading::prefs(ctx).deng;
    if let Some(bytes) = load(if prefer_deng{&deng}else{&yahei}) {
        fonts
            .font_data
            .insert("cjk".to_owned(), egui::FontData::from_owned(bytes).into());
        let mut fallback=(*fonts.font_data["cjk"]).clone();
        fallback.tweak.y_offset_factor=if prefer_deng{-0.075}else{-0.07};
        fonts.font_data.insert("code_cjk".into(),fallback.into());
        fonts.families.entry(FontFamily::Monospace).or_default().push("code_cjk".into());
        for f in [egui::FontFamily::Proportional] {
            fonts.families.entry(f).or_default().push("cjk".to_owned());
        }
    }
    if let Some(bytes) = load(&["segoeuib.ttf"]) {
        fonts
            .font_data
            .insert("ui_bold".to_owned(), egui::FontData::from_owned(bytes).into());
        let mut family = vec!["ui_bold".to_owned()];
        if let Some(bytes) = load(if prefer_deng{&["Dengb.ttf","msyhbd.ttc"]}else{&["msyhbd.ttc","msyhbd.ttf"]}) {
            fonts
                .font_data
                .insert("cjk_bold".to_owned(), egui::FontData::from_owned(bytes).into());
            family.push("cjk_bold".to_owned());
        } else if fonts.font_data.contains_key("cjk") {
            family.push("cjk".to_owned());
        }
        fonts
            .families
            .insert(egui::FontFamily::Name("bold".into()), family);
    }
    let mut hack=egui::FontDefinitions::default().families[&FontFamily::Monospace].clone();
    if fonts.font_data.contains_key("cjk"){ hack.push("code_cjk".into()); }
    fonts.families.insert(FontFamily::Name("Hack".into()),hack);
    ctx.set_fonts(fonts);
}

/// Semi-bold family for wordmarks and headings (falls back to regular when missing).
pub fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn install_theme(ctx: &egui::Context) {
    let mut v = if palette().light {egui::Visuals::light()} else {egui::Visuals::dark()};
    v.panel_fill = palette().panel;
    v.window_fill = palette().panel_alt;
    v.window_stroke = stroke(1.0, palette().border);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.extreme_bg_color = palette().canvas;
    v.faint_bg_color = palette().panel_alt;
    v.code_bg_color = palette().canvas;
    v.hyperlink_color = palette().accent;
    v.warn_fg_color = palette().amber;
    v.error_fg_color = palette().error;
    v.override_text_color = None;
    v.indent_has_left_vline = false;
    v.collapsing_header_frame = false;
    v.striped = false;
    v.button_frame = true;
    v.selection.bg_fill = crate::theme::tint(crate::theme::palette().accent, 70);
    v.selection.stroke = stroke(1.0, palette().accent_light);
    let mut cursor = v.text_cursor;
    cursor.stroke = stroke(1.5, palette().accent_light);
    v.text_cursor = cursor;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = palette().panel;
    w.noninteractive.weak_bg_fill = palette().panel;
    w.noninteractive.bg_stroke = stroke(1.0, palette().border);
    w.noninteractive.fg_stroke = stroke(1.0, palette().text_dim);
    w.noninteractive.corner_radius = CornerRadius::same(6);
    w.noninteractive.expansion = 0.0;

    w.inactive.bg_fill = palette().surface;
    w.inactive.weak_bg_fill = palette().surface;
    w.inactive.bg_stroke = stroke(1.0, palette().border);
    w.inactive.fg_stroke = stroke(1.0, palette().text);
    w.inactive.corner_radius = CornerRadius::same(6);
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = palette().surface_hover;
    w.hovered.weak_bg_fill = palette().surface_hover;
    w.hovered.bg_stroke = stroke(1.0, palette().muted);
    w.hovered.fg_stroke = stroke(1.0, palette().text);
    w.hovered.corner_radius = CornerRadius::same(6);
    w.hovered.expansion = 0.0;

    w.active.bg_fill = palette().accent_dim;
    w.active.weak_bg_fill = palette().accent_dim;
    w.active.bg_stroke = stroke(1.0, palette().accent);
    w.active.fg_stroke = stroke(1.0, palette().accent_text);
    w.active.corner_radius = CornerRadius::same(6);
    w.active.expansion = 0.0;

    w.open.bg_fill = palette().surface;
    w.open.weak_bg_fill = palette().surface;
    w.open.bg_stroke = stroke(1.0, palette().border);
    w.open.fg_stroke = stroke(1.0, palette().text);
    w.open.corner_radius = CornerRadius::same(6);
    w.open.expansion = 0.0;

    ctx.set_theme(if palette().light {egui::Theme::Light}else{egui::Theme::Dark});
    ctx.set_visuals(v);

    let mut s = (*ctx.style()).clone();
    s.spacing.item_spacing = egui::vec2(8.0, 6.0);
    s.spacing.button_padding = egui::vec2(10.0, 5.0);
    s.text_styles
        .insert(egui::TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    s.text_styles
        .insert(egui::TextStyle::Button, FontId::new(13.5, FontFamily::Proportional));
    s.text_styles
        .insert(egui::TextStyle::Small, FontId::new(12.5, FontFamily::Proportional));
    s.text_styles
        .insert(egui::TextStyle::Monospace, FontId::new(13.5, FontFamily::Monospace));
    s.text_styles
        .insert(egui::TextStyle::Heading, FontId::new(18.0, FontFamily::Proportional));

    let mut scroll = egui::style::ScrollStyle::thin();
    scroll.floating = true;
    scroll.foreground_color = true;
    scroll.bar_width = 9.0;
    scroll.floating_width = 6.0;
    scroll.floating_allocated_width = 0.0;
    scroll.bar_inner_margin = 2.0;
    scroll.dormant_handle_opacity = 0.34;
    scroll.active_handle_opacity = 0.5;
    scroll.interact_handle_opacity = 0.85;
    scroll.dormant_background_opacity = 0.0;
    scroll.active_background_opacity = 0.0;
    scroll.interact_background_opacity = 0.0;
    s.spacing.scroll = scroll;
    ctx.set_style(s);
}

// ── File badges ──────────────────────────────────────────────────────────────
pub fn ext_of(path: &std::path::Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub fn file_badge(ext: &str) -> (&'static str, Color32) {
    match ext.to_ascii_lowercase().as_str() {
        "c" => ("C", palette().blue),
        "h" => ("H", palette().purple),
        "s" => ("S", palette().orange),
        "ld" => ("LD", palette().amber),
        "ps1" => ("PS", palette().teal_text),
        "md" => ("MD", palette().muted),
        "" => ("•", palette().muted),
        _ => ("•", palette().muted),
    }
}

pub fn paint_file_badge(p: &Painter, rect: Rect, ext: &str) {
    let (label, color) = file_badge(ext);
    p.rect_filled(rect, CornerRadius::same(3), tint(color, 32));
    let size = if label.len() > 1 {
        rect.width() * 0.44
    } else {
        rect.width() * 0.56
    };
    p.text(
        rect.center() + egui::vec2(0.0, 0.2),
        Align2::CENTER_CENTER,
        label,
        FontId::new(size.max(7.0), FontFamily::Proportional),
        color,
    );
}

pub fn paint_folder(p: &Painter, center: Pos2, open: bool) {
    let color = if open { palette().folder_open } else { palette().folder_closed };
    let body = Rect::from_min_size(egui::pos2(center.x - 7.0, center.y - 3.2), egui::vec2(14.0, 10.0));
    p.rect_filled(body, CornerRadius::same(2), color);
    let tab = Rect::from_min_size(egui::pos2(center.x - 7.0, center.y - 5.6), egui::vec2(6.4, 4.4));
    p.rect_filled(tab, CornerRadius::same(1), color);
}

pub fn paint_chevron(p: &Painter, center: Pos2, open: bool, color: Color32) {
    let st = stroke(1.5, color);
    let s = 3.1;
    if open {
        p.line_segment(
            [center + egui::vec2(-s, -s * 0.45), center + egui::vec2(0.0, s * 0.55)],
            st,
        );
        p.line_segment(
            [center + egui::vec2(0.0, s * 0.55), center + egui::vec2(s, -s * 0.45)],
            st,
        );
    } else {
        p.line_segment(
            [center + egui::vec2(-s * 0.45, -s), center + egui::vec2(s * 0.55, 0.0)],
            st,
        );
        p.line_segment(
            [center + egui::vec2(s * 0.55, 0.0), center + egui::vec2(-s * 0.45, s)],
            st,
        );
    }
}

pub fn paint_close(p: &Painter, center: Pos2, half: f32, color: Color32) {
    let st = stroke(1.5, color);
    p.line_segment(
        [
            center + egui::vec2(-half, -half),
            center + egui::vec2(half, half),
        ],
        st,
    );
    p.line_segment(
        [
            center + egui::vec2(half, -half),
            center + egui::vec2(-half, half),
        ],
        st,
    );
}

pub fn paint_search(p: &Painter, center: Pos2, color: Color32) {
    p.circle_stroke(
        center + egui::vec2(-1.5, -1.5),
        4.0,
        stroke(1.4, color),
    );
    p.line_segment(
        [
            center + egui::vec2(1.6, 1.6),
            center + egui::vec2(5.0, 5.0),
        ],
        stroke(1.5, color),
    );
}

pub fn paint_terminal(p: &Painter, rect: Rect, color: Color32) {
    p.rect_stroke(
        rect,
        CornerRadius::same(3),
        stroke(1.3, color),
        StrokeKind::Inside,
    );
    let c = rect.center();
    let st = stroke(1.3, color);
    p.line_segment([c + egui::vec2(-3.4, -2.8), c + egui::vec2(-0.9, 0.0)], st);
    p.line_segment([c + egui::vec2(-0.9, 0.0), c + egui::vec2(-3.4, 2.8)], st);
    p.line_segment([c + egui::vec2(0.6, 2.8), c + egui::vec2(3.4, 2.8)], st);
}

pub fn paint_exclaim(p: &Painter, center: Pos2, radius: f32, color: Color32) {
    p.circle_filled(center, radius, tint(color, 46));
    p.text(
        center + egui::vec2(0.0, 0.3),
        Align2::CENTER_CENTER,
        "!",
        FontId::new(radius * 1.35, FontFamily::Proportional),
        color,
    );
}

// ── Custom-painted controls ──────────────────────────────────────────────────
#[derive(Clone, Copy)]
pub enum BtnKind {
    Primary,
    Secondary,
}

#[derive(Clone, Copy)]
pub enum Icon {
    Save,
    Play,
}

fn paint_action_icon(p: &Painter, icon: Icon, c: Pos2, color: Color32) {
    match icon {
        Icon::Save => {
            let r = Rect::from_center_size(c, egui::vec2(11.0, 11.0));
            p.rect_stroke(
                r,
                CornerRadius::same(2),
                stroke(1.4, color),
                StrokeKind::Inside,
            );
            p.rect_filled(
                Rect::from_min_size(egui::pos2(c.x - 2.6, c.y - 5.5), egui::vec2(5.2, 3.2)),
                CornerRadius::same(1),
                color,
            );
            p.rect_filled(
                Rect::from_min_size(egui::pos2(c.x - 3.1, c.y + 1.0), egui::vec2(6.2, 4.5)),
                CornerRadius::same(1),
                color,
            );
        }
        Icon::Play => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(c.x - 2.6, c.y - 4.4),
                    egui::pos2(c.x + 4.2, c.y),
                    egui::pos2(c.x - 2.6, c.y + 4.4),
                ],
                color,
                egui::epaint::PathStroke::NONE,
            ));
        }
    }
}

/// Self-painted toolbar button: optional icon, label and keyboard-shortcut pill.
pub fn action_button(
    ui: &mut Ui,
    kind: BtnKind,
    icon: Option<Icon>,
    label: &str,
    kbd: &str,
    enabled: bool,
) -> Response {
    let font = FontId::new(13.0, FontFamily::Proportional);
    let kbd_font = FontId::new(10.5, FontFamily::Monospace);
    let label_g = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), Color32::PLACEHOLDER);
    let kbd_g = if kbd.is_empty() {
        None
    } else {
        Some(
            ui.painter()
                .layout_no_wrap(kbd.to_owned(), kbd_font, Color32::PLACEHOLDER),
        )
    };

    let pad = 11.0;
    let icon_w = if icon.is_some() { 16.0 } else { 0.0 };
    let icon_gap = if icon.is_some() { 7.0 } else { 0.0 };
    let kbd_w = kbd_g.as_ref().map(|g| g.size().x + 12.0).unwrap_or(0.0);
    let kbd_gap = if kbd_g.is_some() { 9.0 } else { 0.0 };
    let w = pad + icon_w + icon_gap + label_g.size().x + kbd_gap + kbd_w + pad;
    let h = 28.0;

    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();

    let (bg, border, fg) = match kind {
        BtnKind::Primary => {
            let bg = if !enabled {
                palette().surface_active
            } else if pressed {
                palette().accent_dim
            } else if hovered {
                palette().accent_light
            } else {
                palette().accent
            };
            let border = if enabled { palette().accent } else { palette().border };
            let fg = if enabled { palette().accent_text } else { palette().subtle };
            (bg, border, fg)
        }
        BtnKind::Secondary => {
            let bg = if pressed {
                palette().surface_active
            } else if hovered {
                palette().surface_hover
            } else {
                palette().surface
            };
            let border = if hovered {
                palette().muted
            } else {
                palette().border
            };
            (bg, border, palette().text)
        }
    };

    let p = ui.painter_at(rect);
    p.rect(
        rect,
        CornerRadius::same(6),
        bg,
        stroke(1.0, border),
        StrokeKind::Inside,
    );

    let mut x = rect.left() + pad;
    if let Some(ic) = icon {
        paint_action_icon(&p, ic, egui::pos2(x + 8.0, rect.center().y), fg);
        x += icon_w + icon_gap;
    }
    p.galley(
        egui::pos2(x, rect.center().y - label_g.size().y * 0.5),
        label_g,
        fg,
    );

    if let Some(kg) = kbd_g {
        let kw = kg.size().x + 12.0;
        let kx = rect.right() - pad - kw;
        let kr = Rect::from_min_size(
            egui::pos2(kx, rect.center().y - 8.5),
            egui::vec2(kw, 17.0),
        );
        let kbg = if !enabled {
            Color32::TRANSPARENT
        } else {
            match kind {
                BtnKind::Primary => tint(palette().accent_text, 30),
                BtnKind::Secondary => crate::theme::tint(crate::theme::palette().text, 14),
            }
        };
        let kfg = if !enabled {
            palette().subtle
        } else {
            match kind {
                BtnKind::Primary => tint(palette().accent_text, 200),
                BtnKind::Secondary => palette().muted,
            }
        };
        p.rect_filled(kr, CornerRadius::same(4), kbg);
        p.galley(
            egui::pos2(
                kr.center().x - kg.size().x * 0.5,
                kr.center().y - kg.size().y * 0.5,
            ),
            kg,
            kfg,
        );
    }

    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Rounded status chip with a coloured dot: `● 3 unsaved`, `● Clean`.
pub fn status_pill(ui: &mut Ui, text: &str, color: Color32) {
    let font = FontId::new(11.0, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, color);
    let w = 17.0 + galley.size().x + 9.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 21.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(10), tint(color, 26));
    p.circle_filled(egui::pos2(rect.left() + 11.0, rect.center().y), 2.6, color);
    p.galley(
        egui::pos2(rect.left() + 17.0, rect.center().y - galley.size().y * 0.5),
        galley,
        color,
    );
}

/// Small quiet text button (used for "Clear" in the activity log header).
pub fn ghost_button(ui: &mut Ui, label: &str, size: f32) -> Response {
    let font = FontId::new(size, FontFamily::Proportional);
    let g = ui.painter().layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(g.size().x + 16.0, 22.0), Sense::click());
    let hov = resp.hovered();
    let p = ui.painter_at(rect);
    if hov {
        p.rect_filled(rect, CornerRadius::same(5), palette().surface);
    }
    p.galley(
        egui::pos2(
            rect.center().x - g.size().x * 0.5,
            rect.center().y - g.size().y * 0.5,
        ),
        g,
        if hov { palette().text } else { palette().muted },
    );
    if hov {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Small coloured dot followed by single-line text; sizes itself tightly.
pub fn dot_text(ui: &mut Ui, dot: Color32, text: &str, text_color: Color32, size: f32) {
    let font = FontId::new(size, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, text_color);
    let w = 11.0 + galley.size().x;
    let h = galley.size().y;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
    let p = ui.painter_at(rect);
    p.circle_filled(egui::pos2(rect.left() + 3.0, rect.center().y), 3.0, dot);
    p.galley(
        egui::pos2(rect.left() + 11.0, rect.center().y - galley.size().y * 0.5),
        galley,
        text_color,
    );
}

/// Vertical hairline with breathing room, for the toolbar.
pub fn v_sep(ui: &mut Ui, gap: f32) {
    ui.add_space(gap);
    let (r, _) = ui.allocate_exact_size(egui::vec2(1.0, 16.0), Sense::hover());
    ui.painter_at(r).rect_filled(r, CornerRadius::ZERO, palette().border);
    ui.add_space(gap);
}

/// Muted middot separator for the status bar.
pub fn dot_sep(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 14.0), Sense::hover());
    ui.painter_at(r).circle_filled(r.center(), 1.6, palette().subtle);
}

/// Framed explorer search field wrapper look (used with a borderless TextEdit inside).
pub fn field_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(palette().surface)
        .stroke(stroke(1.0, palette().border_soft))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 4))
}

/// Segmented control with equal-width pill tabs (used for 工程 / 文件 / 函数).
/// Returns the newly clicked index, if any.
pub fn segmented(ui: &mut Ui, id_salt: &str, labels: &[&str], selected: usize) -> Option<usize> {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 32.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(
        rect,
        CornerRadius::same(8),
        palette().canvas,
        stroke(1.0, palette().border_soft),
        StrokeKind::Inside,
    );
    let inner = rect.shrink(3.0);
    let gap = 2.0;
    let n = labels.len().max(1) as f32;
    let w = ((inner.width() - gap * (n - 1.0)) / n).floor().max(1.0);
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let r = Rect::from_min_size(
            egui::pos2(inner.left() + i as f32 * (w + gap), inner.top()),
            egui::vec2(w, inner.height()),
        );
        let resp = ui.interact(r, ui.id().with((id_salt, i)), Sense::click());
        let on = i == selected;
        if on {
            p.rect_filled(r, CornerRadius::same(6), tint(palette().accent, 36));
        } else if resp.hovered() {
            p.rect_filled(r, CornerRadius::same(6), crate::theme::tint(crate::theme::palette().text, 9));
        }
        let col = if on {
            palette().accent_light
        } else if resp.hovered() {
            palette().text_dim
        } else {
            palette().muted
        };
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            *label,
            FontId::new(12.5, FontFamily::Proportional),
            col,
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// Compact pill toggle for panel tabs and output filters (radius 6 = tab, 12 = chip).
pub fn pill_toggle(ui: &mut Ui, label: &str, selected: bool, radius: u8, text_size: f32) -> Response {
    let font = FontId::new(text_size, FontFamily::Proportional);
    let g = ui.painter().layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let w = g.size().x + 20.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), Sense::click());
    let hov = resp.hovered();
    let p = ui.painter_at(rect);
    if selected {
        p.rect_filled(rect, CornerRadius::same(radius), tint(palette().accent, 36));
    } else if hov {
        p.rect_filled(
            rect,
            CornerRadius::same(radius),
            crate::theme::tint(crate::theme::palette().text, 10),
        );
    }
    let col = if selected {
        palette().accent_light
    } else if hov {
        palette().text
    } else {
        palette().muted
    };
    p.galley(
        egui::pos2(
            rect.center().x - g.size().x * 0.5,
            rect.center().y - g.size().y * 0.5,
        ),
        g,
        col,
    );
    if hov {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}
