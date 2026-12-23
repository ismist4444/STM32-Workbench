use std::{io::{BufRead, BufReader}, net::TcpListener, os::windows::process::CommandExt, path::Path, process::{Child, Command, Stdio}, sync::mpsc, thread, time::{Duration, Instant}};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct Server { child: Child, pub port: u16, events:mpsc::Receiver<String> }

impl Server {
    pub fn start(bin: &Path,cfg:&crate::profile::Profile) -> Result<Self, String> {
        let exe = bin.join("openocd.exe");
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| format!("bind localhost:0: {e}"))?;
        let port = listener.local_addr().map_err(|e| format!("local_addr: {e}"))?.port();
        drop(listener);

        let guard=crate::target::guard(cfg.device());
        let tcl = format!(
            "bindto 127.0.0.1; gdb port {port}; tcl port disabled; telnet port disabled; \
             adapter speed 100; stm32f1x.cpu configure -event gdb-detach {{ \
             if {{[stm32f1x.cpu curstate] eq \"halted\"}} {{resume}}; sleep 100; poll; \
             set dhcsr [lindex [read_memory 0xe000edf0 32 1] 0]; \
             if {{[stm32f1x.cpu curstate] eq \"running\" && ($dhcsr & 0x000a0000) == 0}} \
             {{ echo STM32_RESUMED_OK }} else {{ echo STM32_RESUME_FAILED }} \
             }}; init; set idcode [lindex [read_memory 0xE0042000 32 1] 0]; \
             if {{{guard}}} {{ echo \"STM32_TARGET_BAD_ID\"; shutdown; \
             error \"unexpected target ID\" }} else {{ echo STM32_TARGET_OK }}"
        );
        let mut child = Command::new(&exe).current_dir(bin)
            .args(["-s", "../openocd/scripts", "-f", crate::target::interface(cfg.probe_name())?, "-c", "transport select swd",
                   "-f", "target/stm32f1x.cfg", "-c", tcl.as_str()])
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW).spawn()
            .map_err(|e| format!("spawn {}: {e}", exe.display()))?;

        let (Some(out), Some(err)) = (child.stdout.take(), child.stderr.take()) else {
            let _ = child.kill(); let _ = child.wait();
            return Err("failed to capture openocd pipes".into());
        };
        let (tx, rx) = mpsc::channel::<String>();
        let tx_err = tx.clone();
        thread::spawn(move || { for line in BufReader::new(out).lines().map_while(Result::ok) { let _=tx.send(line); } });
        thread::spawn(move || { for line in BufReader::new(err).lines().map_while(Result::ok) { let _=tx_err.send(line); } });

        let deadline = Instant::now() + Duration::from_secs(10);
        let mut logs = Vec::new();
        let (mut saw_ok, mut saw_gdb) = (false, false);
        let mut failure: Option<String> = None;
        loop {
            if saw_ok && saw_gdb { break; }
            if Instant::now() >= deadline {
                failure = Some("timed out after 10s waiting for gdb/ID markers".into()); break;
            }
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(line) => {
                    if line.trim().ends_with("STM32_TARGET_OK") { saw_ok = true; }
                    if line.contains(&format!("Listening on port {port} ")) && line.contains("for gdb connections") { saw_gdb = true; }
                    let bad = line.contains("STM32_TARGET_BAD_ID") || line.contains("unexpected target ID");
                    logs.push(line);
                    if bad { failure = Some("目标芯片 ID 或容量不符".into()); break; }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if let Ok(Some(s)) = child.try_wait() {
                        failure = Some(format!("openocd exited before ready: {s}")); break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    failure = Some("openocd output closed before ready".into()); break;
                }
            }
        }
        if failure.is_none() {
            if let Ok(Some(s)) = child.try_wait() { failure = Some(format!("openocd exited after ready: {s}")); }
        }
        if let Some(reason) = failure {
            let _ = child.kill(); let _ = child.wait();
            return Err(format!("{reason}\nopenocd logs:\n{}", logs.join("\n")));
        }
        Ok(Self { child, port, events:rx })
    }
}

impl Drop for Server {
    fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); }
}
impl Server {
    pub fn await_resume(&self) -> Result<(), String> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return Err("等待 STM32 恢复超时".into());
            }
            match self.events.recv_timeout(remaining) {
                Ok(line) => match line.trim() {
                    "STM32_RESUMED_OK" => return Ok(()),
                    "STM32_RESUME_FAILED" => return Err("STM32 恢复失败".into()),
                    _ => {}
                },
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    return Err("等待 STM32 恢复超时".into());
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("事件通道已断开".into());
                }
            }
        }
    }
}
