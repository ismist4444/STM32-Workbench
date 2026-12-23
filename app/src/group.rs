use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path};
const FILE: &str = ".stm32-groups";
const HEADER: &str = "stm32-groups\tv1";
#[derive(Clone, Default, Debug,PartialEq)]
pub struct Groups {
    pub names: Vec<String>,
    pub placed: BTreeMap<String, String>,
    pub excluded: BTreeSet<String>,
}
fn valid_name(n: &str) -> Result<(), String> {
    if n.trim().is_empty() || n.starts_with('-') || n.chars().any(|c| c.is_control() || c == '\\' || c == '/') {
        return Err(format!("分组名称无效 {n:?}"));
    }
    Ok(())
}
fn valid_rel(p: &str) -> Result<(), String> {
    let path = Path::new(p);
    let bad = p.is_empty() || p.starts_with('/') || p.starts_with('-') || p.contains('\\') || p.contains(':')
        || p.chars().any(|c| c.is_control()) || path.is_absolute()
        || path.extension().and_then(|e| e.to_str()) != Some("c");
    if bad { return Err(format!("源文件路径无效 {p:?}")); }
    for c in path.components() {
        match c {
            Component::Normal(s) if !s.to_string_lossy().starts_with('-') && s != "." && s != ".." => {}
            _ => return Err(format!("源文件路径无效 {p:?}")),
        }
    }
    Ok(())
}
fn check_fs(root: &Path, rel: &str) -> Result<(), String> {
    let mut cur = root.to_path_buf();
    for c in Path::new(rel).components() {
        cur.push(c);
        match fs::symlink_metadata(&cur) {
            Ok(md) => {
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if md.file_attributes() & 0x400 != 0 { return Err(format!("reparse point not allowed: {rel:?}")); }
                }
                if md.file_type().is_symlink() { return Err(format!("symlink not allowed: {rel:?}")); }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(format!("cannot inspect {rel:?}: {e}")),
        }
    }
    Ok(())
}
impl Groups {
    fn validate(&self, root: &Path) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for n in &self.names {
            valid_name(n)?;
            if !seen.insert(n.to_lowercase()) { return Err(format!("分组名称已存在 {n:?}")); }
        }
        for (p, g) in &self.placed {
            valid_rel(p)?; check_fs(root, p)?;
            if !g.is_empty(){valid_name(g)?;}
        }
        for p in &self.excluded { valid_rel(p)?; check_fs(root, p)?; }
        Ok(())
    }
    pub fn load(root: &Path) -> Result<Self, String> {
        check_fs(root,FILE)?;
        let text = match fs::read_to_string(root.join(FILE)) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("cannot read {FILE}: {e}")),
        };
        let mut lines = text.lines();
        if lines.next().map(|l| l.trim_end_matches('\r')) != Some(HEADER) { return Err(format!("{FILE}: bad header")); }
        let mut g = Self::default();
        for raw in lines {
            let line = raw.trim_end_matches('\r');
            if line.is_empty() { continue; }
            let f: Vec<&str> = line.split('\t').collect();
            match f.as_slice() {
                ["G", name] => g.names.push((*name).to_string()),
                ["P", rel, grp] => {
                    if g.placed.insert((*rel).to_string(), (*grp).to_string()).is_some() { return Err(format!("{FILE}: duplicate path {rel:?}")); }
                }
                ["X", rel] => {
                    if !g.excluded.insert((*rel).to_string()) { return Err(format!("{FILE}: duplicate path {rel:?}")); }
                }
                _ => return Err(format!("{FILE}: invalid line {line:?}")),
            }
        }
        g.validate(root)?;
        Ok(g)
    }
    pub fn save(&self, root: &Path) -> Result<(), String> {
        self.validate(root)?;
        let mut out = format!("{HEADER}\n");
        for n in &self.names { out.push_str(&format!("G\t{n}\n")); }
        for (p, g) in &self.placed { out.push_str(&format!("P\t{p}\t{g}\n")); }
        for p in &self.excluded { out.push_str(&format!("X\t{p}\n")); }
        check_fs(root,FILE)?;
        let dst = root.join(FILE);
        let pid = std::process::id();
        let mut last = String::new();
        for i in 0..64 {
            let tmp = root.join(format!(".stm32-groups.{pid}.{i}.tmp"));
            let mut f = match OpenOptions::new().write(true).create_new(true).open(&tmp) {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => { last = e.to_string(); continue; }
                Err(e) => return Err(format!("cannot create temp file: {e}")),
            };
            let res = f.write_all(out.as_bytes());
            let res = res.and_then(|_| f.sync_all());
            drop(f);
            if let Err(e) = res { let _ = fs::remove_file(&tmp); return Err(format!("cannot write temp file: {e}")); }
            if let Err(e) = fs::rename(&tmp, &dst) { let _ = fs::remove_file(&tmp); return Err(format!("cannot replace {FILE}: {e}")); }
            return Ok(());
        }
        Err(format!("cannot create temp file: {last}"))
    }
    pub fn add_group(&mut self, name: &str) -> Result<(), String> {
        valid_name(name)?;
        let key = name.to_lowercase();
        if self.names.iter().any(|n| n.to_lowercase() == key) { return Err(format!("分组名称已存在 {name:?}")); }
        self.names.push(name.to_string()); Ok(())
    }
    pub fn rename_group(&mut self, old: &str, new: &str) -> Result<(), String> {
        valid_name(new)?;
        let idx = self.names.iter().position(|n| n == old).ok_or_else(|| format!("未找到分组 {old:?}"))?;
        let key = new.to_lowercase();
        if self.names.iter().enumerate().any(|(i, n)| i != idx && n.to_lowercase() == key) { return Err(format!("分组名称已存在 {new:?}")); }
        self.names[idx] = new.to_string();
        for g in self.placed.values_mut() { if g == old { *g = new.to_string(); } }
        Ok(())
    }
}

impl Groups {
    pub fn update_path(root:&Path,old:&Path,new:Option<&Path>)->Result<(),String>{
        let mut g=Self::load(root)?;
        let key=|p:&Path|p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\',"/");
        let prev=key(old);
        let placement=g.placed.remove(&prev);
        let excluded=g.excluded.remove(&prev);
        if let Some(path)=new{
            let next=key(path);
            g.placed.remove(&next);g.excluded.remove(&next);
            if let Some(name)=placement{g.placed.insert(next.clone(),name);}
            if excluded{g.excluded.insert(next);}
        }
        if root.join(FILE).exists(){g.save(root)?;}
        Ok(())
    }
}
