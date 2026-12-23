use eframe::egui::{self, Align2, FontId, Sense, Stroke, StrokeKind};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd {
    Undo, Redo, Cut, Copy, Paste, SelectAll, Comment, Definition, Occurrences,
    Find, Replace, Go, Complete, Snippet, Reset,
}

const W: f32 = 232.0;
const H: f32 = 24.0;

fn row(ui: &mut egui::Ui, label: &str, key: &str, enabled: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(
        egui::vec2(W, H),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let v = ui.visuals();
    let cr = egui::CornerRadius::same(2);
    if enabled && r.hovered() {
        ui.painter().rect_filled(rect, cr, v.widgets.hovered.bg_fill);
    }
    if r.has_focus() {
        ui.painter().rect_stroke(
            rect,
            cr,
            Stroke::new(1.0_f32, v.selection.stroke.color),
            StrokeKind::Inside,
        );
    }
    let fg = if enabled { crate::theme::palette().text } else { crate::theme::palette().muted };
    ui.painter().text(
        rect.left_center() + egui::vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        fg,
    );
    ui.painter().text(
        rect.right_center() - egui::vec2(8.0, 0.0),
        Align2::RIGHT_CENTER,
        key,
        FontId::proportional(12.0),
        crate::theme::palette().muted,
    );
    if enabled && r.clicked() {

        true
    } else {
        false
    }
}

fn item(ui: &mut egui::Ui, out: &mut Option<Cmd>, cmd: Cmd, label: &str, key: &str, enabled: bool) {
    if row(ui, label, key, enabled) {
        *out = Some(cmd);
        ui.close_menu();
    }
}

pub fn menu(ui: &mut egui::Ui, c_mode: bool, selected: bool) -> Option<Cmd> {
    let mut out = None;
    ui.set_min_width(W);
    ui.spacing_mut().item_spacing.y = 2.0;

    item(ui, &mut out, Cmd::Undo, "撤销", "Ctrl+Z", true);
    item(ui, &mut out, Cmd::Redo, "重做", "Ctrl+Y", true);
    ui.separator();

    item(ui, &mut out, Cmd::Cut, "剪切", "Ctrl+X", selected);
    item(ui, &mut out, Cmd::Copy, "复制", "Ctrl+C", selected);
    item(ui, &mut out, Cmd::Paste, "粘贴", "Ctrl+V", true);
    ui.separator();

    item(ui, &mut out, Cmd::SelectAll, "全选", "Ctrl+A", true);
    if c_mode {
        item(ui, &mut out, Cmd::Comment, "注释/取消注释", "Ctrl+/", true);
    }
    ui.separator();

    item(ui, &mut out, Cmd::Find, "查找", "Ctrl+F", true);
    item(ui, &mut out, Cmd::Replace, "替换", "Ctrl+H", true);
    item(ui, &mut out, Cmd::Go, "转到行", "Ctrl+G", true);

    if c_mode {
        ui.separator();
        item(ui, &mut out, Cmd::Complete, "代码补全", "Ctrl+J", true);
        item(ui, &mut out, Cmd::Snippet, "插入片段", "Ctrl+Shift+J", true);
        item(ui, &mut out, Cmd::Definition, "转到定义", "F12", true);
        item(ui, &mut out, Cmd::Occurrences, "查找同名标识符", "Shift+F12", true);
    }

    ui.separator();
    item(ui, &mut out, Cmd::Reset, "恢复默认字号", "Ctrl+0", true);
    out
}

pub fn attach(ui:&egui::Ui,r:&mut egui::text_edit::TextEditOutput,c_mode:bool)->Option<Cmd>{
    use egui::text::CCursorRange;
    let id=r.response.id;
    let mut range=r.state.cursor.char_range().unwrap_or_default();
    if r.response.secondary_clicked(){
        r.response.request_focus();
        if let Some(pos)=r.response.interact_pointer_pos(){
            let hit=r.galley.cursor_from_pos(pos-r.galley_pos).ccursor;
            let lo=range.primary.index.min(range.secondary.index);
            let hi=range.primary.index.max(range.secondary.index);
            if lo==hi{
                range=CCursorRange::one(hit);
                r.state.cursor.set_char_range(Some(range));
                r.state.clone().store(ui.ctx(),id);
            }
        }
    }
    let mut chosen=None;
    r.response.context_menu(|ui|{
        chosen=menu(ui,c_mode,range.primary.index!=range.secondary.index);
    });
    if let Some(cmd)=chosen{
        r.response.request_focus();
        ui.ctx().request_repaint();
        match cmd{
            Cmd::Reset=>crate::reading::reset(ui.ctx()),
            _=>return Some(cmd)
        }
    }
    None
}
pub fn key(ui:&egui::Ui,id:egui::Id,key:egui::Key){
    ui.memory_mut(|m|m.request_focus(id));
    ui.input_mut(|i|{
        for pressed in [true,false]{
            i.events.push(egui::Event::Key{key,physical_key:None,pressed,repeat:false,modifiers:egui::Modifiers::CTRL|egui::Modifiers::COMMAND});
        }
    });
}
