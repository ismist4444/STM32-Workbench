use std::ffi::OsStr;
use std::fs;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SCRIPT: &str = r#"gdb port disabled; tcl port disabled; telnet port disabled; adapter speed 100; init; set idcode [read_memory 0xE0042000 32 1]; if {@guard@} { echo "Chip ID or capacity mismatch: $idcode"; shutdown error } else { program image.elf verify reset exit }"#;

struct Staging {
    dir: PathBuf,
    file: PathBuf,
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.file);
        let _ = fs::remove_dir(&self.dir);
    }
}

fn stage(elf: &Path) -> Result<(Staging, Vec<u8>), String> {
    let parent = elf
        .parent()
        .ok_or_else(|| "ELF path has no parent directory".to_string())?;
    let bytes = fs::read(elf).map_err(|e| format!("read ELF {}: {e}", elf.display()))?;
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let pid = std::process::id();

    for _ in 0..64 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = parent.join(format!(".target-openocd-{}-{}-{}", pid, nanos, seq));

        match fs::create_dir(&dir) {
            Ok(()) => {
                let file = dir.join("image.elf");
                let guard = Staging { dir, file };
                if let Err(e) = fs::write(&guard.file, &bytes) {
                    return Err(format!("stage ELF {}: {e}", guard.file.display()));
                }
                return Ok((guard, bytes));
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("create staging directory: {e}")),
        }
    }

    Err("could not create unique staging directory".to_string())
}

fn pump<R: Read + Send + 'static>(mut r: R) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut out = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            match r.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => out.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        out
    })
}

pub fn run(bin: &Path, project: &Path, elf: &Path) -> Result<String, String> {
    let cfg=crate::profile::Profile::load(project)?;
    crate::profile::check_boot(project)?;
    crate::builder::validate_artifact(project, elf).map_err(|e| e.to_string())?;

    if elf.extension() != Some(OsStr::new("elf")) {
        return Err("only ELF is supported".to_string());
    }
    if !bin.is_absolute() {
        return Err("OpenOCD bin directory must be absolute".to_string());
    }

    let exe = bin.join("openocd.exe");
    if !exe.is_file() {
        return Err(format!("OpenOCD executable not found: {}", exe.display()));
    }

    let scripts = bin.join("..").join("openocd").join("scripts");
    if !scripts.is_dir() {
        return Err(format!(
            "OpenOCD scripts directory not found: {}",
            scripts.display()
        ));
    }

    let (staged, original_bytes) = stage(elf)?;
    crate::builder::validate_bytes(project, elf, &original_bytes)?;

    let staged_bytes = fs::read(&staged.file)
        .map_err(|e| format!("read staged ELF {}: {e}", staged.file.display()))?;
    if staged_bytes != original_bytes {
        return Err("staged ELF bytes do not match source".to_string());
    }

    let mut cmd = Command::new(&exe);
    cmd.arg("-s")
        .arg(&scripts)
        .arg("-f")
        .arg(crate::target::interface(cfg.probe_name())?)
        .arg("-c")
        .arg("transport select swd")
        .arg("-f")
        .arg("target/stm32f1x.cfg")
        .arg("-c")
        .arg(SCRIPT.replace("@guard@",&crate::target::guard(cfg.device())))
        .current_dir(&staged.dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("spawn OpenOCD: {e}"))?;

    let (stdout, stderr) = match (child.stdout.take(), child.stderr.take()) {
        (Some(o), Some(e)) => (o, e),
        _ => {
            let _ = child.kill();
            let _ = child.wait();
            return Err("OpenOCD pipes unavailable".to_string());
        }
    };

    let out_handle = pump(stdout);
    let err_handle = pump(stderr);

    let start = Instant::now();
    let mut timed_out = false;
    let mut wait_error = None;
    let mut status = None;

    loop {
        match child.try_wait() {
            Ok(Some(s)) => {
                status = Some(s);
                break;
            }
            Ok(None) => {
                if start.elapsed() >= Duration::from_secs(40) {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                wait_error = Some(format!("wait OpenOCD: {e}"));
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }

    let stdout_bytes = out_handle.join().unwrap_or_default();
    let stderr_bytes = err_handle.join().unwrap_or_default();

    let mut log = String::from_utf8_lossy(&stdout_bytes).into_owned();
    if !stderr_bytes.is_empty() {
        if !log.is_empty() && !log.ends_with('\n') {
            log.push('\n');
        }
        log.push_str(&String::from_utf8_lossy(&stderr_bytes));
    }

    if let Some(e) = wait_error {
        return Err(format!("{e}\n{log}"));
    }
    if timed_out {
        return Err(format!("OpenOCD timed out after 40s\n{log}"));
    }

    let success = status.map(|s| s.success()).unwrap_or(false);
    log.push_str(&format!("\nOpenOCD exit: {:?}\n", status.and_then(|s| s.code())));
    if check(success, &log) {
        Ok(log)
    } else {
        Err(log)
    }
}

pub fn check(success: bool, log: &str) -> bool {
    if !success {
        return false;
    }

    let mut state = 0u8;
    for raw in log.lines() {
        let line = raw.trim();
        let lower = line.to_ascii_lowercase();
        if lower.contains("error") || lower.contains("fail") {
            return false;
        }

        if state == 0 && line == "** Programming Finished **" {
            state = 1;
        } else if state == 1 && line == "** Verified OK **" {
            state = 2;
        } else if state == 2 && line == "** Resetting Target **" {
            state = 3;
        }
    }

    state == 3
}

#[cfg(test)]
mod tests {
    use super::check;

    const GOOD: &str =
        "Info : x\n** Programming Finished **\n** Verified OK **\n** Resetting Target **\nInfo : done\n";

    #[test]
    fn accepts_success_and_ordered_lines() {
        assert!(check(true, GOOD));
    }

    #[test]
    fn rejects_process_failure() {
        assert!(!check(false, GOOD));
    }

    #[test]
    fn rejects_missing_line() {
        assert!(!check(
            true,
            "** Programming Finished **\n** Verified OK **\n"
        ));
    }

    #[test]
    fn rejects_wrong_order() {
        assert!(!check(
            true,
            "** Verified OK **\n** Programming Finished **\n** Resetting Target **\n"
        ));
    }

    #[test]
    fn rejects_error_line() {
        assert!(!check(
            true,
            "Error: bad\n** Programming Finished **\n** Verified OK **\n** Resetting Target **\n"
        ));
    }

    #[test]
    fn rejects_failure_line() {
        assert!(!check(
            true,
            "** Programming Finished **\n** Programming Failed **\n** Verified OK **\n** Resetting Target **\n"
        ));
    }

    #[test]
    fn accepts_trimmed_lines_in_order() {
        assert!(check(
            true,
            "x\n  ** Programming Finished **  \n** Verified OK **\n  ** Resetting Target **\n"
        ));
    }
}
