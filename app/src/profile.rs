use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

const FILE_NAME: &str = ".target-build";
const HEADER: &str = "# target-build v1";
const PROTECTED:[&str;2]=["STM32F103xB","STM32F103xE"];
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub clocks:crate::pins::Options,
    pub chip:usize, pub probe:usize, pub pins:Option<[u8;128]>,
    pub debug: bool,
    pub level:String,
    pub memory:Option<[String;4]>,
    pub output:String,
    pub sources:String,
    pub defines: String,
    pub includes: String,
    pub exclude: String,
}

impl Profile {
    pub fn device(&self)->crate::target::Chip {crate::target::chip(crate::target::CHIPS[self.chip]).unwrap()}
    pub fn probe_name(&self)->&'static str {crate::target::PROBES[self.probe]}
    pub fn regions(&self)->Option<[String;4]>{self.memory.clone().or_else(|| (self.chip!=0).then(||self.device().defaults()))}

    pub fn load(root: &Path) -> Result<Self, String> {
        let profile=Self::draft(root)?;
        profile.validate(root)?;
        Ok(profile)
    }

    pub fn draft(root: &Path) -> Result<Self, String> {
        let path = root.join(FILE_NAME);
        let path=if !path.exists() && root.join(".pc13-build").is_file(){root.join(".pc13-build")}else{path};
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("read {}: {}", path.display(), e)),
        };
        Self::parse(&text)
    }

    pub fn save(&self, root: &Path) -> Result<(), String> {
        self.validate(root)?;
        let data = self.render();
        let path = root.join(FILE_NAME);

        let pid = std::process::id();
        let mut temp_path = None;
        let mut temp_file = None;
        for _ in 0..256 {
            let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let candidate = root.join(format!(".target-build.tmp.{}.{}", pid, seq));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidate)
            {
                Ok(file) => {
                    temp_path = Some(candidate);
                    temp_file = Some(file);
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("create temp file: {}", e)),
            }
        }

        let temp = temp_path.ok_or_else(|| "cannot create unique temp file".to_string())?;
        let mut file = temp_file.ok_or_else(|| "cannot create temp file".to_string())?;
        let write_result = file
            .write_all(data.as_bytes())
            .and_then(|_| file.sync_all());
        drop(file);

        if let Err(e) = write_result {
            let _ = fs::remove_file(&temp);
            return Err(format!("write temp file: {}", e));
        }
        if let Err(e) = fs::rename(&temp, &path) {
            let _ = fs::remove_file(&temp);
            return Err(format!("replace profile: {}", e));
        }
        Ok(())
    }

    pub fn flags(&self, root: &Path) -> Result<Vec<String>, String> {
        parse_excludes(&self.exclude, root)?;
        let defines = parse_defines(&self.defines)?;
        let includes = parse_includes(&self.includes, root)?;
        let mut out = Vec::with_capacity(1 + defines.len() + includes.len());
        out.push(crate::optim::flag(&self.level,self.debug)?.to_owned());
        for d in defines {
            out.push(format!("-D{}", d));
        }
        for inc in includes {
            out.push(format!("-I{}", inc));
        }
        Ok(out)
    }

    pub fn excluded(&self, rel: &str) -> bool {
        let mut path = rel;
        while let Some(rest) = path.strip_prefix("./") {
            path = rest;
        }
        if path.is_empty()
            || path.starts_with('/')
            || path.contains('\\')
            || path.contains(':')
            || path.chars().any(char::is_control)
        {
            return false;
        }

        let parts: Vec<&str> = path.split('/').collect();
        if parts
            .iter()
            .any(|p| p.is_empty() || *p == "." || *p == "..")
        {
            return false;
        }
        let base = match parts.last() {
            Some(base) => *base,
            None => return false,
        };
        if !is_c_basename(base) {
            return false;
        }
        let in_src = parts.len() == 1
            || (parts.len() >= 3 && parts[0] == "Core" && parts[1] == "Src");
        if !in_src {
            return false;
        }

        self.exclude.split(';').any(|entry| {
            let entry = entry.trim_matches(' ');
            is_c_basename(entry) && entry == base
        })
    }

    fn validate(&self, root: &Path) -> Result<(), String> {
        crate::optim::flag(&self.level,self.debug)?;
        if self.chip>=crate::target::CHIPS.len() || self.probe>=crate::target::PROBES.len(){return Err("目标无效".into())}
        if let Some(m)=&self.pins{
            if !crate::pins::missing(m,self.device().package).is_empty(){return Err("请到引脚配置页处理不属于当前封装的引脚".into())}
            crate::pins::validate(m)?;
            self.clocks.validate()?;
        }
        if let Some(m)=&self.regions(){
            crate::layout_map::validate_for(m,self.device())?;
            let script=fs::read_to_string(root.join("STM32F103C8_FLASH.ld")).map_err(|e|e.to_string())?;
            crate::layout_map::derive_for(&script,m,self.device())?;
        }
        let n=self.output.to_ascii_uppercase();
        if n.len()>48 || (!n.is_empty() && !is_identifier(&n)) || matches!(n.as_str(),"CON"|"NUL"|"AUX"|"PRN") || (n.len()==4 && (n.starts_with("COM")||n.starts_with("LPT")) && n.as_bytes()[3].is_ascii_digit()){
            return Err("输出名请用英文标识符，最多 48 字符，避开系统保留名".into());
        }
        let mut seen=std::collections::HashSet::from(["core/src".to_owned()]);
        for dir in parse_includes(&self.sources,root)?{
            let normalized=dir.to_ascii_lowercase();
            if normalized.starts_with(['-','@']) || normalized.split('/').any(|part|part.starts_with('.')||part.ends_with(['.',' '])||part=="build") || !seen.insert(normalized){
                return Err(format!("无效或重复的源码目录 {dir}"));
            }
        }
        let _ = parse_defines(&self.defines)?;
        let _ = parse_includes(&self.includes, root)?;
        let _ = parse_excludes(&self.exclude, root)?;
        Ok(())
    }

    fn parse(text: &str) -> Result<Self, String> {
        let mut lines: Vec<&str> = text.split('\n').collect();
        if lines.last() == Some(&"") {
            lines.pop();
        }
        if lines.is_empty() {
            return Err("empty profile file".to_string());
        }
        let header = lines[0].strip_suffix('\r').unwrap_or(lines[0]);
        if header != HEADER && header!="# pc13-build v1" {
            return Err("unsupported profile header".to_string());
        }

        let mut profile = Self::default();
        let mut seen = [false; 12];let mut raw_pins=None;
        for raw in &lines[1..] {
            let line = raw.strip_suffix('\r').unwrap_or(raw);
            if line.is_empty() || line.contains('\r') {
                return Err("invalid profile line".to_string());
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| "profile line missing '='".to_string())?;
            let index = match key {
                "debug" => 0,
                "defines" => 1,
                "includes" => 2,
                "exclude" => 3,"output"=>4,"sources"=>5,"optimization"=>6,"memory"=>7,"device"=>8,"probe"=>9,"pins"=>10,"peripherals"=>11,
                _ => return Err(format!("unknown profile key: {}", key)),
            };
            if seen[index] {
                return Err(format!("duplicate profile key: {}", key));
            }
            seen[index] = true;
            match index {
                0 => {
                    profile.debug = match value {
                        "true" => true,
                        "false" => false,
                        _ => return Err("debug must be true or false".to_string()),
                    };
                }
                1 => profile.defines = value.to_string(),
                2 => profile.includes = value.to_string(),
                8=>profile.chip=crate::target::CHIPS.iter().position(|&n|n==value).ok_or("不支持的芯片")?,
                9=>profile.probe=crate::target::PROBES.iter().position(|&n|n==value).ok_or("不支持的调试器")?,
                11=>{
                    let [baud,hz,duty]:[u32;3]=value.split(',').map(|v|v.parse::<u32>()).collect::<Result<Vec<_>,_>>().map_err(|_|"外设参数无效")?.try_into().map_err(|_|"需要三个外设参数")?;
                    profile.clocks=crate::pins::Options{baud,hz,duty};
                    profile.clocks.validate()?;
                }
                10=>raw_pins=Some(value),
                7=>profile.memory=Some(value.split(',').map(str::to_owned).collect::<Vec<_>>().try_into().map_err(|_|"存储区需要四项参数")?),
                6=>profile.level=value.to_owned(),
                5=>profile.sources=value.to_string(), 4=>profile.output=value.to_string(), _ => profile.exclude = value.to_string(),
            }
        }
        if !seen[..4].iter().all(|seen| *seen) {
            return Err("profile missing required key".to_string());
        }
        if let Some(raw)=raw_pins{
            let m=crate::pins::decode(raw,profile.device().package)?;
            profile.pins=(m!=[0;128]).then_some(m);
        }
        Ok(profile)
    }

    fn render(&self) -> String {
        let mut s=format!(
            "{}\ndebug={}\ndefines={}\nincludes={}\nexclude={}\noutput={}\nsources={}\n",
            HEADER, self.debug, self.defines, self.includes, self.exclude,self.output,self.sources
        );
        if !self.level.is_empty(){s.push_str(&format!("optimization={}\n",self.level));}
        if let Some(m)=&self.memory{s.push_str(&format!("memory={}\n",m.join(",")));}
        s.push_str(&format!("device={}\nprobe={}\n",self.device().name,self.probe_name()));
        if let Some(m)=self.pins{s.push_str(&format!("pins={}\n",crate::pins::encode(&m,self.device().package)));}
        if self.clocks!=Default::default(){let c=self.clocks;s.push_str(&format!("peripherals={},{},{}\n",c.baud,c.hz,c.duty));}
        s
    }
}

fn split_entries<'a>(text: &'a str, label: &str) -> Result<Vec<&'a str>, String> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    if text.chars().any(char::is_control) {
        return Err(format!("{} contains control character", label));
    }
    let mut entries = Vec::new();
    for part in text.split(';') {
        let entry = part.trim_matches(' ');
        if entry.is_empty() {
            return Err(format!("{} contains an empty entry", label));
        }
        entries.push(entry);
    }
    Ok(entries)
}

fn parse_defines(text: &str) -> Result<Vec<&str>, String> {
    let entries = split_entries(text, "defines")?;
    for entry in &entries {
        validate_define(entry)?;
    }
    Ok(entries)
}

fn validate_define(entry: &str) -> Result<(), String> {
    let mut parts = entry.split('=');
    let name = parts.next().unwrap_or("");
    let value = parts.next();
    if parts.next().is_some() {
        return Err("define contains multiple '='".to_string());
    }
    if !is_identifier(name) {
        return Err(format!("invalid define name: {}", name));
    }
    if PROTECTED.contains(&name) {
        return Err(format!("protected define: {}", name));
    }
    if let Some(value) = value {
        if value.is_empty() || (!is_identifier(value) && !is_integer(value)) {
            return Err(format!("invalid define value: {}", value));
        }
    }
    Ok(())
}

fn is_identifier(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

fn is_integer(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let (mut i, radix): (usize, u8) =
        if bytes.len() >= 2 && bytes[0] == b'0' && (bytes[1] == b'x' || bytes[1] == b'X') {
            (2, 16)
        } else if bytes.len() >= 2
            && bytes[0] == b'0'
            && (bytes[1] == b'b' || bytes[1] == b'B')
        {
            (2, 2)
        } else {
            (0, 10)
        };
    let start = i;
    while i < bytes.len() {
        let b = bytes[i];
        let digit = match radix {
            16 => b.is_ascii_hexdigit(),
            2 => b == b'0' || b == b'1',
            _ => b.is_ascii_digit(),
        };
        if !digit {
            break;
        }
        i += 1;
    }
    if i == start {
        return false;
    }
    let suffix = &bytes[i..];
    if suffix.is_empty() {
        return true;
    }
    if suffix.len() > 3 {
        return false;
    }
    let mut lower = [0u8; 3];
    for (j, b) in suffix.iter().enumerate() {
        lower[j] = b.to_ascii_lowercase();
    }
    let suffix = std::str::from_utf8(&lower[..suffix.len()]).unwrap_or("");
    matches!(suffix, "u" | "l" | "ul" | "lu" | "ll" | "ull" | "llu")
}

fn parse_includes<'a>(text: &'a str, root: &Path) -> Result<Vec<&'a str>, String> {
    let entries = split_entries(text, "includes")?;
    if entries.is_empty() {
        return Ok(entries);
    }
    let root = fs::canonicalize(root).map_err(|e| format!("resolve project root: {}", e))?;
    if !fs::metadata(&root)
        .map_err(|e| format!("read project root: {}", e))?
        .is_dir()
    {
        return Err("project root is not a directory".to_string());
    }
    for entry in &entries {
        validate_include_syntax(entry)?;
        validate_include_inside(&root, entry)?;
    }
    Ok(entries)
}

fn validate_include_syntax(entry: &str) -> Result<(), String> {
    if entry.is_empty()
        || entry.starts_with('/')
        || entry
            .chars()
            .any(|c| c.is_control() || matches!(c, ':' | '@' | '"' | '\'' | '\\'))
    {
        return Err(format!("invalid include path: {}", entry));
    }
    for part in entry.split('/') {
        if part.is_empty() || part == ".." {
            return Err(format!("invalid include path: {}", entry));
        }
    }
    Ok(())
}

fn validate_include_inside(root: &Path, entry: &str) -> Result<(), String> {
    let mut current = root.to_path_buf();
    let parts: Vec<&str> = entry.split('/').collect();
    for (index, part) in parts.iter().copied().enumerate() {
        current.push(part);
        match fs::symlink_metadata(&current) {
            Ok(_) => {
                let canonical = fs::canonicalize(&current)
                    .map_err(|e| format!("resolve include path {}: {}", entry, e))?;
                if !canonical.starts_with(root) {
                    return Err(format!("include escapes project root: {}", entry));
                }
                let metadata = fs::metadata(&canonical)
                    .map_err(|e| format!("read include path {}: {}", entry, e))?;
                if !metadata.is_dir() {
                    return Err(format!("include is not a directory: {}", entry));
                }
                if index + 1 == parts.len() && !metadata.is_dir() {
                    return Err(format!("include is not a directory: {}", entry));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(format!("missing include directory: {entry}")),
            Err(e) => return Err(format!("inspect include path {}: {}", entry, e)),
        }
    }
    Ok(())
}

fn parse_excludes<'a>(text: &'a str, root: &Path) -> Result<Vec<&'a str>, String> {
    let entries = split_entries(text, "exclude")?;
    if entries.is_empty() {
        return Ok(entries);
    }
    for entry in &entries {
        if !is_c_basename(entry) {
            return Err(format!("invalid exclude basename: {}", entry));
        }
    }
    let source_dir = root.join("Core").join("Src");
    let source_dir = fs::canonicalize(&source_dir)
        .map_err(|e| format!("resolve Core/Src: {}", e))?;
    if !fs::metadata(&source_dir)
        .map_err(|e| format!("read Core/Src: {}", e))?
        .is_dir()
    {
        return Err("Core/Src is not a directory".to_string());
    }
    for entry in &entries {
        let path = source_dir.join(entry);
        let canonical = fs::canonicalize(&path)
            .map_err(|e| format!("excluded file missing in Core/Src: {}: {}", entry, e))?;
        if !canonical.starts_with(&source_dir) {
            return Err(format!("excluded file escapes Core/Src: {}", entry));
        }
        if !fs::metadata(&canonical)
            .map_err(|e| format!("read excluded file {}: {}", entry, e))?
            .is_file()
        {
            return Err(format!("excluded entry is not a file: {}", entry));
        }
    }
    Ok(entries)
}

fn is_c_basename(text: &str) -> bool {
    text.len() > 2
        && text.ends_with(".c")
        && text != "."
        && text != ".."
        && !text
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '@' | '"' | '\''))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct Temp(PathBuf);

    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "pc13_profile_test_{}_{}",
                std::process::id(),
                TEST_SEQ.fetch_add(1, Ordering::Relaxed)
            ));

            fs::create_dir(&path).unwrap();
            Temp(path)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn roundtrip_flags_and_excluded() {
        let temp = Temp::new();
        fs::create_dir_all(temp.0.join("Core/Inc")).unwrap();
        fs::create_dir_all(temp.0.join("Core/Src")).unwrap();
        fs::write(temp.0.join("Core/Src/main.c"), "int main(void){return 0;}\n").unwrap();

        assert_eq!(Profile::load(&temp.0).unwrap(), Profile::default());
        let profile = Profile {
            clocks:Default::default(),chip:0,probe:0,pins:None,debug: true, level:String::new(), memory:None, output:"module1".into(),sources:String::new(),
            defines: "FOO=1;BAR".into(),
            includes: "Core/Inc".into(),
            exclude: "main.c".into(),
        };
        profile.save(&temp.0).unwrap();
        assert_eq!(Profile::load(&temp.0).unwrap(), profile);
        assert_eq!(
            profile.flags(&temp.0).unwrap(),
            vec!["-Og", "-DFOO=1", "-DBAR", "-ICore/Inc"]
        );
        assert!(profile.excluded("Core/Src/main.c"));
        assert!(profile.excluded("main.c"));
        assert!(!profile.excluded("Core/Src/other.c"));
        assert!(!profile.excluded("Drivers/main.c"));
        assert!(fs::read_dir(&temp.0).unwrap().all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".target-build.tmp.")
        }));
        let text = fs::read_to_string(temp.0.join(FILE_NAME)).unwrap();
        assert!(text.starts_with(HEADER));
    }

    #[test]
    fn validation_rejects_bad_profiles() {
        let temp = Temp::new();
        fs::create_dir_all(temp.0.join("Core/Src")).unwrap();
        let base = Profile::default();
        let cases = vec![
            Profile { output: "../evil".into(), ..base.clone() },
            Profile { output: "COM1".into(), ..base.clone() },
            Profile { defines: "A=1+2".into(), ..base.clone() },
            Profile { includes: "../Inc".into(), ..base.clone() },
            Profile { includes: "/tmp".into(), ..base.clone() },
            Profile { includes: "C:/Inc".into(), ..base.clone() },
            Profile { includes: "@args".into(), ..base.clone() },
            Profile { includes: "Core/\"Inc".into(), ..base.clone() },
            Profile { exclude: "missing.c".into(), ..base.clone() },
        ];
        for profile in cases {
            assert!(profile.save(&temp.0).is_err());
        }
        assert!(Profile { exclude: "notc.txt".into(), ..base }.save(&temp.0).is_err());
    }

    #[test]
    fn malformed_file_rejected() {
        let temp = Temp::new();
        fs::write(temp.0.join(FILE_NAME), "wrong header\n").unwrap();
        assert!(Profile::load(&temp.0).is_err());
        fs::write(
            temp.0.join(FILE_NAME),
            format!(
                "{}\ndebug=true\ndebug=false\ndefines=\nincludes=\nexclude=\n",
                HEADER
            ),
        )
        .unwrap();
        assert!(Profile::load(&temp.0).is_err());
    }
}

pub fn check_boot(root:&Path)->Result<(),String>{
    let cfg=Profile::load(root)?; if let Some(m)=cfg.memory.clone(){
        if crate::layout_map::validate_for(&m,cfg.device())?[0]!=0x08000000{
            return Err("IROM 起点偏移，需要匹配的引导程序。请用默认起点进行实物下载和在线调试。".into())
        }
    }
    Ok(())
}
