use crate::{group::Groups,profile::Profile,projects,portable,uv::{self,Target},picker::{pick,Kind}};
use std::{fs,path::{Path,PathBuf},collections::BTreeSet,os::windows::fs::MetadataExt,io::Write};
use eframe::egui;
pub fn matches(p:&Path)->bool{matches!(ext(p).as_str(),"uvproj"|"uvprojx")}
fn f_name(p:&Path)->String{p.file_name().unwrap_or_default().to_string_lossy().to_lowercase()}
fn ext(p:&Path)->String{p.extension().unwrap_or_default().to_string_lossy().to_lowercase()}
fn err(e:std::io::Error)->String{e.to_string()}

fn decode(bytes:Vec<u8>)->Result<String,String>{
 if let Ok(s)=std::str::from_utf8(&bytes){return Ok(s.trim_start_matches('\u{feff}').to_owned())}
 #[link(name="kernel32")]
 extern "system" { fn MultiByteToWideChar(cp:u32,flags:u32,src:*const u8,n:i32,out:*mut u16,len:i32)->i32; }
 let mut buf=vec![0u16;bytes.len()];
 let n=unsafe{MultiByteToWideChar(936,8,bytes.as_ptr(),bytes.len() as i32,buf.as_mut_ptr(),buf.len() as i32)};
 if n<=0{return Err("仅支持 UTF-8 和 GBK 编码".into())}
 String::from_utf16(&buf[..n as usize]).map_err(|e|e.to_string())
}

pub struct Import{
 file:PathBuf,targets:Vec<Target>,idx:usize,adapt:bool,root:PathBuf,dest:PathBuf,name:String
}
impl Import{
 pub fn read(file:&Path)->Result<Self,String>{
    if !matches(file)||!file.is_file()||file.metadata().map_err(err)?.len()>16*1024*1024{return Err("请选择有效的 Keil .uvprojx 或 .uvproj 文件".into())}
    let text=decode(fs::read(file).map_err(err)?)?;
    let text=if text.starts_with("<?xml"){text.split_once("?>").ok_or("XML 声明不完整")?.1}else{&text};
    let targets=uv::parse(text)?;
    if targets.is_empty(){return Err("未找到 Keil 构建目标".into())}
    let dir=file.parent().ok_or("未找到工程目录")?;
    let root=if matches!(dir.file_name().unwrap_or_default().to_string_lossy().to_lowercase().as_str(),"user"|"mdk-arm"|"mdk"|"project"|"keil"|"rvmdk"|"projects"){dir.parent().filter(|d|d.parent().is_some()).unwrap_or(dir)}else{dir};
    let name=format!("{}_GCC",file.file_stem().unwrap_or_default().to_string_lossy());
    let dest=portable::base()?.join("Projects");
    let name=if dest.join(&name).exists(){
        (2..10000).map(|i|format!("{name}_{i}")).find(|n|!dest.join(n).exists()).unwrap_or(name)
    }else{name};
    Ok(Self{file:file.into(),targets,idx:0,adapt:true,root:root.into(),dest,name})
 }
 pub fn ui(&mut self,ui:&mut egui::Ui,busy:bool)->Result<bool,String>{
    crate::surfaces::path(ui,&self.file.display().to_string());
    egui::ComboBox::from_label("构建目标").selected_text(&self.targets[self.idx].name).show_ui(ui,|ui|{
      for (i,t) in self.targets.iter().enumerate(){ui.selectable_value(&mut self.idx,i,&t.name);}
    });
    let t=&self.targets[self.idx];
    let count=t.files.iter().filter(|f|ext(Path::new(&f.path))=="c").count();
    ui.label(format!("器件  {}   ·   {count} 个 C 文件",if t.device.is_empty(){"未声明"}else{&t.device}));
    if !compatible(t){ui.colored_label(crate::theme::palette().error,"当前仅适配 STM32F103C8，无法为此目标生成兼容工程。");}
    ui.separator();
    crate::surfaces::section(ui,"工程副本","复制 C 文件与头文件，保留分组、排除项、宏和包含路径。");
    ui.small("使用随包 GCC 启动文件和链接脚本，副本转为 UTF-8。Keil 汇编、预编译库、脚本及单文件选项不迁移。");
    if t.files.iter().any(|f|matches!(f_name(Path::new(&f.path)).as_str(),"core_cm3.c"|"sys.c")){
        ui.checkbox(&mut self.adapt,"在副本中适配旧版 CMSIS 独占写指令和 MSR_MSP 汇编");
    }
    for (label,path) in [("源码根目录",&mut self.root),("副本父目录",&mut self.dest)] {
        let mut browse=false;
        ui.horizontal(|ui|{ui.label(label);browse=ui.button("浏览…").clicked();crate::surfaces::path(ui,&path.display().to_string());});
        if browse{if let Some(p)=pick(Kind::Folder,path)?{*path=p;}}
    }
    ui.horizontal(|ui|{ui.label("新工程名");ui.text_edit_singleline(&mut self.name);});
    crate::surfaces::path(ui,&self.dest.join(&self.name).display().to_string());
    ui.separator();
    Ok(ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|crate::surfaces::primary(ui,"导入副本并打开",!busy&&compatible(t)&&count>0)).inner)
 }
 pub fn run(&self)->Result<PathBuf,String>{
    let t=&self.targets[self.idx];
    if !compatible(t){return Err("目标不是 STM32F103C8".into())}
    projects::valid_name(&self.name)?;
    let source=self.root.canonicalize().map_err(err)?;
    if source.parent().is_none()||!source.is_dir()||!self.file.canonicalize().map_err(err)?.starts_with(&source){return Err("源码根目录需包含 Keil 工程，不能选择整个磁盘".into())}
    if !self.dest.is_absolute(){return Err("请选择副本父目录".into())}
    fs::create_dir_all(&self.dest).map_err(err)?;
    let parent=self.dest.canonicalize().map_err(err)?;
    let dest=parent.join(&self.name);
    if dest.exists()||dest.starts_with(&source){return Err("请选择源码目录以外的空闲工程名，不覆盖原工程".into())}
    let mut plan=Plan{adapt:self.adapt,root:source,dir:self.file.parent().unwrap().into(),..Default::default()};
    plan.prepare(t)?;
    let temp=projects::create(&portable::template_dir(),&parent,&format!("Import_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()),false)?;
    let result=plan.write(&temp).and_then(|_|fs::rename(&temp,&dest).map_err(err));
    if let Err(e)=result{
        if temp.parent().and_then(|p|p.canonicalize().ok()).as_ref()==Some(&parent) && temp.file_name().unwrap().to_string_lossy().starts_with("Import_"){let _=fs::remove_dir_all(&temp);}
        return Err(e)
    }
    projects::open(&dest)
 }
}
fn compatible(t:&Target)->bool{matches!(t.device.trim().to_uppercase().as_str(),"STM32F103C8"|"STM32F103C8TX"|"STM32F103C8T6"|"STM32F103C8T7")}
#[derive(Default)]
struct Plan{visited:BTreeSet<PathBuf>,adapt:bool,root:PathBuf,dir:PathBuf,files:BTreeSet<PathBuf>,includes:Vec<String>,groups:Groups,profile:Profile,system:bool}
impl Plan{
 fn resolve(&self,raw:&str)->Result<PathBuf,String>{
    let raw=raw.trim().trim_matches('"');
    if raw.is_empty()||raw.contains(':')||raw.starts_with(['\\','/']){return Err(format!("需要工程内相对路径：{raw}"))}
    let path=self.dir.join(raw).canonicalize().map_err(|e|format!("{raw} · {e}"))?;
    if !path.starts_with(&self.root){return Err(format!("超出源码根目录，请重新选择根目录：{raw}"))}
    Ok(path)
 }
 fn rel(&self,path:&Path)->Result<String,String>{
    let rel=path.strip_prefix(&self.root).map_err(|_|"文件越界")?.to_string_lossy().replace('\\',"/");
    Ok(if rel.is_empty(){"Keil".into()}else{format!("Keil/{rel}")})
 }
 fn headers(&mut self,dir:&Path,depth:usize)->Result<(),String>{
    if self.visited.len()>2048{return Err("包含目录过多，请缩小源码范围".into())}
    if depth>0 && !self.visited.insert(dir.to_owned()){return Ok(())}
    if depth>12||!dir.is_dir(){return Err(format!("无效的包含目录 {}",dir.display()))}
    for f in fs::read_dir(dir).map_err(err)?{
        let p=f.map_err(err)?.path();
        let m=p.symlink_metadata().map_err(err)?;
        if m.file_attributes() & 0x400!=0 {continue}
        if m.is_dir() && depth>0 && !matches!(f_name(&p).as_str(),".git"|"build"|"objects"|"listings"|"target"|"node_modules"){self.headers(&p,depth+1)?;}
        if m.is_file() && matches!(ext(&p).as_str(),"h"|"hpp"|"inc"|"inl"|"def"){self.files.insert(p);}
        if self.files.len()>4096{return Err("文件过多，请缩小导入范围".into())}
    }
    Ok(())
 }
 fn prepare(&mut self,t:&Target)->Result<(),String>{
    let mut dirs=BTreeSet::new();
    let mut seen=BTreeSet::new();
    for f in &t.files{
        let suffix=ext(Path::new(&f.path));
        if !matches!(suffix.as_str(),"c"|"h"|"inc"|"hpp"){continue}
        let p=self.resolve(&f.path)?;
        if !p.is_file(){return Err(format!("文件不存在：{}",f.path))}
        self.files.insert(p.clone());
        if suffix!="c"{continue}
        dirs.insert(p.parent().unwrap().to_owned());
        let key=self.rel(&p.with_extension("c"))?;
        let name=if f.group.is_empty(){"User".to_owned()}else{f.group.replace(['\\','/']," · ")};
        if !self.groups.names.contains(&name){self.groups.add_group(&name)?}
        if !seen.insert(key.to_lowercase()) || self.groups.placed.insert(key.clone(),name).is_some(){return Err(format!("重复源文件 {key}"))}
        if f.excluded{self.groups.excluded.insert(key.clone());}
        else if p.file_name().unwrap().to_string_lossy().to_lowercase().starts_with("system_stm32"){self.system=true}
    }
    if self.groups.placed.len()==self.groups.excluded.len(){return Err("没有可用的 C 源文件".into())}
    for raw in t.includes.split(';').map(str::trim).filter(|v|!v.is_empty()){
        let dir=self.resolve(raw)?;
        let rel=self.rel(&dir)?;
        if !self.includes.contains(&rel){
            self.headers(&dir,1)?;
            self.includes.push(rel);
        }
    }
    for dir in dirs{self.headers(&dir,0)?}
    for f in &t.files {
        if ext(Path::new(&f.path))=="h" {
            let file=self.resolve(&f.path)?;
            let name=self.rel(file.parent().unwrap())?;
            if !self.includes.contains(&name){self.includes.push(name);}
        }
    }
    self.profile.includes=self.includes.join(";");
    self.profile.defines=t.defines.split([',',';']).flat_map(str::split_whitespace)
        .filter(|s|*s!="STM32F103xB").collect::<Vec<_>>().join(";");
    Ok(())
 }
 fn write(&self,temp:&Path)->Result<(),String>{
    for path in ["Core/Src/main.c","Core/Inc/main.h","Core/Src/system_stm32f1xx.c"]{
        if path.contains("system_")&&!self.system{continue}
        fs::remove_file(temp.join(path)).map_err(err)?;
    }
    for dir in &self.includes{fs::create_dir_all(temp.join(dir)).map_err(err)?}
    let mut total=0;
    let mut changes=Vec::new();
    for p in &self.files{
        total+=p.metadata().map_err(err)?.len();
        if total>64*1024*1024{return Err("源文件超过 64 MiB".into())}
        let mut to=temp.join(self.rel(p)?);
        if ext(p)=="c"{to.set_extension("c");}
        fs::create_dir_all(to.parent().unwrap()).map_err(err)?;
        let text=decode(fs::read(p).map_err(err)?).map_err(|e|format!("{} · {e}",p.display()))?;
        let text=if self.adapt && ext(p)=="c"{
            let updated=adapt_asm(p,&text);
            if updated!=text{changes.push(self.rel(p)?);}
            updated
        }else{text};
        fs::File::create_new(to).and_then(|mut f|f.write_all(text.as_bytes())).map_err(err)?;
    }
    for key in self.groups.placed.keys(){crate::builder::check_source(temp,key)?}
    if !changes.is_empty(){
        fs::write(temp.join("GCC-adaptations.txt"),format!("以下副本使用了 GCC 汇编兼容处理（STREX 输出约束或 MSR_MSP）。原文件未更改。\n{}",changes.join("\n"))).map_err(err)?;
    }
    self.groups.save(temp)?;
    self.profile.save(temp).map_err(|e|format!("Keil 宏或路径不兼容 GCC 工程配置：{e}"))?;
    Ok(())
 }
}
fn adapt_asm(path:&Path,src:&str)->String{
 let name=path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
 let mut out=src.to_owned();
 if name=="core_cm3.c"{
    for op in ["strex","strexb","strexh"]{
        let before=format!(r#"__ASM volatile ("{op} %0, %2, [%1]" : "=r" (result) : "r" (addr), "r" (value) );"#);
        let after=before.replace("\"=r\"","\"=&r\"").replace("(value) );","(value) : \"memory\" );");
        out=out.replace(&before,&after);
    }
 }
 if name=="sys.c"{
    if let Some((i,_))=src.match_indices("__asm void MSR_MSP(u32 addr)").next(){
        if let Some(j)=src[i..].find('}'){
            let body=&src[i..=i+j];
            let tokens=body.lines().map(|l|l.split("//").next().unwrap()).flat_map(str::split_whitespace).collect::<String>();
            if tokens=="__asmvoidMSR_MSP(u32addr){MSRMSP,r0BXr14}"{
                out.replace_range(i..=i+j,r#"__attribute__((naked)) void MSR_MSP(u32 addr __attribute__((unused))) { __asm volatile("msr msp, r0\nbx lr"); }"#);
            }
        }
    }
 }
 out
}

pub fn entry(root:&Path)->Option<PathBuf>{
 let main=root.join("Core/Src/main.c");
 if main.is_file(){return Some(main)}
 let g=Groups::load(root).ok()?;
 let keys=||g.placed.iter().filter(|(k,v)|!v.is_empty()&&!g.excluded.contains(*k));
 let (key,_)=keys().find(|(k,_)|k.to_lowercase().ends_with("/main.c")).or_else(||keys().next())?;
 crate::builder::check_source(root,key).ok()?;
 Some(root.join(key))
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn old_asm_only_matches_known_sequences(){
    let sample="__asm void MSR_MSP(u32 addr) \r\n{\r\n MSR MSP, r0 // comment\r\n BX r14\r\n}\r\nvoid next(void){}";
    let result=adapt_asm(Path::new("sys.c"),sample);
    assert!(result.contains("naked") && result.ends_with("void next(void){}"));
    let custom=sample.replace("r0","r1");
    assert_eq!(adapt_asm(Path::new("sys.c"),&custom),custom);
    assert_eq!(adapt_asm(Path::new("other.c"),sample),sample);
 }
 #[test]
 fn import_copy(){
    let work=std::env::temp_dir().join(format!("Workbench Keil 中文 {}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&work).unwrap();
    let src=work.join("样例/USER");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir(work.join("样例/Inc")).unwrap();
    fs::write(work.join("样例/Inc/test.h"),"#define OK 1").unwrap();
    fs::write(src.join("main.c"),"#include \"test.h\"\nint main(void){return CHECK-OK;}").unwrap();
    fs::write(src.join("off.c"),"#error excluded").unwrap();
    let xml=r#"<Project><Targets><Target><TargetName>A</TargetName><TargetOption><TargetCommonOption><Device>STM32F103C8</Device></TargetCommonOption><TargetArmAds><Cads><VariousControls><Define>CHECK=1,USER_FLAG</Define><IncludePath>..\Inc</IncludePath></VariousControls></Cads></TargetArmAds></TargetOption><Groups><Group><GroupName>应用</GroupName><Files><File><FilePath>.\main.c</FilePath></File><File><FilePath>off.c</FilePath><FileOption><CommonProperty><IncludeInBuild>0</IncludeInBuild></CommonProperty></FileOption></File></Files></Group></Groups></Target></Targets></Project>"#;
    let file=src.join("样例.uvproj");
    fs::write(&file,xml).unwrap();
    let mut i=Import::read(&file).unwrap();
    i.dest=work.join("输出");
    let out=i.run().unwrap();
    assert!(i.run().is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(),xml);
    assert!(entry(&out).unwrap().ends_with("Keil/USER/main.c"));
    assert_eq!(Profile::load(&out).unwrap().defines,"CHECK=1;USER_FLAG");
    assert!(Groups::load(&out).unwrap().excluded.contains("Keil/USER/off.c"));
    if let Some(gcc)=std::env::var_os("WB_TEST_GCC"){
        crate::builder::compile(&out,Path::new(&gcc),1,|l|println!("{l}")).unwrap();
    }
    i.name="escape".into();
    i.targets[0].files[0].path="../../输出/样例_GCC/Keil/USER/main.c".into();
    assert!(i.run().is_err());
    assert!(!i.dest.join("escape").exists());
    i.targets[0].device="STM32F407VG".into();
    assert!(i.run().is_err());
    fs::remove_dir_all(work).unwrap();
 }
 #[test]
 #[ignore]
 fn import_fixture(){
    let mut i=Import::read(Path::new(&std::env::var_os("WB_TEST_UV").unwrap())).unwrap();
    i.dest=PathBuf::from(std::env::var_os("WB_TEST_OUT").unwrap());
    let root=i.run().unwrap();
    let g=Groups::load(&root).unwrap();
    println!("Imported {} files in {:?} to {}",g.placed.len(),g.names,root.display());
    assert!(entry(&root).unwrap().is_file());
    println!("{:?}",Profile::load(&root).unwrap());
 }
}
