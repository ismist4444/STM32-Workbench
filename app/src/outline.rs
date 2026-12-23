// Rust 2021 + eframe 0.31 侧栏函数浏览器（260 宽由调用方布局，纵向滚动由调用方处理）
use eframe::egui;

const ROW_H: f32 = 26.0;

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn row(ui: &mut egui::Ui, path: &str, name: &str, line: usize, on: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), egui::Sense::click());
    let vis = ui.visuals();
    if resp.hovered() {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(4), vis.widgets.hovered.weak_bg_fill);
    } else if on {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(4), vis.faint_bg_color);
    }
    let cy = rect.center().y;
    let p = ui.painter();
    p.text(egui::pos2(rect.left() + 8.0, cy), egui::Align2::LEFT_CENTER, "f", egui::FontId::monospace(12.0), crate::theme::palette().accent_light);
    let number=p.text(egui::pos2(rect.right() - 6.0, cy), egui::Align2::RIGHT_CENTER, format!("第 {} 行", line), egui::FontId::proportional(10.5), crate::theme::palette().muted);
    let x0 = rect.left() + 22.0;
    let clip = egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2((number.left() - 6.0).max(x0), rect.bottom()));
    let fg = if on { crate::theme::palette().text } else { crate::theme::palette().text_dim };
    let mut job=egui::text::LayoutJob::simple_singleline(format!("{}()",name),egui::FontId::proportional(12.5),fg);
    job.wrap.max_width=clip.width();
    job.wrap.max_rows=1;
    job.wrap.break_anywhere=true;
    let label=ui.fonts(|fonts|fonts.layout_job(job));
    p.with_clip_rect(clip).galley(egui::pos2(x0,cy-label.size().y*0.5),label,fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{}\n{}()  第 {} 行", path, name, line))
        .clicked()
}

pub fn show(
    ui: &mut egui::Ui,
    files: &[(String, Vec<(String, usize)>)],
    query: &str,
    active: &str,
) -> Option<(String, usize)> {
    let q = query.trim().to_lowercase();
    let mut picked = None;
    let mut shown = 0usize;
    ui.spacing_mut().item_spacing.y = 1.0;
    for (path, funcs) in files {
        let path_hit = !q.is_empty() && path.to_lowercase().contains(&q);
        let items: Vec<&(String, usize)> = funcs
            .iter()
            .filter(|(n, _)| q.is_empty() || path_hit || n.to_lowercase().contains(&q))
            .collect();
        if items.is_empty() {
            continue;
        }
        shown += items.len();
        let title = egui::RichText::new(format!("{} ({})", file_name(path), items.len())).size(13.).strong().color(crate::theme::palette().text);
        egui::CollapsingHeader::new(title)
            .id_salt(("functions",path.as_str()))
            .default_open(true)
            .open(if q.is_empty() { None } else { Some(true) })
            .show(ui, |ui| {
                for (name, line) in items {
                    let on = path.as_str() == active;
                    if row(ui, path, name, *line, on) {
                        picked = Some((path.clone(), *line));
                    }
                }
            });
    }
    if shown == 0 {
        ui.add_space(18.0);
        ui.vertical_centered(|ui| {
            let hint = if q.is_empty() { "暂无函数定义" } else { "未找到匹配的函数" };
            ui.label(egui::RichText::new(hint).size(12.0).color(crate::theme::palette().muted));
        });
    }
    picked
}

use std::{path::Path,sync::mpsc::{self,Receiver,TryRecvError}};
type List=Vec<(String, Vec<(String,usize)>)>;
#[derive(Default)]
pub struct Index {
    files:List,
    task:Option<Receiver<Result<List,String>>>,
    loaded:bool,
    error:Option<String>,
    revision:Option<u64>,
}
fn scan(root:&Path)->Result<List,String>{
    let profile=crate::profile::Profile::draft(root)?;
    let groups=crate::group::Groups::load(root)?;
    let files=crate::builder::sources(root,&profile,&groups)?;
    let mut list=vec![];
    for rel in files {
        let data=std::fs::read(root.join(&rel)).map_err(|e|format!("读取 {rel} 失败 · {e}"))?;
        let functions=crate::functions::list(&String::from_utf8_lossy(&data));
        list.push((rel,functions));
    }
    Ok(list)
}
impl Index{
    pub fn show(&mut self,ui:&mut egui::Ui,root:&Path,editor:&crate::editor::Editor,query:&str,active:&str)->Option<(String,usize)>{
        if !self.loaded{
            let task=self.task.get_or_insert_with(||{
                let root=root.to_owned();
                let(tx,rx)=mpsc::channel();
                std::thread::spawn(move||{let _=tx.send(scan(&root));});rx
            });
            let result=match task.try_recv(){
                Ok(r)=>r,
                Err(TryRecvError::Disconnected)=>Err("函数索引中断，请刷新".into()),
                Err(TryRecvError::Empty)=>{ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));ui.spinner();return None}
            };
            self.loaded=true;
            self.task=None;
            match result {Ok(list)=>self.files=list,Err(e)=>self.error=Some(e)}
        }
        if let Some(e)=&self.error{ui.colored_label(crate::theme::palette().error,e);return None}
        if self.revision!=Some(editor.revision){
            for (file,items) in &mut self.files{
                let path=root.join(file.as_str());
                if let Some(t)=editor.tabs.iter().find(|t|t.path==path){
                    *items=crate::functions::list(&t.content);
                }
            }
            self.revision=Some(editor.revision);
        }
        egui::Frame::new().inner_margin(egui::Margin::symmetric(9,2)).show(ui,|ui|{
            ui.set_min_width(ui.available_width());
            show(ui,&self.files,query,active)
        }).inner
    }
}
