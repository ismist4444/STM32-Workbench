use super::*;
use crate::{group::Groups,dialog::Dialog};
use std::collections::{HashMap,BTreeSet};
type Files=Vec<String>;
type Rows=Vec<(String,Files)>;
type Headers=Result<Files,String>;
#[derive(Default)]
pub(super) struct Sidebar{
 pub files:bool,
 index:crate::outline::Index,
 rows:Option<Result<Rows,String>>,groups:Groups,
 folded:BTreeSet<String>,expanded:BTreeSet<String>,
 headers:HashMap<String,Headers>,
 loading:HashMap<String,Receiver<Headers>>,
 pub dialog:Dialog, pending:Option<Op>,pub hide:bool,profile:profile::Profile,
}
#[derive(Clone)]
pub(crate) enum Op{
 NewGroup,RenameGroup(String),DropGroup(String,Files),
 New(String),Existing(String),Rename(String),Remove(String),Exclude(String,bool),Place(String,String)
}
impl Sidebar{
 pub fn refresh(&mut self){self.index=Default::default();self.rows=None;self.headers.clear();self.loading.clear();}
 fn request(&mut self,op:Op,title:&str,help:&str,input:&str){
    self.pending=Some(op);self.dialog.start(title,help,input);
 }
 fn headers(&mut self,root:&Path,key:&str,ui:&mut egui::Ui)->Files{
    if !self.headers.contains_key(key){
        self.loading.retain(|name,_|self.expanded.contains(name));
        if !self.loading.contains_key(key)&&self.loading.len()>=3{
            self.loading.retain(|name,rx|match rx.try_recv(){
                Ok(result)=>{self.headers.insert(name.clone(),result);false}
                Err(TryRecvError::Disconnected)=>false,Err(TryRecvError::Empty)=>true
            });
            if self.loading.len()>=3{ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));ui.weak("          等待分析…");return vec![]}
        }
        let worker=self.loading.entry(key.into()).or_insert_with(||{
            let (tx,rx)=std::sync::mpsc::channel();
            let base=root.to_owned();let src=key.to_owned();
            std::thread::spawn(move||{let _=tx.send(builder::dependencies(&base,&src));});rx
        });
        let result=match worker.try_recv(){
            Ok(v)=>v,Err(TryRecvError::Disconnected)=>Err("依赖分析已停止".into()),
            Err(TryRecvError::Empty)=>{ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));ui.weak("          正在读取头文件…");return vec![]}
        };
        self.loading.remove(key);self.headers.insert(key.into(),result);
    }
    match &self.headers[key]{
        Ok(v)=>{if v.is_empty(){ui.weak("          无工程内头文件");}v.clone()},
        Err(e)=>{ui.colored_label(palette().error,"    无法读取依赖").on_hover_text(e);vec![]}
    }
 }
}
fn catalog(root:&Path,g:&Groups)->Result<Rows,String>{
 let profile=profile::Profile::load(root)?;
 let mut rows:Rows=if g.placed.keys().any(|p|p.starts_with("Keil/")){
    Vec::new()
 }else{vec![("User".into(),vec![]),("System".into(),vec![])]};
 for group in &g.names {rows.push((group.clone(),vec![]))}
 for file in builder::sources(root,&profile,g)?{
    let group=g.placed.get(&file).cloned().unwrap_or_else(||{
        if file=="Core/Src/system_stm32f1xx.c"{"System".into()}
        else if file.starts_with("Core/Src/"){"User".into()}
        else{file.rsplit_once('/').map(|(d,_)|d.replace('/'," · ")).unwrap_or("User".into())}
    });
    if let Some((_,v))=rows.iter_mut().find(|(n,_)|n==&group){v.push(file)}
    else{rows.push((group,vec![file]))}
 }
 Ok(rows)
}
fn menu(ui:&mut egui::Ui,label:&str)->bool{
 if ui.button(label).clicked(){ui.close_menu();true}else{false}
}
impl IdeApp{
 pub(super) fn disk_context(&mut self,r:&egui::Response,path:&Path,dir:bool){
    let Ok(rel)=path.strip_prefix(&self.project) else{return};
    let key=rel.to_string_lossy().replace('\\',"/");
    let busy=self.sidebar_busy();
    r.context_menu(|ui|{
        if !dir&&menu(ui,"打开"){if let Err(e)=self.editor.open(path){self.log(e);}}
        if menu(ui,"复制路径"){ui.ctx().copy_text(path.display().to_string());}
        if dir&&menu(ui,"刷新"){self.tools.sidebar.refresh();}
        ui.add_enabled_ui(!busy,|ui|{
            if dir&&matches!(key.as_str(),"Core/Src"|"Core/Inc")&&menu(ui,"新建文件…"){
                let header=key=="Core/Inc";
                self.tools.sidebar.request(Op::New("User".into()),"新建文件","输入文件名，.c 存入 Core/Src，.h 存入 Core/Inc",if header{"new_file.h"}else{"new_file.c"});
            }
            if !dir&&matches!(key.rsplit_once('/').map(|(d,_)|d),Some("Core/Inc"|"Core/Src"))&&matches!(ext_of(path).as_str(),"c"|"h"){
                if menu(ui,"重命名文件…"){self.tools.sidebar.request(Op::Rename(key.clone()),"重命名文件","请手动更新引用。",path.file_name().unwrap().to_str().unwrap_or(""));}
            }
            if !dir&&key.ends_with(".c")&&menu(ui,"添加到工程…"){
                self.tools.sidebar.request(Op::Existing("User".into()),"添加到 User 组","工程内 .c 文件的相对路径",&key);
            }
        });
    });
 }

 fn sidebar_busy(&self)->bool {
    self.editor.dirty_count()!=0||self.active.is_some()||self.flashing.is_some()||self.confirm.is_some()||
    self.tools.debug.busy()||self.tools.settings.visible||self.panel.visible
 }
 pub(super) fn sidebar_top(&mut self,ui:&mut egui::Ui,name:&str){
    let busy=self.sidebar_busy();
    ui.add_space(10.);
    ui.horizontal(|ui|{
        ui.add_space(12.);
        let w=(ui.available_width()-12.0).max(120.0);
        ui.allocate_ui_with_layout(egui::vec2(w,32.0),egui::Layout::top_down(egui::Align::Min),|ui|{
            ui.set_width(w);
            let sel=if self.tools.functions{2}else if self.tools.sidebar.files{1}else{0};
            if let Some(i)=crate::theme::segmented(ui,"sidebar_view",&["工程","文件","函数"],sel){
                match i{
                    0=>{self.tools.functions=false;self.tools.sidebar.files=false;self.filter.clear();}
                    1=>{self.tools.functions=false;self.tools.sidebar.files=true;self.filter.clear();}
                    _=>{self.tools.sidebar.index=Default::default();self.tools.functions=true;self.filter.clear();}
                }
            }
        });
    });
    ui.add_space(6.);
    ui.horizontal(|ui|{
        ui.add_space(8.);
        ui.menu_button("...",|ui|self.project_menu(ui,busy));
        let r=ui.add(egui::Label::new(RichText::new(format!("工程 · {name}")).strong().color(palette().text)).truncate().sense(egui::Sense::click()));
        r.on_hover_text(self.project.display().to_string()).context_menu(|ui|self.project_menu(ui,busy));
    });
 }
 fn project_menu(&mut self,ui:&mut egui::Ui,busy:bool){
    if !self.tools.debug.busy()&&!self.tools.settings.visible&&menu(ui,"管理工程文件…"){self.panel.select(2);}
    if !self.panel.visible&&!self.tools.debug.busy()&&menu(ui,"目标选项…"){self.open_settings();}
    ui.add_enabled_ui(!busy,|ui|{
        if menu(ui,"添加分组…"){self.tools.sidebar.request(Op::NewGroup,"新建分组","分组名称","");}
    });
    if ui.add_enabled(!self.panel.visible&&!self.tools.settings.visible&&!self.tools.debug.busy(),egui::Button::new("构建目标    F7")).clicked(){ui.close_menu();self.start_build();}
    if menu(ui,"编译清单"){self.preview_plan();}
    if menu(ui,"构建分析"){self.open_analysis(false);}
    if menu(ui,"反汇编"){self.open_analysis(true);}
    if menu(ui,"调试会话"){self.tools.debug.visible=true;}
    ui.separator();
    let side=&mut self.tools.sidebar;
    let mut show=!side.hide;
    if ui.checkbox(&mut show,"显示头文件依赖").changed(){side.hide=!show;}
    if menu(ui,"刷新"){side.refresh();}
 }
 pub(super) fn function_rows(&mut self,ui:&mut egui::Ui){
    let active=self.editor.active().and_then(|t|t.path.strip_prefix(&self.project).ok()).map(|p|p.to_string_lossy().replace('\\',"/")).unwrap_or_default();
    let result=self.tools.sidebar.index.show(ui,&self.project,&self.editor,&self.filter,&active);
    if let Some((path,line))=result{self.navigate(diagnostics::Location{path:path.into(),line,column:1});}
 }
 pub(super) fn project_rows(&mut self,ui:&mut egui::Ui){
    let busy=self.sidebar_busy();
    let root=&self.project;
    let side=&mut self.tools.sidebar;
    if side.rows.is_none(){
        side.rows=Some(Groups::load(root).and_then(|g|{side.groups=g;side.profile=profile::Profile::draft(root)?;catalog(root,&side.groups)}));
    }
    let result=side.rows.as_ref().unwrap();
    let rows=match result{Ok(rows)=>rows.clone(),Err(e)=>{ui.colored_label(palette().error,e.as_str());return;}};
    let groups=side.groups.clone();
    let filter=self.filter.trim().to_lowercase();
    let mut open=None;
    let mut op=None;
    let mut build=false;let mut options=false;
    for (name,files) in &rows{
        let show_group=name.to_lowercase().contains(&filter);
        let visible=files.iter().filter(|p|show_group||p.to_lowercase().contains(&filter)).collect::<Vec<_>>();
        if visible.is_empty()&&!show_group{continue}
        let expanded=!filter.is_empty()||!side.folded.contains(name);
        let row=dir_row(ui,name,0,expanded,files.len());
        if row.clicked()&&!side.folded.remove(name){side.folded.insert(name.clone());}
        row.context_menu(|ui|{
            ui.label(RichText::new(name).color(palette().text).strong());ui.separator();
            ui.add_enabled_ui(!busy,|ui|{
                if menu(ui,"新建文件…"){side.request(Op::New(name.clone()),"新建文件","输入文件名，.c 存入 Core/Src，.h 存入 Core/Inc","");}
                if menu(ui,"添加已有文件…"){match crate::picker::pick(crate::picker::Kind::Source,root).and_then(|p|p.map(|p|crate::picker::relative(root,&p)).transpose()){
                    Ok(Some(key))=>side.request(Op::Existing(name.clone()),"添加已有文件","确认添加以下文件到分组",&key),
                    Err(e)=>{side.request(Op::Existing(name.clone()),"添加已有文件","请选择工程内的 .c 文件","");side.dialog.error=e;}
                    _=>{}
                }}
                if menu(ui,"添加分组…"){side.request(Op::NewGroup,"新建分组","分组名称","");}
                if groups.names.contains(name){
                    if menu(ui,"重命名分组…"){side.request(Op::RenameGroup(name.clone()),"重命名分组","分组名称",name);}
                    if menu(ui,"移出分组…"){side.request(Op::DropGroup(name.clone(),files.clone()),"移出分组",&format!("确认移出分组 {name} 及其中的 {} 个源文件？磁盘文件将保留。",files.len()),"");}
                }
            });
            if busy{ui.weak("请先保存文件并等待当前任务结束。");}
            ui.separator();
            ui.add_enabled_ui(!busy,|ui|{
                if menu(ui,"目标选项…"){options=true;}
                if menu(ui,"构建目标    F7"){build=true;}
            });
            if menu(ui,"刷新"){side.refresh();}
            let mut enabled=!side.hide;
            if ui.checkbox(&mut enabled,"显示头文件依赖").changed(){side.hide=!enabled;side.loading.clear();}
        });
        if !expanded{continue}
        for file in visible{
            let path=root.join(file);
            let active=self.editor.active().is_some_and(|t|t.path==path);
            let dirty=self.editor.tabs.iter().any(|t|t.path==path&&t.is_dirty());
            let by_options=side.profile.excluded(file);
            let disabled=by_options||groups.excluded.contains(file);
            let row=file_row(ui,&path,1,active,dirty);
            let pos=egui::pos2(row.rect.left()+30.,row.rect.center().y);
            if !side.hide{
                let p=ui.painter();
                p.rect_stroke(egui::Rect::from_center_size(pos,egui::vec2(12.,12.)),2.,stroke(1.,palette().muted),egui::StrokeKind::Inside);
                p.text(pos,Align2::CENTER_CENTER,if side.expanded.contains(file){"-"}else{"+"},FontId::monospace(12.),palette().text);
            }
            if disabled{ui.painter().text(row.rect.right_center()-egui::vec2(9.,0.),Align2::RIGHT_CENTER,"已排除",FontId::proportional(11.),palette().amber);}
            if row.clicked(){
                if !side.hide && row.interact_pointer_pos().is_some_and(|v|v.x<=pos.x+9.){
                    if !side.expanded.remove(file){side.headers.remove(file);side.expanded.insert(file.clone());}else{side.loading.remove(file);}
                }else{open=Some(path.clone());}
            }
            row.on_hover_text(file).context_menu(|ui|{
                if menu(ui,"打开"){open=Some(path.clone());}
                if menu(ui,"复制路径"){ui.ctx().copy_text(path.display().to_string());}
                ui.add_enabled_ui(!busy,|ui|{
                    if file.starts_with("Core/Src/") && menu(ui,"重命名文件…"){
                        side.request(Op::Rename(file.clone()),"重命名文件","输入新文件名，重命名后请同步修改引用。",path.file_name().unwrap().to_str().unwrap_or(""));
                    }
                    ui.menu_button("移动到分组",|ui|{
                        for (to,_) in &rows{
                            if to!=name && menu(ui,to){op=Some(Op::Place(file.clone(),to.clone()));}
                        }
                    });
                    if by_options{ui.weak("已在目标选项中排除");}else if menu(ui,if disabled{"参与编译"}else{"排除编译"}){op=Some(Op::Exclude(file.clone(),!disabled));}
                    if menu(ui,"从工程移出…"){side.request(Op::Remove(file.clone()),"移出源文件",&format!("确认从工程移出 {file}？磁盘文件将保留。"),"");}
                });
                if busy{ui.weak("请先保存文件并等待当前任务结束。");}
            });
            if !side.hide&&side.expanded.contains(file){
                if self.editor.dirty_count()>0 {ui.weak("        显示已保存文件的依赖");}
                for rel in side.headers(root,file,ui){
                    let header=root.join(&rel);
                    let active=self.editor.active().is_some_and(|t|t.path==header);
                    let dirty=self.editor.tabs.iter().any(|t|t.path==header&&t.is_dirty());
                    let row=file_row(ui,&header,2,active,dirty).on_hover_text(&rel);
                    if row.clicked(){open=Some(header.clone());}
                    row.context_menu(|ui|{
                        if menu(ui,"打开"){open=Some(header.clone());}
                        if menu(ui,"复制路径"){ui.ctx().copy_text(header.display().to_string());}
                    });
                }
            }
        }
    }
    if build{self.start_build();}
    if options{self.open_settings();}
    if let Some(path)=open {if let Err(e)=self.editor.open(&path){self.log(e);}}
    if let Some(op)=op {if let Err(e)=self.apply_item(op,""){self.log(e);}}
 }

 pub(super) fn sidebar_dialog(&mut self,ctx:&egui::Context){
    let busy=self.sidebar_busy();
    if let Some(value)=self.tools.sidebar.dialog.show(ctx,busy){
        if let Some(op)=self.tools.sidebar.pending.clone(){
            if let Err(e)=self.apply_item(op,&value){
                self.tools.sidebar.dialog.error=e;
                self.tools.sidebar.dialog.visible=true;
            }
        }
    }
 }
 pub(crate) fn apply_item(&mut self,op:Op,input:&str)->Result<(),String>{
    if self.sidebar_busy(){return Err("请先保存文件并等待当前任务结束".into())}
    let root=&self.project;
    let mut g=Groups::load(root)?;
    if self.tools.sidebar.rows.is_some() && g!=self.tools.sidebar.groups{return Err("分组配置已变化，请刷新工程。".into())}
    let rows=catalog(root,&g)?;
    if matches!(op,Op::NewGroup|Op::RenameGroup(_))&&rows.iter().any(|(n,_)|n.eq_ignore_ascii_case(input)){return Err("分组名称已存在".into())}
    let mut added=None;
    match op{
        Op::NewGroup=>g.add_group(input)?,
        Op::RenameGroup(old)=>g.rename_group(&old,input)?,
        Op::DropGroup(name,files)=>{
            g.names.retain(|n|n!=&name);
            for key in files {g.excluded.remove(&key);g.placed.insert(key,String::new());}
        },
        Op::Remove(key)=>{g.excluded.remove(&key);g.placed.insert(key,String::new());},
        Op::Exclude(key,on)=>{if on{g.excluded.insert(key);}else{g.excluded.remove(&key);}},
        Op::Place(key,name)=>{g.placed.insert(key,name);},
        Op::Existing(name)=>{
            let key=input.replace('\\',"/");
            builder::check_source(root,&key)?;
            let path=root.join(&key).canonicalize().map_err(|e|e.to_string())?;
            let base=root.canonicalize().map_err(|e|e.to_string())?;
            let key=path.strip_prefix(base).map_err(|_|"文件不在工程目录内")?.to_string_lossy().replace('\\',"/");
            if rows.iter().any(|(_,v)|v.iter().any(|f|f.eq_ignore_ascii_case(&key))){return Err("文件已在工程中，请使用“移动到分组”。".into())}
            g.placed.insert(key,name);
        }
        Op::New(name)=>{
            if input.ends_with(".h"){return self.project_action(panel::Action::Add(input.into()))}
            let file=projects::add(root,input)?;
            g.placed.insert(format!("Core/Src/{input}"),name);
            added=Some(file);
        },
        Op::Rename(key)=>{
            self.editor.open(&root.join(key))?;
            return self.project_action(panel::Action::Rename(input.to_owned()))
        }
    }
    if let Err(e)=g.save(root){
        if added.is_some(){self.finish_mutation("已新建文件，但分组更新失败".into());}
        return Err(e)
    }
    self.finish_mutation("工程已更新，请重新构建。".into());
    if let Some(file)=added{self.editor.open(&file)?;}
    Ok(())
 }
}
