use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::Duration;

pub enum Action { Pause, Continue, Into, Over, Break(bool), Disconnect }

fn say(tx: &Sender<String>, s: impl Into<String>) { let _ = tx.send(s.into()); }

fn emit_halt(mi: &mut crate::mi::Mi, tx: &Sender<String>,watch:&[String]) {
    for watch in watch{
        match mi.cmd(&format!("-data-evaluate-expression {watch}")){
            Ok(r)=>say(tx,format!("WATCH {watch} {}",crate::mi::field(&r,"value").unwrap_or_else(||"不可用".into()))),Err(_)=>say(tx,format!("WATCH {watch} 不可用"))
        }
    }
    for cmd in [
        "-stack-list-frames 0 6",
        "-data-list-register-values x 13 14 15",
    ] {
        match mi.cmd(cmd) {
            Ok(r) => say(tx, r),
            Err(e) => say(tx, format!("{}: {}", cmd, e)),
        }
    }
}

fn exec(mi: &mut crate::mi::Mi, tx: &Sender<String>, cmd: &str, running: &mut bool) {
    if *running { return; }
    match mi.cmd(cmd) {
        Ok(_) => { *running = true; say(tx, "RUNNING"); }
        Err(e) => say(tx, format!("{} failed: {}", cmd, e)),
    }
}

pub fn preview(project:&Path,elf:&Path,point:&str,watch:&str)->Result<String,String>{
 crate::builder::validate_artifact(project,elf)?;
 let mut mi=crate::mi::Mi::start(&crate::builder::gcc_bin()?.with_file_name("arm-none-eabi-gdb.exe"),elf)?;
 let points=crate::multi::parse(point,4,crate::symbol::breakpoint)?;
 let watch=crate::multi::parse(watch,8,crate::symbol::variable)?;
 let mut text=String::new();
 for point in points{
 let b=mi.cmd(&format!("-break-insert {point}"))?;
 text.push_str(&format!("{}  {}\n",point,crate::symbol::describe(&b)));
 }
 for watch in watch{
    let t=mi.cmd(&format!("-data-evaluate-expression &{watch}"))?;
    text.push_str(&format!("{}  {}\n",watch,crate::mi::field(&t,"value").unwrap_or_default()));
 }
 Ok(text)
}
pub fn session(project: PathBuf, elf: PathBuf, point:String,watch:String, rx: Receiver<Action>, tx: Sender<String>)
    -> Result<(), String> {
    crate::profile::check_boot(&project)?;
    crate::builder::validate_artifact(&project, &elf)?;
    let points=crate::multi::parse(&point,4,crate::symbol::breakpoint)?;
    let watch=crate::multi::parse(&watch,8,crate::symbol::variable)?;
    let image = crate::builder::sealed_image(&elf)?;
    let gcc = crate::builder::gcc_bin()?;
    let gdb = gcc.parent().ok_or_else(|| "gcc path has no parent".to_string())?
        .join("arm-none-eabi-gdb.exe");
    if !gdb.is_file() { return Err(format!("missing {}", gdb.display())); }
    let openocd = crate::builder::openocd_bin()?;
    let bin = if openocd.is_dir() {
        openocd
    } else {
        openocd.parent().ok_or_else(|| "openocd path has no parent".to_string())?
            .to_path_buf()
    };
    let server = crate::probe::Server::start(&bin,&crate::profile::Profile::load(&project)?)?;
    let mut mi = crate::mi::Mi::start(&gdb, &elf)?;
    let mut attached = false;
    let mut running = false;
    let mut bp: Option<String> = None;

    let res = (|| -> Result<(), String> {
        mi.cmd("-gdb-set mi-async on")?;
        mi.cmd(&format!("-target-select remote 127.0.0.1:{}", server.port))?;
        attached = true;
        loop {
            match mi.stopped() {
                Ok(Some(_)) => continue,
                Ok(None) => break,
                Err(e) => return Err(e),
            }
        }
        mi.cmd("-gdb-set trust-readonly-sections off")?;
        let mut off = 0usize;
        while off < image.len() {
            if matches!(rx.try_recv(),Ok(Action::Disconnect)|Err(TryRecvError::Disconnected)){return Ok(())}
            let n = std::cmp::min(512, image.len() - off);
            let addr = 0x0800_0000u64 + off as u64;
            let r = mi.cmd(&format!("-data-read-memory-bytes {:#x} {}", addr, n))?;
            let contents = crate::mi::field(&r, "contents")
                .ok_or_else(|| format!("no memory contents at {:#x}", addr))?;
            let hex=contents;
            let mut expect = String::with_capacity(n * 2);
            for b in &image[off..off + n] { expect.push_str(&format!("{:02x}", *b)); }
            if hex.len() != expect.len() || !hex.eq_ignore_ascii_case(&expect) {
                return Err(format!("板上固件与当前构建不符，已停止调试 · 0x{:08x}", addr));
            }
            off += n;
        }
        say(&tx, "HALTED");
        emit_halt(&mut mi, &tx,&watch);

        loop {
            match mi.stopped() {
                Ok(Some(_)) => {
                    if running {
                        running = false;
                        say(&tx, "HALTED");
                        emit_halt(&mut mi, &tx,&watch);
                    }
                }
                Ok(None) => {}
                Err(e) => return Err(e),
            }
            let mut closed = false;
            loop {
                match rx.try_recv() {
                    Ok(Action::Disconnect) => return Ok(()),
                    Ok(Action::Pause) => {
                        if running {
                            if let Err(e) = mi.cmd("-exec-interrupt") {
                                say(&tx, format!("interrupt failed: {}", e));
                            }
                        }
                    }
                    Ok(Action::Continue) => exec(&mut mi, &tx, "-exec-continue", &mut running),
                    Ok(Action::Into) => exec(&mut mi, &tx, "-exec-step", &mut running),
                    Ok(Action::Over) => exec(&mut mi, &tx, "-exec-next", &mut running),
                    Ok(Action::Break(on)) => {
                        if running { continue; }
                        if on {
                            if bp.is_none() {
                                install(&points,&mut bp,&tx,|cmd|mi.cmd(cmd))?;
                            }
                        } else if let Some(num) = bp.take() {
                            match mi.cmd(&format!("-break-delete {}", num)) {
                                Ok(_) => say(&tx, "BP OFF"),
                                Err(e) => {
                                    say(&tx, format!("break-delete failed: {}", e));
                                    bp = Some(num);
                                }
                            }
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => { closed = true; break; }
                }
            }
            if closed { return Ok(()); }
            std::thread::sleep(Duration::from_millis(40));
        }
    })();

    if attached {
        if running && mi.cmd("-exec-interrupt").is_ok() {
            for _ in 0..50 {
                if !matches!(mi.stopped(),Ok(None)) {break}
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        if let Some(num)=bp.take(){let _=mi.cmd(&format!("-break-delete {num}"));}
        mi.cmd("-target-detach").map_err(|e|format!("脱离失败，请检查运行状态 {e}"))?;
        drop(mi);
        server.await_resume().map_err(|e|format!("断开后无法确认运行，请检查开发板。{e}"))?;
        say(&tx,"已核对芯片恢复运行");
    }
    res
}

fn install(points:&[String],bp:&mut Option<String>,tx:&Sender<String>,mut cmd:impl FnMut(&str)->Result<String,String>)->Result<(),String>{
    let mut ids=Vec::new();
    for point in points {
        let response=cmd(&format!("-break-insert -h {point}"));
        match response {
            Ok(r)=>{
                let id=crate::mi::field(&r,"number").filter(|s|!s.is_empty()&&s.bytes().all(|b|b.is_ascii_digit()))
                    .ok_or("断点编号无效，正在断开调试")?;
                ids.push(id);
                *bp=Some(ids.join(" "));
            }
            Err(e)=>{
                if let Some(group)=bp.as_ref(){
                    cmd(&format!("-break-delete {group}")).map_err(|e|format!("撤回断点失败 {e}"))?;
                    *bp=None;
                }
                say(tx,format!("设置断点 {point} 失败 {e}"));
                return Ok(());
            }
        }
    }
    say(tx,"BP ON");
    Ok(())
}

#[test]
fn group_rollback(){
    let (tx,rx)=std::sync::mpsc::channel();
    let mut bp=None;
    let mut calls=Vec::new();
    install(&["fast_task".into(),"bad".into()],&mut bp,&tx,|s|{
        calls.push(s.to_string());
        if s.ends_with("bad"){Err("missing".into())}else{Ok(r#"1^done,bkpt={number="7"}"#.into())}
    }).unwrap();
    assert!(bp.is_none() && calls.last().unwrap()=="-break-delete 7");
    assert!(rx.try_recv().unwrap().contains("失败"));
    let mut n=0;
    install(&["main".into(),"slow_task".into()],&mut bp,&tx,|_|{
        n+=1;Ok(format!(r#"1^done,bkpt={{number="{n}"}}"#))
    }).unwrap();
    assert_eq!(bp.as_deref(),Some("1 2"));
    assert_eq!(rx.try_recv().unwrap(),"BP ON");
}
