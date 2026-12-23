use crate::{builder,portable,IdeApp};
use eframe::egui;
use std::{io::{Read,Write},path::Path,process::{Command,Stdio},os::windows::process::CommandExt,sync::mpsc::{channel,Receiver},thread,time::{Instant,Duration}};

#[derive(Default)]
pub struct Panel {
    button:usize,uart:String,pin:String,low:bool,t:f32,play:bool,caption:String,
    pub show:bool, adc:u16, job:u64, duration:u32, sampled:u32,
    rx:Option<Receiver<Result<String,String>>>, result:String, error:String,
}
fn output<R:Read+Send+'static>(mut stream:R)->thread::JoinHandle<String>{
    thread::spawn(move||{let mut buf=Vec::new();let _=stream.by_ref().take(262144).read_to_end(&mut buf);String::from_utf8_lossy(&buf).into_owned()})
}
#[cfg(test)]
pub fn run(project:&Path,elf:&Path,ms:u32,adc:u16)->Result<String,String>{
    with_inputs(project,elf,ms,adc,0,"")
}
pub fn with_inputs(project:&Path,elf:&Path,ms:u32,adc:u16,button:usize,uart:&str)->Result<String,String>{
    if uart.len()>128 || button>2{return Err("虚拟串口输入最多 128 字节".into())}
    let rx=uart.as_bytes().to_vec();
    crate::profile::check_boot(project)?;
    builder::validate_artifact(project,elf)?;
    if project.join("FreeRTOS/portable/GCC/ARM_CM3/port.c").is_file(){return Err("当前仿真不支持 RTOS 上下文切换，请使用裸机工程。".into())}
    let image=builder::sealed_image(elf)?;
    let cfg=crate::profile::Profile::load(project)?;
    let dev=cfg.device();
    if image.len()>dev.flash as usize{return Err("固件超出目标存储范围".into())}
    let dir=portable::base()?.join("simulation");
    let mut child=Command::new(dir.join("python.exe")).current_dir(&dir)
        .args(["-I","-B","-X","utf8","worker.py","-",&ms.to_string(),&dev.flash.to_string(),&dev.ram.to_string(),&adc.to_string(),&button.to_string(),&rx.len().to_string()])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(0x08000000)
        .spawn().map_err(|e|format!("仿真运行时未就绪，请检查 simulation 目录。{e}"))?;
    let mut input=child.stdin.take().unwrap();
    thread::spawn(move||{let _=input.write_all(&rx).and_then(|_|input.write_all(&image));});
    let out=output(child.stdout.take().unwrap());
    let err=output(child.stderr.take().unwrap());
    let start=Instant::now();
    let status=loop{
        match child.try_wait(){
            Ok(Some(s))=>break s,
            Ok(None) if start.elapsed()<Duration::from_secs(20)=>thread::sleep(Duration::from_millis(25)),
            _=>{let _=child.kill();let _=child.wait();return Err("仿真超时或进程异常，请缩短时间范围".into());}
        }
    };
    let log=out.join().unwrap_or_default();
    let error=err.join().unwrap_or_default();
    if !status.success() || log.trim().is_empty(){return Err(format!("仿真中止\n{error}\n{log}"))}
    builder::validate_artifact(project,elf)?;
    builder::sealed_image(elf)?;
    Ok(log)
}
impl IdeApp{
    pub(crate) fn sim_window(&mut self,ctx:&egui::Context,busy:bool){
        if !self.tools.sim.show{return;}
        let current=self.last_build.as_ref().filter(|b|b.ok && !b.stale && b.revision==self.editor.revision && self.editor.dirty_count()==0 && self.active.is_none()).and_then(|b|Some((b.job,b.elf.clone()?)));
        let sim=&mut self.tools.sim;
        if sim.duration==0{sim.duration=1600;sim.adc=2048;sim.low=true;}
        if let Some(rx)=&sim.rx{
            use std::sync::mpsc::TryRecvError;
            match rx.try_recv(){
                Err(TryRecvError::Empty)=>ctx.request_repaint_after(Duration::from_millis(70)),
                msg=>{
                    sim.rx=None;
                    match msg.unwrap_or_else(|_|Err("仿真进程中断".into())){
                        Ok(log)=>{sim.result=log;sim.t=0.;sim.play=true;},Err(e)=>sim.error=e,
                    }
                }
            }
        }
        let mut open=true;
        egui::Window::new("软件仿真 · Cortex-M3").open(&mut open).frame(crate::surfaces::frame()).default_width(710.).vscroll(true).default_height(605.).show(ctx,|ui|{
            crate::surfaces::setup(ui);
            ui.label("离线执行本轮固件   /   8 MHz HSI   /   不访问硬件");
            ui.weak("按指令数估时。PA0 接入按键时显示输入，其余显示输出锁存器，PWM 按寄存器推算。暂不支持 RTOS 调度。");
            ui.horizontal(|ui|{
                ui.label("PA0 按键");
                let names=["不接入","松开","按下"];
                egui::ComboBox::from_id_salt("sim_button").width(84.).selected_text(names[sim.button]).show_ui(ui,|ui|{
                    for (i,v) in names.iter().enumerate(){ui.selectable_value(&mut sim.button,i,*v);}
                });
                ui.label("USART1 输入");
                ui.add(egui::TextEdit::singleline(&mut sim.uart).char_limit(128).desired_width(240.).hint_text("启动时注入，最多 128 字节"));
            });
            ui.horizontal(|ui|{
                ui.label("仿真时长");
                ui.add_enabled(sim.rx.is_none(),egui::DragValue::new(&mut sim.duration).range(10..=3000).speed(10).suffix(" ms"));
                ui.label("ADC 共用输入");ui.add_enabled(sim.rx.is_none(),egui::Slider::new(&mut sim.adc,0..=4095));
                if let Some((job,path))=&current{
                    ui.label(format!("构建 #{job}"));
                    if ui.add_enabled(!busy && sim.rx.is_none(),egui::Button::new("运行仿真")).clicked(){
                        sim.job=*job;sim.result.clear();sim.error.clear();sim.sampled=sim.duration;
                        let (tx,rx)=channel();sim.rx=Some(rx);
                        let (dir,file,ms)=(self.project.clone(),path.clone(),sim.sampled);
                        let adc=sim.adc;
                        let button=sim.button;let uart=sim.uart.clone();
                        sim.caption=format!("本次输入   PA0 {}   /   ADC {}   /   USART1 {} 字节",["未接入","松开","按下"][button],adc,uart.len());
                        thread::spawn(move||{let _=tx.send(with_inputs(&dir,&file,ms,adc,button,&uart));});
                        ctx.request_repaint();
                    }
                }else{ui.label("请先按 F7 构建当前工程。");}
                if sim.rx.is_some(){ui.spinner();}
            });
            ui.separator();
            if sim.job!=0 && current.as_ref().map(|c|c.0)!=Some(sim.job){ui.label("上次结果已过期，请重新构建并仿真。");return;}
            if !sim.error.is_empty(){ui.colored_label(crate::theme::palette().error,&sim.error);}
            if sim.result.is_empty(){ui.weak("新建「虚拟实验板」后按 F7，选择按键状态并运行。改变输入后需再次运行仿真。");return;}
            ui.weak(&sim.caption);
            crate::bench::playback(ui,&sim.result,sim.sampled,&mut sim.pin,&mut sim.low,&mut sim.t,&mut sim.play);
            crate::timeline::timeline(ui,&sim.result,sim.sampled);
            for l in sim.result.lines().filter(|l|l.starts_with("PWM ")||l.starts_with("UART ")){ui.colored_label(crate::theme::palette().accent_light,l.trim_end_matches("\\r\\n").replace("\\r\\n","  ·  "));}
            for l in sim.result.lines().filter_map(|l|l.strip_prefix("SNAP ")){ui.monospace(l);}
            for l in sim.result.lines().filter_map(|l|l.strip_prefix("INFO ")){ui.weak(l);}
            ui.collapsing("引脚变化明细",|ui|{for l in sim.result.lines().filter(|l|l.starts_with("EDGE ")){ui.monospace(l);}});
        });
        sim.show=open;
    }
}
