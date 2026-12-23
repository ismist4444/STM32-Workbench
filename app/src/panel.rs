use eframe::egui;
use crate::surfaces as design;
use crate::picker::{pick,Kind};
use std::path::{Path, PathBuf};

pub enum Action {
    Create(PathBuf, String),
    Open(PathBuf),
    Import,
    Add(String),
    Rename(String),
    Trash,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    New,
    Open,
    Import,
    Files,
}

impl Default for Tab {
    fn default() -> Self {
        Tab::New
    }
}

#[derive(Default)]
pub struct Panel {
    pub import:Option<crate::keil::Import>,
    pub recent:Option<Vec<PathBuf>>,
    pub example:bool,pub rtos:bool,pub lab:bool,
    pub chip:usize,pub probe:usize,
    pub visible: bool,
    pub error: String,

    tab: Tab,
    for_project: Option<PathBuf>,
    new_parent: String,
    new_name: String,
    open_path: String,
    add_name: String,
    rename_from: Option<PathBuf>,
    rename_to: String,
    trash_target: Option<PathBuf>,
}

fn valid_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty() && n != "." && n != ".." && !n.contains('/') && !n.contains('\\')
}

fn add_filename(raw: &str, ext: &str) -> Option<String> {
    let n = raw.trim();
    if !valid_name(n) {
        return None;
    }
    let lower = n.to_ascii_lowercase();
    let stem = if lower.ends_with(".c") || lower.ends_with(".h") {
        &n[..n.len() - 2]
    } else {
        n
    };
    let stem = stem.trim_end_matches('.');
    if stem.is_empty() {
        return None;
    }
    Some(format!("{stem}{ext}"))
}

impl Panel {
    pub fn import_from(&mut self,p:&Path){
        self.visible=true;
        self.tab=Tab::Import;
        self.error.clear();
        self.import=match crate::keil::Import::read(p){
            Ok(i)=>Some(i),Err(e)=>{self.error=e;None}
        };
    }
    pub fn select(&mut self,index:usize){
        self.tab=match index{1=>Tab::Open,2=>Tab::Files,_=>Tab::New};
        self.lab=false;self.rtos=false;self.example=false;self.error.clear();self.visible=true;
    }
    fn init_project(&mut self, project: &Path) {
        if self.for_project.as_deref() == Some(project) {
            return;
        }

        self.for_project = Some(project.to_path_buf());

        let mut parent = match project.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => std::env::current_dir().unwrap_or_default(),
        };

        if !parent.is_absolute() {
            if let Ok(cwd) = std::env::current_dir() {
                parent = cwd.join(parent);
            }
        }

        self.new_parent = parent.display().to_string();
        self.new_name = "new_project".to_string();
        self.open_path.clear();
        self.add_name = "new_file".to_string();
        self.rename_from = None;
        self.rename_to.clear();
        self.trash_target = None;
    }

    fn sync_active(&mut self, active: Option<&Path>) {
        if self.rename_from.as_deref() != active {
            self.rename_from = active.map(Path::to_path_buf);
            self.rename_to = active
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.trash_target = None;
        }
    }

    fn preview_path(&self) -> String {
        let parent = self.new_parent.trim();
        let name = self.new_name.trim();
        if parent.is_empty() || name.is_empty() {
            return "—".to_string();
        }
        Path::new(parent).join(name).display().to_string()
    }

    fn new_tab_ui(&mut self,ui:&mut egui::Ui,project:&Path,busy:bool)->Option<Action>{
        design::section(ui,"工程模板","");
        let width=(ui.available_width()-ui.spacing().item_spacing.x)/2.;
        ui.horizontal_wrapped(|ui|{
            for k in 0..4{
                let selected=if self.lab{3}else if self.rtos{2}else{self.example as usize};
                if design::template(ui,k,k==selected,width){self.example=k==1;self.rtos=k==2;self.lab=k==3;}
            }
        });
        ui.add_space(2.);
        ui.horizontal(|ui|{
            ui.label("芯片");crate::target::select(ui,"new_device",&mut self.chip,&crate::target::CHIPS);
            ui.label("探针");crate::target::select(ui,"new_probe",&mut self.probe,&crate::target::PROBES);
        });
        ui.label("工程名称");
        ui.add(egui::TextEdit::singleline(&mut self.new_name).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10,7)).hint_text("例如 MotorControl"));
        ui.label("保存位置");
        ui.horizontal(|ui|{
            ui.add(egui::TextEdit::singleline(&mut self.new_parent).desired_width((ui.available_width()-116.).max(130.)).margin(egui::Margin::symmetric(10,7)).hint_text("选择父目录"));
            if ui.button("浏览…").clicked(){
                let start=Path::new(self.new_parent.trim());
                match pick(Kind::Folder,if start.is_dir(){start}else{project}){
                    Ok(Some(p))=>{self.new_parent=p.display().to_string();self.error.clear()},
                    Err(e)=>self.error=e,_=>{}
                }
            }
        });
        let valid=valid_name(&self.new_name) && Path::new(self.new_parent.trim()).is_absolute();
        if valid{
            ui.horizontal(|ui|{ui.weak("工程路径");design::path(ui,&self.preview_path());});
        }else{ui.colored_label(crate::theme::palette().amber,"请输入有效的工程名称和绝对路径。");}
        let (yes,no)=design::footer(ui,"创建项目",valid&&!busy);
        if no{self.visible=false}
        yes.then(||Action::Create(PathBuf::from(self.new_parent.trim()),self.new_name.trim().to_owned()))
    }

    fn open_tab_ui(&mut self,ui:&mut egui::Ui,project:&Path,busy:bool)->Option<Action>{
        design::section(ui,"工程位置","选择工程目录，或打开 .project、.uvprojx、.uvproj 文件。");
        ui.add(egui::TextEdit::singleline(&mut self.open_path).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10,7)).hint_text("输入或粘贴完整路径"));
        ui.horizontal(|ui|{
            for (label,kind) in [("浏览文件…",Kind::Project),("浏览目录…",Kind::Folder)]{
                if ui.button(label).clicked(){
                    let start=Path::new(self.open_path.trim());
                    match pick(kind,if start.exists(){start}else{project}){
                        Ok(Some(p))=>{self.open_path=p.display().to_string();self.error.clear();if crate::keil::matches(&p){self.import_from(&p)}},
                        Err(e)=>self.error=e,_=>{}
                    }
                }
            }
        });
        let recent=self.recent.get_or_insert_with(crate::history::list);
        if !recent.is_empty(){
            ui.add_space(4.);
            design::section(ui,"最近打开","");
            for item in recent.iter().take(3){
                let path=item.display().to_string();
                if ui.add(egui::Button::new(&path).truncate().min_size(egui::vec2(ui.available_width(),28.))).on_hover_text(&path).clicked(){
                    self.open_path=path;
                }
            }
        }
        let path=PathBuf::from(self.open_path.trim());
        let (yes,no)=design::footer(ui,"打开项目",path.is_absolute()&&!busy);
        if no{self.visible=false}
        if yes && crate::keil::matches(&path){self.import_from(&path);return None}
        yes.then_some(Action::Open(path))
    }

    fn files_tab_ui(
        &mut self,
        ui: &mut egui::Ui,
        active: Option<&Path>,
        busy: bool,
    ) -> Option<Action> {
        let mut action = None;
        let warn = crate::theme::palette().amber;
        let red = crate::theme::palette().error;

        design::section(ui,"活动文件","");

        match active {
            Some(p) => {
                let s = p.display().to_string();
                ui.horizontal(|ui| {
                    design::path(ui,&s);
                });
            }
            None => {
                ui.label(
                    egui::RichText::new("活动文件：无（未保存或未选择）")
                        .small()
                        .weak(),
                );
            }
        }

        ui.add_space(4.0);

        ui.label(egui::RichText::new("新增文件").strong());
        ui.horizontal(|ui| {
            ui.label("文件名");
            ui.add(
                egui::TextEdit::singleline(&mut self.add_name)
                    .desired_width(160.0)
                    .hint_text("例如 main"),
            );
        });

        let c_name = add_filename(&self.add_name, ".c");
        let h_name = add_filename(&self.add_name, ".h");

        if busy {
            ui.label(
                egui::RichText::new("忙碌中：不能新增文件。")
                    .small()
                    .color(warn),
            );
        } else if c_name.is_none() {
            ui.label(
                egui::RichText::new("文件名不能为空，且不能包含路径分隔符。")
                    .small()
                    .color(warn),
            );
        }

        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !busy && c_name.is_some(),
                    egui::Button::new("新增 .c"),
                )
                .clicked()
            {
                if let Some(n) = c_name.clone() {
                    action = Some(Action::Add(n));
                }
            }

            if ui
                .add_enabled(
                    !busy && h_name.is_some(),
                    egui::Button::new("新增 .h"),
                )
                .clicked()
            {
                if let Some(n) = h_name.clone() {
                    action = Some(Action::Add(n));
                }
            }
        });

        ui.separator();
        ui.label(egui::RichText::new("重命名活动文件").strong());

        ui.horizontal(|ui| {
            ui.label("新名称");
            ui.add(
                egui::TextEdit::singleline(&mut self.rename_to)
                    .desired_width(180.0)
                    .hint_text("新文件名"),
            );
        });

        let active_ok = active.is_some();
        let new_name = self.rename_to.trim();
        let differs = active
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .map(|cur| cur != new_name)
            .unwrap_or(true);
        let name_valid = valid_name(&self.rename_to);
        let can_rename = !busy && active_ok && name_valid && differs;

        if !active_ok {
            ui.label(
                egui::RichText::new("未保存或无活动文件：重命名不可用。")
                    .small()
                    .color(warn),
            );
        } else if busy {
            ui.label(
                egui::RichText::new("忙碌中：不能重命名。")
                    .small()
                    .color(warn),
            );
        } else if !name_valid {
            ui.label(
                egui::RichText::new("新名称不能为空，且不能包含路径分隔符。")
                    .small()
                    .color(warn),
            );
        } else if !differs {
            ui.label(
                egui::RichText::new("新名称需与当前文件名不同。")
                    .small()
                    .weak(),
            );
        }

        if ui
            .add_enabled(can_rename, egui::Button::new("重命名"))
            .clicked()
        {
            action = Some(Action::Rename(self.rename_to.trim().to_string()));
        }

        ui.separator();
        ui.label(egui::RichText::new("移入 .trash").strong());

        let can_trash = !busy && active.is_some();

        if active.is_none() {
            ui.label(
                egui::RichText::new("未保存或无活动文件：不能移入 .trash。")
                    .small()
                    .color(warn),
            );
        } else if busy {
            ui.label(
                egui::RichText::new("忙碌中：不能移入 .trash。")
                    .small()
                    .color(warn),
            );
        }

        if ui
            .add_enabled(can_trash, egui::Button::new("移入 .trash…"))
            .clicked()
        {
            self.trash_target = active.map(Path::to_path_buf);
        }

        let target = self.trash_target.clone();
        if let Some(target) = target {
            ui.group(|ui| {
                ui.label(
                    egui::RichText::new("确认移入 .trash")
                        .strong()
                        .color(red),
                );
                ui.label("将以下活动文件移入项目的 .trash 目录：");
                ui.monospace(target.display().to_string());

                let same = active == Some(target.as_path());
                if !same {
                    ui.label(
                        egui::RichText::new("活动文件已变化，请重新选择。")
                            .small()
                            .color(warn),
                    );
                }

                ui.horizontal(|ui| {
                    let confirm_ok = !busy && same;
                    if ui
                        .add_enabled(confirm_ok, egui::Button::new("确认移入 .trash"))
                        .clicked()
                    {
                        action = Some(Action::Trash);
                    }

                    if ui.button("取消").clicked() {
                        self.trash_target = None;
                    }
                });
            });
        }

        action
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        project: &std::path::Path,
        active: Option<&std::path::Path>,
        busy: bool,
    ) -> Option<Action> {
        if !self.visible {
            return None;
        }

        self.init_project(project);
        self.sync_active(active);

        let mut open = self.visible;
        let mut action: Option<Action> = None;

        let _ = egui::Window::new("项目").frame(crate::surfaces::frame())
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(562.0).default_height(605.)

            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                design::setup(ui);
                ui.set_min_width(518.0);
                if !self.error.is_empty() {
                    ui.colored_label(
                        crate::theme::palette().error,
                        self.error.as_str(),
                    );
                    ui.add_space(2.0);
                }

                let mut selected=self.tab as usize;
                design::tabs(ui,&["新建项目","打开项目","导入 Keil","文件管理"],&mut selected);
                let next=[Tab::New,Tab::Open,Tab::Import,Tab::Files][selected];
                if next!=self.tab{self.error.clear();self.tab=next;}
                ui.add_space(3.);
                if busy {
                    ui.label(
                        egui::RichText::new("请先保存修改并等待当前任务结束，再切换工程。")
                            .small()
                            .color(crate::theme::palette().amber),
                    );
                    ui.add_space(2.0);
                }

                let act=egui::ScrollArea::vertical().max_height((ctx.screen_rect().height()-180.).max(215.)).auto_shrink([false,true]).show(ui,|ui|match self.tab {
                    Tab::New => self.new_tab_ui(ui, project, busy),
                    Tab::Open => self.open_tab_ui(ui, project, busy),
                    Tab::Import=>{
                        if self.import.is_none(){
                            design::section(ui,"从 Keil µVision 导入","选择 .uvprojx 或 .uvproj 文件，在新目录创建可编辑的 GCC 工程副本。");
                        }
                        if ui.button("选择 Keil 工程…").clicked(){
                            match pick(Kind::Keil,project){Ok(Some(p))=>self.import_from(&p),Err(e)=>self.error=e,_=>{}}
                        }
                        match self.import.as_mut().map(|i|i.ui(ui,busy)){
                            Some(Ok(true))=>Some(Action::Import),
                            Some(Err(e))=>{self.error=e;None}
                            _=>None
                        }
                    },
                    Tab::Files => self.files_tab_ui(ui, active, busy),
                }).inner;

                if let Some(a) = act {
                    action = Some(a);
                }
            });

        self.visible &= open;
        action
    }
}
