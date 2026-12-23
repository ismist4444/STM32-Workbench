use eframe::egui;
use crate::diagnostics::Location;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
const CAP: usize = 500;
struct Done { req: u64, rev: u64, defs: bool, items: Vec<Location>, full: bool }
#[derive(Default)]
pub struct Lookup { pub visible: bool, rx: Option<Receiver<Done>>, req: u64, rev: u64, title: &'static str, status: String, rows: Vec<Location>, full: bool }
fn accept(c: u64, m: u64, r: u64, e: u64) -> bool { m == c && r == e }
fn scan(root: &Path, tabs: Vec<(PathBuf, String)>, name: &str, defs: bool) -> (Vec<Location>, bool) {
    let (mut out, mut full) = (Vec::new(), false);
    crate::search::visit(root, &tabs, |rel, text| {
        if defs { for (n, line) in crate::functions::list(text) { if n == name {
            if out.len() >= CAP { full = true; return false; }
            out.push(Location { path: rel.to_owned(), line, column: 1 });
        } } } else {
            crate::words::each(text, |word, line, col| { if word == name {
                if out.len() >= CAP { full = true; } else { out.push(Location { path: rel.to_owned(), line, column: col }); }
            } });
            if full { return false; }
        }
        true
    });
    (out, full)
}
impl Lookup {
    pub fn start(&mut self, root: &Path, editor: &crate::editor::Editor, name: String, definitions: bool) {
        self.req = self.req.wrapping_add(1); self.rev = editor.revision; self.visible = true; self.rows.clear(); self.full = false;
        self.title = if definitions { "函数定义" } else { "同名标识符" }; self.status = format!("正在搜索“{}”…", name);
        let tabs: Vec<(PathBuf, String)> = editor.tabs.iter().map(|t| (t.path.clone(), t.content.clone())).collect();
        let (tx, rx) = mpsc::channel(); self.rx = Some(rx);
        let (root, req, rev) = (root.to_path_buf(), self.req, editor.revision);
        let _ = std::thread::Builder::new().name("lookup".into()).spawn(move || {
            let (items, full) = scan(&root, tabs, &name, definitions);
            let _ = tx.send(Done { req, rev, defs: definitions, items, full });
        });
    }
    pub fn show(&mut self, ctx: &egui::Context, editor: &crate::editor::Editor) -> Option<Location> {
        if !self.visible { return None; }
        if self.rev!=editor.revision {
            self.status="编辑内容已修改，请重新查找".into();
            self.rx=None;self.rows.clear();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.visible = false; self.rx = None; self.req = self.req.wrapping_add(1); return None; }
        if let Some(rx) = &self.rx { match rx.try_recv() {
            Ok(d) => { self.rx = None;
                if accept(self.req, d.req, d.rev, editor.revision) {
                    self.rows = d.items; self.full = d.full;
                    if d.defs && self.rows.len() == 1 && !self.full { let loc = self.rows.remove(0); self.visible = false; return Some(loc); }
                    self.status = if self.rows.is_empty() { "未找到匹配项（仅词法匹配）".to_string() }
                        else if self.full { format!("已找到 {} 条，达到 {} 条上限，已截断（仅词法匹配）", self.rows.len(), CAP) }
                        else { format!("已找到 {} 条（仅词法匹配）", self.rows.len()) };
                } else if d.req == self.req { self.status = "编辑内容已修改，结果已过期".into(); }
            }
            Err(TryRecvError::Disconnected) => { self.rx = None; self.status = "搜索线程已结束".into(); }
            Err(TryRecvError::Empty) => if editor.revision != self.rev { self.rx = None; self.status = "编辑内容已修改，结果已过期".into(); },
        } }
        let (mut nav, mut stale, mut open) = (None, false, self.visible);
        let title = self.title;
        egui::Window::new(title).frame(crate::surfaces::frame()).open(&mut open).collapsible(false).resizable(true).default_width(520.0).show(ctx, |ui| {
            ui.label("仅按词法名称匹配，不解析作用域或类型。"); ui.label(&self.status); ui.separator();
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| { for loc in &self.rows {
                let text = format!("{}:{}:{}", loc.path.display(), loc.line, loc.column);
                if ui.selectable_label(false, text).clicked() && nav.is_none() { if editor.revision == self.rev { nav = Some(loc.clone()); } else { stale = true; } }
            } });
        });
        if !open { self.visible = false; self.rx = None; self.req = self.req.wrapping_add(1); }
        else if stale { self.status = "编辑内容已修改，结果已过期".into(); }
        else if nav.is_some() { self.visible = false; self.rx = None; }
        if self.rx.is_some() { ctx.request_repaint_after(std::time::Duration::from_millis(40)); }
        nav
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn temp_root(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("lookup_{}_{}_{}", std::process::id(), tag, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }
    #[test]
    fn scan_defs_and_usages() {
        let root = temp_root("scan");
        let src = "int foo(void) { return 1; }\nint bar(void) { return foo(); }\n";
        std::fs::write(root.join("a.c"), src).unwrap();
        let tabs = vec![(root.join("a.c"), src.to_string())];
        let (defs, full) = scan(&root, tabs.clone(), "foo", true);
        assert_eq!(defs.len(), 1);
        assert_eq!((defs[0].line, defs[0].column), (1, 1));
        assert!(!full);
        let (uses, full) = scan(&root, tabs, "foo", false);
        assert_eq!(uses.len(), 2);
        assert!(uses.iter().any(|l| l.line == 1 && l.column == 5));
        assert!(uses.iter().any(|l| l.line == 2 && l.column == 24));
        assert!(!full);
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn rejects_old_request_and_stale_revision() {
        assert!(accept(4, 4, 9, 9));
        assert!(!accept(4, 3, 9, 9));
        assert!(!accept(4, 4, 9, 10));
    }
    #[test] fn cap_is_500() { assert_eq!(CAP, 500); }
}
