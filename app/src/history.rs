use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::atomic::{AtomicU64, Ordering};

const HISTORY_FILE: &str = ".recent-projects";
const MAX_ENTRIES: usize = 8;
const REL_PREFIX: &str = "@rel:";

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn list() -> Vec<PathBuf> {
    let base = match crate::portable::base() {
        Ok(path) => path,
        Err(_) => return Vec::new(),
    };
    let base = match normalize_absolute(&base) {
        Ok(path) => path,
        Err(_) => return Vec::new(),
    };
    load_entries(&base).unwrap_or_default()
}

pub fn remember(p: &Path) -> Result<(), String> {
    if !p.is_absolute() {
        return Err("recent project path is not absolute".to_string());
    }
    if !p.is_dir() {
        return Err("recent project path is not a directory".to_string());
    }

    let base = crate::portable::base()?;
    let base = normalize_absolute(&base)
        .map_err(|error| format!("invalid application base directory: {error}"))?;
    let path = normalize_absolute(p)
        .map_err(|error| format!("invalid recent project path: {error}"))?;

    let mut entries = load_entries(&base)?;
    add_recent(&mut entries, path);
    save_entries(&base, &entries)
}

pub fn clear() -> Result<(), String> {
    let base = crate::portable::base()?;
    let path = base.join(HISTORY_FILE);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("failed to clear project history: {error}")),
    }
}

fn load_entries(base: &Path) -> Result<Vec<PathBuf>, String> {
    let path = base.join(HISTORY_FILE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("failed to read project history: {error}")),
    };
    let content = String::from_utf8(bytes)
        .map_err(|_| "project history file is not valid UTF-8".to_string())?;
    Ok(parse_entries(base, &content))
}

fn save_entries(base: &Path, entries: &[PathBuf]) -> Result<(), String> {
    fs::create_dir_all(base)
        .map_err(|error| format!("failed to create history directory: {error}"))?;

    let mut content = String::new();
    for entry in entries {
        content.push_str(&encode_entry(base, entry)?);
        content.push('\n');
    }

    let target = base.join(HISTORY_FILE);
    let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = base.join(format!(
        ".recent-projects.tmp-{}-{}",
        std::process::id(),
        sequence
    ));

    let mut file = File::create_new(&temp)
        .map_err(|error| format!("failed to create temporary history file: {error}"))?;
    let write_result = (|| -> Result<(), String> {
        file.write_all(content.as_bytes())
            .map_err(|error| format!("failed to write temporary history file: {error}"))?;
        file.sync_all()
            .map_err(|error| format!("failed to sync temporary history file: {error}"))?;
        Ok(())
    })();

    drop(file);
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }

    if let Err(error) = fs::rename(&temp, &target) {
        let _ = fs::remove_file(&temp);
        return Err(format!("failed to replace history file: {error}"));
    }

    Ok(())
}

fn add_recent(entries: &mut Vec<PathBuf>, path: PathBuf) {
    entries.retain(|entry| !same_path(entry, &path));
    entries.insert(0, path);
    entries.truncate(MAX_ENTRIES);
}

fn parse_entries(base: &Path, content: &str) -> Vec<PathBuf> {
    let mut entries:Vec<PathBuf> = Vec::new();
    for line in content.lines() {
        if line.is_empty() {
            continue;
        }
        let Some(path) = decode_entry(base, line) else {
            continue;
        };
        if entries.iter().any(|entry| same_path(entry, &path)) {
            continue;
        }
        entries.push(path);
        if entries.len() >= MAX_ENTRIES {
            break;
        }
    }
    entries
}

fn encode_entry(base: &Path, path: &Path) -> Result<String, String> {
    let path = normalize_absolute(path)?;

    if let Some(relative) = relative_to_base(base, &path) {
        let mut line = String::from(REL_PREFIX);
        let mut first = true;

        for component in relative.components() {
            match component {
                Component::Normal(part) => {
                    let text = part
                        .to_str()
                        .ok_or_else(|| "project path is not valid UTF-8".to_string())?;

                    if text.is_empty()
                        || text == "."
                        || text == ".."
                        || text.contains('\n')
                        || text.contains('\r')
                        || text.contains(':')
                        || text.contains('\\')
                        || text.contains('/')
                    {
                        return Err(
                            "project path component cannot be stored safely".to_string()
                        );
                    }

                    if !first {
                        line.push('\\');
                    }
                    line.push_str(text);
                    first = false;
                }
                _ => {
                    return Err(
                        "project path contains an unsafe relative component".to_string()
                    );
                }
            }
        }

        Ok(line)
    } else {
        let text = path
            .to_str()
            .ok_or_else(|| "project path is not valid UTF-8".to_string())?;
        if text.contains('\n') || text.contains('\r') {
            return Err("project path cannot be stored safely".to_string());
        }
        Ok(text.to_string())
    }
}

fn decode_entry(base: &Path, line: &str) -> Option<PathBuf> {
    if line.is_empty() {
        return None;
    }

    if let Some(rest) = line.strip_prefix(REL_PREFIX) {
        let relative = parse_safe_relative(rest)?;
        let joined = if relative.as_os_str().is_empty() {
            base.to_path_buf()
        } else {
            base.join(relative)
        };
        return normalize_absolute(&joined).ok();
    }

    let path = Path::new(line);
    if !path.is_absolute() {
        return None;
    }
    normalize_absolute(path).ok()
}

fn parse_safe_relative(rest: &str) -> Option<PathBuf> {
    if rest.is_empty() {
        return Some(PathBuf::new());
    }

    let mut relative = PathBuf::new();

    for component in Path::new(rest).components() {
        match component {
            Component::Normal(part) => {
                let text = part.to_str()?;
                if text.is_empty()
                    || text == "."
                    || text == ".."
                    || text.contains(':')
                    || text.contains('\\')
                    || text.contains('/')
                {
                    return None;
                }
                relative.push(part);
            }
            Component::CurDir
            | Component::ParentDir
            | Component::RootDir
            | Component::Prefix(_) => return None,
        }
    }

    if relative.as_os_str().is_empty() {
        return None;
    }

    Some(relative)
}

fn relative_to_base(base: &Path, path: &Path) -> Option<PathBuf> {
    let base = normalize_absolute(base).ok()?;
    let path = normalize_absolute(path).ok()?;

    let base_keys = component_keys(&base);
    let path_keys = component_keys(&path);

    if base_keys.len() > path_keys.len() {
        return None;
    }

    if base_keys
        .iter()
        .zip(path_keys.iter())
        .any(|(left, right)| left != right)
    {
        return None;
    }

    let mut relative = PathBuf::new();
    for component in path.components().skip(base_keys.len()) {
        match component {
            Component::Normal(part) => relative.push(part),
            _ => return None,
        }
    }

    Some(relative)
}

fn same_path(left: &Path, right: &Path) -> bool {
    match (normalize_absolute(left), normalize_absolute(right)) {
        (Ok(left), Ok(right)) => component_keys(&left) == component_keys(&right),
        _ => false,
    }
}

fn component_keys(path: &Path) -> Vec<String> {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

fn normalize_absolute(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("path is not absolute".to_string());
    }

    let mut prefix = None;
    let mut has_root = false;
    let mut parts: Vec<OsString> = Vec::new();

    for component in path.components() {
        match component {
            Component::Prefix(value) => {
                if prefix.is_some() {
                    return Err("path has multiple prefixes".to_string());
                }
                prefix = Some(prefix_without_verbatim(value.kind(), value.as_os_str()));
            }
            Component::RootDir => has_root = true,
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop();
            }
            Component::Normal(part) => parts.push(part.to_os_string()),
        }
    }

    let prefix = prefix.ok_or_else(|| "path has no prefix".to_string())?;
    if !has_root {
        return Err("path has no root".to_string());
    }

    let mut normalized = PathBuf::new();
    normalized.push(prefix);
    normalized.push("\\");
    for part in parts {
        normalized.push(part);
    }

    Ok(normalized)
}

fn prefix_without_verbatim(prefix: Prefix<'_>, raw:&std::ffi::OsStr) -> OsString {
    match prefix {
        Prefix::VerbatimDisk(drive) => OsString::from(format!("{}:", drive as char)),
        Prefix::VerbatimUNC(server, share) => {
            let mut value = OsString::from("\\\\");
            value.push(server);
            value.push("\\");
            value.push(share);
            value
        }
        _ => raw.to_os_string(),
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn normalizes_verbatim_and_parent_segments() {
        assert_eq!(
            normalize_absolute(Path::new(r"\\?\C:\Apps\Demo\..\Tool\.\bin")).unwrap(),
            PathBuf::from(r"C:\Apps\Tool\bin")
        );
    }

    #[test]
    fn normalizes_verbatim_unc() {
        assert_eq!(
            normalize_absolute(Path::new(r"\\?\UNC\Server\Share\Dir")).unwrap(),
            PathBuf::from(r"\\Server\Share\Dir")
        );
    }

    #[test]
    fn dedups_case_insensitively_and_verbatim() {
        assert!(same_path(
            Path::new(r"C:\Work\Project"),
            Path::new(r"\\?\c:\work\PROJECT")
        ));
        assert!(same_path(
            Path::new(r"\\?\UNC\Server\Share\Dir"),
            Path::new(r"\\server\share\dir")
        ));
        assert!(!same_path(
            Path::new(r"C:\Work\A"),
            Path::new(r"C:\Work\B")
        ));
    }

    #[test]
    fn relative_and_absolute_encoding_round_trips() {
        let base = Path::new(r"C:\Portable\App");
        let inside = Path::new(r"c:\portable\app\Projects\Demo");

        assert_eq!(
            relative_to_base(base, inside).unwrap(),
            PathBuf::from(r"Projects\Demo")
        );
        assert_eq!(
            encode_entry(base, inside).unwrap(),
            r"@rel:Projects\Demo"
        );
        assert_eq!(
            decode_entry(base, r"@rel:Projects\Demo").unwrap(),
            base.join(r"Projects\Demo")
        );

        let base_line = encode_entry(base, base).unwrap();
        assert_eq!(base_line, "@rel:");
        assert_eq!(
            decode_entry(base, &base_line).unwrap(),
            PathBuf::from(r"C:\Portable\App")
        );

        let outside = Path::new(r"D:\Other");
        assert_eq!(encode_entry(base, outside).unwrap(), r"D:\Other");
        assert!(relative_to_base(base, outside).is_none());
    }

    #[test]
    fn rejects_relative_traversal_and_absolute_escape() {
        let base = Path::new(r"C:\Portable\App");

        assert!(decode_entry(base, r"@rel:..\Outside").is_none());
        assert!(decode_entry(base, r"@rel:a\..\..\Outside").is_none());
        assert!(decode_entry(base, r"@rel:a/../../Outside").is_none());
        assert!(decode_entry(base, r"@rel:\Windows").is_none());
        assert!(decode_entry(base, r"@rel:C:\Windows").is_none());
        assert!(decode_entry(base, r"@rel:\\server\share").is_none());
        assert!(decode_entry(base, r"@rel:.").is_none());
        assert!(decode_entry(base, r"@rel:a\..\b").is_none());
    }

    #[test]
    fn parse_preserves_missing_entries_without_touching_disk() {
        let base = Path::new(r"C:\Portable\App");
        let content = concat!(
            "C:\\Does\\Not\\Exist\n",
            "@rel:MissingFolder\n",
            "D:\\Also\\Missing\n"
        );

        let entries = parse_entries(base, content);

        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0], PathBuf::from(r"C:\Does\Not\Exist"));
        assert_eq!(
            entries[1],
            PathBuf::from(r"C:\Portable\App\MissingFolder")
        );
        assert_eq!(entries[2], PathBuf::from(r"D:\Also\Missing"));
    }

    #[test]
    fn add_recent_dedups_and_caps_at_eight() {
        let mut entries: Vec<PathBuf> = Vec::new();

        for index in 0..10 {
            add_recent(
                &mut entries,
                PathBuf::from(format!(r"C:\Work\{index}")),
            );
        }

        assert_eq!(entries.len(), 8);
        assert_eq!(entries[0], PathBuf::from(r"C:\Work\9"));
        assert_eq!(entries[7], PathBuf::from(r"C:\Work\2"));

        let duplicate = normalize_absolute(Path::new(r"\\?\c:\work\5")).unwrap();
        add_recent(&mut entries, duplicate);

        assert_eq!(entries.len(), 8);
        assert!(same_path(&entries[0], Path::new(r"C:\Work\5")));
        assert_eq!(
            entries
                .iter()
                .filter(|entry| same_path(entry, Path::new(r"C:\Work\5")))
                .count(),
            1
        );
    }
}
