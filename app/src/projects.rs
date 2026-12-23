use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

const LD: &str = "STM32F103C8_FLASH.ld";
const MARKER: &str = "STM32/1\ntarget=.target-build\n";
const MARKER_LINES: [&str; 3] = ["STM32/1", "chip=STM32F103C8T6", "probe=ST-Link"];

fn is_reparse(m: &fs::Metadata) -> bool {
    if m.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    false
}

fn strip_verbatim(p: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        use std::ffi::OsString;
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let w: Vec<u16> = p.as_os_str().encode_wide().collect();
        if w.len() >= 4 && w[0] == 92 && w[1] == 92 && w[2] == 63 && w[3] == 92 {
            let rest = &w[4..];
            if rest.len() >= 4
                && rest[0] == 85
                && rest[1] == 78
                && rest[2] == 67
                && rest[3] == 92
            {
                let mut out = vec![92u16, 92u16];
                out.extend_from_slice(&rest[4..]);
                return PathBuf::from(OsString::from_wide(&out));
            }
            return PathBuf::from(OsString::from_wide(rest));
        }
        return p.to_path_buf();
    }
    #[cfg(not(windows))]
    {
        p.to_path_buf()
    }
}

pub(crate) fn valid_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." {
        return Err("invalid name".into());
    }
    if name.ends_with(' ') || name.ends_with('.') {
        return Err("invalid name".into());
    }
    if name.trim().is_empty() {
        return Err("invalid name".into());
    }
    if name
        .chars()
        .any(|c| (c as u32) <= 0x1f || (c as u32) == 0x7f)
    {
        return Err("invalid name".into());
    }
    if name
        .chars()
        .any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
    {
        return Err("invalid name".into());
    }
    if name.encode_utf16().count() > 255 {
        return Err("name too long".into());
    }
    let base = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end_matches(|c| c == ' ' || c == '.');
    let upper = base.to_ascii_uppercase();
    let reserved = matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) || (upper.len() == 4
        && (upper.starts_with("COM") || upper.starts_with("LPT"))
        && upper.as_bytes()[3].is_ascii_digit()
        && upper.as_bytes()[3] != b'0');
    if reserved {
        return Err("reserved name".into());
    }
    Ok(())
}

fn validate_file_name(name: &str, ext: &str) -> Result<(), String> {
    valid_name(name)?;
    let suffix = format!(".{}", ext);
    if !name.ends_with(&suffix) {
        return Err("wrong extension".into());
    }
    let stem = &name[..name.len() - suffix.len()];
    if stem.is_empty()
        || stem == "."
        || stem == ".."
        || stem.ends_with(' ')
        || stem.ends_with('.')
    {
        return Err("invalid name".into());
    }
    Ok(())
}

fn validate_marker(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|_| "missing stm32.project".to_string())?;
    if is_reparse(&meta) || !meta.file_type().is_file() {
        return Err("invalid stm32.project".into());
    }
    let text = fs::read_to_string(path).map_err(|_| "invalid stm32.project".to_string())?;
    if text.lines().eq(MARKER.lines()){return Ok(())}
    let mut lines = text.lines();
    for expected in MARKER_LINES {
        match lines.next() {
            Some(line) if line == expected || (expected=="STM32/1" && line=="PC13/1") => {}
            _ => return Err("invalid stm32.project".into()),
        }
    }
    if lines.next().is_some() {
        return Err("invalid stm32.project".into());
    }
    Ok(())
}

fn dir_no_link(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|_| "missing directory".to_string())?;
    if is_reparse(&meta) || !meta.file_type().is_dir() {
        return Err("invalid directory".into());
    }
    Ok(())
}

fn file_no_link(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|_| "missing file".to_string())?;
    if is_reparse(&meta) || !meta.file_type().is_file() {
        return Err("invalid file".into());
    }
    Ok(())
}

fn validate_structure(root: &Path) -> Result<(), String> {
    dir_no_link(root)?;
    dir_no_link(&root.join("Core"))?;
    dir_no_link(&root.join("Core").join("Src"))?;
    dir_no_link(&root.join("Core").join("Inc"))?;
    dir_no_link(&root.join("Core").join("Startup"))?;
    dir_no_link(&root.join("Drivers"))?;
    dir_no_link(&root.join("Drivers").join("CMSIS"))?;
    file_no_link(&root.join(LD))?;
    Ok(())
}

fn real_root(root: &Path) -> Result<PathBuf, String> {
    if !root.is_absolute() {
        return Err("root must be absolute".into());
    }
    let real = fs::canonicalize(root).map_err(|_| "missing project root".to_string())?;
    validate_structure(&real)?;
    Ok(real)
}

fn write_marker(root: &Path) -> Result<(), String> {
    let path = root.join("stm32.project");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|_| "cannot write stm32.project".to_string())?;
    file.write_all(MARKER.as_bytes())
        .map_err(|_| "cannot write stm32.project".to_string())?;
    Ok(())
}

fn skip_entry(name: &OsStr) -> bool {
    match name.to_str() {
        Some(s) => {
            let lower = s.to_ascii_lowercase();
            matches!(
                lower.as_str(),
                "build" | "builds" | "script" | "scripts"
            )
        }
        None => false,
    }
}

fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(src).map_err(|_| "missing source directory".to_string())?;
    if is_reparse(&meta) || !meta.file_type().is_dir() {
        return Err("invalid source directory".into());
    }
    fs::create_dir(dst).map_err(|_| "cannot create directory".to_string())?;
    let entries = fs::read_dir(src).map_err(|_| "cannot read directory".to_string())?;
    for entry in entries {
        let entry = entry.map_err(|_| "cannot read directory entry".to_string())?;
        let name = entry.file_name();
        if skip_entry(&name) {
            continue;
        }
        let src_path = entry.path();
        let meta =
            fs::symlink_metadata(&src_path).map_err(|_| "cannot stat source".to_string())?;
        if is_reparse(&meta) {
            continue;
        }
        let dst_path = dst.join(&name);
        if meta.file_type().is_dir() {
            copy_dir(&src_path, &dst_path)?;
        } else if meta.file_type().is_file() {
            fs::copy(&src_path, &dst_path).map_err(|_| "copy failed".to_string())?;
        }
    }
    Ok(())
}

pub fn create(template: &Path, parent: &Path, name: &str, example:bool) -> Result<PathBuf, String> {
    create_configured(template,parent,name,example,false,Default::default())
}

pub fn create_configured(template:&Path,parent:&Path,name:&str,example:bool,rtos:bool,cfg:crate::profile::Profile)->Result<PathBuf,String>{
    create_variant(template,parent,name,example,rtos,false,cfg)
}
pub fn create_variant(template:&Path,parent:&Path,name:&str,example:bool,rtos:bool,lab:bool,mut cfg:crate::profile::Profile)->Result<PathBuf,String>{
    if lab && (example||rtos){return Err("模板冲突".into())}
    if rtos && example{return Err("请选择单个模板".into());}
    valid_name(name)?;
    if !parent.is_absolute() {
        return Err("parent must be absolute".into());
    }
    let parent_real =
        fs::canonicalize(parent).map_err(|_| "missing parent".to_string())?;
    let parent_meta =
        fs::symlink_metadata(&parent_real).map_err(|_| "missing parent".to_string())?;
    if is_reparse(&parent_meta) || !parent_meta.file_type().is_dir() {
        return Err("invalid parent".into());
    }
    let template_real =
        fs::canonicalize(template).map_err(|_| "missing template".to_string())?;
    validate_structure(&template_real)?;

    let dest = parent_real.join(name);
    if dest.starts_with(&template_real) {
        return Err("project path nested inside template".into());
    }
    fs::create_dir(&dest).map_err(|_| "project already exists or cannot create".to_string())?;

    let result = (|| -> Result<PathBuf, String> {
        if example {
            copy_dir(&template_real.join("Core"), &dest.join("Core"))?;
        } else {
            let core=dest.join("Core");
            for d in [&core,&core.join("Src"),&core.join("Inc")] {fs::create_dir(d).map_err(|e|e.to_string())?;}
            copy_dir(&template_real.join("Core/Startup"),&core.join("Startup"))?;
            let system=template_real.join("Core/Src/system_stm32f1xx.c");
            file_no_link(&system)?;
            fs::copy(system,core.join("Src/system_stm32f1xx.c")).map_err(|e|e.to_string())?;
            fs::write(core.join("Src/main.c"),"#include \"main.h\"\n\nint main(void)\n{\n    for (;;) {\n        __NOP();\n    }\n}\n").map_err(|e|e.to_string())?;
        }
        let header=dest.join("Core/Inc/main.h");
        if !header.exists(){
            fs::write(header,"#ifndef MAIN_H\n#define MAIN_H\n\n#include \"stm32f1xx.h\"\n\n#endif /* MAIN_H */\n").map_err(|e|e.to_string())?;
        }
        if example{
            let entry=dest.join("Core/Src/main.c");
            let text=fs::read_to_string(&entry).map_err(|e|e.to_string())?;
            fs::write(entry,text.replacen("#include \"stm32f1xx.h\"","#include \"main.h\"",1)).map_err(|e|e.to_string())?;
        }
        copy_dir(&template_real.join("Drivers"), &dest.join("Drivers"))?;
        let src_ld = template_real.join(LD);
        file_no_link(&src_ld)?;
        fs::copy(&src_ld, dest.join(LD)).map_err(|_| "copy linker script failed".to_string())?;
        if lab{
            let src=template_real.parent().ok_or("缺少模板根目录")?.join("Tasks/virtual.c");
            file_no_link(&src)?;
            fs::copy(src,dest.join("Core/Src/main.c")).map_err(|e|e.to_string())?;
        }
        if rtos{
            let resources=template_real.parent().ok_or("缺少模板根目录")?;
            copy_dir(&resources.join("FreeRTOS"),&dest.join("FreeRTOS"))?;
            for (name,out) in [("FreeRTOSConfig.h","Core/Inc"),("main.c","Core/Src")]{
                let src=resources.join("Tasks").join(name);
                file_no_link(&src)?;
                fs::copy(src,dest.join(out).join(name)).map_err(|e|e.to_string())?;
            }
            cfg.sources="FreeRTOS;FreeRTOS/portable/GCC/ARM_CM3;FreeRTOS/portable/MemMang".into();
            cfg.includes="FreeRTOS/include;FreeRTOS/portable/GCC/ARM_CM3".into();
        }
        if cfg!=Default::default(){cfg.save(&dest)?;}
        write_marker(&dest)?;
        Ok(strip_verbatim(&dest))
    })();

    result.map_err(|e|format!("{e} (incomplete project: {})",dest.display()))
}

pub fn open(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("path must be absolute".into());
    }
    let meta = fs::metadata(path).map_err(|_| "missing project".to_string())?;
    let root_real: PathBuf;

    if meta.is_dir() {
        root_real = fs::canonicalize(path).map_err(|_| "missing project".to_string())?;
        let marker = if root_real.join("stm32.project").exists(){root_real.join("stm32.project")}else{root_real.join("pc13.project")};
        match fs::symlink_metadata(&marker) {
            Ok(_) => validate_marker(&marker)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err("invalid stm32.project".into()),
        }
    } else if meta.is_file() {
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if !name.eq_ignore_ascii_case("stm32.project") && !name.eq_ignore_ascii_case("pc13.project") {
            return Err("not a project or stm32.project".into());
        }
        let marker_real =
            fs::canonicalize(path).map_err(|_| "missing stm32.project".to_string())?;
        validate_marker(&marker_real)?;
        root_real = marker_real
            .parent()
            .ok_or_else(|| "invalid project path".to_string())?
            .to_path_buf();
        validate_marker(&root_real.join(name))?;
    } else {
        return Err("invalid project path".into());
    }

    if let Ok(template) = fs::canonicalize(crate::template_dir()) {
        if root_real.starts_with(template) {return Err("请从模板新建工程，避免直接修改原始模板".into());}
    }
    validate_structure(&root_real)?;
    Ok(strip_verbatim(&root_real))
}

pub fn add(root: &Path, name: &str) -> Result<PathBuf, String> {
    let real = real_root(root)?;
    let ext = match Path::new(name).extension().and_then(|s| s.to_str()) {
        Some("c") => "c",
        Some("h") => "h",
        _ => return Err("only .c or .h files are allowed".into()),
    };
    validate_file_name(name, ext)?;
    let dir = real
        .join("Core")
        .join(if ext == "c" { "Src" } else { "Inc" });
    dir_no_link(&dir)?;
    let dest = dir.join(name);
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
        .map_err(|_| "file already exists or cannot create".to_string())?;
    drop(file);
    Ok(strip_verbatim(&dest))
}

fn resolve_old(real_root: &Path, old: &Path) -> Result<PathBuf, String> {
    for component in old.components() {
        if matches!(component, Component::ParentDir) {
            return Err("invalid old path".into());
        }
    }
    let abs = if old.is_absolute() {
        old.to_path_buf()
    } else {
        real_root.join(old)
    };
    let meta = fs::symlink_metadata(&abs).map_err(|_| "missing old file".to_string())?;
    if is_reparse(&meta) || !meta.file_type().is_file() {
        return Err("old must be a regular file".into());
    }
    let file_name = abs
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "invalid old path".to_string())?;
    valid_name(file_name)?;
    let ext = abs.extension().and_then(|s| s.to_str()).unwrap_or("");
    let expected_dir = match ext {
        "c" => real_root.join("Core").join("Src"),
        "h" => real_root.join("Core").join("Inc"),
        _ => return Err("old must be a .c or .h file".into()),
    };
    let old_real = fs::canonicalize(&abs).map_err(|_| "missing old file".to_string())?;
    let parent_real = old_real
        .parent()
        .ok_or_else(|| "invalid old path".to_string())?;
    let expected_real =
        fs::canonicalize(&expected_dir).map_err(|_| "missing project directory".to_string())?;
    if parent_real != expected_real {
        return Err("old file outside project source directories".into());
    }
    Ok(old_real)
}

pub fn rename(root: &Path, old: &Path, name: &str) -> Result<PathBuf, String> {
    let real = real_root(root)?;
    let old_real = resolve_old(&real, old)?;
    let ext = old_real
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if ext != "c" && ext != "h" {
        return Err("old must be a .c or .h file".into());
    }
    validate_file_name(name, ext)?;
    let parent = old_real
        .parent()
        .ok_or_else(|| "invalid old path".to_string())?;
    let dest = parent.join(name);
    match fs::symlink_metadata(&dest) {
        Ok(_) => return Err("destination already exists".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err("cannot check destination".into()),
    }
    fs::rename(&old_real, &dest).map_err(|_| "rename failed".to_string())?;
    Ok(strip_verbatim(&dest))
}

pub fn trash(root: &Path, old: &Path) -> Result<PathBuf, String> {
    let real = real_root(root)?;
    let old_real = resolve_old(&real, old)?;
    let trash_dir = real.join(".trash");
    match fs::symlink_metadata(&trash_dir) {
        Ok(meta) => {
            if is_reparse(&meta) || !meta.file_type().is_dir() {
                return Err("invalid .trash directory".into());
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(&trash_dir).map_err(|_| "cannot create .trash".to_string())?;
        }
        Err(_) => return Err("cannot check .trash".into()),
    }

    let file_name = old_real
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "invalid old name".to_string())?;
    let mut dest: Option<PathBuf> = None;
    for i in 0..10000u32 {
        let candidate_name = if i == 0 {
            file_name.to_string()
        } else {
            format!("{}.{}", file_name, i)
        };
        let candidate = trash_dir.join(&candidate_name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                drop(file);
                dest = Some(candidate);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err("cannot reserve trash name".into()),
        }
    }
    let dest = dest.ok_or_else(|| "cannot find unique trash name".to_string())?;
    if fs::rename(&old_real, &dest).is_err() {
        let _ = fs::remove_file(&dest);
        return Err("trash move failed".into());
    }
    Ok(strip_verbatim(&dest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_names() {
        for name in [
            "新 项目",
            "电机 控制",
            "New Project",
            "main.c",
            "a_b-1.h",
            ".gitignore",
        ] {
            assert!(valid_name(name).is_ok(), "{}", name);
        }
        for name in [
            "",
            ".",
            "..",
            "CON",
            "con.txt",
            "COM1",
            "LPT9.log",
            "CON .txt",
            "a/b",
            "a\\b",
            "a:b",
            "a*",
            "a?",
            "x ",
            "x.",
            "NUL.h",
        ] {
            assert!(valid_name(name).is_err(), "{}", name);
        }
        assert!(validate_file_name("主 程序.c", "c").is_ok());
        assert!(validate_file_name("主 程序.h", "h").is_ok());
        assert!(validate_file_name("main.h", "c").is_err());
        assert!(validate_file_name(".c", "c").is_err());
        assert!(validate_file_name("CON.c", "c").is_err());
        assert!(validate_file_name("a .c", "c").is_err());
    }
}
