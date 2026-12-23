use eframe::egui;
use std::path::Path;
fn check(name: &str, path: &Path) -> (String, bool, String) {
    let ok = std::fs::metadata(path).map(|m| m.is_file() && m.len() > 0).unwrap_or(false);
    (name.to_owned(), ok, path.display().to_string())
}
pub fn inspect(gcc_dir: &Path, ocd_dir: &Path, project: &Path) -> Vec<(String, bool, String)> {
    let mut rows = Vec::with_capacity(10);
    for t in ["gcc", "objcopy", "size", "nm", "objdump", "gdb"] {
        let exe = format!("arm-none-eabi-{t}.exe");
        rows.push(check(&exe, &gcc_dir.join(&exe)));
    }
    rows.push(check("openocd.exe", &ocd_dir.join("openocd.exe")));
    let scripts = ocd_dir.parent().unwrap_or(Path::new(".")).join("openocd").join("scripts");
    let name=if crate::profile::Profile::draft(project).is_ok_and(|c|c.probe==1){"cmsis-dap.cfg"}else{"stlink.cfg"};
    rows.push(check(name, &scripts.join("interface").join(name)));
    rows.push(check("stm32f1x.cfg", &scripts.join("target/stm32f1x.cfg")));
    rows.push(check("STM32F103C8_FLASH.ld", &project.join("STM32F103C8_FLASH.ld")));
    rows
}
pub fn show(ui: &mut egui::Ui, rows: &[(String, bool, String)]) {
    use crate::theme::palette;
    let good=rows.iter().filter(|(_,ok,_)|*ok).count();
    let summary=if rows.is_empty(){"尚未检查".into()}else{format!("{good} / {} 项可用",rows.len())};
    crate::surfaces::section(ui,&summary,"仅检查文件存在且非空，不连接开发板。悬停文件名可查看完整路径。");
    ui.separator();
    egui::Grid::new("tool_health").min_col_width(70.).spacing([14.,5.]).show(ui,|ui|{
        for (name,ok,path) in rows{
            let color=if *ok{palette().accent_light}else{palette().error};
            ui.add_sized([255.,26.],egui::Label::new(egui::RichText::new(name).monospace().color(palette().text_dim)).truncate().halign(egui::Align::Min)).on_hover_text(path);
            ui.colored_label(color,if *ok{"已找到"}else{"缺失或为空"});
            if ui.small_button("复制路径").on_hover_text(path).clicked(){ui.ctx().copy_text(path.to_owned());}
            ui.end_row();
        }
    });
    ui.separator();
}
#[cfg(test)]
mod tests {
    use super::*;
    fn find(rows: &[(String, bool, String)], key: &str) -> bool {
        rows.iter().find(|r| r.0 == key).expect(key).1
    }
    #[test]
    fn inspect_is_read_only_and_flags_missing_or_empty() {
        let root = std::env::temp_dir().join(format!("envcheck_{}", std::process::id()));
        let (gcc, ocd, project) = (root.join("gcc"), root.join("ocd/bin"), root.join("proj"));
        let scripts = root.join("ocd/openocd/scripts");
        for d in [&gcc, &ocd, &project, &scripts.join("interface"), &scripts.join("target")] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(gcc.join("arm-none-eabi-gcc.exe"), b"nonempty").unwrap();
        std::fs::write(gcc.join("arm-none-eabi-size.exe"), b"").unwrap();
        let rows = inspect(&gcc, &ocd, &project);
        assert_eq!(rows.len(), 10);
        assert!(find(&rows, "arm-none-eabi-gcc.exe"));
        assert!(!find(&rows, "arm-none-eabi-size.exe"));
        assert!(!find(&rows, "openocd.exe") && !find(&rows, "stlink.cfg") && !find(&rows, "stm32f1x.cfg"));
        assert!(!find(&rows, "STM32F103C8_FLASH.ld"));
        for key in ["objcopy","nm","objdump","gdb"] { std::fs::write(gcc.join(format!("arm-none-eabi-{key}.exe")), b"x").unwrap(); }
        for (d, f) in [(&gcc, "arm-none-eabi-size.exe"), (&ocd, "openocd.exe"), (&scripts.join("interface"), "stlink.cfg"), (&scripts.join("target"), "stm32f1x.cfg"), (&project, "STM32F103C8_FLASH.ld")] {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        let rows = inspect(&gcc, &ocd, &project);
        assert!(rows.iter().all(|r| r.1 && !r.2.is_empty()));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
