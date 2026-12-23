use std::path::PathBuf; use eframe::egui::{self, RichText}; use crate::{diagnostics::Location, mi::field};
#[derive(Default)]
pub struct Watch { values:std::collections::BTreeMap<String,String>, value:Option<String>, regs: [Option<String>; 3], frames: Vec<Frame> }
#[derive(Default, Clone)]
struct Frame { level: u32, func: String, file: String, line: u32 }
fn base(p:&str)->&str{p.rsplit(|c|c=='/'||c=='\\').next().unwrap_or(p)}
impl Watch {
    pub fn feed(&mut self, line:&str){
        if let Some((name,value))=line.strip_prefix("WATCH ").and_then(|s|s.split_once(' ')){self.values.insert(name.into(),value.into());return;}
        if line.contains("^done,value="){self.value=field(line,"value");}
        if let Some(st)=line.split_once(",stack=").map(|x|x.1) {
            self.frames.clear();
            for p in st.split("frame={").skip(1) {
                let b=p.split('}').next().unwrap_or(p);
                let file=match field(b,"file"){Some(f) if !f.is_empty()=>f,_=>continue};
                let func=field(b,"func").unwrap_or_default();
                let line=field(b,"line").and_then(|x|x.parse::<u32>().ok()).unwrap_or(0);
                let level=field(b,"level").and_then(|x|x.parse::<u32>().ok()).unwrap_or(0);
                self.frames.push(Frame{level,func,file,line});
            }
            self.frames.sort_by_key(|f|f.level);
        }
        if let Some(r)=line.split_once(",register-values=").map(|x|x.1){
            for p in r.split('{').skip(1){
                let b=p.split('}').next().unwrap_or(p);
                let n=field(b,"number").and_then(|x|x.parse::<u8>().ok());
                if let (Some(n),Some(v))=(n,field(b,"value")){ match n{13=>self.regs[0]=Some(v),14=>self.regs[1]=Some(v),15=>self.regs[2]=Some(v),_=>{}} }
            }
        }
    }
    pub fn show(&self, ui:&mut egui::Ui,var:&str)->Option<Location>{
        let mut pick=None;
        ui.group(|ui|{
            ui.set_min_width(240.0); ui.spacing_mut().item_spacing.y=3.0;
            if !var.is_empty(){ui.label("监视变量");for name in var.split(',').map(str::trim){ui.monospace(format!("{name} = {}",self.values.get(name).map(String::as_str).unwrap_or("不可用")));}}
            ui.separator(); ui.label(RichText::new("调用栈").small().strong());
            if self.frames.is_empty(){ ui.label(RichText::new("暂无栈帧").small().weak()); }
            for f in &self.frames {
                let txt=format!("{}  {}:{}",if f.func.is_empty(){"?"}else{&f.func},base(&f.file),f.line);
                if ui.add(egui::Button::new(RichText::new(txt).monospace().size(12.0))).clicked() && f.line>0 {
                    pick=Some(Location{path:PathBuf::from(&f.file),line:f.line as usize,column:1});
                }
            }
            ui.separator(); ui.label(RichText::new("寄存器").small().strong());
            let r=|i:usize|self.regs.get(i).and_then(|x|x.as_deref()).unwrap_or("—");
            ui.label(RichText::new(format!("SP {}   LR {}   PC {}",r(0),r(1),r(2))).monospace().size(12.0));
        });
        pick
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stack_regs_watch(){
        let mut w=Watch::default();
        w.feed(r#"2^done,stack=[frame={level="0",func="process",file="Core/Src/process.c",line="49"},frame={level="1",func="main",file="main.c",line="57"}]"#);
        w.feed(r#"3^done,register-values=[{number="13",value="0x42"},{number="15",value="0x800017c"}]"#);
        w.feed(r#"4^done,value="500""#);
        assert_eq!(w.frames.len(),2);assert_eq!(w.frames[0].line,49);
        assert_eq!(w.regs[2].as_deref(),Some("0x800017c")); assert_eq!(w.value.as_deref(),Some("500"));
    }
}