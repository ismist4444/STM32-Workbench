use eframe::egui::{self, Color32, ComboBox, Id, PopupCloseBehavior, RichText, TextEdit, Ui};


/// Compact `＋ 添加外设` dropdown; returns the original `items` index of a clicked available row.
pub fn pick(ui: &mut Ui, package: u32, items: &[(String, String, String, bool)]) -> Option<usize> {
    let salt = ("periph_pick", package);

    let qid = Id::new(("periph_search", package));
    let ctx = ui.ctx().clone();
    let mut query = ctx.data(|d| d.get_temp::<String>(qid)).unwrap_or_default();
    let mut chosen=None;

    ComboBox::from_id_salt(salt)
        .width(210.0)
        .height(370.0)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .selected_text(format!("＋ 添加外设（{}）", items.len()))
        .show_ui(ui, |ui| {
            ui.set_width(355.0);
            ui.add(TextEdit::singleline(&mut query).hint_text("搜索通道或引脚").desired_width(355.0));

            let mut count=0;
            let q = query.trim().to_ascii_lowercase();
            for (i, (label, pins, status, avail)) in items.iter().enumerate() {
                if !q.is_empty() && !label.to_ascii_lowercase().contains(&q) && !pins.to_ascii_lowercase().contains(&q) {
                    continue;
                }
                count+=1;
                let color = if !*avail { Color32::from_gray(130) } else if status == "已配置" { crate::theme::palette().accent_light } else { ui.visuals().text_color() };
                let text = if status.is_empty() { format!("{label}    {pins}") } else { format!("{label}    {pins}    {status}") };
                let tip = format!("{label} · {pins}\n{status}");
                let btn = egui::Button::new(RichText::new(text).color(color))
                    .min_size(egui::vec2(355.0, 24.0))
                    .wrap_mode(egui::TextWrapMode::Truncate);
                let r = ui.add_enabled(*avail, btn).on_hover_text(tip.as_str()).on_disabled_hover_text(tip.as_str());
                if *avail && r.clicked() { chosen = Some(i);query.clear();ui.memory_mut(|m|m.close_popup()); }
            }
            if count==0{ui.weak("当前型号无匹配项");}
        });

    ctx.data_mut(|d| { d.insert_temp(qid, query); });

    chosen
}
