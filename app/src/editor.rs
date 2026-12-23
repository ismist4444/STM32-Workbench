use std::{fs, path::{Path, PathBuf}};

pub struct Tab { pub path: PathBuf, pub content: String, pub revision: u64, pub saved_revision: u64, pub has_bom: bool, pub crlf: bool, pub last_error: Option<String> }

impl Tab {
    pub fn is_dirty(&self) -> bool { self.revision != self.saved_revision }
    pub fn name(&self) -> String { self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.path.display().to_string()) }
}

#[derive(Default)]
pub struct SaveReport { pub saved: usize, pub errors: Vec<(PathBuf, String)> }

pub struct Editor { pub tabs: Vec<Tab>, pub active: usize, pub revision: u64 }

impl Editor {
    pub fn new() -> Self { Self { tabs: Vec::new(), active: 0, revision: 0 } }
    pub fn active(&self) -> Option<&Tab> { self.tabs.get(self.active) }
    pub fn active_index(&self) -> Option<usize> { (!self.tabs.is_empty()).then_some(self.active) }
    pub fn dirty_count(&self) -> usize { self.tabs.iter().filter(|t| t.is_dirty()).count() }

    pub fn open(&mut self, path: &Path) -> Result<usize, String> {
        if let Some(i) = self.tabs.iter().position(|t| t.path.as_path() == path) { self.active = i; return Ok(i); }
        let bytes = fs::read(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
        let has_bom = bytes.starts_with(&[0xEF, 0xBB, 0xBF]);
        let body = if has_bom { &bytes[3..] } else { &bytes[..] };
        let text = std::str::from_utf8(body).map_err(|e| format!("{} is not valid UTF-8: {e}", path.display()))?;
        let crlf = text.contains("\r\n");
        let content = if crlf { text.replace("\r\n", "\n") } else { text.to_owned() };
        self.tabs.push(Tab { path: path.to_path_buf(), content, revision: 0, saved_revision: 0, has_bom, crlf, last_error: None });
        self.active = self.tabs.len() - 1;
        Ok(self.active)
    }

    pub fn mark_edited(&mut self, idx: usize) {
        if let Some(t) = self.tabs.get_mut(idx) { t.revision += 1; self.revision += 1; }
    }

    pub fn close(&mut self, idx: usize) -> Result<(), String> {
        let Some(tab) = self.tabs.get(idx) else { return Ok(()); };
        if tab.is_dirty() { return Err(format!("{} has unsaved changes", tab.path.display())); }
        self.tabs.remove(idx);
        if self.tabs.is_empty() { self.active = 0; }
        else if idx < self.active { self.active -= 1; }
        else if self.active >= self.tabs.len() { self.active = self.tabs.len() - 1; }
        Ok(())
    }

    pub fn save_all(&mut self) -> SaveReport {
        let mut report = SaveReport::default();
        for tab in &mut self.tabs {
            if !tab.is_dirty() { continue; }
            let body = if tab.crlf { tab.content.replace("\r\n", "\n").replace('\n', "\r\n") } else { tab.content.clone() };
            let mut bytes = Vec::with_capacity(body.len() + 3);
            if tab.has_bom { bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]); }
            bytes.extend_from_slice(body.as_bytes());
            match fs::write(&tab.path, bytes) {
                Ok(()) => { tab.saved_revision = tab.revision; tab.last_error = None; report.saved += 1; }
                Err(e) => { let msg = e.to_string(); tab.last_error = Some(msg.clone()); report.errors.push((tab.path.clone(), msg)); }
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::atomic::{AtomicU64, Ordering}, time::{SystemTime, UNIX_EPOCH}};

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            static N: AtomicU64 = AtomicU64::new(0);
            let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
            let p = std::env::temp_dir().join(format!("pc13_ide_{}_{}_{}", std::process::id(), nanos, N.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        fn write(&self, rel: &str, text: &str) -> PathBuf {
            let p = self.0.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text.as_bytes()).unwrap();
            p
        }
    }
    impl Drop for Temp { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

    #[test]
    fn switch_reopen_two_files_with_chinese_and_bom_crlf() {
        let tmp = Temp::new();
        let main = tmp.write("Core/Src/main.c", "\u{feff}#include \"main.h\"\r\n// 中文注释\r\nint main(void) { return 0; }\r\n");
        let note = tmp.write("Core/Inc/note.h", "// 头文件\n");
        let mut ed = Editor::new();
        assert_eq!(ed.open(&main).unwrap(), 0);
        assert_eq!(ed.tabs[0].content, "#include \"main.h\"\n// 中文注释\nint main(void) { return 0; }\n");
        assert!(ed.tabs[0].has_bom && ed.tabs[0].crlf && !ed.tabs[0].is_dirty());
        assert_eq!(ed.open(&note).unwrap(), 1);
        ed.tabs[1].content.push_str("// 修改后\n");
        ed.mark_edited(1);
        assert!(ed.tabs[1].is_dirty());
        assert_eq!(ed.open(&main).unwrap(), 0);
        assert_eq!(ed.tabs.len(), 2);
        assert!(ed.tabs[1].content.contains("修改后"));
        assert_eq!(ed.open(&note).unwrap(), 1);
        assert_eq!(ed.tabs[1].content, "// 头文件\n// 修改后\n");
        assert!(ed.close(1).is_err());
        assert_eq!(ed.tabs.len(), 2);
        let r = ed.save_all();
        assert_eq!((r.saved, r.errors.len()), (1, 0));
        assert_eq!(fs::read_to_string(&note).unwrap(), "// 头文件\n// 修改后\n");
        ed.tabs[0].content.push_str("// 再见\n");
        ed.mark_edited(0);
        let r = ed.save_all();
        assert_eq!((r.saved, r.errors.len()), (1, 0));
        let raw = fs::read(&main).unwrap();
        assert!(raw.starts_with(&[0xEF, 0xBB, 0xBF]));
        let body = std::str::from_utf8(&raw[3..]).unwrap();
        assert!(body.contains("再见") && body.contains("\r\n"));
        assert!(body.match_indices('\n').all(|(i, _)| i > 0 && body.as_bytes()[i - 1] == b'\r'));
        assert!(ed.close(1).is_ok());
        assert_eq!(ed.tabs.len(), 1);
        assert_eq!(ed.active, 0);
        assert!(ed.close(0).is_ok());
        assert!(ed.tabs.is_empty());
    }

    #[test]
    fn save_failure_keeps_edits_and_reports_path_while_other_files_save() {
        let tmp = Temp::new();
        let fail = tmp.write("gone/fail.c", "int x;\n");
        let hidden = tmp.write("keep/.hidden.c", "// hidden\n");
        let mut ed = Editor::new();
        ed.open(&fail).unwrap();
        ed.open(&hidden).unwrap();
        ed.tabs[0].content.push_str("// 未保存的修改\n");
        ed.mark_edited(0);
        ed.tabs[1].content.push_str("// saved\n");
        ed.mark_edited(1);
        fs::remove_dir_all(tmp.0.join("gone")).unwrap();
        let r = ed.save_all();
        assert_eq!(r.saved, 1);
        assert_eq!(r.errors.len(), 1);
        assert_eq!(r.errors[0].0, fail);
        assert!(!r.errors[0].1.is_empty());
        let failed = &ed.tabs[0];
        assert!(failed.is_dirty() && failed.content.contains("未保存的修改") && failed.last_error.is_some());
        assert_eq!(failed.path, fail);
        assert!(ed.close(0).is_err());
        assert_eq!(ed.dirty_count(), 1);
        assert!(!ed.tabs[1].is_dirty());
        assert_eq!(fs::read_to_string(&hidden).unwrap(), "// hidden\n// saved\n");
    }
}