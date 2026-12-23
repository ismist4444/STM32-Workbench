use eframe::egui;
use crate::link::{Event, Link};
use std::time::Duration;
const MAX_RX: usize = 16 * 1024;

#[derive(Default)]
pub struct Console {
    pub visible: bool,
    ports: Vec<String>, port: String, baud: u32, link: Option<Link>, connected: bool,
    rx: Vec<u8>, rx_count: u64, tx_count: u64,
    hex_view: bool, hex_send: bool, crlf: bool, input: String, status: String,
}

impl Console {
    fn refresh_ports(&mut self) {
        self.ports = crate::port::list();
        if !self.ports.iter().any(|p| p == "LOOP") { self.ports.insert(0,"LOOP".into()); }
        if self.port.is_empty() || !self.ports.contains(&self.port) {
            self.port = self.ports.first().cloned().unwrap_or_default();
        }
    }

    fn payload(&self) -> Result<Vec<u8>, String> {
        let mut data = if self.hex_send {
            let s: String = self.input.chars().filter(|c| !c.is_whitespace()).collect();
            if s.len() % 2 != 0 || !s.chars().all(|c| c.is_ascii_hexdigit()) { return Err("HEX 格式无效".into()); }
            (0..s.len()).step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| "HEX 格式无效".to_string()))
                .collect::<Result<Vec<u8>, String>>()?
        } else { self.input.as_bytes().to_vec() };
        if self.crlf { data.extend_from_slice(b"\r\n"); }
        Ok(data)
    }

    fn send_input(&mut self) {
        if !self.connected { self.status = "未连接".into(); return; }
        let data = match self.payload() {
            Ok(d) => d,
            Err(e) => { self.status = e; return; }
        };
        self.status = match self.link.as_ref().map(|l| l.send(data)) {
            Some(Ok(())) => "等待写入".into(),
            Some(Err(e)) => format!("发送失败: {e}"),
            None => "未连接".into(),
        };
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.visible { self.link = None; self.connected = false; return; }
        if self.baud == 0 { self.baud = 115200; }
        if self.ports.is_empty() { self.refresh_ports(); }

        let mut err = None;
        if let Some(link) = self.link.as_mut() {
            for _ in 0..64 {let Some(ev)=link.poll() else{break};
                match ev {
                    Event::Open => { self.connected = true; self.status = "已连接".into(); }
                    Event::Rx(data) => {
                        self.rx_count += data.len() as u64;
                        self.rx.extend_from_slice(&data);
                        if self.rx.len() > MAX_RX {
                            let cut = self.rx.len() - MAX_RX;
                            self.rx.drain(..cut);
                        }
                    }
                    Event::Tx(n) => {self.tx_count += n as u64;self.status=format!("已发送 {n} 字节");},
                    Event::Error(e) => { err = Some(e); break; }
                }
            }
        }
        if let Some(e) = err { self.link = None; self.connected = false; self.status = format!("错误: {e}"); }

        let mut open = self.visible;
        let _ = egui::Window::new("串口助手")
            .open(&mut open)
            .frame(crate::surfaces::frame()).default_width(650.0)
            .show(ctx, |ui| {
                crate::surfaces::setup(ui);
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(self.link.is_none(),|ui|{ui.horizontal(|ui|{
                    if ui.button("刷新").clicked() { self.refresh_ports(); }
                    let ports = self.ports.clone();
                    egui::ComboBox::from_id_salt("console_port")
                        .selected_text(if self.port.is_empty() { "选择端口".to_owned() } else { self.port.clone() })
                        .show_ui(ui, |ui| {
                            for p in &ports { ui.selectable_value(&mut self.port, p.clone(), p.as_str()); }
                        });
                    ui.label("波特率");
                    egui::ComboBox::from_id_salt("console_baud")
                        .selected_text(self.baud.to_string())
                        .show_ui(ui, |ui| {
                            for b in [9600u32, 19200, 38400, 57600, 115200] {
                                ui.selectable_value(&mut self.baud, b, b.to_string());
                            }
                        });
                    });});
                    if self.link.is_some() {
                        if ui.button("断开").clicked() {
                            self.link = None; self.connected = false; self.status = "已断开".into();
                        }
                    } else if ui.add_enabled(!self.port.is_empty(), egui::Button::new("连接")).clicked() {
                        self.rx.clear();self.tx_count=0;self.rx_count=0;
                        self.link = Some(Link::start(self.port.clone(), self.baud));
                        self.connected = false; self.status = "连接中…".into();
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.hex_view, "HEX 显示");
                    if ui.button("清空").clicked() { self.rx.clear(); self.rx_count = 0; self.tx_count = 0; }
                    let state = if self.connected { "已连接" } else if self.link.is_some() { "连接中" } else { "未连接" };
                    ui.label(format!("{state} | RX {} | TX {}", self.rx_count, self.tx_count));
                });
                ui.weak(if self.port=="LOOP"{"LOOP · 本地回环，仅用于收发自测，不访问串口。"}else{"8N1 · 无流控 · 仅显示最近 16 KiB"});
                let rx_text = if self.hex_view {
                    self.rx.iter().map(|b| format!("{b:02X} ")).collect::<String>()
                } else { String::from_utf8_lossy(&self.rx).into_owned() };
                egui::ScrollArea::vertical().max_height(220.0).min_scrolled_height(150.).auto_shrink([false,false]).stick_to_bottom(true).show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(rx_text).monospace()).wrap().selectable(true));
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let hint = if self.hex_send { "HEX，如 01 A2 FF" } else { "发送文本" };
                    let edit = ui.add(egui::TextEdit::singleline(&mut self.input).hint_text(hint).desired_width(360.0));
                    ui.checkbox(&mut self.hex_send, "HEX 发送");
                    ui.checkbox(&mut self.crlf, "CRLF");
                    let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let clicked = ui.add_enabled(self.connected, egui::Button::new("发送")).clicked();
                    if (clicked || enter) && self.connected { self.send_input(); }
                });
                if !self.status.is_empty() { ui.label(self.status.as_str()); }
            });
        self.visible = open;
        if !self.visible { self.link = None; self.connected = false; self.status.clear(); }
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}

#[test]
fn encoding(){
 let mut c=Console::default();c.input="A串口".into();c.crlf=true;
 assert_eq!(c.payload().unwrap(),"A串口\r\n".as_bytes());
 c.hex_send=true;c.input="FF 00 4a".into();
 assert_eq!(c.payload().unwrap(),[255,0,74,13,10]);
 for bad in ["AA G0","B","中文"]{c.input=bad.into();assert!(c.payload().is_err());}
}
