use eframe::egui::{self, Color32, Label, RichText};

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineEnding {
    None,
    Lf,
    CrLf,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CodeLine<'a> {
    text: &'a str,
    ending: LineEnding,
}

fn split_code_lines(s: &str) -> Vec<CodeLine<'_>> {
    let mut lines = Vec::new();
    let bytes = s.as_bytes();
    let mut start = 0usize;

    for (i, b) in bytes.iter().copied().enumerate() {
        if b == b'\n' {
            let mut text_end = i;
            let ending = if text_end > start && bytes[text_end - 1] == b'\r' {
                text_end -= 1;
                LineEnding::CrLf
            } else {
                LineEnding::Lf
            };

            lines.push(CodeLine {
                text: &s[start..text_end],
                ending,
            });
            start = i + 1;
        }
    }

    if start < s.len() {
        lines.push(CodeLine {
            text: &s[start..],
            ending: LineEnding::None,
        });
    }

    lines
}

fn line_text(line: &CodeLine<'_>, sign: char) -> String {
    let mut out = String::with_capacity(line.text.len() + 16);
    out.push(sign);
    out.push(' ');

    if line.text.is_empty() {
        out.push_str("（空行）");
    } else {
        out.push_str(line.text);
    }

    match line.ending {
        LineEnding::None => {}
        LineEnding::Lf => out.push_str(" ↵"),
        LineEnding::CrLf => out.push_str(" ↵（CRLF）"),
    }

    out
}

fn render_row(ui: &mut egui::Ui, text: String, bg: Color32, fg: Color32) {
    egui::Frame::new().fill(bg).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.add(
            Label::new(RichText::new(text).monospace().color(fg))
                .wrap(),
        );
    });
}

fn render_folded(ui: &mut egui::Ui, text: String) {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(128, 128, 128, 24))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(
                Label::new(RichText::new(text).color(Color32::from_gray(150)))
                    .wrap(),
            );
        });
}

pub fn preview(ui: &mut eframe::egui::Ui, before: &str, after: &str) {
    let before_lines = split_code_lines(before);
    let after_lines = split_code_lines(after);

    ui.label(RichText::new("代码差异预览").strong());

    if before_lines == after_lines {
        if before_lines.is_empty() {
            ui.label(RichText::new("修改前与修改后均为空").color(Color32::from_gray(150)));
        } else {
            ui.label(RichText::new("修改前与修改后一致").color(Color32::from_gray(150)));
            render_folded(
                ui,
                format!("全部 {} 行相同（已折叠）", before_lines.len()),
            );
        }
        return;
    }

    let min_len = before_lines.len().min(after_lines.len());

    let mut prefix = 0usize;
    while prefix < min_len && before_lines[prefix] == after_lines[prefix] {
        prefix += 1;
    }

    let mut suffix = 0usize;
    while suffix + prefix < min_len
        && before_lines[before_lines.len() - 1 - suffix]
            == after_lines[after_lines.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let removed = &before_lines[prefix..before_lines.len() - suffix];
    let added = &after_lines[prefix..after_lines.len() - suffix];

    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!("删除 {} 行", removed.len()))
                .color(crate::theme::palette().error),
        );
        ui.label(
            RichText::new(format!("新增 {} 行", added.len()))
                .color(crate::theme::palette().green),
        );
    });

    if prefix > 0 {
        render_folded(ui, format!("前面 {} 行相同（已折叠）", prefix));
    }

    let removed_bg = Color32::from_rgba_unmultiplied(180, 50, 50, 36);
    let removed_fg = crate::theme::palette().error;
    let added_bg = Color32::from_rgba_unmultiplied(50, 160, 80, 36);
    let added_fg = crate::theme::palette().green;

    for line in removed {
        render_row(ui, line_text(line, '-'), removed_bg, removed_fg);
    }

    for line in added {
        render_row(ui, line_text(line, '+'), added_bg, added_fg);
    }

    if suffix > 0 {
        render_folded(ui, format!("后面 {} 行相同（已折叠）", suffix));
    }
}
