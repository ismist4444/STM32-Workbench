use eframe::egui::{self, Context};

#[derive(Default)]
pub struct Dialog {
    pub title: String,
    pub help: String,
    pub input: String,
    pub error: String,
    pub visible: bool,
}

impl Dialog {
    pub fn start(&mut self, title: &str, help: &str, initial: &str) {
        self.title = title.to_owned();
        self.help = help.to_owned();
        self.input = initial.to_owned();
        self.error.clear();
        self.visible = true;
    }

    pub fn show(&mut self, ctx: &Context, busy: bool) -> Option<String> {
        if !self.visible { return None; }
        let confirm = self.help.starts_with("确认");
        let mut result = None;
        let mut open = true;
        egui::Window::new(&self.title).frame(crate::surfaces::frame()).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            crate::surfaces::setup(ui);
            ui.set_min_width(370.);
            ui.label(&self.help);
            let enter = !confirm && !busy && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if !confirm {
                let edit=ui.add(egui::TextEdit::singleline(&mut self.input).margin(egui::Margin::symmetric(9,7)).desired_width(f32::INFINITY));
                edit.request_focus();
            }
            if !self.error.is_empty() {
                ui.colored_label(crate::theme::palette().error, &self.error);
            }
            let (ok,cancel)=crate::surfaces::footer(ui,"确定",!busy);
            if ok || enter{result=Some(if confirm{String::new()}else{self.input.trim().to_owned()});}
            if cancel{self.visible=false;}
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) { self.visible = false; }
        });
        if !open { self.visible = false; }
        if result.is_some() { self.visible = false; }
        result
    }
}
