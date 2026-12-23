use eframe::egui;
use crate::theme::palette;
use egui::{Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin, RichText, Sense, Stroke, TextWrapMode, TextStyle, Vec2};

pub fn frame() -> Frame {
    Frame::new()
        .fill(palette().panel_alt)
        .stroke(Stroke::new(1.0_f32, crate::theme::palette().surface_active))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(18, 14))
        .shadow(egui::epaint::Shadow {
            offset: [0, 8],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(110),
        })
}

pub fn tabs(ui: &mut egui::Ui, labels: &[&str], index: &mut usize) {
    let font = FontId::proportional(13.5);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 36.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                for (i, label) in labels.iter().enumerate() {
                    let selected = *index == i;
                    let width = ui.painter().layout_no_wrap((*label).to_owned(), font.clone(), palette().text).size().x;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::click());
                    if resp.clicked() {
                        *index = i;
                    }
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                    let color = if selected {
                        palette().text
                    } else if resp.hovered() {
                        palette().text
                    } else {
                        palette().text_dim
                    };
                    let mut rt = RichText::new(*label).font(font.clone()).color(color);
                    if selected {
                        rt = rt.strong();
                    }
                    let galley = egui::WidgetText::from(rt).into_galley(
                        ui,
                        Some(TextWrapMode::Extend),
                        f32::INFINITY,
                        TextStyle::Body,
                    );
                    let pos = egui::pos2(rect.left(), rect.center().y - galley.size().y * 0.5);
                    let painter = ui.painter();
                    painter.galley(pos, galley, color);
                    if selected {
                        let bar = egui::Rect::from_min_size(
                            egui::pos2(rect.left(), rect.bottom() - 2.0),
                            Vec2::new(rect.width(), 2.0),
                        );
                        painter.rect_filled(bar, CornerRadius::same(1), palette().accent);
                    }
                }
            },
        );
    });
}

pub fn primary(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    let button=egui::Button::new(RichText::new(label).size(14.).color(palette().accent_text).strong())
        .min_size(egui::vec2(98.,32.)).fill(palette().accent).stroke(Stroke::NONE);
    ui.add_enabled(enabled,button).on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub fn section(ui: &mut egui::Ui, title: &str, description: &str) {
    ui.scope(|ui| {
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).size(15.0).strong().color(palette().text));
            let description = description.trim();
            if !description.is_empty() {
                ui.add(
                    egui::Label::new(RichText::new(description).size(12.5).color(palette().text_dim))
                        .wrap(),
                );
            }
        });
    });
}

pub fn setup(ui:&mut egui::Ui){
    let s=ui.spacing_mut();
    s.item_spacing=egui::vec2(10.,9.);
    s.button_padding=egui::vec2(13.,6.);
    s.interact_size.y=30.;
    ui.visuals_mut().widgets.inactive.weak_bg_fill=crate::theme::palette().surface_hover;
}

pub fn footer(ui:&mut egui::Ui,label:&str,enabled:bool)->(bool,bool){
    ui.add_space(4.);
    ui.separator();
    let mut confirm=false;
    let mut cancel=false;
    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
        confirm=primary(ui,label,enabled);
        cancel=ui.add(egui::Button::new("取消").min_size(Vec2::new(74.,32.))).clicked();
    });
    (confirm,cancel)
}

pub fn path(ui:&mut egui::Ui,path:&str){
    ui.add(egui::Label::new(RichText::new(path).color(palette().text_dim).size(13.)).truncate()).on_hover_text(path);
}

pub fn template(ui:&mut egui::Ui,kind:usize,selected:bool,width:f32)->bool{
    use crate::theme::*;
    let (rect,response)=ui.allocate_exact_size(egui::vec2(width,74.),Sense::click());
    let p=ui.painter();
    let edge=if selected{palette().accent}else if response.hovered(){palette().muted}else{palette().surface_active};
    let fill=if selected{crate::theme::palette().surface_active}else if response.hovered(){palette().surface_hover}else{palette().surface};
    p.rect(rect,8,fill,stroke(1.,edge),egui::StrokeKind::Inside);
    let origin=rect.left_top();
    let icon=origin+egui::vec2(24.,25.);
    let color=if selected{palette().accent_light}else{palette().text_dim};
    if kind==2{
        for y in [-6.,0.,6.]{p.hline(icon.x-8.0..=icon.x+8.0,icon.y+y,stroke(2.,color));}
    }else if kind==1{
        p.circle_stroke(icon,6.,stroke(1.5,color));
        for i in 0..8{
            let v=Vec2::angled(i as f32*std::f32::consts::FRAC_PI_4);
            p.line_segment([icon+v*9.,icon+v*11.],stroke(1.3,color));
        }
    }else{
        p.rect_stroke(egui::Rect::from_center_size(icon,egui::vec2(15.,19.)),2,stroke(1.4,color),egui::StrokeKind::Inside);
        for y in [-3.,1.,5.]{p.hline(icon.x-4.0..=icon.x+if y==5.{0.}else{4.},icon.y+y,stroke(1.,color));}
    }
    let family=if ui.fonts(|f|f.families().contains(&bold_family())){bold_family()}else{egui::FontFamily::Proportional};
    p.text(origin+egui::vec2(44.,24.),egui::Align2::LEFT_CENTER,["空白工程","LED 闪烁","FreeRTOS","虚拟实验板"][kind],FontId::new(15.,family),palette().text);
    p.text(origin+egui::vec2(14.,52.),egui::Align2::LEFT_CENTER,["main.c 与 main.h","LED 驱动与延时","双任务与调度器","按键、LED、ADC 与串口"][kind],FontId::proportional(13.),palette().text_dim);
    let dot=rect.right_top()+egui::vec2(-20.,23.);
    p.circle_stroke(dot,6.,stroke(1.4,if selected{palette().accent}else{palette().subtle}));
    if selected{p.circle_filled(dot,3.,palette().accent);}
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
