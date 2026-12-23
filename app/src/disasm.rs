use eframe::egui;
use std::{path::{Path, PathBuf}, process::Command};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
pub fn read(elf: &Path) -> Result<Vec<String>, String> {
    let gcc = crate::builder::gcc_bin()?;
    let dir = gcc.parent().ok_or_else(|| "找不到工具目录".to_string())?;
    let file = elf.file_name().ok_or_else(|| "无效的 ELF 文件名".to_string())?;
    let mut cmd = Command::new(dir.join("arm-none-eabi-objdump.exe"));
    cmd.current_dir(elf.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")))
        .arg("-d").arg("-l").arg(file);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let out = cmd.output().map_err(|e| format!("运行 objdump 失败: {e}"))?;
    if !out.status.success() { return Err(format!("objdump 失败: {}", String::from_utf8_lossy(&out.stderr))); }
    Ok(String::from_utf8_lossy(&out.stdout).lines().map(|s| s.to_string()).collect())
}
#[derive(Default)]
pub struct View { filter: String }
fn is_func_header(line: &str) -> bool { line.contains('<') && line.contains(">:") }
fn func_name(line: &str) -> &str {
    let a = line.find('<').unwrap_or(0);
    let b = line.find(">:").unwrap_or(line.len());
    if b > a { &line[a + 1..b] } else { "" }
}
fn filtered(lines: &[String], q: &str) -> Vec<usize> {
    let q = q.trim();
    if q.is_empty() { return (0..lines.len()).collect(); }
    let ql = q.strip_prefix("0x").filter(|s|!s.is_empty()).unwrap_or(q).to_lowercase();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if is_func_header(&lines[i]) {
            let mut j = i + 1;
            while j < lines.len() && !is_func_header(&lines[j]) { j += 1; }
            if lines[i].to_lowercase().contains(ql.as_str())
                || func_name(&lines[i]).to_lowercase().contains(ql.as_str()) { out.extend(i..j); }
            else { for k in i..j { if lines[k].to_lowercase().contains(ql.as_str()) { out.push(k); } } }
            i = j;
        } else { if lines[i].to_lowercase().contains(ql.as_str()) { out.push(i); } i += 1; }
    }
    out
}
fn marker(s: &str) -> Option<(PathBuf, usize)> {
    let t = s.trim(); let b = t.as_bytes(); let mut i = b.len();
    while i > 0 {
        i -= 1;
        if b[i] == b':' && i + 1 < b.len() && b[i + 1].is_ascii_digit() {
            let mut j = i + 1;
            while j < b.len() && b[j].is_ascii_digit() { j += 1; }
            let rest = t[j..].trim_start();
            if rest.is_empty() || rest.starts_with("(discriminator") {
                if let Ok(line) = t[i + 1..j].parse::<usize>() {
                    let path = &t[..i];
                    if line > 0 && !path.is_empty() { return Some((PathBuf::from(path), line)); }
                }
            }
        }
    }
    None
}
impl View {
    pub fn show(&mut self, ui: &mut egui::Ui, lines: &[String]) -> Option<crate::diagnostics::Location> {
        let changed=ui.horizontal(|ui| {
            ui.label("筛选");
            let changed=ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("函数/地址/指令")).changed();
            ui.weak("点击高亮行打开源码");
            changed
        }).inner;
        let idxs = filtered(lines, &self.filter);
        if idxs.is_empty(){ui.weak("没有匹配的指令");}
        let rh = ui.text_style_height(&egui::TextStyle::Monospace);
        let mut hit = None;
        let mut scroll=egui::ScrollArea::both().id_salt("instructions").max_height(420.).auto_shrink([false, false]);
        if changed {scroll=scroll.vertical_scroll_offset(0.);}
        scroll.show_rows(ui, rh, idxs.len(), |ui, range| {
            for row in range {
                let line = &lines[idxs[row]];
                if let Some((path, ln)) = marker(line) {
                    let resp = ui.add(egui::Label::new(egui::RichText::new(line.as_str()).monospace().color(crate::theme::palette().accent_light)).extend().sense(egui::Sense::click()));
                    if resp.clicked() { hit = Some(crate::diagnostics::Location { path, line: ln, column: 1 }); }
                } else { ui.add(egui::Label::new(egui::RichText::new(line.as_str()).monospace()).extend()); }
            }
        });
        hit
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn markers() {
        let (p, l) = marker("Core/Src/main.c:5").unwrap();
        assert_eq!((p, l), (PathBuf::from("Core/Src/main.c"), 5));
        let (p, l) = marker("D:/中文 路径/main.c:53 (discriminator 1)").unwrap();
        assert_eq!((p, l), (PathBuf::from("D:/中文 路径/main.c"), 53));
        assert!(marker("  10: e3a00001 mov r0, #1").is_none());
    }
    #[test]
    fn filtering() {
        let lines: Vec<String> = ["00000000 <main>:", "   0: b580 push", "   2: 2000 movs", "00000004 <foo>:", "   4: 4770 bx"].iter().map(|s| s.to_string()).collect();
        assert_eq!(filtered(&lines, "main"), vec![0, 1, 2]);
        assert_eq!(filtered(&lines, "2000"), vec![2]);
        assert_eq!(filtered(&lines, "4770"), vec![4]);
    }
}
