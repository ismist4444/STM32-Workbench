use eframe::egui::{self,Context,FontFamily,FontId,Key,Modifiers};
const BASE:i32=15;
#[derive(Clone,Copy,PartialEq)]
pub struct Prefs {pub size:i32, pub deng:bool, pub hack:bool}
impl Default for Prefs {fn default()->Self{Self{size:BASE,deng:true,hack:true}}}
impl Prefs{
 fn parse(s:&str)->Option<Self>{
    let mut v=s.split_whitespace();
    Some(Self{size:v.next()?.parse::<i32>().ok()?.clamp(10,32),deng:v.next()?.parse().ok()?,hack:v.next()?.parse().ok()?})
 }
 fn load()->Self{
    #[cfg(not(test))]
    if let Ok(base)=crate::portable::base(){
        if let Ok(text)=std::fs::read_to_string(base.join(".editor-font")){
            return Self::parse(&text).unwrap_or_default()
        }
    }
    Self::default()
 }
 fn store(self,ctx:&Context){
    ctx.data_mut(|d|d.insert_temp(egui::Id::new("editor_prefs"),self));
    #[cfg(not(test))]
    if let Ok(base)=crate::portable::base(){
        let path=base.join(".editor-font");
        let _=std::fs::write(path,format!("{} {} {}\n",self.size,self.deng,self.hack));
    }
    ctx.request_repaint();
 }
 pub fn font(self,ctx:&Context)->FontId{
    let family=FontFamily::Name("Hack".into());
    let available=self.hack && ctx.fonts(|f|f.families().contains(&family));
    FontId::new(self.size as f32,if available{family}else{FontFamily::Monospace})
 }
}
pub fn prefs(ctx:&Context)->Prefs{
 ctx.data_mut(|d|*d.get_temp_mut_or_insert_with(egui::Id::new("editor_prefs"),Prefs::load))
}
pub fn reset(ctx:&Context){
 let mut p=prefs(ctx);p.size=BASE;p.store(ctx);
 ctx.data_mut(|d|d.remove::<f32>(egui::Id::new("wheel_fraction")));
}
pub fn controls(ui:&mut egui::Ui){
 let old=prefs(ui.ctx());
 let mut p=old;
 ui.label("中文界面与注释");
 ui.horizontal(|ui|{ui.selectable_value(&mut p.deng,true,"等线");ui.selectable_value(&mut p.deng,false,"微软雅黑");});
 ui.separator();
 ui.label("代码字体");
 ui.horizontal(|ui|{ui.selectable_value(&mut p.hack,true,"Hack");ui.selectable_value(&mut p.hack,false,"Consolas");});
 ui.horizontal(|ui|{
    if ui.button("−").clicked(){p.size=(p.size-1).max(10)}
    ui.label(format!("{} pt",p.size));
    if ui.button("+").clicked(){p.size=(p.size+1).min(32)}
    if ui.button("重置").clicked(){p.size=BASE}
 });
 ui.small("Ctrl + 滚轮调整字号    Ctrl + 0 恢复");
 if p!=old{
    p.store(ui.ctx());
    if p.deng!=old.deng{crate::theme::install_fonts(ui.ctx());}
 }
}
pub fn input(ui:&egui::Ui,id:egui::Id,enabled:bool)->FontId{
 let ctx=ui.ctx();
 let mut p=prefs(ctx);
 let hover=ui.rect_contains_pointer(ui.available_rect_before_wrap());
 if enabled && (hover || ctx.memory(|m|m.has_focus(id))){
    if ui.input_mut(|i|i.consume_key(Modifiers::COMMAND,Key::Num0)){reset(ctx);p=prefs(ctx);}
    let key_step=ui.input_mut(|i|{
        if i.consume_key(Modifiers::COMMAND,Key::Plus) || i.consume_key(Modifiers::COMMAND,Key::Equals){1}
        else if i.consume_key(Modifiers::COMMAND,Key::Minus){-1}else{0}
    });
    if key_step!=0{p.size=(p.size+key_step).clamp(10,32);p.store(ctx);}
    if hover {
        let key=egui::Id::new("wheel_fraction");
        let mut fraction=ctx.data(|d|d.get_temp::<f32>(key)).unwrap_or_default();
        let steps=ctx.input_mut(|i|{
            let n=crate::zoom38::wheel(&i.events,&mut fraction);
            i.events.retain(|evt|!matches!(evt,egui::Event::MouseWheel{modifiers,..} if modifiers.ctrl));
            n
        });
        ctx.data_mut(|d|d.insert_temp(key,fraction));
        if steps!=0{p.size=(p.size+steps).clamp(10,32);p.store(ctx);}
    }
 }
 p.font(ctx)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn safe_size(){
 assert!(Prefs::parse("x").is_none());
 assert_eq!(Prefs::parse("900 false true").unwrap().size,32);
 assert_eq!(Prefs::parse("-10 true false").unwrap().size,10);
 }
}
