// Required Cargo features for windows = "0.58" (no other dependencies):
//   Win32_Foundation
//   Win32_System_Com
//   Win32_UI_Shell
//   Win32_UI_Shell_Common

use std::ffi::{c_void, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::thread;

use windows::core::{PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, IShellItem, SIGDN_FILESYSPATH, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
    FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SHCreateItemFromParsingName,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;

const CANCEL_HRESULT: i32 = 0x800704C7u32 as i32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Project,
    Keil,
    Source,
    Any,
}

pub fn pick(kind: Kind, start: &Path) -> Result<Option<PathBuf>, String> {
    let start = normalize_start(start);

    let handle = thread::Builder::new()
        .name("file-picker-sta".to_string())
        .spawn(move || pick_on_sta(kind, start))
        .map_err(|e| format!("无法创建选择对话框线程: {e}"))?;

    handle
        .join()
        .map_err(|_| "选择对话框线程异常终止".to_string())?
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn add_filter(names: &mut Vec<Vec<u16>>, specs: &mut Vec<Vec<u16>>, name: &str, spec: &str) {
    names.push(wide(name));
    specs.push(wide(spec));
}

fn normalize_start(start: &Path) -> Option<PathBuf> {
    if start.as_os_str().is_empty() {
        return None;
    }

    let mut base = if start.is_absolute() {
        start.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(start)
    };

    match std::fs::metadata(&base) {
        Ok(meta) => {
            if meta.is_file() {
                base = base.parent()?.to_path_buf();
            }
        }
        Err(_) => return None,
    }

    let base = std::fs::canonicalize(&base).unwrap_or(base);
    let w: Vec<u16> = base.as_os_str().encode_wide().collect();

    if w.len() >= 4
        && w[0] == b'\\' as u16
        && w[1] == b'\\' as u16
        && w[2] == b'?' as u16
        && w[3] == b'\\' as u16
    {
        if w.len() >= 8
            && w[4] == b'U' as u16
            && w[5] == b'N' as u16
            && w[6] == b'C' as u16
            && w[7] == b'\\' as u16
        {
            let mut out = vec![b'\\' as u16, b'\\' as u16];
            out.extend_from_slice(&w[8..]);
            return Some(PathBuf::from(OsString::from_wide(&out)));
        }

        if w.len() >= 6 && w[5] == b':' as u16 {
            return Some(PathBuf::from(OsString::from_wide(&w[4..])));
        }
    }

    Some(base)
}

struct ComGuard;

impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

fn pick_on_sta(kind: Kind, start: Option<PathBuf>) -> Result<Option<PathBuf>, String> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()
            .map_err(|e| format!("COM 初始化失败: {e}"))?;
        let _com_guard = ComGuard;

        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("创建文件对话框失败: {e}"))?;

        let options = if kind == Kind::Folder {
            FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR | FOS_PICKFOLDERS
        } else {
            FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR | FOS_FILEMUSTEXIST
        };
        dialog
            .SetOptions(options)
            .map_err(|e| format!("设置对话框选项失败: {e}"))?;

        let title_text = match kind {
            Kind::Folder => "选择文件夹",
            Kind::Project => "选择 STM32/Keil 工程",
            Kind::Keil => "选择 Keil 工程",
            Kind::Source => "选择源文件",
            Kind::Any => "选择文件",
        };
        let title_wide = wide(title_text);
        dialog
            .SetTitle(PCWSTR(title_wide.as_ptr()))
            .map_err(|e| format!("设置对话框标题失败: {e}"))?;

        let mut filter_names: Vec<Vec<u16>> = Vec::new();
        let mut filter_specs: Vec<Vec<u16>> = Vec::new();


        if kind != Kind::Folder {
            match kind {
                Kind::Project => add_filter(
                    &mut filter_names,
                    &mut filter_specs,
                    "工程 (*.uvprojx; *.uvproj; stm32.project; pc13.project)",
                    "*.uvprojx;*.uvproj;stm32.project;pc13.project",
                ),
                Kind::Keil => add_filter(
                    &mut filter_names,
                    &mut filter_specs,
                    "Keil 工程文件 (*.uvprojx; *.uvproj)",
                    "*.uvprojx;*.uvproj",
                ),
                Kind::Source => add_filter(
                    &mut filter_names,
                    &mut filter_specs,
                    "C 源文件 (*.c)",
                    "*.c",
                ),
                Kind::Any => add_filter(
                    &mut filter_names,
                    &mut filter_specs,
                    "所有文件 (*.*)",
                    "*.*",
                ),
                Kind::Folder => {}
            }

            if kind != Kind::Any {
                add_filter(&mut filter_names, &mut filter_specs, "所有文件 (*.*)", "*.*");
            }

            let filters:Vec<_> = filter_names
                .iter()
                .zip(filter_specs.iter())
                .map(|(name, spec)| COMDLG_FILTERSPEC {
                    pszName: PCWSTR(name.as_ptr()),
                    pszSpec: PCWSTR(spec.as_ptr()),
                })
                .collect();

            dialog
                .SetFileTypes(&filters)
                .map_err(|e| format!("设置文件类型过滤器失败: {e}"))?;
        }

        if let Some(dir) = start {
            let name: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
            if let Ok(item) = SHCreateItemFromParsingName::<_,_,IShellItem>(PCWSTR(name.as_ptr()), None) {
                let _ = dialog.SetFolder(&item);
            }
        }
        match dialog.Show(windows::Win32::Foundation::HWND::default()) {
            Ok(()) => {}
            Err(e) if e.code().0 == CANCEL_HRESULT => return Ok(None),
            Err(e) => return Err(format!("打开文件对话框失败: {e}")),
        }

        let result_item = dialog
            .GetResult()
            .map_err(|e| format!("获取选择结果失败: {e}"))?;

        let display_name = result_item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(|e| format!("获取所选路径失败: {e}"))?;

        let ptr = display_name.0;
        if ptr.is_null() {
            return Err("获取所选路径失败: 返回了空指针".to_string());
        }

        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }

        let slice = std::slice::from_raw_parts(ptr as *const u16, len);
        let os = OsString::from_wide(slice);
        CoTaskMemFree(Some(ptr as *const c_void));

        let path = PathBuf::from(os);
        if path.as_os_str().is_empty() {
            return Ok(None);
        }
        Ok(Some(path))
    }
}

pub fn relative(root:&Path,p:&Path)->Result<String,String>{
 let root=root.canonicalize().map_err(|e|e.to_string())?;
 let p=p.canonicalize().map_err(|e|e.to_string())?;
 let rel=p.strip_prefix(&root).map_err(|_|"请选择当前工程内的文件或目录")?.to_string_lossy().replace('\\',"/");
 if rel.is_empty() || rel.contains(';'){return Err("请选择工程内的子目录或文件，路径不能包含分号".into())}
 Ok(rel)
}
pub fn folder_button(ui:&mut eframe::egui::Ui,root:&Path,value:&mut String,error:&mut String){
 if ui.button("浏览…").clicked(){
    match pick(Kind::Folder,root).and_then(|p|p.map(|p|relative(root,&p)).transpose()){
        Ok(Some(path))=>{
            if !value.split(';').any(|v|v.trim().eq_ignore_ascii_case(&path)){
                if !value.is_empty()&&!value.ends_with(';'){value.push(';')}
                value.push_str(&path);
            }
            error.clear();
        }
        Err(e)=>*error=e,
        _=>{}
    }
 }
}
