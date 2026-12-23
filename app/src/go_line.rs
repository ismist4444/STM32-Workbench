use eframe::egui;

#[derive(Default)]
pub struct GoTo {
    pub visible: bool,
    input: String,
    error: String,
    focus: bool,
}

impl GoTo {
    pub fn open(&mut self) {
        self.visible = true;
        self.input.clear();
        self.error.clear();
        self.focus = true;
    }

    pub fn show(&mut self, ctx: &egui::Context, text: &str) -> Option<usize> {
        if !self.visible { return None; }
        let total = text.split('\n').count();
        let (mut confirm, mut cancel) = (false, false);
        egui::Window::new("跳转到行").frame(crate::surfaces::frame())
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                crate::surfaces::setup(ui);
                ui.set_min_width(310.);
                ui.label(format!("输入行号，范围为 1 至 {total}"));
                let edit=ui.add(egui::TextEdit::singleline(&mut self.input).margin(egui::Margin::symmetric(10,7)).desired_width(f32::INFINITY));
                if self.focus{edit.request_focus();self.focus=ui.is_sizing_pass();}
                let (yes,no)=crate::surfaces::footer(ui,"跳转",true);
                confirm=yes || ((edit.lost_focus() || edit.has_focus()) && ui.input(|i|i.key_pressed(egui::Key::Enter)));
                cancel=no;
                if !self.error.is_empty() {
                    ui.colored_label(crate::theme::palette().error, self.error.as_str());
                }
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
        if cancel { self.visible = false; self.error.clear(); return None; }
        if confirm {
            match resolve(text, &self.input) {
                Ok(offset) => { self.visible = false; self.error.clear(); return Some(offset); }
                Err(e) => { self.error = e; self.focus = true; }
            }
        }
        None
    }
}

fn resolve(text: &str, input: &str) -> Result<usize, String> {
    let total = text.split('\n').count();
    let n: usize = input.trim().parse().map_err(|_| format!("请输入 1-{} 之间的行号", total))?;
    if n == 0 || n > total { return Err(format!("行号超出范围（1-{}）", total)); }
    Ok(text.chars().enumerate().filter(|(_, c)| *c == '\n').take(n - 1).last().map_or(0, |(i, _)| i + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_offsets() {
        let t = "第一行\n第二行\n";
        assert_eq!([resolve(t, "1"), resolve(t, "2"), resolve(t, "3")], [Ok(0), Ok(4), Ok(8)]);
        assert_eq!(resolve(t, " 1 "), Ok(0));
    }

    #[test]
    fn rejects_invalid() {
        for s in ["0", "3", "abc", "第一行", "-1", ""] { assert!(resolve("a\nb", s).is_err(), "{s}"); }
    }
}
