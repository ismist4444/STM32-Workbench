use eframe::egui::{self, RichText};
use crate::diagnostics::{parse, Location};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Severity { Error, Warning, Note }

fn severity(line: &str) -> Option<Severity> {
    let s = line.to_ascii_lowercase();
    if s.contains("fatal error:") || s.contains("error:") || s.contains("undefined reference")
        || s.contains("multiple definition") || s.contains("overflowed by")
    { Some(Severity::Error) }
    else if s.contains("warning:") { Some(Severity::Warning) }
    else if s.contains("note:") { Some(Severity::Note) } else { None }
}

fn channel(line: &str) -> u8 {
    if line.starts_with("[下载]") { 2 }
    else if line.starts_with("[调试]") { 3 }
    else if line.starts_with("[build ") || line.starts_with("Build ") || line.starts_with("开始构建") || line.starts_with("[构建]") { 1 }
    else { 0 }
}

pub fn collect(items: &mut Vec<String>, raw: &str, done: bool, success: bool) {
    if done {
        if !success && !items.iter().any(|l| severity(l)==Some(Severity::Error)) {
            items.push(format!("error: {}", raw.lines().next().unwrap_or("构建失败")));
        }
        return;
    }
    let body = raw.split_once("stderr: ").map_or(raw, |(_,s)|s);
    for line in body.lines() {
        if severity(line).is_some() && !line.split_once(" | ").is_some_and(|(n,_)|n.trim().chars().all(|c|c.is_ascii_digit())) {
            items.push(line.to_owned());
        }
    }
}

fn filtered_lines<'a>(logs: &'a [String], cat:u8, q:&str) -> Vec<&'a str> {
    logs.iter().filter(|s| cat == 0 || channel(s) == cat)
        .flat_map(|s| s.lines())
        .filter(|line| q.is_empty() || line.to_lowercase().contains(q)).collect()
}

#[derive(Default)]
pub struct Output {
    pub problems: bool,
    query: String,
    pquery: String,
    sev: u8,
    cat: u8,
}

impl Output {
    pub fn show(&mut self, ctx: &egui::Context, logs: &[String], diagnostics: &[String],status:&str) -> (bool, Option<Location>) {
        let (mut clear, mut target) = (false, None);
        let frame = egui::Frame::new().fill(crate::theme::palette().panel).inner_margin(egui::Margin::same(6));
        egui::TopBottomPanel::bottom("log").resizable(true).default_height(185.0).min_height(80.0).frame(frame).show(ctx, |ui| {
            ui.visuals_mut().dark_mode = true;
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 3.0);
            let (mut e, mut w, mut n) = (0, 0, 0);
            for l in diagnostics.iter().flat_map(|s| s.lines()) {
                match severity(l) { Some(Severity::Error) => e += 1, Some(Severity::Warning) => w += 1, Some(Severity::Note) => n += 1, None => {} }
            }
            ui.horizontal(|ui| {
                let (icon,_) = ui.allocate_exact_size(egui::vec2(16.,14.),egui::Sense::hover());
                crate::theme::paint_terminal(ui.painter(),icon,crate::theme::palette().muted);
                if crate::theme::pill_toggle(ui, "输出", !self.problems, 6, 12.0).clicked() { self.problems = false; }
                if crate::theme::pill_toggle(ui, &format!("问题  {}",e+w+n), self.problems, 6, 12.0).clicked() { self.problems = true; }
                if !status.is_empty(){ui.add(egui::Label::new(egui::RichText::new(status).small().weak()).truncate()).on_hover_text(status);}
            });
            if self.problems {
                ui.horizontal(|ui| {
                    for (i, name, count, col) in [
                        (1u8, "错误", e, crate::theme::palette().error),
                        (2, "警告", w, crate::theme::palette().amber),
                        (3, "提示", n, crate::theme::palette().blue),
                    ] {
                        let txt = RichText::new(format!("{name} {count}")).color(col);
                        if ui.selectable_label(self.sev == i, txt).clicked() { self.sev = if self.sev == i { 0 } else { i }; }
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.pquery).hint_text("搜索问题").desired_width(180.0));
                });
                let (sev, q) = (self.sev, self.pquery.to_lowercase());
                let items: Vec<&str> = diagnostics.iter().flat_map(|s| s.lines()).filter(|l| {
                    let ok = match severity(l) {
                        Some(Severity::Error) => sev == 0 || sev == 1,
                        Some(Severity::Warning) => sev == 0 || sev == 2,
                        Some(Severity::Note) => sev == 0 || sev == 3,
                        None => false,
                    };
                    ok && q.is_empty() || l.to_lowercase().contains(&q)
                }).collect();
                egui::ScrollArea::both().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                    for l in items {
                        let loc = parse(l).filter(|loc| loc.path.extension().is_some_and(|e| e != "o"));
                        let resp = ui.add(egui::Label::new(RichText::new(l).color(crate::log_color(l))).sense(egui::Sense::click()).wrap_mode(egui::TextWrapMode::Extend));
                        if resp.clicked() { if loc.is_some() { target = loc; } }
                    }
                });
            } else {
                let (cat, q) = (self.cat, self.query.to_lowercase());
                let filtered = filtered_lines(logs, cat, &q);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("搜索日志").desired_width(160.0));
                    for (i, name) in [(0u8, "全部日志"), (1, "构建"), (2, "下载"), (3, "调试")] {
                        if crate::theme::pill_toggle(ui, name, self.cat == i, 12, 11.5).clicked() { self.cat = i; }
                    }
                    if crate::theme::ghost_button(ui,"复制",12.).clicked() { ctx.copy_text(filtered.join("\n")); }
                    if crate::theme::ghost_button(ui,"清空",12.).clicked() { clear = true; }
                });
                egui::ScrollArea::both().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                    for l in filtered {
                        let loc = parse(l).filter(|loc| loc.path.extension().is_some_and(|e| e != "o"));
                        let resp = ui.add(egui::Label::new(RichText::new(l).color(crate::log_color(l))).sense(egui::Sense::click()).wrap_mode(egui::TextWrapMode::Extend));
                        if resp.clicked() { if loc.is_some() { target = loc; } }
                    }
                });
            }
        });
        (clear, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classifies_build_errors() {
        assert_eq!(severity("a.c:1:2: error: bad"), Some(Severity::Error));
        assert_eq!(severity("fatal error: missing.h"), Some(Severity::Error));
        assert_eq!(severity("x.o: undefined reference to `f'"), Some(Severity::Error));
        assert_eq!(severity("multiple definition of `f'"), Some(Severity::Error));
        assert_eq!(severity("region overflowed by 12 bytes"), Some(Severity::Error));
        assert_eq!(severity("a.c:3:4: warning: unused"), Some(Severity::Warning));
        assert_eq!(severity("a.c:5:6: note: here"), Some(Severity::Note));
        assert_eq!(severity("plain"), None);
    }
    #[test]
    fn filtered_copy_and_diagnostics() {
        let logs = ["[下载] start\nRAW flash".to_string(), "[build #1] flash.c\nRAW debug".to_string()];
        assert_eq!(filtered_lines(&logs,1,"raw").join("\n"), "RAW debug");
        assert_eq!(filtered_lines(&logs,2,"").join("\n"), logs[0]);
        let mut items=Vec::new();
        collect(&mut items,"2 [C x.c] stderr: x.c:1: warning: a | b\n  1 | error: example\nx.c:2: note: more\nx.o: undefined reference to f",false,false);
        collect(&mut items,"Native build FAILED: x.o: undefined reference to f",true,false);
        assert_eq!(items.len(),3);
        assert!(parse(&items[2]).is_none());
    }
    #[test]
    fn classifies_channels() {
        assert_eq!(channel("[构建] compiling"), 1);
        assert_eq!(channel("[build #2] flash.c debug"), 1);
        assert_eq!(channel("[下载] 下载固件 100%"), 2);
        assert_eq!(channel("[调试] 调试器已连接"), 3);
    }
}
