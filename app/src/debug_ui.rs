use crate::{IdeApp, debugger::{self,Action},watch::Watch};
use eframe::egui;
use std::sync::mpsc::{self,Sender,Receiver,TryRecvError};
#[derive(Default)]
pub struct DebugUi {
 pub visible:bool, consent:bool, tx:Option<Sender<Action>>, rx:Option<Receiver<String>>,
 point:String,var:String,state:String, note:String, bp:bool, watch:Watch,
}
impl DebugUi {
 pub fn reset_build(&mut self){
    self.note.clear(); self.consent=false;
 }
 pub fn gutter(&mut self,ui:&mut egui::Ui,rect:egui::Rect,path:&std::path::Path,lines:usize){
    let file=path.to_string_lossy().replace('\\',"/");
    let h=rect.height()/lines.max(1) as f32;
    let prefix=format!("{file}:");
    let selected=self.point.split(',').filter_map(|s|s.trim().strip_prefix(&prefix)?.parse::<usize>().ok());
    for n in selected.filter(|&n|n>0&&n<=lines){
        let pos=egui::pos2(rect.left()-7.,rect.top()+(n as f32-0.5)*h);
        ui.painter().circle_filled(pos,4.5,if self.bp{crate::theme::palette().error}else{crate::theme::palette().amber});
    }
    if self.busy()||crate::symbol::breakpoint(&format!("{prefix}1")).is_err(){return}
    let area=egui::Rect::from_min_max(rect.min-egui::vec2(12.,0.),rect.max);
    let r=ui.interact(area,ui.id().with("breakpoint"),egui::Sense::click())
        .on_hover_text("选择或清除候选断点，连接后在调试会话中设置");
    if r.clicked(){
        if let Some(pos)=r.interact_pointer_pos(){
            let n=1+((pos.y-rect.top())/h) as usize;
            let mut points=self.point.split(',').map(str::trim).filter(|s|!s.is_empty()).map(str::to_owned).collect::<Vec<_>>();
            let key=format!("{prefix}{n}");
            if points.contains(&key){points.retain(|s|*s!=key);}
            else if points.len()<4{points.push(key);}
            else{self.note="最多 4 个断点".into();self.visible=true;return;}
            self.point=points.join(", ");
            self.reset_build();
        }
    }
 }

 pub fn busy(&self)->bool {self.rx.is_some()}
 fn poll(&mut self,ctx:&egui::Context){
    while let Some(rx)=&self.rx {
        match rx.try_recv(){
            Ok(s)=>match s.as_str(){
                "HALTED"=>{self.state=s;self.watch=Watch::default()},
                "RUNNING"=>self.state=s,
                "BP ON"=>self.bp=true,"BP OFF"=>self.bp=false,
                _ if s.starts_with("WATCH ")||s.contains("^done,")=>{
                    self.watch.feed(&s);
                },
                _=>self.note=s,
            },
            Err(TryRecvError::Empty)=>{ctx.request_repaint_after(std::time::Duration::from_millis(50));break},
            Err(_)=>{self.rx=None;self.tx=None;self.state.clear();self.bp=false;self.consent=false;}
        }
    }
 }
}
impl IdeApp {
 pub(crate) fn debug_window(&mut self,ctx:&egui::Context,busy:bool){
    let d=&mut self.tools.debug;
    let prev = (d.state.clone(),d.note.clone());
    d.poll(ctx);
    if d.state != prev.0 || d.note != prev.1 {
        let msg = format!("[调试] {} {}",d.state,d.note);
        self.log(msg);
    }
    let d=&mut self.tools.debug;
    if !d.visible{return}
    let fresh=self.last_build.as_ref().filter(|b|b.ok&&!b.stale&&b.revision==self.editor.revision&&b.elf.is_some());
    let mut go=None;
    egui::Window::new("调试会话").frame(crate::surfaces::frame()).default_width(495.).vscroll(true).show(ctx,|ui|{
      crate::surfaces::setup(ui);
      ui.horizontal(|ui|{
        ui.colored_label(crate::theme::palette().text,crate::profile::Profile::draft(&self.project).map(|p|format!("{}   /   {}   /   SWD",p.device().name,p.probe_name())).unwrap_or_default());
        if !d.busy() && ui.button("关闭").clicked(){d.visible=false;d.consent=false;}
      });
      ui.separator();
      if let Some(tx)=&d.tx {
        let halt=d.state=="HALTED";
        let run=d.state=="RUNNING";
        ui.label(if halt{"已暂停 · 观测值取自当前停点"}else if run{"运行中 · 暂停后刷新观测值"}else{"正在连接并核对板上固件…"});
        if fresh.is_none(){ui.colored_label(crate::theme::palette().amber,"源码已改动，本次调试仍使用连接时的固件。");}
        ui.horizontal_wrapped(|ui|{
            for (enabled,label,action) in [(halt,"继续",Action::Continue),(run,"暂停",Action::Pause),(halt,"步入",Action::Into),(halt,"步过",Action::Over),(halt,if d.bp{"移除断点"}else{"设置断点"},Action::Break(!d.bp)),(true,"断开",Action::Disconnect)]{
                if ui.add_enabled(enabled,egui::Button::new(label)).clicked(){let _=tx.send(action);}
            }
        });
        if halt{
            ui.monospace(format!("断点  {}",if d.point.is_empty(){"main"}else{&d.point}));
            go=d.watch.show(ui,&d.var);
        }
      } else if d.busy(){ui.spinner();}
      else if let Some(b)=fresh.filter(|_|!busy&&!self.panel.visible&&!self.tools.settings.visible) {
        ui.label(format!("构建 #{}  ·  {}",b.job,b.elf.as_ref().unwrap().file_name().unwrap().to_string_lossy()));
        ui.horizontal(|ui|{ui.label("断点");if ui.add(egui::TextEdit::singleline(&mut d.point).desired_width(340.).hint_text("main 或 Core/Src/main.c:5")).changed(){d.note.clear();}});
        ui.horizontal(|ui|{ui.label("监视");if ui.add(egui::TextEdit::singleline(&mut d.var).desired_width(340.).hint_text("fast_count, slow_count")).changed(){d.note.clear();}});
        ui.small("点行号切换断点，留空使用 main。英文逗号分隔，最多 4 个断点、8 个变量。");
        let offline=ui.button("离线解析符号").clicked();
        ui.separator();
        ui.checkbox(&mut d.consent,"允许暂停开发板并核对固件（不会下载，断开时尝试恢复）");
        let live=crate::surfaces::primary(ui,"连接并暂停",d.consent);
        if live||offline{
            let point=if d.point.is_empty(){String::from("main")}else{d.point.clone()};let watch=d.var.clone();
            let project=self.project.clone();let elf=b.elf.clone().unwrap();
            let (out,rx)=mpsc::channel();let (tx,input)=mpsc::channel();
            d.rx=Some(rx); d.tx=live.then_some(tx);d.note.clear();d.consent=false;
            std::thread::spawn(move||{
                let result=if live{debugger::session(project,elf,point,watch,input,out.clone()).map(|_|"调试已结束".to_owned())}else{debugger::preview(&project,&elf,&point,&watch)};
                let _=out.send(result.unwrap_or_else(|e|format!("调试失败 · {e}")));
            });
            ctx.request_repaint();
        }
      } else {ui.label("请先保存文件、关闭工程设置并按 F7 成功构建。");d.consent=false;}
      if !d.note.is_empty() && (fresh.is_some() || d.note.starts_with("调试失败")){ui.separator();egui::ScrollArea::vertical().max_height(120.).show(ui,|ui|{ui.label(&d.note);});}
    });
    if let Some(loc)=go{self.navigate(loc)}
 }
}
