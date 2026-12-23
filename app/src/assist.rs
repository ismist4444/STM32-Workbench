use eframe::egui;

struct Item { label: String, ins: String }

#[derive(Default)]
pub struct Assist {
    pub visible: bool,
    snippets: bool,
    scroll: bool,
    items: Vec<Item>,
    sel: usize,
    start: usize, end: usize,
}

impl Assist {
    pub fn open(&mut self, text: &str, start: usize, end: usize, others: &[String], snippets: bool) {
        self.snippets = snippets;
        self.items.clear();
        self.sel = 0;
        self.scroll = true;
        if snippets {
            self.start = start; self.end = end;
            for (label, tpl) in crate::snips::ITEMS {
                self.items.push(Item { label: (*label).to_string(), ins: (*tpl).to_string() });
            }
        } else {
            let (ts, te, _word) = crate::words::token(text, start);
            let prefix: String = text.chars().skip(ts).take(start.saturating_sub(ts)).collect();
            self.start = ts; self.end = te;
            for c in crate::words::completions(&prefix, text, others) {
                if c==prefix { continue; }
                self.items.push(Item { label: c.clone(), ins: c });
            }
        }
        self.visible = !self.items.is_empty();
    }

    pub fn show(&mut self, ctx: &egui::Context, text: &str) -> Option<(String, usize, usize)> {
        if !self.visible || self.items.is_empty() {
            self.visible = false;
            return None;
        }
        let n = self.items.len();
        let (down, up, enter, esc) = ctx.input(|i| (
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        ));
        if esc { self.visible = false; return None; }
        if down { self.sel = (self.sel + 1) % n; self.scroll = true; }
        if up { self.sel = (self.sel + n - 1) % n; self.scroll = true; }
        let mut pick = if enter { Some(self.sel % n) } else { None };
        let title = if self.snippets { "代码片段" } else { "补全" };
        let scroll = self.scroll;
        egui::Window::new(title).frame(crate::surfaces::frame()).resizable(false).collapsible(false).anchor(egui::Align2::CENTER_CENTER,egui::Vec2::ZERO)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    for i in 0..n {
                        let selected = i == self.sel;
                        let resp = ui.selectable_label(selected, &self.items[i].label);
                        if resp.clicked() { pick = Some(i); }
                        if selected && scroll { resp.scroll_to_me(Some(egui::Align::Center)); }
                    }
                });
            });
        self.scroll = false;
        if let Some(i) = pick {
            self.visible = false;
            let ins = self.items[i].ins.clone();
            let (t, a, b) = crate::snips::insert(text, self.start, self.end, &ins);
            return Some((t, a, b));
        }
        None
    }
}
