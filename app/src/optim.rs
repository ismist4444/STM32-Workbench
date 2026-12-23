//! GCC 优化级别选择器。

use eframe::egui;

pub const LEVELS: [&str; 7] = ["-O0", "-O1", "-O2", "-O3", "-Os", "-Og", "-Ofast"];

const DESCRIPTIONS: [(&str, &str); 7] = [
    ("-O0", "不优化（编译最快，便于调试）"),
    ("-O1", "基础优化（编译较快，体积较小）"),
    ("-O2", "标准优化（发布常用）"),
    ("-O3", "激进优化（速度优先，可能增大代码体积）"),
    ("-Os", "体积优化（尽量减小代码体积）"),
    ("-Og", "调试优化（保留调试信息，便于调试）"),
    ("-Ofast", "极速优化（性能优先，忽略部分严格标准）"),
];

fn level_description(level: &str) -> Option<&'static str> {
    DESCRIPTIONS
        .iter()
        .find_map(|&(flag, description)| (flag == level).then_some(description))
}

fn display_label(level: &str) -> String {
    match level_description(level) {
        Some(description) => format!("{level} — {description}"),
        None => level.to_owned(),
    }
}

pub fn flag(value: &str, debug: bool) -> Result<&'static str, String> {
    let trimmed = value.trim();

    if trimmed.is_empty() {
        return Ok(if debug { "-Og" } else { "-O2" });
    }

    LEVELS
        .iter()
        .copied()
        .find(|level| *level == trimmed)
        .ok_or_else(|| format!("未知的 GCC 优化级别：{value}"))
}

pub fn picker(ui: &mut egui::Ui, value: &mut String, debug: &mut bool) {
    let trimmed = value.trim();
    let selected_level = LEVELS.iter().copied().find(|level| *level == trimmed);

    let selected_text = if let Some(level) = selected_level {
        display_label(level)
    } else if trimmed.is_empty() {
        let fallback = if *debug { "-Og" } else { "-O2" };
        format!("默认：{}", display_label(fallback))
    } else {
        format!("未知：{value}")
    };

    let mut chosen: Option<&'static str> = None;

    egui::ComboBox::from_id_salt("gcc_optimization_level")
        .selected_text(selected_text)
        .width(325.0)
        .height(280.0)
        .show_ui(ui, |ui| {
            for &(level, description) in &DESCRIPTIONS {
                let selected = flag(value,*debug).ok()==Some(level);
                if ui
                    .selectable_label(selected, format!("{level} — {description}"))
                    .clicked()
                {
                    chosen = Some(level);
                }
            }
        });

    if let Some(level) = chosen {
        *value = level.to_owned();
        *debug = level == "-Og";
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptions_cover_all_levels_in_order() {
        assert_eq!(DESCRIPTIONS.len(), LEVELS.len());

        for (&level, &(described_level, description)) in LEVELS.iter().zip(DESCRIPTIONS.iter()) {
            assert_eq!(level, described_level);
            assert!(!description.is_empty());
        }
    }

    #[test]
    fn flag_accepts_all_known_levels() {
        for level in LEVELS {
            assert_eq!(flag(level, false), Ok(level));
            assert_eq!(flag(level, true), Ok(level));
        }
    }

    #[test]
    fn flag_empty_uses_debug_dependent_fallback() {
        assert_eq!(flag("", false), Ok("-O2"));
        assert_eq!(flag("", true), Ok("-Og"));
        assert_eq!(flag("   ", false), Ok("-O2"));
        assert_eq!(flag(" \t\n", true), Ok("-Og"));
    }

    #[test]
    fn flag_trims_known_levels() {
        assert_eq!(flag(" -O3 ", false), Ok("-O3"));
        assert_eq!(flag("\t-Og\n", false), Ok("-Og"));
    }

    #[test]
    fn flag_rejects_unknown_levels() {
        assert!(flag("-O4", false).is_err());
        assert!(flag("O2", true).is_err());
        assert!(flag("--fast", false).is_err());
    }

    #[test]
    fn picker_is_idle_when_not_interacted() {
        let ctx = egui::Context::default();
        let mut value = String::new();
        let mut debug = false;

        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                picker(ui, &mut value, &mut debug);
            });
        });

        assert_eq!(value, "");
        assert!(!debug);
    }

    #[test]
    fn picker_keeps_existing_value_when_idle() {
        let ctx = egui::Context::default();
        let mut value = "-O3".to_owned();
        let mut debug = true;

        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                picker(ui, &mut value, &mut debug);
            });
        });

        assert_eq!(value, "-O3");
        assert!(debug);
    }
}
