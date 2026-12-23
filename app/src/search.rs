use std::{collections::HashSet, fs, path::{Path, PathBuf}, sync::mpsc, thread};
use eframe::egui;
use crate::{diagnostics::Location, editor::Editor};
#[derive(Default, Debug)]
pub struct Search {
    pub visible: bool, query: String, case: bool,
    results: Vec<Location>, truncated: bool, running: bool, stale: bool, rev: u64,
    rx: Option<mpsc::Receiver<(u64, Vec<Location>, bool)>>, focus: bool,
}
impl Search {
    pub fn open(&mut self) { self.visible = true; self.focus = true; }
    fn start(&mut self, root: &Path, editor: &Editor) {
        let query = self.query.clone();
        if query.is_empty() { self.running = false; self.rx = None; self.results.clear(); self.truncated = false; self.stale = false; return; }
        let (case, root, rev) = (self.case, root.to_path_buf(), editor.revision);
        let tabs: Vec<_> = editor.tabs.iter().filter(|t| ok_ext(&t.path) && t.path.starts_with(&root)).map(|t| (t.path.clone(), t.content.clone())).collect();
        self.rev = rev; self.results.clear(); self.truncated = false; self.stale = false; self.running = true;
        let (tx, rx) = mpsc::channel(); self.rx = Some(rx);
        let _ = thread::spawn(move || { let (loc, tr) = scan(&root, &query, case, &tabs, LIMIT); let _ = tx.send((rev, loc, tr)); });
    }
    fn poll(&mut self, ctx: &egui::Context, editor: &Editor) {
        match self.rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok((rev, loc, tr))) => {
                self.rx = None; self.running = false;
                if rev == editor.revision { self.results = loc; self.truncated = tr; self.stale = false; }
                else { self.results.clear(); self.truncated = false; self.stale = true; }
                ctx.request_repaint();
            }
            Some(Err(mpsc::TryRecvError::Empty)) => ctx.request_repaint_after(std::time::Duration::from_millis(30)),
            Some(Err(mpsc::TryRecvError::Disconnected)) => { self.rx = None; self.running = false; self.stale = true; }
            None => {}
        }
        if !self.running && self.rev != editor.revision && (!self.results.is_empty() || self.truncated) { self.results.clear(); self.truncated = false; self.stale = true; }
    }
    pub fn show(&mut self, ctx: &egui::Context, root: &Path, editor: &Editor) -> Option<Location> {
        if !self.visible { return None; }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.visible = false; return None; }
        self.poll(ctx, editor);
        let (mut open, mut picked) = (self.visible, None::<Location>);
        egui::Window::new("全工程查找").frame(crate::surfaces::frame()).open(&mut open).collapsible(false).resizable(true).default_width(560.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let edit = ui.add(egui::TextEdit::singleline(&mut self.query).desired_width(302.).hint_text("搜索工程中的代码…").margin(egui::Margin::symmetric(9,7)));
                if self.focus { edit.request_focus(); self.focus = ui.is_sizing_pass(); }
                let changed = ui.checkbox(&mut self.case, "区分大小写").changed();
                if changed || edit.changed() { self.results.clear(); self.truncated=false; self.stale=true; self.rx=None; self.running=false; }
                if crate::surfaces::primary(ui,"查找",!self.running) || ((edit.lost_focus() || edit.has_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter))) { self.start(root, editor); }
            });
            let status = if self.query.is_empty() { "搜索工程中的 C 源码、头文件、汇编和链接脚本".to_owned() } else if self.running { "正在查找…".to_owned() } else if self.stale { "内容已变化，请重新查找".to_owned() } else {
                let mut s = format!("{} 个结果", self.results.len()); if self.truncated { s.push_str("（已截断）"); } s
            };
            ui.label(status);
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for loc in &self.results {
                    let shown = loc.path.strip_prefix(root).unwrap_or(&loc.path);
                    if ui.button(format!("{}:{}:{}", shown.display(), loc.line, loc.column)).clicked() { picked = Some(loc.clone()); }
                }
            });
        });
        if !open { self.visible = false; }
        if let Some(mut loc) = picked {
            loc.path = loc.path.strip_prefix(root).ok()?.to_owned();
            self.visible = false;
            return Some(loc);
        }
        None
    }
}
const LIMIT: usize = 1000;
fn ok_ext(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).map(|e| matches!(e.to_ascii_lowercase().as_str(), "c" | "h" | "s" | "inc" | "ld")).unwrap_or(false) }
fn skip_name(n: &std::ffi::OsStr) -> bool { let s = n.to_string_lossy(); s.starts_with('.') || matches!(s.to_ascii_lowercase().as_str(), "build" | "target" | "node_modules") }
fn is_link(md: &fs::Metadata) -> bool {
    if md.file_type().is_symlink() { return true; }
    #[cfg(windows)] { use std::os::windows::fs::MetadataExt; md.file_attributes() & 0x400 != 0 }
    #[cfg(not(windows))] { false }
}
fn scan_text(path: &Path, content: &str, q: &[char], case: bool, out: &mut Vec<Location>, tr: &mut bool, limit: usize) -> bool {
    if q.is_empty() { return false; }
    let eq = |a: char, b: char| a == b || (!case && if a.is_ascii() && b.is_ascii() { a.eq_ignore_ascii_case(&b) } else { a.to_lowercase().eq(b.to_lowercase()) });
    for (li, line) in content.lines().enumerate() {
        let cs: Vec<char> = line.chars().collect(); let mut i = 0;
        while i + q.len() <= cs.len() {
            if eq(cs[i],q[0]) && q.iter().enumerate().skip(1).all(|(j, &c)| eq(cs[i + j], c)) {
                if out.len() >= limit { *tr = true; return true; }
                out.push(Location { path: path.to_path_buf(), line: li + 1, column: i + 1 }); i += q.len();
            } else { i += 1; }
        }
    }
    false
}
fn walk(dir: &Path, q: &[char], case: bool, seen: &HashSet<PathBuf>, out: &mut Vec<Location>, tr: &mut bool, limit: usize) {
    let rd = match fs::read_dir(dir) { Ok(r) => r, Err(_) => return };
    for ent in rd.flatten() {
        if *tr { return; }
        let path = ent.path();
        let md = match fs::symlink_metadata(&path) { Ok(m) => m, Err(_) => continue };
        if is_link(&md) { continue; }
        let ft = md.file_type();
        if ft.is_dir() { if !skip_name(ent.file_name().as_os_str()) { walk(&path, q, case, seen, out, tr, limit); } }
        else if ft.is_file() && ok_ext(&path) && !seen.contains(&path) {
            if let Ok(content) = fs::read_to_string(&path) { if scan_text(&path, content.strip_prefix('\u{feff}').unwrap_or(&content), q, case, out, tr, limit) { return; } }
        }
    }
}
fn scan(root: &Path, query: &str, case: bool, tabs: &[(PathBuf, String)], limit: usize) -> (Vec<Location>, bool) {
    let q: Vec<char> = query.chars().collect(); let mut out = Vec::new(); let mut tr = false;
    if q.is_empty() { return (out, tr); }
    let mut seen = HashSet::new();
    for (path, content) in tabs {
        if path.strip_prefix(root).is_ok_and(|rel| !rel.iter().any(skip_name)) && ok_ext(path) { seen.insert(path.clone()); if scan_text(path, content, &q, case, &mut out, &mut tr, limit) { break; } }
    }
    if !tr { walk(root, &q, case, &seen, &mut out, &mut tr, limit); }
    (out, tr)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("egui_search_{}_{}_{}", std::process::id(), tag, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(&p).unwrap(); p
    }
    #[test]
    fn literal_unicode_repeat_case_and_skip() {
        let root = tmp("a");
        fs::create_dir_all(root.join("中文 目录")).unwrap();
        fs::create_dir_all(root.join("build")).unwrap();
        fs::create_dir_all(root.join(".hidden")).unwrap();
        fs::write(root.join("中文 目录").join("a b.c"), "abc abc\n中文 abc\n").unwrap();
        fs::write(root.join("中文 目录").join("x.inc"), "\u{feff}ABC\n").unwrap();
        fs::write(root.join("build").join("b.c"), "abc\n").unwrap();
        fs::write(root.join(".hidden").join("c.c"), "abc\n").unwrap();
        let (r, tr) = scan(&root, "abc", true, &[], LIMIT);
        assert!(!tr); assert_eq!(r.len(), 3);
        assert!(r.iter().any(|l| l.line == 1 && l.column == 1));
        assert!(r.iter().any(|l| l.line == 1 && l.column == 5));
        assert!(r.iter().any(|l| l.line == 2 && l.column == 4));
        let (r2, _) = scan(&root, "abc", false, &[], LIMIT);
        assert_eq!(r2.len(), 4);
        assert!(r2.iter().any(|l|l.path.ends_with("x.inc") && l.column==1));
        let _ = fs::remove_dir_all(&root);
    }
    #[test]
    fn limit_and_tab_override() {
        let root = tmp("b"); fs::create_dir_all(&root).unwrap();
        let p = root.join("m.c"); fs::write(&p, "no\n").unwrap();
        let tabs = vec![(p.clone(), "abc abc abc\n".to_string())];
        let (r, tr) = scan(&root, "abc", true, &tabs, 2);
        assert_eq!(r.len(), 2); assert!(tr);
        let (r2, tr2) = scan(&root, "abc", true, &tabs, 3);
        assert_eq!(r2.len(), 3); assert!(!tr2);
        let _ = fs::remove_dir_all(&root);
    }
}

pub fn visit(root:&Path,tabs:&[(PathBuf,String)],mut callback:impl FnMut(&Path,&str)->bool) {
    fn descend(root:&Path,dir:&Path,tabs:&[(PathBuf,String)],cb:&mut impl FnMut(&Path,&str)->bool)->bool{
        let Ok(entries)=fs::read_dir(dir) else{return true};
        for entry in entries.flatten(){
            if skip_name(&entry.file_name()){continue}
            let path=entry.path();
            let Ok(md)=fs::symlink_metadata(&path) else{continue};
            if is_link(&md){continue}
            if md.is_dir(){
                if !descend(root,&path,tabs,cb){return false}
            }else if md.is_file() && path.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("c")||ext.eq_ignore_ascii_case("h")){
                let Ok(rel)=path.strip_prefix(root) else{continue};
                if let Some((_,text))=tabs.iter().find(|(p,_)|p==&path){
                    if !cb(rel,text){return false}
                }else if let Ok(s)=fs::read_to_string(&path){
                    if !cb(rel,s.strip_prefix('\u{feff}').unwrap_or(&s)){return false}
                }
            }
        }
        true
    }
    descend(root,root,tabs,&mut callback);
}
