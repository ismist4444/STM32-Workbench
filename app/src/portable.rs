use std::path::PathBuf;
#[cfg(any(debug_assertions, test))]
use std::path::Path;

#[cfg(all(not(debug_assertions), not(test)))]
fn dev_base() -> Result<PathBuf, String> {
    Err("Missing stm32.portable next to stm32-workbench.exe".into())
}

#[cfg(any(debug_assertions, test))]
fn dev_base() -> Result<PathBuf, String> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "CARGO_MANIFEST_DIR has no parent".to_string())
}

fn portable_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.to_path_buf();
    if dir.join("stm32.portable").is_file() {
        Some(dir)
    } else {
        None
    }
}

pub fn base() -> Result<PathBuf, String> {
    match portable_root() {
        Some(dir) => Ok(dir),
        None => dev_base(),
    }
}

pub fn template_dir() -> PathBuf {
    base()
        .unwrap_or_else(|_| dev_base().unwrap_or_default())
        .join("templates")
        .join(if portable_root().is_some(){"stm32f103"}else{"pc13"})
}

pub fn startup() -> Result<PathBuf, String> {
    if let Some(arg) = std::env::args().skip(1).find(|a|a!="--check-project") {
        if !arg.is_empty() {
            return crate::projects::open(&std::path::absolute(&arg).map_err(|e| e.to_string())?);
        }
    }
    default_project()
}

fn default_project()->Result<PathBuf,String>{
    let projects = base()?.join("Projects");
    std::fs::create_dir_all(&projects)
        .map_err(|e| format!("create_dir_all {}: {e}", projects.display()))?;
    let project = projects.join("Project1");
    if project.exists() {
        crate::projects::open(&project)
    } else {
        crate::projects::create(&template_dir(), &projects, "Project1",false)
    }
}

pub fn packaged_tool(key: &str) -> Result<Option<PathBuf>, String> {
    let root = match portable_root() {
        Some(r) => r,
        None => return Ok(None),
    };
    let dir = match key {
        "gccBin" => root.join("tools").join("gcc").join("bin"),
        "openocdBin" => root.join("tools").join("openocd").join("bin"),
        _ => return Err(format!("unknown packaged tool key: {key}")),
    };
    if !dir.is_dir() {
        return Err(format!("missing packaged tool directory: {}", dir.display()));
    }
    #[cfg(windows)]
    let dir = if key == "gccBin" { plain_windows(dir) } else { dir };
    Ok(Some(dir))
}

#[cfg(windows)]
fn plain_windows(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy().into_owned();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p
    }
}

pub fn gui_startup() -> Result<PathBuf,String> {
    if std::env::args_os().nth(1).is_some(){startup()}else{restore_or_default()}
}
pub fn restore_or_default() -> Result<PathBuf,String>{
    for dir in crate::history::list(){
        if let Ok(root)=crate::projects::open(&dir){return Ok(root)}
    }
    default_project()
}
