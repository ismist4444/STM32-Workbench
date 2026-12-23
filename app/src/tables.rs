use eframe::egui::{self, RichText, Ui};
#[derive(Default)]
pub struct Tables {
    tab: Tab,
    filter: String,
    key: Key,
    asc: bool,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum Tab { #[default] Sections, Symbols }
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum Key { Name, Address, #[default] Size }
struct Row<'a> { name: &'a str, addr: u64, size: u64 }
impl Tables {
    pub fn show(&mut self, ui: &mut Ui, r: &crate::analysis::Report) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, Tab::Sections, "段表");
            ui.selectable_value(&mut self.tab, Tab::Symbols, "符号");
        });
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("筛选名称/地址/大小"));
        let f = self.filter.trim().to_lowercase();
        let mut rows: Vec<Row<'_>> = match self.tab {
            Tab::Sections => r.sections.iter().map(|(n, a, s)| Row { name: n, addr: *a, size: *s }).collect(),
            Tab::Symbols => r.symbols.iter().map(|(n, s, a)| Row { name: n, addr: *a, size: *s }).collect(),
        };
        rows.retain(|x| keep(x, &f));
        sort_rows(&mut rows, self.key, self.asc);
        egui::ScrollArea::both().id_salt("memory_rows").max_height(300.0).show(ui, |ui| {
            egui::Grid::new("tables_grid").striped(true).num_columns(3).show(ui, |ui| {
                self.head(ui, Key::Name, "名称");
                self.head(ui, Key::Address, "地址");
                self.head(ui, Key::Size, "大小");
                ui.end_row();
                for x in &rows {
                    let (tag, color) = region_label(x.addr,r.flash_base,r.flash_cap,r.ram_base,r.ram_cap);
                    ui.horizontal(|ui| {
                        ui.label(x.name);
                        ui.label(RichText::new(tag).size(11.0).color(color));
                    });
                    ui.monospace(format!("0x{:08X}", x.addr));
                    ui.monospace(format!("{} B", x.size));
                    ui.end_row();
                }
            });
        });
    }
    fn head(&mut self, ui: &mut Ui, key: Key, text: &str) {
        let mark = if self.key == key { if self.asc { " ▲" } else { " ▼" } } else { "" };
        if ui.selectable_label(self.key == key, format!("{text}{mark}")).clicked() {
            if self.key == key { self.asc = !self.asc; } else { self.key = key; self.asc = key != Key::Size; }
        }
    }
}
#[cfg(test)]
fn label(a:u64)->(&'static str,egui::Color32){region_label(a,0x08000000,65536,0x20000000,20480)}
fn region_label(a: u64,f:u64,fs:u64,r:u64,rs:u64) -> (&'static str, egui::Color32) {
    if (f..f+fs).contains(&a) { ("Flash", crate::theme::palette().amber) }
    else if (r..r+rs).contains(&a) { ("RAM", crate::theme::palette().green) }
    else { ("其他", crate::theme::palette().muted) }
}
fn keep(x: &Row<'_>, f: &str) -> bool {
    f.is_empty() || x.name.to_lowercase().contains(f) || format!("{:#010x}", x.addr).contains(f) || x.size.to_string().contains(f)
}
fn sort_rows(rows: &mut [Row<'_>], key: Key, asc: bool) {
    rows.sort_by(|a, b| {
        let o = match key {
            Key::Name => a.name.cmp(b.name),
            Key::Address => a.addr.cmp(&b.addr),
            Key::Size => a.size.cmp(&b.size),
        };
        if asc { o } else { o.reverse() }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    fn row(name: &str, addr: u64, size: u64) -> Row<'_> { Row { name, addr, size } }
    #[test]
    fn defaults_labels_and_filter() {
        let t = Tables::default();
        assert_eq!((t.tab, t.key, t.asc), (Tab::Sections, Key::Size, false));
        assert_eq!(label(0x0800_0000).0, "Flash");
        assert_eq!(label(0x0800_FFFF).0, "Flash");
        assert_eq!(label(0x0801_0000).0, "其他");
        assert_eq!(label(0x2000_4FFF).0, "RAM");
        assert_eq!(label(0x2000_5000).0, "其他");
        let x = row("Main", 0x2000_0000, 12);
        assert!(keep(&x, "main") && keep(&x, "20000000") && keep(&x, "12"));
        assert!(!keep(&x, "flash"));
    }
    #[test]
    fn stable_sorting() {
        let mut v = vec![row("a", 0x2000_0000, 4), row("b", 0x0800_0000, 4), row("c", 0x0800_0000, 9)];
        sort_rows(&mut v, Key::Size, false);
        assert_eq!(v.iter().map(|r| r.name).collect::<Vec<_>>(), ["c", "a", "b"]);
        sort_rows(&mut v, Key::Address, true);
        assert_eq!(v.iter().map(|r| r.name).collect::<Vec<_>>(), ["c", "b", "a"]);
    }
}
