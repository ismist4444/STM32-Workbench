use eframe::egui;
#[derive(Clone)]
pub struct Config{
 pub api:bool,pub endpoint:String,pub model:String,pub buddy:String,pub key:String,pub limit:usize
}
impl Default for Config{
 fn default()->Self{Self{api:false,endpoint:"https://api.openai.com/v1".into(),model:"".into(),buddy:"deepseek-v4.1-flash".into(),key:String::new(),limit:64}}
}
impl Config{
 pub fn name(&self)->&str{if self.api{&self.model}else{&self.buddy}}
 fn file()->Result<std::path::PathBuf,String>{Ok(crate::portable::base()?.join(".vibe-settings"))}
 fn encode(&self)->String{format!("{}\n{}\n{}\n{}\n{}\n",self.api,self.endpoint,self.model,self.buddy,self.limit)}
 fn decode(s:&str)->Option<Self>{
 let mut v=s.lines();
 let c=Self{api:v.next()?.parse().ok()?,endpoint:v.next()?.into(),model:v.next()?.into(),buddy:v.next()?.into(),limit:v.next()?.parse().ok()?,key:String::new()};
 c.validate().ok()?;Some(c)
 }
 fn validate(&self)->Result<(),String>{
 if !matches!(self.limit,32|64|128|256){return Err("请重新选择上下文大小".into())}
 if self.name().trim().is_empty() || [&self.model,&self.buddy].iter().any(|v|v.starts_with('-')||v.len()>160||v.chars().any(|c|c.is_control()||c.is_whitespace())){
 return Err("请输入有效的模型 ID".into())}
 let u=&self.endpoint;
 let local=u.strip_prefix("http://").and_then(|s|s.split('/').next()).and_then(|s|s.split(':').next()).is_some_and(|h|matches!(h,"localhost"|"127.0.0.1"));
 if (!local&&!u.starts_with("https://"))||u.contains(['?','#','@','\\'])||u.chars().any(|c|c.is_control()||c.is_whitespace())||u.split_once("://").is_none_or(|(_,v)|v.is_empty()||v.starts_with('/')){
 return Err("请填写 HTTPS API 地址，HTTP 仅限 localhost 或 127.0.0.1。不要把密钥放入地址。".into())}
 Ok(())
 }
}
#[derive(Default)]
pub struct Settings{pub active:Config,draft:Option<Config>,pub about:bool,loaded:bool,error:String}
impl Settings{
 pub fn load(&mut self){
 if self.loaded{return}self.loaded=true;
 if let Some(c)=Config::file().ok().and_then(|p|std::fs::read_to_string(p).ok()).and_then(|s|Config::decode(&s)){self.active=c}
 }
 pub fn open(&mut self){self.load();self.error.clear();self.draft=Some(self.active.clone());}
 pub fn show(&mut self,ctx:&egui::Context){
 self.load();
 if self.about{
 egui::Window::new("关于 STM32 Workbench").open(&mut self.about).frame(crate::surfaces::frame()).resizable(false).collapsible(false).show(ctx,|ui|{
 ui.heading("STM32 Workbench");ui.label("v1.0.0   ·   Windows x64");ui.separator();ui.label("Arm GCC    /    OpenOCD    /    GDB");
 });}
 let Some(c)=&mut self.draft else{return};
 let mut visible=true;let mut close=false;
 egui::Window::new("Vibe Coding 设置").open(&mut visible).frame(crate::surfaces::frame()).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER,egui::Vec2::ZERO).show(ctx,|ui|{
 crate::surfaces::setup(ui);ui.set_width(440.);
 let mut page=c.api as usize;
 crate::surfaces::tabs(ui,&["CodeBuddy","兼容 OpenAI 的 API"],&mut page);
 c.api=page==1;
 if c.api{
 ui.label("API 地址");
 if ui.add(egui::TextEdit::singleline(&mut c.endpoint).desired_width(f32::INFINITY)).changed(){c.key.clear();}
 ui.small("填写服务根地址（含版本路径）或完整的 /chat/completions 地址。");
 ui.label("API Key");
 ui.add(egui::TextEdit::singleline(&mut c.key).password(true).desired_width(f32::INFINITY).hint_text("仅本次运行有效，本地无鉴权服务可留空"));
 ui.small("修改地址会清空密钥。密钥不会保存到工程或设置文件。");
 }else{
 ui.label("使用本机 CodeBuddy 登录状态");
 ui.small(if super::ai::cli().is_some(){"已找到 CLI，实际可用模型取决于账户权限。"}else{"未找到 CLI，请设置 STM32_CODEBUDDY 指向 bin/codebuddy。"});
 }
 ui.add_space(4.);
 ui.label("模型 ID");
 let field=if c.api{&mut c.model}else{&mut c.buddy};
 ui.horizontal(|ui|{
 ui.add(egui::TextEdit::singleline(field).desired_width(300.).hint_text("输入服务商提供的模型 ID"));
 ui.menu_button("常用模型",|ui|{
 let choices:&[&str]=if c.api{&["deepseek-chat","deepseek-reasoner","gpt-4o-mini","gpt-4.1-mini"]}else{&["deepseek-v4.1-flash","deepseek-v4-flash","deepseek-v4-pro"]};
 for m in choices{if ui.selectable_label(field==m,*m).clicked(){*field=m.to_string();ui.close_menu();}}
 });
 });
 ui.small("常用模型为填写示例，请按所选服务的支持情况选择。");
 ui.separator();ui.label("工作区附加代码上限");
 ui.horizontal(|ui|{for n in [32,64,128,256]{ui.selectable_value(&mut c.limit,n,format!("{n} KB"));}});
 if !self.error.is_empty(){ui.colored_label(crate::theme::palette().error,&self.error);}
 let (yes,no)=crate::surfaces::footer(ui,"保存设置",true);
 if no{close=true}
 if yes{
 c.endpoint=c.endpoint.trim().trim_end_matches('/').to_owned();
 c.buddy=c.buddy.trim().to_owned();c.model=c.model.trim().to_owned();
 match c.validate().and_then(|_|std::fs::write(Config::file()?,c.encode()).map_err(|e|e.to_string())){
 Ok(())=>{self.active=c.clone();close=true},Err(e)=>self.error=e}
 }
 });
 if !visible||close{self.draft=None}
 }
}
#[test]
fn settings_roundtrip(){
 let mut c=Config::default();c.key="test-secret".into();c.api=true;c.model="custom".into();
 assert!(!c.encode().contains(&c.key));let d=Config::decode(&c.encode()).unwrap();assert_eq!(d.name(),"custom");assert!(d.key.is_empty());
 for u in ["http://remote","https://host/?key=1","http://localhost@evil","http://localhost.evil"]{c.endpoint=u.into();assert!(c.validate().is_err())}
}
