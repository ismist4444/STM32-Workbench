use super::*;
use std::time::{Instant,SystemTime,UNIX_EPOCH};
#[derive(Default)]
pub(crate) struct Delivery {
    job:u64, start:Option<Instant>, ms:u128, state:Status,
    rows:Option<Vec<(String,bool,String)>>, pub summary:bool, message:String,
}
impl Delivery {
    pub fn reset(&mut self){self.job=0;self.state=Status::Unwritten;self.message.clear();self.ms=0;self.start=None;}
    pub fn begin(&mut self,job:u64){self.reset();self.job=job;self.start=Some(Instant::now());}
    pub fn finish(&mut self)->u128{self.ms=self.start.take().map_or(0,|s|s.elapsed().as_millis());self.ms}
    pub fn set(&mut self,job:u64,status:Status){if job==self.job{self.state=status;self.message.clear();}}
    pub fn sim(&mut self,job:u64,ok:bool){
        if matches!(self.state,Status::Unwritten|Status::Simulated|Status::SimFailed){
            self.set(job,if ok{Status::Simulated}else{Status::SimFailed});
        }
    }
    pub fn inspect(&mut self,root:&Path){
        let tools=portable::base().unwrap_or_default().join("tools");
        let gcc=builder::gcc_bin().ok().and_then(|p|p.parent().map(Path::to_owned)).unwrap_or_else(||tools.join("gcc/bin"));
        let oc=builder::openocd_bin().unwrap_or_else(|_|tools.join("openocd/bin"));
        self.rows=Some(environment::inspect(&gcc,&oc,root));
    }
}
impl IdeApp{
    pub(crate) fn report_status(&self)->Result<Status,String>{
        let d=&self.tools.delivery;
        if self.active.is_some(){return Err("正在构建，请等待完成。".into())}
        let b=self.last_build.as_ref().filter(|b|b.job==d.job).ok_or("请先按 F7 构建。")?;
        if b.stale || b.revision!=self.editor.revision || self.editor.dirty_count()>0{return Ok(Status::Stale)}
        if !b.ok || b.elf.is_none(){return Err("本次构建失败，无有效固件。".into())}
        Ok(d.state)
    }
    pub(crate) fn export_receipt(&self)->Result<PathBuf,String>{
        use std::io::Write;
        let status=self.report_status()?;
        if matches!(status,Status::Stale|Status::Pending)||self.confirm.is_some(){return Err("结果过期或下载未结束，禁止导出。".into())}
        let elf=self.last_build.as_ref().and_then(|b|b.elf.as_ref()).ok_or("缺少构建结果")?;
        builder::validate_artifact(&self.project,elf).map_err(|e|format!("已过期，请重新构建。{e}"))?;
        let r=analysis::read(elf)?;
        let bin=builder::sealed_image(elf)?;
        let d=&self.tools.delivery;
        let display_path=elf.with_extension("bin");
        let relative=display_path.strip_prefix(&self.project).unwrap_or(&display_path);
        let doc=receipt::Report{project:self.project.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            job:d.job,elapsed_ms:d.ms,flash:r.flash,ram:r.ram,digest:digest::sha256(&bin)?,
            firmware:relative.to_string_lossy().into_owned(),
            status,version:"STM32 Workbench v1.0.0".into()}.for_target(&crate::profile::Profile::load(&self.project)?);
        let id=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let out=elf.with_file_name(format!("report-{}-{id}.html",d.job));
        fs::OpenOptions::new().create_new(true).write(true).open(&out)
            .and_then(|mut f|f.write_all(doc.as_bytes())).map_err(|e|e.to_string())?;
        Ok(out)
    }
    pub(crate) fn delivery_windows(&mut self,ctx:&egui::Context){
        if let Some(rows)=&self.tools.delivery.rows{
            let mut open=true;let mut refresh=false;
            egui::Window::new("环境检测").frame(crate::surfaces::frame()).open(&mut open).default_width(530.).vscroll(true).show(ctx,|ui|{
                crate::surfaces::setup(ui);
                environment::show(ui,rows);
                refresh=ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|crate::surfaces::primary(ui,"重新检测",true)).inner;
            });
            if !open{self.tools.delivery.rows=None;}else if refresh{self.tools.delivery.inspect(&self.project);}
        }
        let mut open=self.tools.delivery.summary;
        if !open{return}
        egui::Window::new("导出构建报告").frame(crate::surfaces::frame()).open(&mut open).default_width(480.).show(ctx,|ui|{
            crate::surfaces::setup(ui);
            let status=match self.report_status(){Ok(s)=>s,Err(e)=>{ui.label(e);return}};
            let d=&self.tools.delivery;
            crate::surfaces::section(ui,&format!("构建 #{}    ·    {} ms",d.job,d.ms),status.label());
            ui.separator();
            if status==Status::Stale{ui.label("请重新构建后再导出。");return}
            ui.horizontal_wrapped(|ui|{
            if crate::surfaces::primary(ui,"保存离线 HTML",status!=Status::Pending&&self.confirm.is_none()){
                self.tools.delivery.message=match self.export_receipt(){
                    Ok(path)=>{let s=path.display().to_string();self.log(format!("已导出 {s}"));s},
                    Err(e)=>e
                };
            }
            if ui.add_enabled(status!=Status::Pending&&self.confirm.is_none(),egui::Button::new("另选目录保存…")).clicked(){
                match picker::pick(picker::Kind::Folder,&self.project){
                    Ok(Some(dir))=>{
                        self.tools.delivery.message=match self.export_receipt().and_then(|path|{
                            let to=dir.join(path.file_name().ok_or("报告路径错误")?);
                            let bytes=fs::read(path).map_err(|e|e.to_string())?;
                            fs::File::create_new(&to).and_then(|mut f|std::io::Write::write_all(&mut f,&bytes)).map_err(|e|e.to_string())?;
                            Ok(to)
                        }){Ok(path)=>path.display().to_string(),Err(e)=>e};
                    }
                    Ok(None)=>{}
                    Err(e)=>self.tools.delivery.message=e
                }
            }
            });
            if !self.tools.delivery.message.is_empty(){ui.add(egui::Label::new(&self.tools.delivery.message).wrap());}
            if self.tools.delivery.message.ends_with(".html")&&ui.button("复制报告路径").clicked(){ctx.copy_text(self.tools.delivery.message.clone());}
        });
        self.tools.delivery.summary=open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn job_isolation(){
        let mut d=Delivery::default();
        d.begin(1);d.set(1,Status::Verified);
        d.begin(2);d.set(1,Status::Verified);
        assert_eq!(d.state,Status::Unwritten);
        d.sim(2,false);assert_eq!(d.state,Status::SimFailed);
        d.set(2,Status::Failed);d.sim(2,true);
        assert_eq!(d.state,Status::Failed);
    }
}
