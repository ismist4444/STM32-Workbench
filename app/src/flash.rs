use std::collections::HashSet;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))]
pub enum Scenario {
    Good,
    MissingVerify,
    Failed,
    VerifyFailed,
}

#[derive(Default)]
pub struct Flash {
    pub writes: usize,
    jobs: HashSet<u64>,
}

impl Flash {
    #[cfg(test)]
    pub fn run(&mut self, job: u64, elf: &Path, scenario: Scenario) -> Result<String, String> {
        self.run_for(job,elf,scenario,"ST-Link")
    }
    pub fn run_for(&mut self, job: u64, elf: &Path, scenario: Scenario,probe:&str) -> Result<String, String> {
        if self.jobs.contains(&job) {
            return Err(format!("SIMULATED job {job}: duplicate job"));
        }
        let path = mock_path(elf).map_err(|e| format!("SIMULATED job {job}: {e}"))?;
        let meta = fs::metadata(elf)
            .map_err(|e| format!("SIMULATED job {job}: invalid elf file: {e}"))?;
        if !meta.is_file() || meta.len() == 0 {
            return Err(format!(
                "SIMULATED job {job}: invalid elf file: must be a nonempty file"
            ));
        }
        self.jobs.insert(job);
        let args = mock_args(&path,crate::target::interface(probe)?);
        let (transcript, exit_code) = simulate(&args, scenario);
        evaluate(&transcript, exit_code).map_err(|e| format!("SIMULATED job {job}: {e}"))?;
        self.writes += 1;
        Ok(format!("SIMULATED job {job}: programmed and verified {path} · {probe} · {}",args[1]))
    }
}

fn mock_path(elf: &Path) -> Result<String, String> {
    match elf.extension().and_then(|e| e.to_str()) {
        Some(e) if e.eq_ignore_ascii_case("elf") => {}
        _ => return Err("elf path must end with .elf".to_string()),
    }
    let s = elf
        .to_str()
        .ok_or_else(|| "elf path is not valid UTF-8".to_string())?;
    let mut p = s.replace('\\', "/");
    if let Some(rest) = p.strip_prefix("//?/") {
        let is_unc = rest
            .get(..4)
            .map(|h| h.eq_ignore_ascii_case("UNC/"))
            .unwrap_or(false);
        p = if is_unc {
            format!("//{}", &rest[4..])
        } else {
            rest.to_string()
        };
    }
    if p.is_empty() {
        return Err("elf path is empty".to_string());
    }
    if p.chars()
        .any(|c| c.is_control() || matches!(c, '{' | '}' | '"'))
    {
        return Err("elf path contains unsafe characters".to_string());
    }
    Ok(p)
}

fn mock_args(path: &str,interface:&str) -> Vec<String> {
    vec![
        "-f".to_string(),
        interface.to_string(),
        "-f".to_string(),
        "target/stm32f1x.cfg".to_string(),
        "-c".to_string(),
        format!("program {{{path}}} verify reset exit"),
    ]
}

fn simulate(args: &[String], scenario: Scenario) -> (String, i32) {
    let mut t = String::from("OpenOCD mock transcript (SIMULATED)\n");
    t.push_str(&format!(
        "Info : interface {}\n",
        args.get(1).map(String::as_str).unwrap_or("")
    ));
    t.push_str(&format!(
        "Info : target {}\n",
        args.get(3).map(String::as_str).unwrap_or("")
    ));
    match scenario {
        Scenario::Good => {
            t.push_str("** Programming Started **\n** Programming Finished **\n** Verify Started **\n** Verified OK **\n** Resetting Target **\n");
            (t, 0)
        }
        Scenario::MissingVerify => {
            t.push_str("** Programming Started **\n** Programming Finished **\n** Resetting Target **\n");
            (t, 0)
        }
        Scenario::Failed => {
            t.push_str("** Programming Started **\n** Programming Failed **\n");
            (t, 1)
        }
        Scenario::VerifyFailed => {
            t.push_str("** Programming Started **\n** Programming Finished **\n** Verify Started **\n** Verify Failed **\n");
            (t, 1)
        }
    }
}

fn evaluate(transcript: &str, exit_code: i32) -> Result<(), String> {
    const NEED: [&str; 5] = [
        "** Programming Started **",
        "** Programming Finished **",
        "** Verify Started **",
        "** Verified OK **",
        "** Resetting Target **",
    ];
    let mut next = 0usize;
    let mut failed: Option<String> = None;
    for raw in transcript.lines() {
        let line = raw.trim();
        if line.starts_with("**")
            && line.ends_with("**")
            && (line.contains("Fail") || line.contains("FAIL") || line.contains("fail"))
        {
            failed = Some(line.to_string());
        }
        if next < NEED.len() && line == NEED[next] {
            next += 1;
        }
    }
    let missing = if next == NEED.len() {
        None
    } else {
        Some(NEED[next])
    };
    if exit_code == 0 && failed.is_none() && missing.is_none() {
        return Ok(());
    }
    let mut parts = Vec::new();
    if exit_code != 0 {
        parts.push(format!("exit code {exit_code}"));
    }
    if let Some(f) = failed {
        parts.push(format!("failure marker {f}"));
    }
    if let Some(m) = missing {
        parts.push(format!("missing or out-of-order marker {m}"));
    }
    Err(format!("mock OpenOCD rejected: {}", parts.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempElf(PathBuf);

    impl Drop for TempElf {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    fn unique_name() -> String {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let s = SEQ.fetch_add(1, Ordering::Relaxed);
        format!("PC13 模拟 测试 {n} {s}.elf")
    }

    fn temp_elf() -> TempElf {
        let path = std::env::temp_dir().join(unique_name());
        fs::copy(std::env::current_exe().unwrap(), &path).unwrap();
        TempElf(path)
    }

    #[test]
    fn scenarios_duplicate_and_writes() {
        let elf = temp_elf();
        let mut flash = Flash::default();

        let ok = flash.run(7, &elf.0, Scenario::Good).unwrap();
        assert!(ok.contains("SIMULATED"));
        assert!(ok.contains("job 7"));
        assert_eq!(flash.writes, 1);

        assert!(flash.run(8, &elf.0, Scenario::MissingVerify).is_err());
        assert!(flash.run(9, &elf.0, Scenario::Failed).is_err());
        let err = flash
            .run(10, &elf.0, Scenario::VerifyFailed)
            .unwrap_err();
        assert!(err.contains("SIMULATED"));
        assert!(err.contains("job 10"));
        assert_eq!(flash.writes, 1);

        assert!(flash.run(10, &elf.0, Scenario::Good).is_err());
        assert!(flash.run(7, &elf.0, Scenario::Good).is_err());
        assert_eq!(flash.writes, 1);
    }

    #[test]
    fn invalid_path_rejected() {
        let mut flash = Flash::default();
        let missing = std::env::temp_dir().join(unique_name());
        assert!(flash.run(21, &missing, Scenario::Good).is_err());

        let wrong = std::env::temp_dir().join("PC13 模拟 测试.bin");
        assert!(flash.run(22, &wrong, Scenario::Good).is_err());
        assert_eq!(flash.writes, 0);
    }

    #[test]
    fn windows_prefix_normalization_and_rejection() {
        let p = mock_path(Path::new(r"\\?\C:\中文 空格\app.elf")).unwrap();
        assert_eq!(p, "C:/中文 空格/app.elf");
        let u = mock_path(Path::new(r"\\?\UNC\srv\分享\a.elf")).unwrap();
        assert_eq!(u, "//srv/分享/a.elf");
        assert!(mock_path(Path::new(r"\\?\C:\中文 {bad}\app.elf")).is_err());
    }
}
