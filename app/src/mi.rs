use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};
#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub struct Mi { child: Child, stdin: ChildStdin, rx: Receiver<String>, stopped: VecDeque<String>, token: u64 }

impl Mi {
    pub fn start(exe: &Path, elf: &Path) -> Result<Self, String> {
        let cwd = elf.parent().ok_or("elf has no parent")?;
        let exe = if exe.is_absolute() { exe.to_path_buf() } else {
            std::env::current_dir().map_err(|e| e.to_string())?.join(exe)
        };
        let mut c = Command::new(exe);
        c.current_dir(cwd).args(["-nx", "-q", "-iex", "set auto-load off", "--interpreter=mi2"])
            .arg(elf.file_name().ok_or("missing ELF name")?).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        c.creation_flags(0x0800_0000);
        let mut child = c.spawn().map_err(|e| e.to_string())?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(l)=line else {break}; if tx.send(l).is_err(){break}
            }
        });
        Ok(Self { child, stdin, rx, stopped: VecDeque::new(), token: 0 })
    }

    pub fn cmd(&mut self, command: &str) -> Result<String, String> {
        self.token += 1;
        let t = self.token;
        write!(self.stdin, "{}{}\n", t, command).map_err(|e| format!("write: {e}"))?;
        self.stdin.flush().map_err(|e| format!("write: {e}"))?;
        let deadline = Instant::now() + Duration::from_secs(8);
        let prefix = format!("{t}^");
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() { return Err("timeout".into()); }
            match self.rx.recv_timeout(left) {
                Ok(l) => {
                    if l.starts_with("*stopped") { self.stopped.push_back(l); continue; }
                    if let Some(rest) = l.strip_prefix(&prefix) {
                        let cls = rest.split(',').next().unwrap_or("");
                        if cls == "done" || cls == "running" || cls == "connected" { return Ok(l); }
                        if cls == "error" { return Err(l); }
                    }
                }
                Err(RecvTimeoutError::Timeout) => return Err("timeout".into()),
                Err(RecvTimeoutError::Disconnected) => return Err("gdb closed".into()),
            }
        }
    }

    pub fn stopped(&mut self) -> Result<Option<String>, String> {
        loop {
            match self.rx.try_recv() {
                Ok(l) => if l.starts_with("*stopped") { self.stopped.push_back(l); },
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if self.stopped.is_empty() { return Err("gdb closed".into()); }
                    break;
                }
            }
        }
        Ok(self.stopped.pop_front())
    }
}

impl Drop for Mi {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn field(line: &str, key: &str) -> Option<String> {
    if key.is_empty() { return None; }
    let b = line.as_bytes();
    let mut at = 0;
    while let Some(p) = line[at..].find(key) {
        let i = at + p;
        at = i + key.len();
        if i > 0 && b[i - 1] != b',' && b[i - 1] != b'{' { continue; }
        let q = i + key.len();
        if b.get(q) != Some(&b'=') || b.get(q + 1) != Some(&b'"') { continue; }
        return decode(&b[q + 2..]);
    }
    None
}

fn decode(s: &[u8]) -> Option<String> {
    let (mut out, mut i) = (Vec::with_capacity(s.len()), 0);
    while i < s.len() {
        let c = s[i];
        if c == b'"' { return String::from_utf8(out).ok(); }
        if c != b'\\' { out.push(c); i += 1; continue; }
        i += 1;
        let e = *s.get(i)?;
        match e {
            b'n' => out.push(b'\n'), b'r' => out.push(b'\r'), b't' => out.push(b'\t'),
            b'\\' => out.push(b'\\'), b'"' => out.push(b'"'), b'\'' => out.push(b'\''),
            b'0'..=b'7' => {
                let mut v = 0u32;
                let mut n = 0;
                while i < s.len() && n < 3 && matches!(s[i], b'0'..=b'7') {
                    v = v * 8 + (s[i] - b'0') as u32; i += 1; n += 1;
                }
                if v > 255 { return None; }
                out.push(v as u8);
                continue;
            }
            _ => out.push(e),
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::field;
    #[test]
    fn exact_escaped() {
        let l = r#"*stopped,reason="bp",frame={file="C:\\a\\b.c"},msg="\344\270\255\n",q="a\"b""#;
        assert_eq!(field(l, "reason").as_deref(), Some("bp"));
        assert_eq!(field(l, "file").as_deref(), Some(r"C:\a\b.c"));
        assert_eq!(field(l, "msg").as_deref(), Some("中\n"));
        assert_eq!(field(l, "q").as_deref(), Some("a\"b"));
    }
    #[test]
    fn exact_key_not_substring() {
        let l = r#"x="1",myreason="bad",{ok="yes"},reason="good""#;
        assert_eq!(field(l, "reason").as_deref(), Some("good"));
        assert_eq!(field(l, "myreason").as_deref(), Some("bad"));
        assert_eq!(field(r#"x="1",myreason="bad""#, "reason"), None);
        assert_eq!(field(l, "ok").as_deref(), Some("yes"));
        assert_eq!(field(l, "so"), None);
    }
}