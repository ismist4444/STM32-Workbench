use std::path::{Path, PathBuf};

pub(super) fn config_name(name: &str) -> bool {
    matches!(name, "stm32.project" | "pc13.project" | ".target-build" | ".pc13-build" | ".stm32-groups") || name.ends_with(".ld")
}

fn root_config(p: &Path, root: &Path) -> bool {
    p.parent() == Some(root) && p.file_name().and_then(|n| n.to_str()).is_some_and(config_name)
}

fn hint(name: &str) -> &'static str {
    match name {
        "stm32.project" => "工程标识与目标配置",
        "pc13.project" => "PC13 工程配置文件",
        ".target-build" => "目标构建配置文件",
        ".pc13-build" => "PC13 构建配置文件",
        ".stm32-groups" => "STM32 分组配置文件",
        _ if name.ends_with(".ld") => "链接脚本，定义 Flash 和 RAM 布局及各段位置",
        _ => "工程配置",
    }
}

impl crate::IdeApp {
    pub(super) fn config_rows(&mut self, ui: &mut eframe::egui::Ui, root: &Path, entries: &mut Vec<(PathBuf, bool)>) {
        let mut files = Vec::new();
        entries.retain(|(p, dirty)| {
            if root_config(p, root) && p.is_file() {
                files.push((p.clone(), *dirty));
                false
            } else { true }
        });
        if files.is_empty() { return; }
        let id = eframe::egui::Id::new(("config_tree", root));
        let mut open = ui.ctx().data_mut(|d| d.get_persisted::<bool>(id).unwrap_or(false));
        let head = crate::dir_row(ui, "工程配置", 0, open, files.len());
        if head.clicked() {
            open = !open;
            ui.ctx().data_mut(|d| d.insert_persisted(id, open));
        }
        if !open { return; }
        for (path, _) in files {
            let dirty = self.editor.tabs.iter().any(|t| t.path == path && t.is_dirty());
            let active = self.editor.active().is_some_and(|t| t.path == path);
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let resp = crate::file_row(ui, &path, 1, active, dirty).on_hover_text(hint(name));
            if resp.clicked() {
                if let Err(e) = self.editor.open(&path) { self.log(e); }
            }
            self.disk_context(&resp, &path, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn predicates() {
        for n in ["stm32.project", "pc13.project", ".target-build", ".pc13-build", ".stm32-groups", "x.ld"] { assert!(config_name(n)); }
        for n in ["a.txt", "x.ld.bak", "stm32.project2"] { assert!(!config_name(n)); }
        let r = Path::new("/p");
        assert!(root_config(Path::new("/p/a.ld"), r));
        assert!(!root_config(Path::new("/p/sub/a.ld"), r));
        assert!(!root_config(Path::new("/q/a.ld"), r));
    }
}
