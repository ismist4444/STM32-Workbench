#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod wand;
mod ai;
mod vibe;
mod workspace;
mod rank;
mod vibe_button;
mod diff39;
mod editmenu;
mod reading;
mod zoom38;
mod surfaces;
mod keil;
mod picker;
mod history;
mod uv;
mod config_tree;
mod go_line;
mod output;
mod search;
mod outline;
mod group;
mod sidebar;
mod dialog;
mod deps;
mod functions;
mod symbol;
mod debugger;
mod probe;
mod mi;
mod watch;
mod debug_ui;
mod profile;
mod analysis;
mod manifest;
mod tables;
mod disasm;
mod controls;
mod peripheral;
mod peripheral_menu;
mod simulation;
mod bench;
mod console;
mod multi;
mod members;
mod clock;
mod link;
mod port;
mod timeline;
mod pins;
mod target;
mod vectors;
mod pinui;
mod large_package;
mod bridge;
mod environment;
mod receipt;
mod digest;
mod delivery;
use receipt::Status;
mod assist;
mod optim;
mod layout_map;
mod live;
mod autoprefix;
mod popup;
mod snips;
mod words;
mod lookup;
#[derive(Clone,Copy)]
enum CodeAction { Complete,Snippet,Comment,Definition,Occurrences }
mod highlight;
mod typing;
mod find;
mod projects;
mod panel;
mod portable;
use portable::template_dir;
mod openocd;
mod diagnostics;
mod flash;
mod builder;
mod editor;
mod theme;
mod appearance;
mod style_picker;

use editor::{Editor, SaveReport};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, TryRecvError},
    time::Duration,
};
use theme::*;


const ROW_H: f32 = 25.0;

struct BuildEvent { job: u64, seq: u64, line: String, done: bool, success: bool, elf: Option<PathBuf> }
struct BuildRequest { job: u64, project: PathBuf, revision: u64 }
trait BuildBackend { fn start(&mut self, request: BuildRequest) -> Receiver<BuildEvent>; }

struct ActiveBuild { job: u64, revision: u64, rx: Receiver<BuildEvent>, stale_logged: bool }
struct BuildSummary { job: u64, revision: u64, ok: bool, stale: bool, elf: Option<PathBuf> }
struct IdeApp { project: PathBuf, editor: Editor, logs: Vec<String>, active: Option<ActiveBuild>, last_build: Option<BuildSummary>, next_job: u64, builder: Box<dyn BuildBackend>, filter: String, flash: flash::Flash, pending: Option<u64>, jump: Option<usize>, real: bool, confirm: Option<u64>, flashing: Option<(u64,Receiver<Result<String,String>>)>, consumed: Option<u64>, panel:panel::Panel, find:find::Find, tools:ProjectTools, logo:egui::TextureHandle }

impl IdeApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        appearance::restore(&cc.egui_ctx);
        let logo = theme::logo_texture(&cc.egui_ctx);
        let import_arg=std::env::args_os().nth(1).map(PathBuf::from).filter(|p|keil::matches(p));
        let initial = if import_arg.is_some(){portable::restore_or_default()}else{portable::gui_startup()};
        let project = initial.as_ref().cloned().unwrap_or_else(|_| portable::base().unwrap_or_default().join("Projects"));
        let mut app = Self { project: project.clone(), editor: Editor::new(), logs: Vec::new(), active: None, last_build: None, next_job: 1, builder: Box::new(builder::NativeBuilder), filter: String::new(), flash: Default::default(), pending: None, jump: None, real:false, confirm:None, flashing:None, consumed:None, panel:Default::default(), find:Default::default(), tools:Default::default(), logo };
        if let Err(e) = initial {
            app.panel.visible=true;
            app.panel.error=e.clone();
            app.log(e);
            return app;
        }
        app.record_project();
        if let Some(p)=import_arg{app.panel.import_from(&std::path::absolute(&p).unwrap_or(p));}
        app.log(format!("STM32 Workbench 已就绪 · 工程 {}", project.display()));
        app.log("F7 仅构建。默认模拟下载。按 Alt+F7 → 调试与下载 选择探针，写入前需确认。");
        if let Some(main) = keil::entry(&project){
        match app.editor.open(&main) { Ok(_) => app.log(format!("已打开 {}", main.display())), Err(e) => app.log(format!("Startup open: {e}")) }}
        app
    }
    fn log(&mut self, msg: impl Into<String>) { self.logs.push(msg.into()); if self.logs.len() > 500 { self.logs.remove(0); } }
    fn report_save(&mut self, report: &SaveReport) {
        if report.saved > 0 { self.tools.index=Default::default(); self.tools.sidebar.refresh(); self.log(format!("已保存 {} 个文件。", report.saved)); }
        if report.errors.is_empty() && report.saved == 0 { self.log("没有需要保存的修改。"); }
        for (path, err) in &report.errors { self.log(format!("SAVE FAILED {}: {err}", path.display())); }
    }
    fn start_build(&mut self) {
        if self.tools.debug.busy(){return ;}
        if self.flashing.is_some() || self.confirm.is_some() { return; }
        if self.active.is_some() { self.log("Build request ignored: a build is already running (no duplicate jobs)."); return; }
        self.tools.delivery.reset();
        self.tools.diagnostics.clear();
        self.tools.sidebar.refresh();
        self.tools.debug.reset_build();
        self.tools.analysis=None;
        self.tools.listing=None;
        self.tools.reading=None;
        self.tools.dumping=None;
        if self.tools.show_plan { self.preview_plan(); }
        if let Some(b) = &mut self.last_build { b.elf = None; }
        let report = self.editor.save_all();
        self.report_save(&report);
        if !report.errors.is_empty() { self.log("Build stopped: Save All failed; failed edits were retained."); return; }
        let job = self.next_job; self.next_job += 1;
        let revision = self.editor.revision;
        self.tools.delivery.begin(job);
        let rx = self.builder.start(BuildRequest { job, project: self.project.clone(), revision });
        self.active = Some(ActiveBuild { job, revision, rx, stale_logged: false });
        self.log(format!("开始构建 #{job} · 版本 {revision} · arm-none-eabi-gcc"));
    }
    fn poll_build(&mut self) {
        let mut events = Vec::new();
        let mut disconnected = false;
        let info = self.active.as_ref().map(|a| (a.job, a.revision));
        if let Some(a) = &self.active {
            loop {
                match a.rx.try_recv() {
                    Ok(ev) => events.push(ev),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => { disconnected = true; break; }
                }
            }
        }
        let Some((job, rev)) = info else { return; };
        let mut finished = false;
        for ev in events {
            if ev.job != job { continue; }
            let stale = rev != self.editor.revision;
            let tag = if stale { "STALE: " } else { "" };
            if !stale { output::collect(&mut self.tools.diagnostics,&ev.line,ev.done,ev.success); }
            let seq = ev.seq;
            self.log(format!("[build #{job} event #{seq}] {tag}{}", ev.line));
            if ev.done {
                finished = true;
                let ok = ev.success && !stale;
                let elf = if ok { ev.elf } else { None };
                if let Some(path) = &elf { self.log(format!("[build #{job}] ELF: {}", path.display())); }
                self.last_build = Some(BuildSummary { job, revision: rev, ok, stale, elf });
            }
        }
        if finished || disconnected {
            if disconnected && !finished {
                if rev==self.editor.revision { self.tools.diagnostics.push("error: 构建进程意外退出".into()); }
                self.log(format!("[build #{job}] worker disconnected unexpectedly; build failed."));
                self.last_build = Some(BuildSummary { job, revision: rev, ok: false, stale: rev != self.editor.revision, elf: None });
            }
            let ms=self.tools.delivery.finish();
            self.log(format!("[build #{job}] 构建耗时 {ms} ms"));
            self.active = None;
        }
    }
    fn sync_stale(&mut self) {
        let rev = self.editor.revision;
        let mut active_stale = None;
        if let Some(a) = &mut self.active { if a.revision != rev && !a.stale_logged { a.stale_logged = true; active_stale = Some(a.job); } }
        if let Some(job) = active_stale { self.tools.diagnostics.clear(); self.log(format!("Build #{job} is now STALE: sources changed while it ran.")); }
        let mut done_stale = None;
        if let Some(b) = &mut self.last_build { if b.revision != rev { b.elf = None; if !b.stale { b.stale = true; done_stale = Some(b.job); } } }
        if let Some(job) = done_stale { self.tools.diagnostics.clear(); self.tools.analysis=None; self.tools.listing=None; self.log(format!("Build #{job} result is now STALE: sources changed after it finished.")); }
    }

    // ── Toolbar ──────────────────────────────────────────────────────────────
    fn toolbar(&mut self, ctx: &egui::Context) {
        let project_name = self.project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "project".to_owned());
        let project_path = self.project.display().to_string();
        let building = self.tools.sidebar.dialog.visible || self.tools.debug.busy() || self.tools.settings.visible || self.panel.visible || self.active.is_some() || self.flashing.is_some() || self.confirm.is_some();
        let dirty = self.editor.dirty_count();
        let mut do_save = false;
        let mut do_build = false;
        egui::TopBottomPanel::top("menu").show(ctx,|ui|{
            egui::menu::bar(ui,|ui|{
                ui.menu_button("文件",|ui|{
                    if ui.add_enabled(!building,egui::Button::new("新建工程…")).clicked(){self.panel.select(0);ui.close_menu();}
                    if ui.add_enabled(!building,egui::Button::new("打开工程…")).clicked(){self.panel.select(1);ui.close_menu();}
                    if ui.add_enabled(!building&&dirty==0,egui::Button::new("导入 Keil 工程…")).clicked(){
                        ui.close_menu();
                        match picker::pick(picker::Kind::Keil,&self.project){
                            Ok(Some(path))=>self.panel.import_from(&path),
                            Err(e)=>{self.panel.select(1);self.panel.error=e;}
                            _=>{}
                        }
                    }
                    if ui.add_enabled(!building,egui::Button::new("打开工程内文件…")).clicked(){
                        ui.close_menu();
                        let result=picker::pick(picker::Kind::Any,&self.project).and_then(|p|{
                            if let Some(file)=p{
                                let key=picker::relative(&self.project,&file)?;
                                if !matches!(ext_of(&file).as_str(),"c"|"h"|"s"|"ld"|"txt"|"md"|"inc"){return Err("请选择工程内的源文件或文本文件".into())}
                                self.editor.open(&self.project.join(key))?;
                            }
                            Ok(())
                        });
                        if let Err(e)=result{self.log(e.clone());self.panel.select(2);self.panel.error=e;}
                    }
                    if ui.button("全部保存    Ctrl+S").clicked(){do_save=true;ui.close_menu();}
                    ui.separator();
                    ui.weak("最近打开的工程");
                    let entries=self.panel.recent.get_or_insert_with(history::list).clone();
                    if entries.is_empty(){ui.weak("暂无记录");}
                    for (i,path) in entries.iter().enumerate(){
                        let full=path.display().to_string();
                        let short=if full.chars().count()>52{format!("{}…{}",full.chars().take(3).collect::<String>(),full.chars().skip(full.chars().count()-46).collect::<String>())}else{full.clone()};
                        if ui.add_enabled(!building && dirty==0,egui::Button::new(format!("{}    {short}",i+1))).on_hover_text(full).clicked(){
                            if let Err(e)=self.project_action(panel::Action::Open(path.clone())){
                                self.panel.select(1);
                                self.panel.error=format!("无法打开 {} · {e}",path.display());
                            }
                            ui.close_menu();
                        }
                    }
                    if dirty>0{ui.weak("请先保存修改再切换工程");}
                    if !entries.is_empty() && ui.button("清空最近工程记录").clicked(){
                        if let Err(e)=history::clear(){self.log(e);}
                        self.panel.recent=None;
                        ui.close_menu();
                    }
                });
                ui.menu_button("编辑",|ui|{
                    let c=self.editor.active().is_some_and(|t|matches!(ext_of(&t.path).as_str(),"c"|"h"));
                    for (label,action) in [
                        ("标识符补全    Ctrl+J",CodeAction::Complete),
                        ("代码片段    Ctrl+Shift+J",CodeAction::Snippet),
                        ("切换行注释    Ctrl+/",CodeAction::Comment),
                        ("转到函数定义    F12",CodeAction::Definition),
                        ("查找同名标识符    Shift+F12",CodeAction::Occurrences),
                    ]{
                        if ui.add_enabled(c,egui::Button::new(label)).clicked(){self.tools.action=Some(action);ui.close_menu();}
                    }
                    ui.separator();
                    if ui.button("全工程查找    Ctrl+Shift+F").clicked(){ self.open_search(); ui.close_menu(); }
                    if ui.add_enabled(self.editor.active().is_some(),egui::Button::new("跳转到行    Ctrl+G")).clicked(){ self.open_line(); ui.close_menu(); }
                    if ui.button("查找    Ctrl+F").clicked(){self.find.open(false,"");ui.close_menu();}
                    if ui.button("替换    Ctrl+H").clicked(){self.find.open(true,"");ui.close_menu();}
                });
                ui.menu_button("验收",|ui|{
                    if ui.button("软件仿真 · 波形…").clicked(){self.tools.sim.show=true;ui.close_menu();}
                    if ui.button("环境检测").clicked(){self.tools.delivery.inspect(&self.project);ui.close_menu();}
                    if ui.button("导出构建报告…").clicked(){self.tools.delivery.summary=true;ui.close_menu();}
                    if ui.button("保存界面截图    F6").clicked() {
                        ui.close_menu();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                    }

                });
                ui.menu_button("视图",|ui|{
                    if ui.button("时钟树计算器…").clicked(){self.tools.clock.visible=true;ui.close_menu();}
                    if ui.button("串口助手…").clicked(){self.tools.console.visible=true;ui.close_menu();}
                    ui.menu_button("外观主题",appearance::menu);
                    ui.menu_button("字体与字号",reading::controls);
                    ui.separator();
                    if ui.button("工程树").clicked(){self.tools.functions=false;self.tools.sidebar.files=false;self.filter.clear();ui.close_menu();}
                    if ui.button("函数列表").clicked(){self.tools.sidebar.refresh();self.filter.clear();self.tools.functions=true;ui.close_menu();}
                    if ui.button("构建分析").clicked(){self.open_analysis(false);ui.close_menu();}
                    if ui.button("反汇编").clicked(){self.open_analysis(true);ui.close_menu();}
                });
                ui.menu_button("项目",|ui|{
                    ui.add_enabled_ui(!building,|ui|{
                        if ui.button("管理源文件…").clicked(){self.panel.select(2);ui.close_menu();}
                        if ui.button("魔法棒 · 目标选项    Alt+F7").clicked(){self.open_settings();ui.close_menu();}
                        if ui.button("编译清单").clicked(){self.preview_plan();ui.close_menu();}
                        if ui.button("全部构建    F7").clicked(){do_build=true;ui.close_menu();}
                    });
                });
                ui.menu_button("下载",|ui|{
                    ui.add_enabled_ui(!building,|ui|{
                        if ui.button("下载设置…").clicked(){self.open_settings();self.tools.settings.tab=3;ui.close_menu();}
                        if ui.button("下载当前构建    F8").clicked(){self.download();ui.close_menu();}
                        if ui.button("构建并下载    F9").clicked(){self.build_download();ui.close_menu();}
                    });
                });
                ui.menu_button("调试",|ui|{
                    if ui.button("调试会话    Ctrl+F5").clicked(){self.tools.debug.visible=true;ui.close_menu();}
                });
                ui.menu_button("设置",|ui|{
                    if ui.button("Vibe Coding…").clicked(){self.tools.vibe.open();ui.close_menu();}
                    if ui.button("关于 STM32 Workbench").clicked(){self.tools.vibe.about=true;ui.close_menu();}
                });
                ui.separator();ui.small("STM32F10x");
            });
        });
        egui::TopBottomPanel::top("toolbar")
            .frame(Frame::new().fill(palette().panel_alt).inner_margin(Margin::symmetric(14, 8)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 9.0;
                    let word_font = FontId::new(15.5, if ui.fonts(|f|f.families().contains(&bold_family())) {bold_family()}else{FontFamily::Proportional});
                    let word = "Workbench";
                    let word_w = ui.painter().layout_no_wrap(word.to_owned(), word_font.clone(), palette().text).size().x;
                    let (brand, brand_resp) = ui.allocate_exact_size(egui::vec2(45.0 + word_w.max(68.0), 36.0), egui::Sense::hover());
                    let bp = ui.painter_at(brand);
                    let mark = egui::Rect::from_min_size(egui::pos2(brand.left(), brand.center().y - 18.0), egui::vec2(36.0, 36.0));
                    paint_logo(&bp, mark, &self.logo);
                    let tx = brand.left() + 45.0;
                    bp.text(egui::pos2(tx + 0.5, brand.top() + 3.0), Align2::LEFT_TOP, "STM32", FontId::new(10.0, FontFamily::Proportional), palette().text_dim);
                    bp.galley(egui::pos2(tx, brand.top() + 12.5), ui.painter().layout_no_wrap(word.to_owned(), word_font, palette().text), palette().text);
                    let _ = brand_resp.on_hover_text("STM32 Workbench");
                    v_sep(ui, 10.0);
                    let chip = Frame::new()
                        .fill(palette().surface)
                        .stroke(stroke(1.0, palette().border_soft))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                                paint_folder(&ui.painter_at(r), r.center(), true);
                                ui.label(RichText::new(project_name.chars().take(if ui.ctx().screen_rect().width()<1100. {6}else{20}).collect::<String>()).size(12.5).color(palette().text));

                            });
                        });
                    let _ = chip.response.on_hover_text(project_path);
                    v_sep(ui, 10.0);
                    let save = action_button(ui, BtnKind::Secondary, Some(Icon::Save), "全部保存", "Ctrl+S", true);
                    if save.clicked() { do_save = true; }
                    let _ = save.on_hover_text("保存全部修改 (Ctrl+S)");
                    let build = action_button(ui, BtnKind::Primary, Some(Icon::Play), "构建", "F7", !building);
                    if build.clicked() { do_build = true; }
                    let _ = build.on_hover_text("保存并构建工程 (F7)");
                    if wand::wand(ui,!building && !self.panel.visible && !self.tools.settings.visible && !self.tools.debug.busy()){self.open_settings();}
                    if vibe_button::button(ui,self.tools.ai.visible){self.tools.ai.visible^=true;}
                    if ui.add_enabled(!building, egui::Button::new(if self.real { "实物下载 F8" } else { "模拟 F8" })).on_hover_text("F8 · 当前有效固件").clicked() { self.download(); }
                    if ui.add_enabled(!building, egui::Button::new(if self.real { "构建并下载 F9" } else { "构建并模拟 F9" })).on_hover_text("F9 · 先编译，成功后再下载").clicked() { self.build_download(); }
                    if self.active.is_some() {
                        ui.add_space(2.0);
                        ui.add(egui::Spinner::new().size(13.0).color(palette().accent_light));
                        ui.label(RichText::new("构建中…").size(12.0).color(palette().accent_light));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if dirty > 0 { status_pill(ui, &format!("{dirty} 个未保存"), palette().amber); }
                        else { status_pill(ui, "已保存", palette().green); }
                    });
                });
            });
        if do_save { let report = self.editor.save_all(); self.report_save(&report); }
        if do_build { self.start_build(); }
    }

    // ── Status bar ───────────────────────────────────────────────────────────
    fn status_bar(&mut self, ctx: &egui::Context) {
        let (dot, label, text_col) = if let Some((job,_)) = &self.flashing { (palette().amber,format!("实物 #{} 正在写入",job),palette().amber) } else if let Some(a) = &self.active {
            let stale = a.revision != self.editor.revision;
            if stale { (palette().amber, format!("正在构建 #{} · 已过期", a.job), palette().amber) }
            else { (palette().accent_light, format!("正在构建 #{}", a.job), palette().text_dim) }
        } else if let Some(b) = &self.last_build {
            let stale = b.stale || b.revision != self.editor.revision;
            if b.ok && !stale { (palette().green, format!("构建 #{} 成功", b.job), palette().text_dim) }
            else if b.ok && stale { (palette().amber, format!("构建 #{} 成功 · 已过期", b.job), palette().amber) }
            else { (palette().error, format!("构建 #{} 失败{}", b.job, if stale { " · 已过期" } else { "" }), if stale { palette().amber } else { palette().text_dim }) }
        } else {
            (palette().muted, "尚未构建".to_owned(), palette().muted)
        };
        let (active_badge, active_rel, meta) = match self.editor.active() {
            Some(tab) => {
                let ext = ext_of(&tab.path);
                let rel = tab.path.strip_prefix(&self.project).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| tab.name());
                let enc = if tab.has_bom { "UTF-8 BOM" } else { "UTF-8" };
                let eol = if tab.crlf { "CRLF" } else { "LF" };
                (Some(ext), Some(rel), Some((enc, eol)))
            }
            None => (None, None, None),
        };
        let rev = self.editor.revision;
        let dirty = self.editor.dirty_count();
        egui::TopBottomPanel::bottom("status")
            .frame(Frame::new().fill(palette().panel_alt).inner_margin(Margin::symmetric(14, 5)))
            .show(ctx, move |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    dot_text(ui, dot, &label, text_col, 11.5);
                    dot_sep(ui);
                    if let (Some(rel), Some(ext)) = (&active_rel, &active_badge) {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(13.0, 13.0), egui::Sense::hover());
                        paint_file_badge(&ui.painter_at(r), r, ext);
                        ui.label(RichText::new(rel).size(11.5).color(palette().text_dim));
                    } else {
                        ui.label(RichText::new("没有打开的文件").size(11.5).color(palette().muted));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if dirty > 0 { dot_text(ui, palette().amber, &format!("{dirty} 个未保存"), palette().amber, 11.5); }
                        else { dot_text(ui, palette().green, "已保存", palette().muted, 11.5); }
                        dot_sep(ui);
                        ui.label(RichText::new(format!("修订 {rev}")).size(11.5).color(palette().muted));
                        if let Some((enc, eol)) = meta {
                            let font=reading::prefs(ui.ctx());
                            if ui.small_button(format!("{} pt",font.size)).on_hover_text("恢复默认字号    Ctrl+0").clicked(){reading::reset(ui.ctx())}
                            dot_sep(ui);
                            ui.label(RichText::new(eol).size(11.5).color(palette().muted));
                            dot_sep(ui);
                            ui.label(RichText::new(enc).size(11.5).color(palette().muted));
                        }
                    });
                });
            });
    }

    fn log_panel(&mut self,ctx:&egui::Context) {
        let live=&mut self.tools.live;
        if let Some(t)=self.editor.active().filter(|t|matches!(ext_of(&t.path).as_str(),"c"|"h") && t.last_error.is_none()){
            live.tick(ctx,&self.project,&t.path,self.editor.revision,&t.content);
        }else{*live=Default::default();}
        let mut rows=self.tools.diagnostics.clone();
        for line in &live.rows{
            if !rows.iter().any(|s|s==line || s.ends_with(line)){rows.push(format!("[实时] {line}"));}
        }
        let (clear,target)=self.tools.output.show(ctx,&self.logs,&rows,&live.status);
        if clear { self.logs.clear(); }
        if let Some(loc)=target { self.navigate(loc); }
    }
    fn log_download(&mut self, msg: impl Into<String>) {
        self.log(format!("[下载] {}",msg.into()));
    }
    fn open_search(&mut self) {
        self.find.visible=false;
        self.tools.go.visible=false;
        self.tools.search.open();
    }
    fn open_line(&mut self) {
        self.find.visible=false;
        self.tools.search.visible=false;
        self.tools.go.open();
    }
    fn tree_panel(&mut self, ctx: &egui::Context) {
        let root = self.project.clone();
        let project_name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "project".to_owned());
        egui::SidePanel::left("tree").resizable(true).default_width(268.0).min_width(200.0).max_width(420.0)
            .frame(Frame::new().fill(palette().panel).inner_margin(Margin::ZERO))
            .show(ctx, |ui| {
                self.sidebar_top(ui,&project_name);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    let outer_w = (ui.available_width() - 10.0).max(120.0);
                    field_frame().show(ui, |ui| {
                        ui.set_width(outer_w - 16.0);
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let (r, _) = ui.allocate_exact_size(egui::vec2(13.0, 13.0), egui::Sense::hover());
                            paint_search(&ui.painter_at(r), r.center(), palette().subtle);
                            let clear_w = if self.filter.is_empty() { 0.0 } else { 22.0 };
                            let tw = (outer_w - 16.0 - 13.0 - 6.0 - clear_w).max(40.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.filter)
                                    .id(egui::Id::new("tree_filter"))
                                    .hint_text(RichText::new("筛选…").size(12.0).color(palette().subtle))
                                    .frame(false)
                                    .margin(Margin::ZERO)
                                    .font(FontId::new(12.0, FontFamily::Proportional))
                                    .text_color(palette().text)
                                    .desired_width(tw),
                            );
                            if !self.filter.is_empty() {
                                let (cr, cresp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
                                let chov = cresp.hovered();
                                paint_close(&ui.painter_at(cr), cr.center(), 3.2, if chov { palette().text } else { palette().muted });
                                if chov { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                                if cresp.clicked() { self.filter.clear(); }
                            }
                        });
                    });
                });
                ui.add_space(8.0);
                ui.add(egui::Separator::default().spacing(0.0));
                egui::ScrollArea::vertical()
                    .id_salt(("tree_scroll",self.tools.functions,self.tools.sidebar.files))
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add_space(6.0);
                        if self.tools.functions {
                            self.function_rows(ui);
                        } else if root.is_dir() && !self.tools.sidebar.files {
                            self.project_rows(ui);
                        } else if root.is_dir() {
                            if self.filter.trim().is_empty() {
                                self.tree(ui, &root, 0, &root);
                            } else {
                                self.filtered_tree(ui, &root);
                            }
                        } else {
                            ui.horizontal(|ui| {
                                ui.add_space(14.0);
                                ui.label(RichText::new("找不到工程目录").size(12.0).color(palette().error));
                            });
                        }
                        ui.add_space(8.0);
                    });
                let bounds = ui.max_rect();
                ui.painter().vline(bounds.right() - 0.5, bounds.y_range(), stroke(1.0, palette().border));
            });
    }

    fn tree(&mut self, ui: &mut egui::Ui, dir: &Path, depth: usize, root: &Path) {
        let Ok(read) = fs::read_dir(dir) else { return; };
        let mut entries: Vec<(PathBuf, bool)> = read
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let ft = e.file_type().ok()?;
                let is_dir = ft.is_dir();
                let name = e.file_name().to_string_lossy().into_owned();
                if (!visible_entry(&name, is_dir) && !(depth==0 && config_tree::config_name(&name))) || (!is_dir && !ft.is_file()) { return None; }
                Some((e.path(), is_dir))
            })
            .collect();
        entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| name_key(&a.0).cmp(&name_key(&b.0))));
        if depth==0 { self.config_rows(ui,root,&mut entries); }
        for (path, is_dir) in entries {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if is_dir {
                let rel = path.strip_prefix(root).unwrap_or(path.as_path());
                let default_open = !is_vendor(rel) && depth < 2;
                let id = ui.make_persistent_id(("dir", &path));
                let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, default_open);
                let open = state.is_open();
                let count = count_children(&path);
                let title=&name;
                let response=dir_row(ui, title, depth, open, count);
                self.disk_context(&response,&path,true);
                if response.clicked() {
                    state.set_open(!open);
                    state.store(ui.ctx());
                }
                if state.is_open() {
                    self.tree(ui, &path, depth + 1, root);
                }
            } else {
                let active = self.editor.active().map(|t| t.path == path).unwrap_or(false);
                let dirty = self.editor.tabs.iter().any(|t| t.path == path && t.is_dirty());
                let response=file_row(ui,&path,depth,active,dirty);
                self.disk_context(&response,&path,false);
                if response.clicked() {
                    if let Err(e) = self.editor.open(&path) { self.log(format!("打开失败 · {e}")); }
                }
            }
        }
    }

    fn filtered_tree(&mut self, ui: &mut egui::Ui, root: &Path) {
        let needle = self.filter.trim().to_ascii_lowercase();
        let mut files = Vec::new();
        collect_files(root, &mut files);
        for name in [".target-build", ".pc13-build", ".stm32-groups"] {
            let path = root.join(name);
            if path.symlink_metadata().is_ok_and(|m|m.is_file()) { files.push(path); }
        }
        let mut matches: Vec<PathBuf> = files
            .into_iter()
            .filter(|p| {
                p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/").to_ascii_lowercase().contains(&needle)
            })
            .collect();
        matches.sort_by(|a, b| name_key(a).cmp(&name_key(b)).then_with(|| a.cmp(b)));
        if matches.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                ui.label(RichText::new(format!("没有匹配的文件 \"{}\"", self.filter.trim())).size(12.0).color(palette().muted));
            });
            return;
        }
        for path in matches {
            let active = self.editor.active().map(|t| t.path == path).unwrap_or(false);
            let dirty = self.editor.tabs.iter().any(|t| t.path == path && t.is_dirty());
            let folder = path.parent().and_then(|d| d.strip_prefix(root).ok()).map(|d| d.to_string_lossy().replace('\\', "/")).filter(|s| !s.is_empty());
            if match_row(ui, &path, folder.as_deref(), active, dirty).clicked() {
                if let Err(e) = self.editor.open(&path) { self.log(format!("打开失败 · {e}")); }
            }
        }
    }

    // ── Center: tabs, breadcrumb, editor ────────────────────────────────────
    fn central(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(palette().canvas).inner_margin(Margin::ZERO))
            .show(ctx, |ui| {
                self.show_tabbar(ui);
                if self.editor.active_index().is_some() { self.show_breadcrumb(ui); }
                self.show_editor(ui);
            });
    }

    fn show_tabbar(&mut self, ui: &mut egui::Ui) {
        let full_w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(full_w, 36.0), egui::Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, CornerRadius::ZERO, palette().panel);
        p.hline(rect.x_range(), rect.bottom() - 0.5, stroke(1.0, palette().border));
        if self.editor.tabs.is_empty() { return; }

        let infos: Vec<(String, String, bool, bool, String)> = self.editor.tabs.iter().enumerate()
            .map(|(i, t)| (t.name(), ext_of(&t.path), t.is_dirty(), i == self.editor.active, t.path.display().to_string()))
            .collect();
        let (mut switch, mut close) = (None, None);
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            egui::ScrollArea::horizontal()
                .id_salt("tabbar_scroll")
                .auto_shrink([false, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let font = FontId::new(13.0, FontFamily::Proportional);
                        for (i, (name, ext, dirty, active, tip)) in infos.iter().enumerate() {
                            let text_w = ui.painter().layout_no_wrap(name.clone(), font.clone(), palette().text).size().x;
                            let w = (12.0 + 16.0 + 7.0 + text_w + if *dirty { 12.0 } else { 0.0 } + 8.0 + 20.0 + 8.0).clamp(118.0, 240.0);
                            let (tab_rect, resp) = ui.allocate_exact_size(egui::vec2(w, 36.0), egui::Sense::click());
                            let hov = resp.hovered();
                            let tp = ui.painter_at(tab_rect);
                            if *active {
                                tp.rect_filled(tab_rect, CornerRadius::ZERO, palette().canvas);
                                tp.rect_filled(
                                    egui::Rect::from_min_size(egui::pos2(tab_rect.left() + 9.0, tab_rect.top()), egui::vec2((w - 18.0).max(4.0), 2.0)),
                                    CornerRadius::same(1),
                                    palette().accent,
                                );
                            } else if hov {
                                tp.rect_filled(tab_rect, CornerRadius::ZERO, crate::theme::tint(crate::theme::palette().text, 9));
                            }
                            if !*active {
                                tp.vline(tab_rect.right() - 0.5, (tab_rect.top() + 9.0)..=(tab_rect.bottom() - 9.0), stroke(1.0, palette().border_soft));
                            }
                            let badge = egui::Rect::from_min_size(egui::pos2(tab_rect.left() + 12.0, tab_rect.center().y - 8.0), egui::vec2(16.0, 16.0));
                            paint_file_badge(&tp, badge, ext);
                            let text_x = tab_rect.left() + 35.0;
                            let name_col = if *active { palette().text } else if hov { palette().text_dim } else { palette().muted };
                            tp.text(egui::pos2(text_x, tab_rect.center().y), Align2::LEFT_CENTER, name, font.clone(), name_col);
                            if *dirty {
                                tp.circle_filled(egui::pos2(text_x + text_w + 7.0, tab_rect.center().y), 2.5, palette().amber);
                            }
                            let close_center = egui::pos2(tab_rect.right() - 20.0, tab_rect.center().y);
                            let close_rect = egui::Rect::from_center_size(close_center, egui::vec2(20.0, 20.0));
                            let close_hovered = hov && resp.hover_pos().map(|pos| close_rect.contains(pos)).unwrap_or(false);
                            if close_hovered {
                                tp.rect_filled(close_rect, CornerRadius::same(5), palette().surface_active);
                            }
                            let close_col = if close_hovered { palette().text } else if *active || hov { palette().muted } else { palette().subtle };
                            paint_close(&tp, close_center, 3.6, close_col);
                            if hov { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                            if resp.clicked() {
                                if resp.interact_pointer_pos().map(|pos| close_rect.contains(pos)).unwrap_or(false) { close = Some(i); }
                                else { switch = Some(i); }
                            }
                            let _ = resp.on_hover_text(tip.clone());
                        }
                    });
                });
        });
        if let Some(i) = close {
            if let Err(e) = self.editor.close(i) { self.log(format!("Close blocked: {e}")); }
        }
        if let Some(i) = switch { if i < self.editor.tabs.len() { self.editor.active = i; } }
    }

    fn show_breadcrumb(&mut self, ui: &mut egui::Ui) {
        let Some(idx) = self.editor.active_index() else { return; };
        let full_w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(full_w, 28.0), egui::Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, CornerRadius::ZERO, palette().canvas);
        p.hline(rect.x_range(), rect.bottom() - 0.5, stroke(1.0, palette().border_soft));
        let tab = &self.editor.tabs[idx];
        let ext = ext_of(&tab.path);
        let rel: Vec<String> = match tab.path.strip_prefix(&self.project) {
            Ok(r) => r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect(),
            Err(_) => vec![tab.name()],
        };
        let cy = rect.center().y;
        let badge = egui::Rect::from_min_size(egui::pos2(rect.left() + 15.0, cy - 7.0), egui::vec2(14.0, 14.0));
        paint_file_badge(&p, badge, &ext);
        let font = FontId::new(11.5, FontFamily::Proportional);
        let mut x = badge.right() + 8.0;
        for (i, seg) in rel.iter().enumerate() {
            let last = i + 1 == rel.len();
            let r = p.text(egui::pos2(x, cy), Align2::LEFT_CENTER, seg, font.clone(), if last { palette().text_dim } else { palette().muted });
            x = r.right();
            if !last {
                let sr = p.text(egui::pos2(x + 5.0, cy - 0.5), Align2::LEFT_CENTER, "›", font.clone(), palette().subtle);
                x = sr.right() + 5.0;
            }
        }
        let lines = tab.content.split('\n').count().max(1);
        let info = format!("{} · {} 行", language_label(&ext), lines);
        let button = egui::Rect::from_center_size(egui::pos2(rect.right()-162.0, cy), egui::vec2(104.0,22.0));
        if button.left() > x + 8.0 {
            let resp = ui.interact(button,ui.id().with("find_button"),egui::Sense::click());
            p.text(button.center(),Align2::CENTER_CENTER,"查找 / 替换",font.clone(),if resp.hovered(){palette().text}else{palette().accent_light});
            if resp.on_hover_text("Ctrl+F 查找  ·  Ctrl+H 替换  ·  F3 下一个").clicked(){self.find.open(true,"");}
        }
        p.text(egui::pos2(rect.right() - 15.0, cy), Align2::RIGHT_CENTER, info, font, palette().subtle);
    }

    fn show_empty(&mut self, ui: &mut egui::Ui) {
        ui.centered_and_justified(|ui| {
            Frame::new()
                .fill(palette().panel)
                .stroke(stroke(1.0, palette().border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::symmetric(34, 26))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        let (r, _) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::hover());
                        paint_logo(&ui.painter_at(r), r, &self.logo);
                        ui.add_space(6.0);
                        ui.label(RichText::new("没有打开的文件").size(15.0).color(palette().text_dim));
                        ui.label(RichText::new("在工程树中选择文件开始编辑。").size(12.0).color(palette().muted));
                    });
                });
        });
    }

    fn show_editor(&mut self, ui: &mut egui::Ui) {
        let Some(idx) = self.editor.active_index() else { self.show_empty(ui); return; };
        if let Some(err) = self.editor.tabs[idx].last_error.clone() {
            let path = self.editor.tabs[idx].path.display().to_string();
            Frame::new()
                .fill(tint(palette().error, 20))
                .stroke(stroke(1.0, tint(palette().error, 80)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 7))
                .outer_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                        paint_exclaim(&ui.painter_at(r), r.center(), 7.5, palette().error);
                        ui.add(egui::Label::new(RichText::new(format!("Save failed for {path}: {err}")).size(12.0).color(palette().error)).wrap());
                    });
                });
        }
        let path = self.editor.tabs[idx].path.clone();
        let id = egui::Id::new(("editor_text", &path));
        let c_mode = matches!(ext_of(&path).as_str(), "c" | "h");
        let enabled = !self.tools.go.visible && !self.tools.search.visible && !self.panel.visible && self.confirm.is_none();
        let enabled=enabled && !self.tools.settings.visible && !self.tools.sidebar.dialog.visible;
        if !enabled || !c_mode || self.tools.assist_target.as_ref()!=Some(&(path.clone(),self.editor.revision)) || self.jump.is_some(){
            self.tools.assist.visible=false;
        }
        let mut action=self.tools.action.take();
        if let Some((_,_,cmd))=self.tools.edit_command.take().filter(|(k,rev,_)|*k==id && *rev==self.editor.revision && enabled){
            use editmenu::Cmd;
            match cmd{
                Cmd::Cut|Cmd::Copy|Cmd::Paste=>{
                    ui.memory_mut(|m|m.request_focus(id));
                    if cmd==Cmd::Paste{ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);}
                    else{ui.input_mut(|i|i.events.push(if cmd==Cmd::Copy{egui::Event::Copy}else{egui::Event::Cut}));}
                },
                Cmd::Undo=>editmenu::key(ui,id,egui::Key::Z),
                Cmd::Redo=>editmenu::key(ui,id,egui::Key::Y),
                Cmd::SelectAll=>editmenu::key(ui,id,egui::Key::A),
                Cmd::Find=>editmenu::key(ui,id,egui::Key::F),
                Cmd::Replace=>editmenu::key(ui,id,egui::Key::H),
                Cmd::Go=>self.open_line(),
                Cmd::Comment=>action=Some(CodeAction::Comment),
                Cmd::Definition=>action=Some(CodeAction::Definition),
                Cmd::Occurrences=>action=Some(CodeAction::Occurrences),
                Cmd::Complete=>action=Some(CodeAction::Complete),
                Cmd::Snippet=>action=Some(CodeAction::Snippet),
                _=>{}
            }
        }
        if enabled && c_mode && !self.tools.assist.visible && ui.memory(|m|m.has_focus(id)) {
            use egui::{Key,Modifiers as M};
            for (mods,key,cmd) in [(M::COMMAND|M::SHIFT,Key::J,CodeAction::Snippet),
                (M::COMMAND,Key::J,CodeAction::Complete),(M::COMMAND,Key::Slash,CodeAction::Comment),
                (M::SHIFT,Key::F12,CodeAction::Occurrences),(M::NONE,Key::F12,CodeAction::Definition)] {
                if ui.input_mut(|i|i.consume_key(mods,key)){action=Some(cmd);break;}
            }
        }
        let mut supplied=None;
        if let Some(command)=action.filter(|_|enabled && c_mode){
            self.find.visible=false;
            self.tools.lookup.visible=false;
            self.tools.assist.visible=false;
            let text=&self.editor.tabs[idx].content;
            let range=egui::TextEdit::load_state(ui.ctx(),id).and_then(|s|s.cursor.char_range()).unwrap_or_default();
            let len=text.chars().count();
            let (a,b)=(range.primary.index.min(len),range.secondary.index.min(len));
            let (start,end)=(a.min(b),a.max(b));
            match command {
                CodeAction::Comment=>supplied=Some(snips::toggle(text,start,end)),
                CodeAction::Complete|CodeAction::Snippet=>{
                    let snippet=matches!(command,CodeAction::Snippet);
                    let others=if snippet {vec![]} else {self.editor.tabs.iter().filter(|t|t.path!=path && matches!(ext_of(&t.path).as_str(),"c"|"h")).map(|t|t.content.clone()).collect()};
                    self.tools.assist.open(text,start,end,&others,snippet);
                    self.tools.assist_target=Some((path.clone(),self.editor.revision));
                }
                _=>{
                    let name=words::token(text,start).2;
                    if name.is_empty(){self.log("请将光标放在 C 标识符上。");}
                    else {self.tools.lookup.start(&self.project,&self.editor,name,matches!(command,CodeAction::Definition));}
                }
            }
        }
        let picking=self.tools.assist.visible;
        if c_mode {self.tools.index.poll(&self.project,ui.ctx());}
        let auto=enabled && c_mode && !picking && supplied.is_none() && self.jump.is_none() && !self.find.visible;
        if !auto || self.tools.popup_target!=Some((id,self.editor.revision)) {
            self.tools.popup.items.clear();
        }else if !self.tools.popup.items.is_empty(){
            let dismiss=ui.input(|i|i.key_pressed(egui::Key::Escape));
            supplied=self.tools.popup.show(ui.ctx(),&self.editor.tabs[idx].content);
            if dismiss{ui.memory_mut(|m|m.request_focus(id));}
        }
        let typing=auto && supplied.is_none() && ui.memory(|m|m.has_focus(id)) &&
            ui.input(|i|i.events.iter().any(|e|matches!(e,egui::Event::Text(t)|egui::Event::Ime(egui::ImeEvent::Commit(t)) if t.ends_with(|c:char|c.is_ascii_alphanumeric()||matches!(c,'_'|'.'|'>')))));
        let mut offer=None;
        if picking {
            supplied=self.tools.assist.show(ui.ctx(),&self.editor.tabs[idx].content);
            if !self.tools.assist.visible {
                ui.input_mut(|i|{i.consume_key(egui::Modifiers::NONE,egui::Key::Enter);});
                ui.memory_mut(|m|m.request_focus(id));
            }
        }
        if enabled && !picking {
            if let Some(edit)=self.tools.ai.take_edit(&path,self.editor.revision,&self.editor.tabs[idx].content){supplied=Some(edit);}
        }
        let (assisted, scroll) = bridge::prepare(ui,id,&mut self.editor.tabs[idx].content,&mut self.find,c_mode,enabled && !picking,supplied);
        let view = ui.available_size();
        let (line_count, cols) = {
            let content = &self.editor.tabs[idx].content;
            let line_count = content.split('\n').count().max(1);
            let cols = content.split('\n').map(|l| l.chars().map(|c| if c.is_ascii() { 1usize } else { 2 }).sum::<usize>()).max().unwrap_or(80).max(60);
            (line_count, cols)
        };
        let code_font = reading::input(ui,id,enabled && !picking);
        let row_height=ui.fonts(|f|f.row_height(&code_font)).max(code_font.size*1.38);
        let anchor=ui.input(|i|i.pointer.hover_pos()).filter(|p|ui.available_rect_before_wrap().contains(*p))
            .map(|p|(p.y-ui.cursor().top()-10.).max(0.)).unwrap_or(0.);
        let revision=self.editor.revision;
        let ch_w = ui.ctx().fonts(|f| f.glyph_width(&code_font, '0')).max(6.0);
        let changed = {
            let tab = &mut self.editor.tabs[idx];
            let nums = (1..=line_count).map(|n| format!("{n:>4}")).collect::<Vec<_>>().join("\n");
            let width = (cols as f32 * ch_w + 28.0).max((view.x - 110.0).max(240.0));
            let rows = ((view.y / row_height).ceil() as usize).max(line_count).max(1);
            let mut changed = false;
            ui.push_id(("editor_scroll", &path), |ui| {
                let scroll_id=ui.make_persistent_id(egui::Id::new("editor_scroll_area"));
                let previous=ui.ctx().data_mut(|d|{
                    let id=scroll_id.with("row_height");
                    let old=d.get_temp::<f32>(id).unwrap_or(row_height);
                    d.insert_temp(id,row_height);
                    old
                });
                let mut area=egui::ScrollArea::both();
                if previous!=row_height && previous>0.{
                    if let Some(st)=egui::scroll_area::State::load(ui.ctx(),scroll_id){
                        area=area.vertical_scroll_offset(((st.offset.y+anchor)*row_height/previous-anchor).max(0.));
                    }
                }
                area.id_salt("editor_scroll_area")
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                        ui.add_space(10.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(14.0);
                            let mut lines=egui::text::LayoutJob::default();
                            lines.append(&nums,0.,egui::TextFormat{font_id:code_font.clone(),line_height:Some(row_height),color:palette().subtle,..Default::default()});
                            let numbers=ui.add(egui::Label::new(lines).extend());
                            if c_mode {
                                if let Ok(rel)=path.strip_prefix(&self.project) {
                                    self.tools.debug.gutter(ui,numbers.rect,rel,line_count);
                                }
                            }
                            ui.add_space(12.0);
                            let mut layout = |ui: &egui::Ui, text: &str, _: f32| {
                                let mut job=if c_mode{highlight::layout(text,&code_font)}else{
                                    egui::text::LayoutJob::simple(text.to_owned(),code_font.clone(),palette().text,f32::INFINITY)
                                };
                                for section in &mut job.sections{section.format.line_height=Some(row_height);}
                                ui.fonts(|f|f.layout_job(job))
                            };
                            let edit = egui::TextEdit::multiline(&mut tab.content).interactive(!self.tools.assist.visible);
                            let edit=edit.layouter(&mut layout);
                            let line_mark=ui.painter().add(egui::Shape::Noop);
                            // egui treats any pointer press as the start of a text drag.
                            let saved=if ui.input(|i| i.pointer.secondary_down() || i.pointer.secondary_pressed()){
                                egui::TextEdit::load_state(ui.ctx(),id).and_then(|s|s.cursor.char_range()).filter(|r|r.primary.index!=r.secondary.index)
                            }else{None};
                            let mut r = edit
                                    .id(id)
                                    .code_editor()
                                    .frame(false)
                                    .margin(Margin::ZERO)
                                    .font(code_font.clone())
                                    .text_color(palette().text)
                                    .desired_width(width)
                                    .desired_rows(rows).show(ui);
                            if let Some(range)=saved{
                                r.state.cursor.set_char_range(Some(range));
                                r.state.clone().store(ui.ctx(),id);
                                if r.cursor_range.is_some_and(|x|x.is_empty()){ui.ctx().request_repaint();}
                            }
                            if r.response.has_focus() {
                                if let Some(range)=r.cursor_range.filter(|v|v.is_empty()){
                                    let caret=r.galley.pos_from_cursor(&range.primary).translate(r.galley_pos.to_vec2());
                                    let mut line=r.response.rect;
                                    line.min.y=caret.center().y-row_height/2.;
                                    line.max.y=line.min.y+row_height;
                                    line.min.x=numbers.rect.left();
                                    ui.painter().set(line_mark,egui::Shape::rect_filled(line,0,tint(palette().accent,14)));
                                }
                            }
                            if enabled && !picking {
                                if let Some(cmd)=editmenu::attach(ui,&mut r,c_mode){
                                    self.tools.edit_command=Some((id,revision,cmd));
                                }
                            }
                            changed = assisted || r.response.changed();
                            if typing && changed && !assisted {
                                if let Some(range)=r.cursor_range.filter(|v|v.is_empty()){
                                    let end=range.primary.ccursor.index;
                                    let member=self.tools.index.member(&tab.content,end);
                                    if let Some(prefix)=member.as_ref().map(|m|m.0.clone()).or_else(||autoprefix::prefix(&tab.content,end)){
                                        let rect=r.galley.pos_from_cursor(&range.primary).translate(r.galley_pos.to_vec2());
                                        offer=Some((prefix,end,rect.left_bottom(),member));
                                    }
                                }
                            }
                            if c_mode && !changed {self.tools.live.paint(ui,&r,&path);}
                            if let Some(end) = scroll {
                                let caret = r.galley.pos_from_ccursor(egui::text::CCursor::new(end)).translate(r.galley_pos.to_vec2());
                                ui.scroll_to_rect(caret, None);
                            }
                            if let Some(index) = self.jump.take() { jump_cursor(ui, r, index); }
                        });
                        ui.add_space(10.0);
                    });
            });
            changed
        };
        if changed { self.editor.mark_edited(idx); }
        if let Some((prefix,end,pos,member))=offer{
            let items=member.map(|m|m.1).unwrap_or_else(||self.tools.index.matches(&prefix,&self.editor));
            self.tools.popup=popup::Popup{items,pos,sel:0,start:end-prefix.len(),end};
            self.tools.popup_target=Some((id,self.editor.revision));
            ui.ctx().request_repaint();
        }
    }
}

// ── Tree helpers ─────────────────────────────────────────────────────────────
fn dir_row(ui: &mut egui::Ui, name: &str, depth: usize, open: bool, children: usize) -> egui::Response {
    let width = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, ROW_H), egui::Sense::click());
    let cy = rect.center().y;
    let base = rect.left() + 10.0 + depth as f32 * 14.0;
    let p = ui.painter_at(rect);
    let hov = resp.hovered();
    if hov {
        p.rect_filled(rect.shrink2(egui::vec2(6.0, 1.0)), CornerRadius::same(5), palette().surface);
    }
    paint_chevron(&p, egui::pos2(base + 6.0, cy), open, if hov { palette().text_dim } else { palette().muted });
    paint_folder(&p, egui::pos2(base + 23.0, cy), open);
    let name_col = if open || hov { palette().text } else { palette().text_dim };
    p.text(egui::pos2(base + 38.0, cy), Align2::LEFT_CENTER, name, FontId::new(13.0, FontFamily::Proportional), name_col);
    p.text(egui::pos2(rect.right() - 12.0, cy), Align2::RIGHT_CENTER, children.to_string(), FontId::new(10.5, FontFamily::Proportional), palette().subtle);
    if hov { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

fn file_row(ui: &mut egui::Ui, path: &Path, depth: usize, active: bool, dirty: bool) -> egui::Response {
    let width = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, ROW_H), egui::Sense::click());
    let cy = rect.center().y;
    let base = rect.left() + 10.0 + depth as f32 * 14.0;
    let p = ui.painter_at(rect);
    let hov = resp.hovered();
    let bg = rect.shrink2(egui::vec2(6.0, 1.0));
    if active {
        p.rect_filled(bg, CornerRadius::same(5), tint(palette().accent, 30));
        p.rect_filled(egui::Rect::from_min_size(egui::pos2(bg.left() + 0.5, cy - 7.0), egui::vec2(2.0, 14.0)), CornerRadius::same(1), palette().accent);
    } else if hov {
        p.rect_filled(bg, CornerRadius::same(5), palette().surface);
    }
    let ext = ext_of(path);
    paint_file_badge(&p, egui::Rect::from_min_size(egui::pos2(base + 16.0, cy - 8.0), egui::vec2(16.0, 16.0)), &ext);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let col = if active || hov { palette().text } else { palette().text_dim };
    let tr = p.text(egui::pos2(base + 38.0, cy), Align2::LEFT_CENTER, &name, FontId::new(13.0, FontFamily::Proportional), col);
    if dirty { p.circle_filled(egui::pos2(tr.right() + 8.0, cy), 2.5, palette().amber); }
    if hov { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

fn match_row(ui: &mut egui::Ui, path: &Path, folder: Option<&str>, active: bool, dirty: bool) -> egui::Response {
    let width = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, ROW_H), egui::Sense::click());
    let cy = rect.center().y;
    let p = ui.painter_at(rect);
    let hov = resp.hovered();
    let bg = rect.shrink2(egui::vec2(6.0, 1.0));
    if active {
        p.rect_filled(bg, CornerRadius::same(5), tint(palette().accent, 30));
        p.rect_filled(egui::Rect::from_min_size(egui::pos2(bg.left() + 0.5, cy - 7.0), egui::vec2(2.0, 14.0)), CornerRadius::same(1), palette().accent);
    } else if hov {
        p.rect_filled(bg, CornerRadius::same(5), palette().surface);
    }
    let ext = ext_of(path);
    paint_file_badge(&p, egui::Rect::from_min_size(egui::pos2(rect.left() + 17.0, cy - 8.0), egui::vec2(16.0, 16.0)), &ext);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let col = if active || hov { palette().text } else { palette().text_dim };
    let tr = p.text(egui::pos2(rect.left() + 39.0, cy), Align2::LEFT_CENTER, &name, FontId::new(13.0, FontFamily::Proportional), col);
    if dirty { p.circle_filled(egui::pos2(tr.right() + 8.0, cy), 2.5, palette().amber); }
    if let Some(folder) = folder {
        p.text(egui::pos2(rect.right() - 12.0, cy), Align2::RIGHT_CENTER, folder, FontId::new(10.5, FontFamily::Proportional), palette().subtle);
    }
    if hov { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

fn visible_entry(name: &str, is_dir: bool) -> bool {
    if name.starts_with('.') { return false; }
    if is_dir {
        let l = name.to_ascii_lowercase();
        !matches!(l.as_str(), "build" | "target" | "node_modules")
    } else { true }
}

fn is_vendor(rel: &Path) -> bool {
    rel.components().any(|c| {
        let s = c.as_os_str().to_string_lossy();
        ["drivers", "middlewares", "libraries", "cmsis"].iter().any(|v| s.eq_ignore_ascii_case(v))
    })
}

fn name_key(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

fn count_children(dir: &Path) -> usize {
    let Ok(read) = fs::read_dir(dir) else { return 0; };
    read.filter_map(|e| e.ok()).filter(|e| {
        let ft = e.file_type().ok();
        let is_dir = ft.map(|t| t.is_dir()).unwrap_or(false);
        let name = e.file_name().to_string_lossy().into_owned();
        visible_entry(&name, is_dir) && ft.map(|t| t.is_file() || t.is_dir()).unwrap_or(false)
    }).count()
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = fs::read_dir(dir) else { return; };
    for e in read.filter_map(|e| e.ok()) {
        let Ok(ft) = e.file_type() else { continue; };
        let name = e.file_name().to_string_lossy().into_owned();
        if !visible_entry(&name, ft.is_dir()) { continue; }
        let p = e.path();
        if ft.is_dir() { collect_files(&p, out); }
        else if ft.is_file() { out.push(p); }
    }
}

fn language_label(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "c" => "C",
        "h" => "C 头文件",
        "s" => "ARM Assembly",
        "ld" => "链接脚本",
        "ps1" => "PowerShell",
        "md" => "Markdown",
        _ => "Text",
    }
}

fn log_color(line: &str) -> Color32 {
    let lower = line.to_ascii_lowercase();
    if line.contains("烧录失败") || line.contains("无法烧录") || line.contains("FAILED") || lower.contains("failed") || lower.contains("disconnected") || lower.contains("error") { palette().error }
    else if line.contains("STALE") { palette().amber }
    else if line.contains("烧录成功") || line.contains("Native build OK") { palette().green }
    else if line.contains("BUILD") || line.contains("Native build") || line.contains("ELF:") || line.contains("Saved ") { palette().accent_light }
    else { palette().text_dim }
}

fn save_screen(image: &egui::ColorImage) -> Result<PathBuf, String> {
    use eframe::icon_data::IconDataExt;
    use std::io::Write;
    let dir = portable::base()?.join("Screenshots");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?.as_millis();
    let path = dir.join(format!("Workbench-{stamp}.png"));
    let png = egui::IconData {
        width: image.width() as u32,
        height: image.height() as u32,
        rgba: image.pixels.iter().flat_map(|p| p.to_array()).collect(),
    }.to_png_bytes()?;
    std::fs::File::create_new(&path).and_then(|mut f| f.write_all(&png))
        .map_err(|e| e.to_string())?;
    Ok(path)
}

impl eframe::App for IdeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(msg)=appearance::poll(ctx){self.log(msg);}
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F6)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        if let Some(image) = ctx.input(|i| i.events.iter().find_map(|e| match e {
            egui::Event::Screenshot { image, .. } => Some(image.clone()),
            _ => None,
        })) {
            self.log(match save_screen(&image) {
                Ok(path) => format!("界面截图已保存到 {}", path.display()),
                Err(e) => format!("截图保存失败 · {e}"),
            });
        }
        self.poll_build();
        self.poll_flash();
        self.finish_download();
        if (self.tools.debug.busy() || self.editor.dirty_count() > 0 || self.flashing.is_some()) && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.log("请先结束调试、等待下载完成并保存文件。");
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) { let report = self.editor.save_all(); self.report_save(&report); }
        let pressed = |key| ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key:k, pressed:true, repeat:false,modifiers,.. } if *k==key && modifiers.is_none())));
        if ctx.input(|i|i.modifiers.is_none()) && !self.panel.visible && !self.tools.settings.visible && pressed(egui::Key::F7) { self.start_build(); }
        else if !self.panel.visible && !self.tools.settings.visible && pressed(egui::Key::F9) { self.build_download(); }
        else if !self.panel.visible && !self.tools.settings.visible && pressed(egui::Key::F8) { self.download(); }
        if ctx.input_mut(|i|i.consume_key(egui::Modifiers::ALT,egui::Key::F7)) && !self.panel.visible && !self.tools.settings.visible && !self.tools.debug.busy(){self.open_settings();}
        if ctx.input_mut(|i|i.consume_key(egui::Modifiers::CTRL,egui::Key::F5)){self.tools.debug.visible=true;}
        if !self.panel.visible && !self.tools.settings.visible && self.confirm.is_none() && !self.tools.sidebar.dialog.visible {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND|egui::Modifiers::SHIFT,egui::Key::F)) { self.open_search(); }
            if self.editor.active().is_some() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND,egui::Key::G)) { self.open_line(); }
        }
        self.toolbar(ctx);
        self.status_bar(ctx);
        self.log_panel(ctx);
        self.tree_panel(ctx);
        self.sidebar_dialog(ctx);
        self.tools.vibe.show(ctx);
        self.ai_panel(ctx);
        self.central(ctx);
        if let Some(loc)=self.tools.lookup.show(ctx,&self.editor){
            self.navigate(loc);
            ctx.request_repaint();
        }
        if let Some(loc)=self.tools.search.show(ctx,&self.project,&self.editor) {
            self.navigate(loc);
            ctx.request_repaint();
        }
        if let Some(tab)=self.editor.active() {
            if let Some(index)=self.tools.go.show(ctx,&tab.content) {
                self.jump=Some(index);
                ctx.request_repaint();
            }
        } else { self.tools.go.visible=false; }
        self.sync_stale();
        let busy = self.tools.debug.busy() || self.active.is_some() || self.confirm.is_some() || self.flashing.is_some() || self.editor.dirty_count()!=0;
        if let Some(action) = self.panel.show(ctx,&self.project,self.editor.active().map(|t|t.path.as_path()),busy) {
            match self.project_action(action) {
                Ok(()) => { self.panel.visible=false; self.panel.error.clear(); }
                Err(e) => { self.log(e.clone()); self.panel.error=e; }
            }
        }
        self.project_windows(ctx,busy);
        self.delivery_windows(ctx);
        self.debug_window(ctx,busy);
        self.sim_window(ctx,busy);
        self.tools.console.show(ctx);
        self.tools.clock.show(ctx);
        self.flash_dialog(ctx);
        if self.active.is_some() || self.flashing.is_some() { ctx.request_repaint_after(Duration::from_millis(50)); }
    }
}

#[cfg(test)]
mod tests {
use super::*;
use std::sync::mpsc::{channel, Receiver};
struct Fake(Option<Receiver<BuildEvent>>);
impl BuildBackend for Fake {
fn start(&mut self, _: BuildRequest) -> Receiver<BuildEvent> { self.0.take().unwrap() }
}
#[test]
fn t() {
let (tx, rx) = channel();
let mut app = IdeApp { project: std::path::PathBuf::new(), editor: Editor::new(), logs: vec![], active: None, last_build: None, next_job: 1, builder: Box::new(Fake(Some(rx))), filter: String::new(), flash: Default::default(), pending: None, jump: None, real:false, confirm:None, flashing:None, consumed:None, panel:Default::default(), find:Default::default(), tools:Default::default(), logo: crate::theme::logo_texture(&egui::Context::default()) };
app.start_build();
assert_eq!(app.next_job, 2);
        let _ = tx.send(BuildEvent { job: 9, seq: 1, line: String::new(), done: true, success: true, elf: Some(std::path::PathBuf::from("firmware.elf")) });
app.poll_build();
assert!(app.active.is_some() && app.last_build.is_none() && !app.logs.is_empty());
app.editor.revision += 1;
        let _ = tx.send(BuildEvent { job: 1, seq: 2, line: String::new(), done: true, success: true, elf: Some(std::path::PathBuf::from("firmware.elf")) });
app.poll_build();
let s = app.last_build.as_ref().unwrap();
assert!(s.stale && !s.ok);
}
}
fn check_project() -> Result<(),String> {
    let project = portable::startup()?;
    let gcc = builder::gcc_bin()?;
    let oc = builder::openocd_bin()?;
    let scripts = oc.join("../openocd/scripts");
    for f in [oc.join("openocd.exe"), scripts.join(target::interface(profile::Profile::load(&project)?.probe_name())?), scripts.join("target/stm32f1x.cfg")] {
        if !f.is_file() { return Err(format!("Missing {}", f.display())); }
    }
    println!("GCC {} / OpenOCD {}", gcc.display(), oc.display());
    let elf = builder::compile(&project, &gcc, 1, |line| println!("{line}"))?;
    builder::validate_artifact(&project, &elf)?;
    let report=analysis::read(&elf)?;
    println!("Flash={} RAM={} data={} bss={} reserved={}",report.flash,report.ram,report.data,report.bss,report.reserve);
    println!("PASS {}", elf.display());
    Ok(())
}

fn main() -> eframe::Result {
    if std::env::args().nth(1).as_deref()==Some("--check-project") {
        #[cfg(windows)]
        {
            // Only CLI invocations may attach to an existing terminal. Keep redirected handles.
            #[link(name="kernel32")]
            extern "system" { fn AttachConsole(pid:u32)->i32; fn GetStdHandle(kind:u32)->*mut std::ffi::c_void; }
            unsafe { if GetStdHandle(-11i32 as u32).is_null() { AttachConsole(u32::MAX); } }
        }
        if let Err(e)=check_project() { eprintln!("{e}"); std::process::exit(1); }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(theme::app_icon())
            .with_inner_size([1280.0, 820.0]).with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("STM32 Workbench", options, Box::new(|cc| Ok(Box::new(IdeApp::new(cc)))))
}

impl IdeApp {
    fn download(&mut self) {
        if self.tools.debug.busy(){return ;}
        if self.confirm.is_some() { return; }
        if self.real { self.request_flash(); return; }
        if self.active.is_some() {
            self.log_download("SIMULATED: rejected: build active");
            return;
        }
        if self.editor.dirty_count() > 0 {
            self.log_download("SIMULATED: rejected: unsaved edits");
            return;
        }

        self.sync_stale();

        let (job, revision, ok, stale, elf) = match self.last_build.as_ref() {
            Some(b) => (b.job, b.revision, b.ok, b.stale, b.elf.clone()),
            None => {
                self.log_download("SIMULATED: rejected: missing build");
                return;
            }
        };

        if stale {
            self.log_download("SIMULATED: rejected: stale artifact");
            return;
        }
        if !ok {
            self.log_download("SIMULATED: rejected: failed build");
            return;
        }
        if revision != self.editor.revision {
            self.log_download("SIMULATED: rejected: revision mismatch");
            return;
        }
        let Some(elf) = elf else {
            self.log_download("SIMULATED: rejected: missing ELF");
            return;
        };

        let elf = elf.as_path();
        if let Err(e) = builder::validate_artifact(&self.project, elf) {
            self.log_download(format!("SIMULATED: artifact error: {e}"));
            return;
        }

        match profile::Profile::load(&self.project).and_then(|cfg|self.flash.run_for(job, elf, flash::Scenario::Good,cfg.probe_name())) {
            Ok(msg) => { self.tools.delivery.sim(job,true);self.log_download(format!("SIMULATED: {msg}")); },
            Err(e) => { self.tools.delivery.sim(job,false); self.log_download(format!("SIMULATED: flash error: {e}")); },
        }
    }

    fn build_download(&mut self) {
        if self.tools.debug.busy(){return ;}
        if self.confirm.is_some() || self.flashing.is_some() { return; }
        if self.active.is_some() {
            return;
        }
        self.start_build();
        self.pending = self.active.as_ref().map(|a| a.job);
    }

    fn finish_download(&mut self) {
        if self.active.is_some() {
            return;
        }
        let Some(job) = self.pending.take() else {
            return;
        };
        let successful = self
            .last_build
            .as_ref()
            .map_or(false, |b| b.job == job && b.ok);
        if successful {
            self.download();
        } else {
            self.log_download(format!("Download skipped: build job {job} cancelled"));
        }
    }

    fn navigate(&mut self, loc: diagnostics::Location) {
        let Ok(root) = std::fs::canonicalize(&self.project) else {
            return;
        };
        let Some(target) = diagnostics::resolve(&self.project, &loc) else {
            return;
        };
        let Ok(rel) = target.strip_prefix(&root) else {
            return;
        };
        let path = self.project.join(rel);
        let idx = match self.editor.open(&path) {
            Ok(i) => i,
            Err(_) => return,
        };
        let tab = &self.editor.tabs[idx];
        self.jump = Some(diagnostics::offset(&tab.content, loc.line, loc.column));
    }
}


fn jump_cursor(ui: &egui::Ui, mut output: egui::text_edit::TextEditOutput, index: usize) {
    let ccursor = egui::text::CCursor::new(index);
    output.state.cursor.set_char_range(Some(egui::text::CCursorRange::one(ccursor)));
    output.state.store(ui.ctx(), output.response.id);
    output.response.request_focus();
    let caret = output
        .galley
        .pos_from_ccursor(ccursor)
        .translate(output.galley_pos.to_vec2());
    ui.scroll_to_rect(caret, Some(egui::Align::Center));
}

impl IdeApp {
    fn valid_job(&self) -> Option<u64> {
        if self.active.is_some() || self.flashing.is_some() {
            return None;
        }
        if self.editor.dirty_count() != 0 {
            return None;
        }
        let b = self.last_build.as_ref()?;
        if !b.ok || b.stale || b.revision != self.editor.revision || b.elf.is_none() {
            return None;
        }
        if self.consumed == Some(b.job) {
            return None;
        }
        Some(b.job)
    }

    fn request_flash(&mut self) {
        if let Err(e)=profile::check_boot(&self.project){self.log_download(e);return}
        if self.active.is_some() || self.flashing.is_some() {
            self.log_download("无法烧录：当前有构建或烧录任务正在进行");
            return;
        }
        if self.editor.dirty_count() > 0 {
            self.log_download("无法烧录：存在未保存的修改");
            return;
        }
        let Some(b) = self.last_build.as_ref() else {
            self.log_download("无法烧录：尚无可用构建");
            return;
        };
        let (job, ok, stale, rev, has_elf) =
            (b.job, b.ok, b.stale, b.revision, b.elf.is_some());

        if !ok {
            self.log_download("无法烧录：最近一次构建失败");
            return;
        }
        if stale {
            self.log_download("无法烧录：构建结果已过期");
            return;
        }
        if rev != self.editor.revision {
            self.log_download("无法烧录：构建版本与当前版本不一致");
            return;
        }
        if !has_elf {
            self.log_download("无法烧录：缺少 ELF 文件");
            return;
        }
        if self.consumed == Some(job) {
            self.log_download(format!("无法烧录：构建任务 #{job} 已尝试烧录，请重新构建"));
            return;
        }

        match self.valid_job() {
            Some(j) => {
                self.confirm = Some(j);
                self.log_download(format!("已请求烧录任务 #{j}，请在确认窗口中明确确认写入"));
            }
            None => self.log_download("无法烧录：当前构建状态无效"),
        }
    }

    fn flash_dialog(&mut self, ctx: &egui::Context) {
        let Some(job) = self.confirm else {
            return;
        };
        let elf = self
            .last_build
            .as_ref()
            .filter(|b| b.job == job)
            .and_then(|b| b.elf.as_ref())
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "（ELF 不可用或已失效）".to_owned());
        let real = self.real;
        let mut cancel = false;
        let mut write = false;

        egui::Window::new("确认烧录").frame(crate::surfaces::frame())
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(
                        "警告：实物烧录将覆盖目标芯片 上的现有固件。",
                    )
                    .strong().color(palette().amber),
                );
                crate::surfaces::setup(ui);
                ui.label(format!("构建任务 #{job}"));
                ui.label(egui::RichText::new(elf.to_string()).monospace().size(13.).color(palette().text_dim));
                if real {
                    if let Ok(p)=profile::Profile::load(&self.project){ui.label(format!("实物写入    {}  /  {}",p.device().name,p.probe_name()));}
                } else {
                    ui.label("模式：模拟模式（不会执行实物写入）");
                }
                ui.label("请确认目标板已连接且固件正确；本操作不会自动批准。");
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("取消").clicked() {
                        cancel = true;
                    }
                    if ui.add(egui::Button::new(egui::RichText::new("确认写入").color(palette().amber)).stroke(stroke(1.,palette().amber))).clicked() {
                        write = true;
                    }
                });
            });

        if cancel {
            self.confirm = None;
            self.log_download(format!("已取消烧录任务 #{job}"));
        } else if write {
            self.launch_flash(job);
        }
    }

    fn launch_flash(&mut self, job: u64) {
        if !self.real || self.confirm != Some(job) {
            self.log_download(format!("忽略烧录任务 #{job}：未获得明确确认"));
            return;
        }
        if self.valid_job() != Some(job) {
            self.confirm = None;
            self.log_download(format!("无法烧录任务 #{job}：状态已变化或确认已失效"));
            return;
        }
        let Some(elf) = self
            .last_build
            .as_ref()
            .filter(|b| b.job == job)
            .and_then(|b| b.elf.clone())
        else {
            self.confirm = None;
            self.log_download(format!("无法烧录任务 #{job}：缺少 ELF 文件"));
            return;
        };

        self.confirm = None;
        self.consumed = Some(job);

        let (tx, rx) = std::sync::mpsc::channel::<Result<String, String>>();
        self.tools.delivery.set(job,Status::Pending);
        self.flashing = Some((job, rx));

        let project = self.project.clone();
        self.log_download(format!("开始烧录任务 #{job}：{}", elf.display()));
        let _ = std::thread::spawn(move || {
            let res = (|| -> Result<String, String> {
                let bin = builder::openocd_bin()?;
                openocd::run(&bin, &project, &elf)
            })();
            let _ = tx.send(res);
        });
    }

    fn poll_flash(&mut self) {
        let job = match self.flashing.as_ref() {
            Some((j, _)) => *j,
            None => return,
        };
        let recv = match self.flashing.as_ref() {
            Some((_, rx)) => rx.try_recv(),
            None => return,
        };

        match recv {
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.tools.delivery.set(job,Status::Failed);
                self.flashing = None;
                self.log_download(format!(
                    "烧录失败（任务 #{job}）：烧录线程异常断开，结果未知，请检查探针 后重试"
                ));
            }
            Ok(res) => {
                self.tools.delivery.set(job,Status::Failed);
                self.flashing = None;
                let old = self
                    .last_build
                    .as_ref()
                    .map(|b| {
                        if b.job == job {
                            b.revision != self.editor.revision
                        } else {
                            true
                        }
                    })
                    .unwrap_or(false);
                let old_note = if old { "，旧版本" } else { "" };

                match res {
                    Ok(raw) => {
                        self.tools.delivery.set(job,if old {Status::Stale}else{Status::Verified});
                        self.log_download(raw);
                        self.log_download(format!("烧录成功（任务 #{job}{old_note}）：已验证并复位"));
                    }
                    Err(err) => {
                        let disconnected = err.contains("unable to connect to the target");
                        self.log_download(err);
                        if disconnected {
                            self.log_download("无法连接芯片，请检查板卡供电、共地、SWDIO 和 SWCLK。");
                        }
                        self.log_download(format!("烧录失败（任务 #{job}{old_note}），详见上方日志"));
                    }
                }
            }
        }
    }
}

impl IdeApp {
    fn project_action(&mut self, action: panel::Action) -> Result<(), String> {
        if self.tools.debug.busy(){return Err("请先结束调试".into());}
        use panel::Action;
        if self.active.is_some()
            || self.flashing.is_some()
            || self.confirm.is_some()
            || self.editor.dirty_count() != 0
        {
            return Err("cannot change projects while an action is pending or a buffer is dirty".into());
        }
        match action {
            Action::Import=>{
                let path=self.panel.import.as_ref().ok_or("请先选择 Keil 工程")?.run()?;
                self.switch_project(path)?;
                self.panel.import=None;
                self.finish_mutation(format!("已导入 Keil 副本 {}。启动文件和链接脚本使用 GCC 模板，按 F7 检查兼容性。",self.project.display()));
                self.record_project();
            }
            Action::Create(parent, name) => {
                let path=projects::create_variant(&template_dir(),&parent,&name,self.panel.example,self.panel.rtos,self.panel.lab,
                    profile::Profile{chip:self.panel.chip,probe:self.panel.probe,..Default::default()})?;
                self.switch_project(path)?;
                self.finish_mutation(format!("已新建工程 {name}"));
                self.record_project();
            }
            Action::Open(path) => {
                let path = projects::open(&path)?;
                let label = path.display().to_string();
                self.switch_project(path)?;
                self.finish_mutation(format!("已打开工程 {label}"));
                self.record_project();
            }
            Action::Add(name) => {
                let file = projects::add(&self.project, &name)?;
                self.editor.open(&file)?;
                self.finish_mutation(format!("added {}", file.display()));
            }
            Action::Rename(name) => {
                let old = self.active_file()?;
                let new = projects::rename(&self.project, &old, &name)?;
                if let Err(e)=group::Groups::update_path(&self.project,&old,Some(&new)){
                    let _=projects::rename(&self.project,&new,old.file_name().unwrap().to_str().unwrap());return Err(e);
                }
                self.replace_tab(&new)?;
                self.finish_mutation(format!("renamed {} to {}", old.display(), new.display()));
            }
            Action::Trash => {
                let old = self.active_file()?;
                let index = self.editor.active_index().ok_or_else(|| "no active file".to_string())?;
                let before=group::Groups::load(&self.project)?;
                group::Groups::update_path(&self.project,&old,None)?;
                if let Err(e)=projects::trash(&self.project, &old){
                    if self.project.join(".stm32-groups").exists(){before.save(&self.project)?;}
                    return Err(e);
                }
                self.editor.close(index)?;
                self.finish_mutation(format!("trashed {}", old.display()));
            }
        }
        Ok(())
    }

    fn record_project(&mut self) {
        self.panel.recent=None;
        if let Err(e)=history::remember(&self.project){self.log(format!("无法保存最近工程 · {e}"));}
    }

    fn switch_project(&mut self, path: std::path::PathBuf) -> Result<(), String> {
        let mut editor = Editor::new();
        if let Some(main)=keil::entry(&path){ editor.open(&main)?; }
        self.editor = editor;
        self.find = Default::default();
        self.project = path;
        self.real = false;
        self.logs.clear();
        self.filter.clear();
        self.jump = None;
        Ok(())
    }

    fn active_file(&self) -> Result<std::path::PathBuf, String> {
        self.editor
            .active()
            .map(|tab| tab.path.clone())
            .ok_or_else(|| "no active file".to_string())
    }

    fn replace_tab(&mut self, new: &std::path::Path) -> Result<(), String> {
        let index = self.editor.active_index().ok_or_else(|| "no active file".to_string())?;
        self.editor.open(new)?;
        self.editor.close(index)?;
        Ok(())
    }

    fn finish_mutation(&mut self, message: String) {
        let hide=self.tools.sidebar.hide;
        let vibe=std::mem::take(&mut self.tools.vibe);
        self.tools=Default::default();
        self.tools.vibe=vibe;
        self.tools.sidebar.hide=hide;
        self.last_build = None;
        self.pending = None;
        self.editor.revision = self.editor.revision.wrapping_add(1);
        self.log(message);
    }
}

#[derive(Default)]
struct ProjectTools {
    console:console::Console,
    clock:clock::Clock,
    sim:simulation::Panel,
    ai:ai::Panel,
    vibe:vibe::Settings,
    delivery: delivery::Delivery,
    assist: assist::Assist,
    popup:popup::Popup,
    popup_target:Option<(egui::Id,u64)>,
    index:autoprefix::Index,
    live:live::Live,
    assist_target: Option<(PathBuf,u64)>,
    lookup: lookup::Lookup,
    action: Option<CodeAction>,
    edit_command: Option<(egui::Id,u64,editmenu::Cmd)>,
    go: go_line::GoTo,
    search: search::Search,
    output: output::Output,
    diagnostics: Vec<String>,
    sidebar:sidebar::Sidebar,
    functions:bool,
    debug:debug_ui::DebugUi,
    settings: controls::Controls,
    original: Option<profile::Profile>,
    show_plan: bool,
    plan: Option<Result<manifest::Plan,String>>,
    planning: Option<Receiver<Result<manifest::Plan,String>>>,
    tables: tables::Tables,
    assembly: disasm::View,
    show_disasm: bool,
    listing: Option<(u64,Result<Vec<String>,String>)>,
    dumping: Option<(u64,Receiver<Result<Vec<String>,String>>)>,
    show_report: bool,
    analysis: Option<(u64,Result<analysis::Report,String>)>,
    reading: Option<(u64,Receiver<Result<analysis::Report,String>>)>,
}

impl IdeApp {
    fn open_settings(&mut self) {
        let page=&mut self.tools.settings;
        *page=Default::default();
        page.selected=9;page.visible=true;page.real=self.real;
        self.tools.original=None;
        match profile::Profile::draft(&self.project) {
            Err(e)=>page.error=e,
            Ok(config)=>{
                page.profile=config.clone();
                self.tools.original=Some(config);
            }
        }
    }
    fn apply_settings(&mut self)->Result<(),String> {
        if self.tools.debug.busy(){return Err("请先结束调试".into());}
        if self.active.is_some() || self.confirm.is_some() || self.flashing.is_some() || self.editor.dirty_count()!=0 {
            return Err("请先保存所有文件并等待当前任务结束".into());
        }
        let previous=self.tools.original.as_ref().ok_or("请重新打开目标选项")?;
        if profile::Profile::draft(&self.project)?!=*previous{return Err("磁盘配置已改变，请重新打开目标选项".into());}
        if *previous==self.tools.settings.profile {
            self.real=self.tools.settings.real;
            return Ok(())
        }
        self.tools.settings.profile.save(&self.project)?;
        self.real=self.tools.settings.real;
        self.finish_mutation("目标选项已应用，请按 F7 重新构建".into());
        Ok(())
    }
    fn open_analysis(&mut self, assembly:bool) {
        self.tools.show_report=true;
        self.tools.show_disasm=assembly;
        self.tools.analysis=None;
        self.tools.listing=None;
    }
    fn preview_plan(&mut self) {
        self.tools.show_plan=true;
        self.tools.plan=None;
        let (tx,rx)=std::sync::mpsc::channel();
        let root=self.project.clone();
        std::thread::spawn(move||{let _=tx.send(builder::preview(&root));});
        self.tools.planning=Some(rx);
    }
    fn plan_window(&mut self,ctx:&egui::Context) {
        if !self.tools.show_plan {return}
        if let Some(rx)=&self.tools.planning {
            let result=match rx.try_recv(){
                Ok(r)=>Some(r), Err(TryRecvError::Disconnected)=>Some(Err("读取清单中断".into())), _=>None
            };
            if let Some(r)=result {self.tools.plan=Some(r);self.tools.planning=None;}
            else {ctx.request_repaint_after(Duration::from_millis(40));}
        }
        let mut refresh=false;
        egui::Window::new("编译清单").frame(crate::surfaces::frame()).open(&mut self.tools.show_plan).default_width(570.).show(ctx,|ui|{
            ui.horizontal(|ui|{
                ui.weak("按磁盘上已保存的工程配置预览");
                refresh=ui.add_enabled(self.tools.planning.is_none(),egui::Button::new("重新读取")).clicked();
            });
            match &self.tools.plan {
                Some(Ok(plan))=>plan.show(ui),
                Some(Err(e))=>{ui.colored_label(palette().error,format!("请检查工程配置或目录。{e}"));},
                None=>{ui.spinner();}
            }
        });
        if refresh {self.preview_plan();}
    }
    fn project_windows(&mut self,ctx:&egui::Context,busy:bool) {
        if self.tools.settings.visible && self.tools.settings.show(ctx,&self.project,busy || self.tools.original.is_none()) {
            if let Err(e)=self.apply_settings(){self.tools.settings.visible=true;self.tools.settings.error=e;}
        }
        self.plan_window(ctx);
        if !self.tools.show_report{return}
        let valid=self.last_build.as_ref().filter(|b|b.ok && !b.stale && b.revision==self.editor.revision)
            .and_then(|b|b.elf.clone().map(|p|(b.job,p)));
        if let Some((job,elf))=&valid {
            if self.tools.show_disasm {
                if self.tools.listing.as_ref().map(|r|r.0)!=Some(*job) && self.tools.dumping.as_ref().map(|r|r.0)!=Some(*job) {
                    let (tx,rx)=std::sync::mpsc::channel();
                    let project=self.project.clone();let path=elf.clone();
                    std::thread::spawn(move||{
                        let _=tx.send(builder::validate_artifact(&project,&path).and_then(|_|disasm::read(&path)));
                    });
                    self.tools.dumping=Some((*job,rx));
                }
                if let Some((n,rx))=&self.tools.dumping {
                    match rx.try_recv(){
                        Err(TryRecvError::Empty)=>ctx.request_repaint_after(Duration::from_millis(40)),
                        result=>{
                            self.tools.listing=Some((*n,result.unwrap_or_else(|_|Err("反汇编进程中断".into()))));
                            self.tools.dumping=None;
                        }
                    }
                }
            } else {
                if self.tools.analysis.as_ref().map(|a|a.0)!=Some(*job) && self.tools.reading.as_ref().map(|a|a.0)!=Some(*job) {
                    let (tx,rx)=std::sync::mpsc::channel();
                    let project=self.project.clone();let path=elf.clone();
                    std::thread::spawn(move||{let _=tx.send(builder::validate_artifact(&project,&path).and_then(|_|analysis::read(&path)));});
                    self.tools.reading=Some((*job,rx));
                }
                if let Some((n,rx))=&self.tools.reading{
                    let result=match rx.try_recv(){Ok(r)=>Some(r),Err(TryRecvError::Disconnected)=>Some(Err("分析进程中断".into())),_=>None};
                    if let Some(result)=result {self.tools.analysis=Some((*n,result));self.tools.reading=None;}
                    else{ctx.request_repaint_after(Duration::from_millis(50));}
                }
            }
        }
        let mut jump=None;
        let mut tab=self.tools.show_disasm;
        egui::Window::new("构建分析").frame(crate::surfaces::frame()).open(&mut self.tools.show_report).default_width(660.0).show(ctx,|ui|{
            let mut selected=usize::from(tab);
            surfaces::tabs(ui,&["资源占用","反汇编"],&mut selected);
            tab=selected==1;
            if let Some((job,path))=valid {
                if tab {
                    ui.weak(format!("构建 #{job} · {} · 只读",path.file_name().unwrap_or_default().to_string_lossy()));
                    match &self.tools.listing {
                        Some((n,Ok(lines))) if *n==job=>jump=self.tools.assembly.show(ui,lines),
                        Some((n,Err(e))) if *n==job=>{ui.colored_label(palette().error,e);},
                        _=>{ui.spinner();}
                    }
                } else {
                    match &self.tools.analysis {
                        Some((n,Ok(report))) if *n==job=>{
                            controls::report(ui,job,report);
                            self.tools.tables.show(ui,report);
                        },
                        Some((n,Err(e))) if *n==job=>{ui.colored_label(palette().error,e);},
                        _=>{ui.spinner();}
                    }
                }
            }else{ui.label("请先按 F7 成功编译当前工程。");}
        });
        if self.tools.show_disasm!=tab {self.open_analysis(tab);ctx.request_repaint();}
        if let Some(loc)=jump {
            self.navigate(loc);
            if self.jump.is_some(){self.tools.show_report=false;ctx.request_repaint();}
            else {self.log("无法定位工程内源码。");}
        }
    }
}
