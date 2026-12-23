use eframe::egui::{self, RichText, Ui};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct Plan { pub c: Vec<String>, pub asm: Vec<String>, pub ld: String, pub flags: Vec<String>, pub excluded: Vec<String>, pub output: String }

fn bn(s: &str) -> String { Path::new(s).file_name().and_then(|x| x.to_str()).unwrap_or(s).to_ascii_lowercase() }

fn warns(p: &Plan) -> Vec<String> {
    let mut w = Vec::new();
    if p.asm.len() > 1 { w.push(format!("存在多个汇编文件，请检查启动汇编是否重复：{} 个", p.asm.len())); }
    let sys = p.c.iter().filter(|s| { let b = bn(s); b.starts_with("system_stm32") && b.ends_with(".c") }).count();
    if sys > 1 { w.push(format!("system_stm32*.c 候选不唯一：{} 个", sys)); }
    let mut m: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for s in p.c.iter().chain(p.asm.iter()) { m.entry(bn(s)).or_default().insert(s.clone()); }
    for (b, ps) in m { if ps.len() > 1 { w.push(format!("同名不同路径：{}（{} 处）", b, ps.len())); } }
    w
}

fn fgroups(fs: &[String]) -> (Vec<String>, Vec<String>, Vec<String>) {
    let (mut d, mut i, mut o) = (Vec::new(), Vec::new(), Vec::new());
    for f in fs { if f.starts_with("-D") { d.push(f.clone()); } else if f.starts_with("-I") { i.push(f.clone()); } else { o.push(f.clone()); } }
    (d, i, o)
}

fn cgroups(c: &[String]) -> BTreeMap<String, Vec<String>> {
    let mut g: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for s in c {
        let p = Path::new(s);
        let dir = p.parent().and_then(|x| x.to_str()).filter(|x| !x.is_empty()).unwrap_or(".").to_string();
        let f = p.file_name().and_then(|x| x.to_str()).unwrap_or(s).to_string();
        g.entry(dir).or_default().push(f);
    }
    for v in g.values_mut() { v.sort(); } g
}

fn list(ui: &mut Ui, xs: &[String]) {
    if xs.is_empty() { ui.label("（无）"); } else { for s in xs { ui.label(RichText::new(s).monospace()); } }
}

fn row(ui: &mut Ui, k: &str, xs: &[String]) {
    ui.label(RichText::new(k).strong());
    if xs.is_empty() { ui.label("（无）"); } else { ui.horizontal_wrapped(|ui| { for s in xs { ui.label(RichText::new(s).monospace()); } }); }
}

impl Plan {
    pub fn show(&self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().max_height(480.).show(ui, |ui| {
            let ws = warns(self);
            if !ws.is_empty() {
                ui.label(RichText::new("警告（仅提示，不自动修改）").strong().color(crate::theme::palette().amber));
                for w in &ws { ui.label(RichText::new(w).color(crate::theme::palette().error)); }
                ui.separator();
            }
            ui.label(RichText::new(format!("参与编译的 C 文件（{}）", self.c.len())).strong());
            if self.c.is_empty() { ui.label("（无）"); }
            for (dir, fs) in cgroups(&self.c) {
                egui::CollapsingHeader::new(format!("{}（{}）", dir, fs.len())).default_open(true).show(ui, |ui| {
                    for f in &fs { ui.label(RichText::new(f).monospace()); }
                });
            }
            ui.separator();
            ui.label(RichText::new(format!("启动汇编（{}）", self.asm.len())).strong()); list(ui, &self.asm);
            ui.label(RichText::new("链接脚本").strong());
            ui.label(RichText::new(if self.ld.is_empty() { "（未指定）" } else { self.ld.as_str() }).monospace());
            ui.label(RichText::new("输出名称").strong());
            ui.label(RichText::new(if self.output.is_empty() { "（未指定）" } else { self.output.as_str() }).monospace());
            ui.separator();
            let (d, i, o) = fgroups(&self.flags);
            ui.label(RichText::new("编译选项").strong());
            row(ui, "宏定义", &d); row(ui, "包含路径", &i); row(ui, "其他", &o);
            ui.separator();
            ui.label(RichText::new(format!("排除文件（{}）", self.excluded.len())).strong()); list(ui, &self.excluded);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(c: &[&str], asm: &[&str]) -> Plan { Plan { c: c.iter().map(|s| s.to_string()).collect(), asm: asm.iter().map(|s| s.to_string()).collect(), ..Default::default() } }
    #[test] fn warns_multi() { let x = p(&["a/system_stm32f4.c", "b/System_STM32F4.c"], &["a/startup.s", "b/startup.S"]); let w = warns(&x); assert!(w.iter().any(|s| s.contains("启动汇编"))); assert!(w.iter().any(|s| s.contains("system_stm32"))); assert!(w.iter().any(|s| s.contains("同名不同路径"))); }
    #[test] fn warns_dup_case_path() { let x = p(&["A/Main.c", "b/main.c"], &[]); assert!(warns(&x).iter().any(|s| s.contains("同名不同路径"))); }
    #[test] fn no_auto_change_and_same_path() { let x = p(&["a/main.c", "a/main.c"], &[]); let w = warns(&x); assert!(w.is_empty()); assert_eq!(x.c.len(), 2); }
    #[test] fn flags_grouped() { let f: Vec<String> = vec!["-DFOO".into(), "-Iinc".into(), "-O2".into(), "-Wall".into()]; let (d, i, o) = fgroups(&f); assert_eq!((d.len(), i.len(), o.len()), (1, 1, 2)); }
    #[test] fn c_grouped_by_dir() { let x = p(&["b/x.c", "a/z.c", "a/y.c"], &[]); let g = cgroups(&x.c); assert_eq!(g["a"].join(","), "y.c,z.c"); assert_eq!(g["b"].join(","), "x.c"); }
}
