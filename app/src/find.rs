use eframe::egui::{Button, Key, Label, TextEdit, Ui};

#[derive(Default)]
pub struct Find {
    pub visible: bool,
    pub query: String,
    pub replacement: String,
    show_replace: bool,
    focus_query: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Next, Prev, Replace, All }

fn find_all(text: &str, query: &str) -> Vec<(usize, usize)> {
    let t: Vec<char> = text.chars().collect();
    let q: Vec<char> = query.chars().collect();
    if q.is_empty() { return Vec::new(); }
    let mut out = Vec::new();
    let mut i = 0;
    while i + q.len() <= t.len() {
        if t[i..i + q.len()] == q[..] {
            out.push((i, i + q.len()));
            i += q.len();
        } else {
            i += 1;
        }
    }
    out
}

impl Find {
    pub fn open(&mut self, replace: bool, selected: &str) {
        self.visible = true;
        self.show_replace = replace;
        if let Some(line)=selected.lines().next() { self.query = line.to_owned(); }
        self.focus_query = true;
    }

    pub fn show(&mut self, ui: &mut Ui, text: &str) -> Option<Action> {
        if !self.visible { return None; }
        let mut out = None;
        ui.horizontal_wrapped(|ui| {
            ui.set_row_height(28.);
            ui.spacing_mut().interact_size.y=28.;
            ui.spacing_mut().item_spacing.x = 4.0;
            let qid = ui.make_persistent_id("find.query");
            let focus = self.focus_query;
            if focus { ui.ctx().memory_mut(|m| m.request_focus(qid)); }
            let q = ui.add(TextEdit::singleline(&mut self.query).id(qid)
                .margin(eframe::egui::Margin::symmetric(6,5)).vertical_align(eframe::egui::Align::Center).desired_width(135.0).hint_text("查找"));
            if focus {
                use eframe::egui::text::{CCursorRange, CCursor};
                let mut state = TextEdit::load_state(ui.ctx(),qid).unwrap_or_default();
                state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0),CCursor::new(self.query.chars().count()))));
                state.store(ui.ctx(),qid);
            }
            self.focus_query = false;
            let mut active = if q.has_focus() || q.lost_focus() { Some(qid) } else { None };

            if self.show_replace {
                let rid = ui.make_persistent_id("find.replacement");
                let r = ui.add(TextEdit::singleline(&mut self.replacement).id(rid)
                    .margin(eframe::egui::Margin::symmetric(6,5)).vertical_align(eframe::egui::Align::Center).desired_width(100.0).hint_text("替换为"));
                if r.has_focus() || r.lost_focus() { active = Some(rid); }
            }

            let n = find_all(text, &self.query).len();
            ui.add_sized([42.0, 28.0], Label::new(n.to_string())).on_hover_text("匹配数");

            let enter = active.is_some() && ui.input_mut(|i| {
                let mods = i.modifiers;
                i.consume_key(mods, Key::Enter)
            });
            if enter {
                if let Some(id) = active {
                    let prev = ui.input(|i| i.modifiers.shift);
                    out = Some(if prev { Action::Prev } else { Action::Next });
                    ui.ctx().memory_mut(|m| m.request_focus(id));
                }
            }

            if ui.add_sized([24.0, 28.0], Button::new("↑")).on_hover_text("上一个 (Shift+Enter)").clicked() {
                out = Some(Action::Prev);
            }
            if ui.add_sized([24.0, 28.0], Button::new("↓")).on_hover_text("下一个 (Enter)").clicked() {
                out = Some(Action::Next);
            }
            if self.show_replace {
                if ui.add_sized([40.0, 28.0], Button::new("替换")).clicked() {
                    out = Some(Action::Replace);
                }
                if ui.add_sized([40.0, 28.0], Button::new("全部")).clicked() {
                    out = Some(Action::All);
                }
            }
            if ui.add_sized([20.0, 28.0], Button::new("×")).on_hover_text("关闭").clicked() {
                self.visible = false;
                out = None;
            }
        });
        out
    }

    pub fn apply(&self, action: Action, text: &str, start: usize, end: usize)
        -> Option<(String, usize, usize)>
    {
        let q: Vec<char> = self.query.chars().collect();
        if q.is_empty() { return None; }
        let t: Vec<char> = text.chars().collect();
        let n = t.len();
        let (mut s, mut e) = (start.min(n), end.min(n));
        if s > e { std::mem::swap(&mut s, &mut e); }
        let ms = find_all(text, &self.query);
        if ms.is_empty() { return None; }
        match action {
            Action::Next => {
                let (a, b) = ms.iter().copied().find(|(a, _)| *a >= e).unwrap_or(ms[0]);
                Some((text.to_owned(), a, b))
            }
            Action::Prev => {
                let (a, b) = ms.iter().rev().copied().find(|(_, b)| *b <= s).unwrap_or(*ms.last().unwrap());
                Some((text.to_owned(), a, b))
            }
            Action::Replace => {
                if e > s && t[s..e] == q[..] {
                    let rp: Vec<char> = self.replacement.chars().collect();
                    let mut out = String::new();
                    out.extend(t[..s].iter().copied());
                    out.extend(rp.iter().copied());
                    out.extend(t[e..].iter().copied());
                    Some((out, s, s + rp.len()))
                } else {
                    let (a, b) = ms.iter().copied().find(|(a, _)| *a >= e).unwrap_or(ms[0]);
                    let mut out = String::new();
                    out.extend(t[..a].iter());
                    out.push_str(&self.replacement);
                    out.extend(t[b..].iter());
                    Some((out, a, a + self.replacement.chars().count()))
                }
            }
            Action::All => {
                let rp: Vec<char> = self.replacement.chars().collect();
                let mut out = String::new();
                let mut last = 0;
                for &(a, b) in &ms {
                    out.extend(t[last..a].iter().copied());
                    out.extend(rp.iter().copied());
                    last = b;
                }
                out.extend(t[last..].iter().copied());
                let (a, _) = ms[0];
                Some((out, a, a + rp.len()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn make(q: &str, r: &str) -> Find { let mut f = Find::default(); f.query = q.into(); f.replacement = r.into(); f }
    #[test]
    fn chinese_nav_wrap_and_open() {
        let mut f = Find::default();
        f.open(true, "你好\n世界");
        assert_eq!(f.query, "你好");
        let n = |a| f.apply(a, "你好世界你好", 0, 2).unwrap();
        assert_eq!(n(Action::Next), ("你好世界你好".into(), 4, 6));
        assert_eq!(n(Action::Prev), ("你好世界你好".into(), 4, 6));
        assert_eq!(f.apply(Action::Prev, "你好世界你好", 4, 6).unwrap().1, 0);
        assert_eq!(f.apply(Action::Next, "abc", 0, 0), None);
    }
    #[test]
    fn chinese_unicode_replace_all() {
        let f = make("😀a", "");
        let r = f.apply(Action::Next, "中😀a😀a", 0, 0).unwrap(); assert_eq!((r.1, r.2), (1, 3));
        assert_eq!(find_all("aaaaa", "aa"), vec![(0, 2), (2, 4)]);
        let g = make("红", "蓝蓝");
        assert_eq!(g.apply(Action::All, "红红火火红", 0, 0).unwrap(), ("蓝蓝蓝蓝火火蓝蓝".into(), 0, 2));
        assert_eq!(g.apply(Action::Replace, "小红", 1, 2).unwrap(), ("小蓝蓝".into(), 1, 3));
        assert_eq!(g.apply(Action::Replace, "小红", 0, 0).unwrap(), ("小蓝蓝".into(), 1, 3));
        assert_eq!(make("", "x").apply(Action::Next, "abc", 0, 0), None);
    }
}
