use eframe::egui;
use egui::{Color32, RichText};

fn commas(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i != 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn memory_bar(
    ui: &mut egui::Ui,
    label: &str,
    used: u64,
    cap: u64,
    base: Color32,
    width: f32,
) {
    let ratio = if cap == 0 {
        0.0
    } else {
        used as f64 / cap as f64
    };
    let frac = ratio.clamp(0.0, 1.0) as f32;
    let pct = ratio * 100.0;
    let fill = if used > cap {
        crate::theme::palette().error
    } else {
        base
    };
    let text = format!("{} / {} B  ({:.1}%)", commas(used), commas(cap), pct);
    ui.horizontal(|ui| {
        ui.add_sized(
            [44.0, 18.0],
            egui::Label::new(RichText::new(label).strong().color(base)),
        );
        ui.add(
            egui::ProgressBar::new(frac)
                .desired_width(width)
                .fill(fill)
                .text(text),
        );
    });
}

#[derive(Default)]
pub struct Controls {
    pub visible: bool,
    pub profile: crate::profile::Profile,
    pub error: String,
    pub tab: usize,
    pub selected:usize,
    pub real:bool,
}

impl Controls {
    pub fn show(&mut self, ctx: &egui::Context, root:&std::path::Path, busy: bool) -> bool {
        if !self.visible {
            return false;
        }
        let (mut apply, mut open) = (false, true);
        egui::Window::new("魔法棒 · 目标选项").frame(crate::surfaces::frame())
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                use crate::surfaces as design;
                design::setup(ui);
                ui.set_min_width(532.);
                design::tabs(ui,&["目标器件","C / C++","输出文件","调试与下载","引脚配置"],&mut self.tab);
                egui::ScrollArea::vertical().id_salt(("wand_body",self.tab)).max_height((ctx.screen_rect().height()-234.).max(150.)).show(ui,|ui|{
                let title=root.file_name().unwrap_or_default().to_string_lossy();
                let hint=match self.tab{
                    0=>"切换芯片将恢复该型号的默认存储布局。",
                    4=>"点击引脚选择模式。应用后按 F7，初始化代码在进入 main 前执行。",
                    1=>"目录相对工程根目录填写，多项使用分号分隔。",
                    2=>"同一次构建的 ELF、HEX、BIN 和 MAP 共用文件名。",
                    _=>"以下为支持的接口。连接和写入都需要单独确认。"
                };
                design::section(ui,&title,hint);
                ui.add_space(2.);
                if self.tab==4{self.pin_editor(ui);}else{egui::Grid::new(("opt_grid",self.tab)).num_columns(2).spacing([22.0, 9.0]).min_col_width(100.).show(ui, |ui| {
                    match self.tab {
                        0 => {
                            ui.label("目标芯片");
                            if crate::target::select(ui,"device",&mut self.profile.chip,&crate::target::CHIPS){self.profile.memory=None;self.real=false;self.error.clear();self.selected=0;}
                            ui.end_row();
                            let chip=self.profile.device();
                            ui.label("封装与容量");ui.label(format!("LQFP{}   /   Flash {} KiB   /   RAM {} KiB",chip.package,chip.flash/1024,chip.ram/1024));ui.end_row();
                            ui.label("内核");ui.label("Arm Cortex-M3");ui.end_row();
                            ui.label("编译器");ui.label("Arm GNU GCC");ui.end_row();
                            ui.label("链接脚本"); ui.monospace("STM32F103C8_FLASH.ld  ·  基础模板"); ui.end_row();
                            ui.label("存储布局");
                            let mut custom=self.profile.memory.is_some();
                            if ui.checkbox(&mut custom,"自定义 IROM / IRAM").changed(){
                                self.profile.memory=custom.then(||chip.defaults());
                            }
                            ui.end_row();
                            let mut original=chip.defaults();
                            let m=self.profile.memory.as_mut().unwrap_or(&mut original);
                            ui.label("区域");ui.horizontal(|ui|{ui.add_sized([142.,18.],egui::Label::new("起始地址"));ui.label("大小（字节）");});ui.end_row();
                            for (name,i) in [("IROM1 · Flash",0),("IRAM1 · SRAM",2)]{
                                ui.label(name);
                                ui.horizontal(|ui|{
                                    for v in &mut m[i..i+2]{
                                        ui.add_enabled(custom,egui::TextEdit::singleline(v).font(egui::TextStyle::Monospace).desired_width(133.).margin(egui::Margin::symmetric(6,5)));
                                    }
                                });ui.end_row();
                            }
                            if custom{
                                ui.label("地址检查");
                                match crate::layout_map::validate_for(m,chip){
                                    Err(e)=>{ui.colored_label(crate::theme::palette().error,e);}
                                    Ok([a,_,_,_]) if a!=0x08000000=>{ui.label("偏移启动需引导程序，仅支持构建和离线分析。");}
                                    _=>{ui.label("仅派生本次构建脚本，原 .ld 保持不变。");}
                                }
                                ui.end_row();
                            }
                        }
                        1 => {
                            ui.label("优化");
                            crate::optim::picker(ui,&mut self.profile.level,&mut self.profile.debug);
                            ui.end_row();
                            ui.label("宏定义"); ui.add(egui::TextEdit::singleline(&mut self.profile.defines).margin(egui::Margin::symmetric(8,6)).desired_width(348.).hint_text("例如 DEBUG;LED_COUNT=2")); ui.end_row();
                            ui.label("包含路径"); ui.horizontal(|ui|{ui.add(egui::TextEdit::singleline(&mut self.profile.includes).margin(egui::Margin::symmetric(8,6)).desired_width(271.)).on_hover_text(self.profile.includes.replace(';',"\n"));crate::picker::folder_button(ui,root,&mut self.profile.includes,&mut self.error);}); ui.end_row();
                            ui.label("附加源码目录");ui.horizontal(|ui|{ui.add(egui::TextEdit::singleline(&mut self.profile.sources).margin(egui::Margin::symmetric(8,6)).desired_width(271.)).on_hover_text(self.profile.sources.replace(';',"\n"));crate::picker::folder_button(ui,root,&mut self.profile.sources,&mut self.error);}).response.on_hover_text("例如 BSP;System，编译每个目录直属的 .c 文件");ui.end_row();
                            ui.label("Core/Src 排除文件"); ui.add(egui::TextEdit::singleline(&mut self.profile.exclude).margin(egui::Margin::symmetric(8,6)).desired_width(348.).hint_text("例如 old.c")); ui.end_row();
                            ui.label("编译范围");ui.small("Core/Src、附加目录及分组内的 C 文件（排除项除外）");ui.end_row();

                        }
                        2 => {
                            ui.label("输出文件名"); ui.add(egui::TextEdit::singleline(&mut self.profile.output).hint_text("firmware").margin(egui::Margin::symmetric(8,6)).desired_width(348.)); ui.end_row();

                        }
                        _ => {
                            ui.label("探针");if crate::target::select(ui,"probe",&mut self.profile.probe,&crate::target::PROBES){self.real=false;}ui.end_row();
                            ui.label("接口");ui.monospace("SWD   /   100 kHz");ui.end_row();
                            ui.label("调试工具");ui.label("OpenOCD + GDB");ui.end_row();
                            ui.label("下载模式"); ui.checkbox(&mut self.real,"使用所选探针 写入实物（仅本次工程会话）");ui.end_row();
                            ui.label("F8 / F9");ui.label(if self.real{"写入前需要再次确认"}else{"仅模拟，不写入开发板"}); ui.end_row();
                        }
                    }
                });}
                if !self.error.is_empty() && self.tab!=4 {
                    ui.colored_label(crate::theme::palette().error, &self.error);
                }
                });
                let (yes,no)=design::footer(ui,"应用",!busy);
                apply=yes;
                if no{self.visible=false;}
                });
        if !open || apply {
            self.visible = false;
        }
        apply
    }
}

pub fn report(ui: &mut egui::Ui, job: u64, report: &crate::analysis::Report) {
    ui.style_mut().spacing.item_spacing = egui::vec2(6.0, 4.0);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("分析结果")
                .strong()
                .color(crate::theme::palette().blue),
        );
        ui.label(
            RichText::new(format!("任务 #{job}"))
                .small()
                .color(crate::theme::palette().muted),
        );
    });

    let bar_width = (ui.available_width() - 56.0).max(120.0);
    memory_bar(
        ui,
        "Flash",
        report.flash,
        report.flash_cap,
        crate::theme::palette().amber,
        bar_width,
    );
    memory_bar(
        ui,
        "RAM",
        report.ram,
        report.ram_cap,
        crate::theme::palette().blue,
        bar_width,
    );

    let ram_pct = |v: u64| -> f64 {
        if report.ram_cap == 0 {
            0.0
        } else {
            v as f64 / report.ram_cap as f64 * 100.0
        }
    };

    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!(
                "data {} B ({:.1}%)",
                commas(report.data),
                ram_pct(report.data)
            ))
            .small()
            .monospace(),
        );
        ui.label(
            RichText::new(format!(
                "bss {} B ({:.1}%)",
                commas(report.bss),
                ram_pct(report.bss)
            ))
            .small()
            .monospace(),
        );
        ui.label(
            RichText::new(format!(
                "堆栈预留 {} B ({:.1}%)（预留，不是栈峰值）",
                commas(report.reserve),
                ram_pct(report.reserve)
            ))
            .small()
            .monospace(),
        );
    });

}

impl Controls {
    fn pin_editor(&mut self,ui:&mut egui::Ui){
        use crate::pins::*;
        let chip=self.profile.device();
        let names=physical(chip.package);
        let mut m=self.profile.pins.unwrap_or([0;128]);
        let absent=missing(&m,chip.package);
        if !absent.is_empty(){
            ui.horizontal_wrapped(|ui|{
                ui.colored_label(crate::theme::palette().error,format!("LQFP{} 不支持以下引脚配置：{}",chip.package,absent.iter().map(|&i|NAMES[i]).collect::<Vec<_>>().join("、")));
                if ui.button("仅清除不兼容项").clicked(){for i in absent{m[i]=0;}self.error.clear();}
            });
        }
        if self.selected>=names.len(){self.selected=0;}
        ui.horizontal(|ui|{
            let groups=groups(chip.package);
            let rows=groups.iter().map(|(title,n,ids)|{
                let mut next=m;
                let result=assign(&mut next,*n,ids);
                let status=match &result{Err(e)=>e.clone(),Ok(()) if next==m=>"已配置".to_string(),_=>String::new()};
                (title.clone(),ids.iter().map(|&i|NAMES[i]).collect::<Vec<_>>().join(" / "),status,result.is_ok())
            }).collect::<Vec<_>>();
            if let Some(idx)=crate::peripheral_menu::pick(ui,chip.package,&rows){
                let (_,n,ids)=&groups[idx];
                self.error=assign(&mut m,*n,ids).err().unwrap_or_default();
                if self.error.is_empty(){self.selected=names.iter().position(|&n|n==NAMES[ids[0]]).unwrap_or(0);}
            }
            if self.error.is_empty(){ui.weak("默认引脚映射   /   HSI 8 MHz   /   已占用引脚不会自动覆盖");}else{ui.colored_label(crate::theme::palette().error,&self.error);}
        });
        ui.horizontal_top(|ui|{
            if chip.package==48{
                crate::pinui::package(ui,chip.name,&mut self.selected,(&m[..48]).try_into().unwrap());
            }else{
                let modes=names.iter().map(|n|m[logical(n)]).collect::<Vec<_>>();
                let enabled=names.iter().map(|n|!locked(logical(n))).collect::<Vec<_>>();
                ui.vertical(|ui|{ui.set_width(460.);crate::large_package::draw(ui,chip.name,names,&mut self.selected,&modes,&enabled);});
            }
            ui.vertical(|ui|{
                ui.set_width(277.);
                ui.add_space(4.);
                let i=logical(names[self.selected]);
                ui.heading(format!("{}    ·    {}",NAMES[i],self.selected+1));
                ui.add_space(8.);
                if locked(i){ui.weak("保留引脚，禁止更改");}else{
                    let old=m[i];
                    let mut selected=old;
                    egui::ComboBox::from_id_salt("pin_mode").width(254.).height(330.).selected_text(label(i,old)).show_ui(ui,|ui|{
                        for n in (10..=28u8).chain(0..=9){if supported(chip.package,n)&&mode_allowed_for_pin(i,n){ui.selectable_value(&mut selected,n,label(i,n));}}
                    });
                    if selected!=old{
                        let mut next=m;
                        if matches!(old,17|18|24|25){for v in &mut next{if *v==old{*v=0;}}}
                        next[i]=0;
                        let single=[i];
                        let group:Vec<_>=bus(selected).iter().map(|s|logical(s)).collect();
                        let ids:&[usize]=if matches!(selected,17|18|24|25){&group}else{&single};
                        self.error=assign(&mut next,selected,ids).err().unwrap_or_default();
                        if self.error.is_empty(){m=next;}
                    }
                    let o=&mut self.profile.clocks;
                    match m[i]{
                        10|27|28=>{ui.weak("ADC 单次采样，软件触发，12 位");}
                        11..=13|19..=21=>{
                            ui.horizontal(|ui|{ui.label("频率");ui.add(egui::DragValue::new(&mut o.hz).range(1..=20000).suffix(" Hz"));});
                            ui.horizontal(|ui|{ui.label("占空比");ui.add(egui::Slider::new(&mut o.duty,0..=100).suffix("%"));});
                            ui.small("各 PWM 通道共用频率与占空比");
                        }
                        14..=16|22|23=>{ui.horizontal(|ui|{ui.label("波特率");ui.add(egui::DragValue::new(&mut o.baud).range(1200..=460800));});ui.weak("串口共用波特率   /   8N1");}
                        17|24=>{ui.weak("SPI 主机 · 1 MHz · 模式 0 · 软件片选");}
                        26=>{ui.weak("DAC 12 位输出 · 初值 0，程序可写入 DHR12R 寄存器。");}
                        18|25=>{ui.weak("I²C · 100 kHz · 请外接上拉电阻");}
                        _=>{}
                    }
                    if matches!(old,17|18|24|25){ui.small("改选模式会释放同组总线引脚。");}
                    if i==1{ui.small("PC13 不可作为高电平电流源。");}
                    if m[i]==9{ui.small("仅配置引脚，串口时钟与波特率需另行初始化。");}
                }
                ui.separator();
                ui.label(format!("已配置 {} 个引脚",m.iter().filter(|&&v|v!=0).count())).on_hover_text("在构建目录生成 wb_gpio.c，保留用户源文件。main 中再次配置会覆盖初值。");
                egui::ScrollArea::vertical().id_salt("pins_list").max_height(133.).show(ui,|ui|{
                    for (pos,name) in names.iter().enumerate(){let n=logical(name);let v=m[n];if v!=0 && ui.selectable_label(n==i,format!("{}   {}",NAMES[n],label(n,v))).clicked(){self.selected=pos;}}
                });
                if ui.button("全部恢复默认").clicked(){m.fill(0);self.error.clear();self.profile.clocks=Default::default();}

            });
        });
        self.profile.pins=(m!=[0;128]).then_some(m);
        if let Some(map)=self.profile.pins.as_ref().filter(|map|missing(*map,chip.package).is_empty()){
            ui.collapsing("预览初始化代码",|ui|{egui::ScrollArea::both().max_height(142.).show(ui,|ui|{ui.monospace(generate(map,self.profile.clocks).unwrap_or_else(|e|e));});});
        }
    }
}

#[test]
fn click_large_pins(){
    for (chip,pin) in [(2,54),(3,132)]{
        let ctx=egui::Context::default();
        let mut panel=Controls{visible:true,tab:4,..Default::default()};
        panel.profile.chip=chip;
        let mut render=|events:Vec<egui::Event>|ctx.run(egui::RawInput{
            events,screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1280.,900.))),..Default::default()
        },|c|{panel.show(c,std::path::Path::new("test"),false);});
        for _ in 0..9{render(vec![]);}
        let label=if chip==2{"54 PD2"}else{"132 PG15"};
        for target in [if chip==2{"49–64"}else{"109–144"},label]{
            let out=render(vec![]);
            let pos=out.shapes.iter().find_map(|sh|if let egui::Shape::Text(t)=&sh.shape{
                if t.galley.text().contains(target){Some(t.pos+t.galley.size()/2.)}else{None}
            }else{None}).unwrap_or_else(||panic!("missing {target}"));
            render(vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true,false]{render(vec![egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed,modifiers:Default::default()}]);}
            for _ in 0..9{render(vec![]);}
        }
        assert_eq!(panel.selected,pin-1);
    }
}

#[test]
fn menu_channels(){
    for (chip,count,key,pin,mode) in [(0,43,"TIM1_CH4","PA11",19),(2,75,"UART5","PC12",23),(3,80,"ADC3_IN8","PF10",28)]{
        let ctx=egui::Context::default();
        let mut panel=Controls{visible:true,tab:4,..Default::default()};
        panel.profile.chip=chip;
        let mut frame=|events:Vec<egui::Event>|ctx.run(egui::RawInput{
            events,screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1280.,900.))),..Default::default()
        },|c|{panel.show(c,std::path::Path::new("test"),false);});
        for target in [format!("添加外设（{count}）"),"搜索通道或引脚".into(),key.into()]{
            for _ in 0..8{frame(vec![]);}
            let out=frame(vec![]);
            let pos=out.shapes.iter().find_map(|sh|if let egui::Shape::Text(t)=&sh.shape{
                if t.galley.text().contains(&target){Some(t.pos+t.galley.size()/2.)}else{None}
            }else{None}).unwrap_or_else(||panic!("missing {target}"));
            frame(vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true,false]{frame(vec![egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed,modifiers:Default::default()}]);}
            if target.starts_with("搜索"){frame(vec![egui::Event::Text(key.to_lowercase())]);}
        }
        assert_eq!(panel.profile.pins.unwrap()[crate::pins::logical(pin)],mode);
    }
}
