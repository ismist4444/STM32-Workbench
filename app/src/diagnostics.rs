use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
}

pub fn parse(raw: &str) -> Option<Location> {
    let s = strip_wrapper(raw);
    if s.is_empty() {
        return None;
    }
    let b = s.as_bytes();
    for i in 0..b.len() {
        if b[i] == b':' {
            if let Some(loc) = try_at(s, i) {
                return Some(loc);
            }
        }
    }
    None
}

fn try_at(s: &str, colon: usize) -> Option<Location> {
    let b = s.as_bytes();
    let mut j = colon + 1;
    if j >= b.len() || !b[j].is_ascii_digit() {
        return None;
    }

    let mut line = 0usize;
    while j < b.len() && b[j].is_ascii_digit() {
        line = line
            .checked_mul(10)?
            .checked_add((b[j] - b'0') as usize)?;
        j += 1;
    }
    if line == 0 || j >= b.len() || b[j] != b':' {
        return None;
    }
    j += 1;

    let mut column = 1usize;
    let after_line = j;
    if j < b.len() && b[j].is_ascii_digit() {
        let mut c = 0usize;
        let mut k = j;
        let mut overflow = false;
        while k < b.len() && b[k].is_ascii_digit() {
            if let Some(v) = c
                .checked_mul(10)
                .and_then(|x| x.checked_add((b[k] - b'0') as usize))
            {
                c = v;
            } else {
                overflow = true;
            }
            k += 1;
        }
        if k < b.len() && b[k] == b':' {
            if overflow || c == 0 {
                return None;
            }
            column = c;
            j = k + 1;
        } else {
            j = after_line;
        }
    }

    let suffix = &s[j..];
    if !is_diag_suffix(suffix) {
        return None;
    }

    let path = clean_path(&s[..colon])?;
    Some(Location {
        path: PathBuf::from(path),
        line,
        column,
    })
}

fn strip_wrapper(raw: &str) -> &str {
    let mut s = raw.trim();
    loop {
        if s.starts_with('[') {
            if let Some(end) = s.find(']') {
                let after = &s[end + 1..];
                let trimmed = after.trim_start();
                if trimmed.is_empty() {
                    break;
                }
                let first = after.as_bytes()[0];
                if first == b'['
                    || first.is_ascii_whitespace()
                    || starts_ci(after, "stderr:")
                {
                    s = trimmed;
                    continue;
                }
            }
        }
        break;
    }
    if starts_ci(s, "stderr:") {
        s = s[7..].trim_start();
    }
    s
}

fn clean_path(raw: &str) -> Option<&str> {
    let mut p = raw.trim();
    if p.is_empty() {
        return None;
    }

    let b = p.as_bytes();
    let mut cut = 0usize;
    for (i, &c) in b.iter().enumerate() {
        if c == b':' {
            let prev_alpha = i > 0 && b[i - 1].is_ascii_alphabetic();
            let next_sep = b
                .get(i + 1)
                .map_or(false, |&x| x == b'/' || x == b'\\');
            if !(prev_alpha && next_sep) {
                cut = i + 1;
            }
        }
    }
    if cut > 0 {
        p = p[cut..].trim();
    }
    if p.is_empty()
        || p.starts_with('(')
        || p.contains("(.text")
        || p.contains("(.data")
        || p.contains("(.bss")
    {
        return None;
    }
    Some(p)
}

fn is_diag_suffix(suffix: &str) -> bool {
    let s = suffix.trim_start();
    if s.is_empty() {
        return false;
    }

    for k in ["fatal error", "error", "warning", "note"] {
        if starts_ci(s, k) {
            let rest = &s[k.len()..];
            if rest.is_empty() {
                return true;
            }
            let c = rest.as_bytes()[0];
            if c == b':' || c.is_ascii_whitespace() {
                return true;
            }
        }
    }

    for k in [
        "undefined reference",
        "multiple definition",
        "first defined here",
        "undefined symbol",
        "relocation",
        "cannot find",
        "unrecognized",
        "discarded",
        "dangerous",
        "section ",
    ] {
        if starts_ci(s, k) {
            return true;
        }
    }
    false
}

fn starts_ci(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len() && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

pub fn resolve(root: &Path, loc: &Location) -> Option<PathBuf> {
    let raw = loc.path.to_str()?;
    let b = raw.as_bytes();
    if raw.is_empty() || raw.contains('\0') {
        return None;
    }

    let is_sep = |x: u8| x == b'/' || x == b'\\';
    if b.len() >= 2 && is_sep(b[0]) && is_sep(b[1]) {
        return None;
    }

    for seg in raw.split(|c| c == '/' || c == '\\') {
        if seg == ".." {
            return None;
        }
    }
    if loc
        .path
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return None;
    }

    let root_c = std::fs::canonicalize(root).ok()?;
    if !root_c.is_dir() {
        return None;
    }

    let candidate = if loc.path.is_absolute() {
        loc.path.clone()
    } else {
        root_c.join(&loc.path)
    };
    let candidate_c = std::fs::canonicalize(&candidate).ok()?;

    if candidate_c == root_c || !candidate_c.starts_with(&root_c) {
        return None;
    }
    if !std::fs::metadata(&candidate_c).ok()?.is_file() {
        return None;
    }
    Some(candidate_c)
}

pub fn offset(text: &str, line: usize, column: usize) -> usize {
    let mut lines: Vec<(usize, usize)> = Vec::new();
    let mut start = 0usize;
    let mut len = 0usize;
    let mut last = '\0';

    for c in text.chars() {
        if c == '\n' {
            let content_len = if last == '\r' && len > 0 {
                len - 1
            } else {
                len
            };
            lines.push((start, content_len));
            start += len + 1;
            len = 0;
            last = '\0';
        } else {
            len += 1;
            last = c;
        }
    }
    lines.push((start, len));

    let idx = if line == 0 {
        0
    } else {
        std::cmp::min(line - 1, lines.len() - 1)
    };
    let (line_start, line_len) = lines[idx];
    let col = if column == 0 {
        0
    } else {
        std::cmp::min(column - 1, line_len)
    };
    line_start + col
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loc(path: &str, line: usize, column: usize) -> Location {
        Location {
            path: PathBuf::from(path),
            line,
            column,
        }
    }

    #[test]
    fn parses_gcc_and_assembler() {
        assert_eq!(
            parse("Core/Src/main.c:35:5: error: bad"),
            Some(loc("Core/Src/main.c", 35, 5))
        );
        assert_eq!(
            parse("C:/项目 目录/源 文件.c:12: warning: careful"),
            Some(loc("C:/项目 目录/源 文件.c", 12, 1))
        );
        assert_eq!(
            parse("Core\\Src\\startup.s:45: Error: undefined symbol"),
            Some(loc("Core\\Src\\startup.s", 45, 1))
        );
        assert_eq!(
            parse("main.c:1:10: fatal error: foo.h: No such file"),
            Some(loc("main.c", 1, 10))
        );
        assert_eq!(
            parse("main.c:4: note: here"),
            Some(loc("main.c", 4, 1))
        );
    }

    #[test]
    fn parses_linker_and_wrapper() {
        assert_eq!(
            parse("foo.o:Core/Src/main.c:35: undefined reference to `f'"),
            Some(loc("Core/Src/main.c", 35, 1))
        );
        assert_eq!(
            parse("C:/tool/ld.exe: C:/dir x/main.c:22: undefined reference to `f'"),
            Some(loc("C:/dir x/main.c", 22, 1))
        );
        assert_eq!(
            parse("foo.o:C:/dir x/main.c:22:5: undefined reference to `f'"),
            Some(loc("C:/dir x/main.c", 22, 5))
        );
        assert_eq!(
            parse("[build #2 event #3] [compile] stderr: Core/Src/main.c:7:2: error: oops"),
            Some(loc("Core/Src/main.c", 7, 2))
        );
    }

    #[test]
    fn ignores_nonlocatable_and_offsets() {
        assert_eq!(
            parse("C:/tool/ld.exe: warning: cannot find entry symbol"),
            None
        );
        assert_eq!(
            parse("C:/tool/ld.exe: foo.o: in function `main':"),
            None
        );
        assert_eq!(
            parse("foo.o:(.text+0x1c): undefined reference to `f'"),
            None
        );
        assert_eq!(
            parse("C:/tool/ld.exe: C:/obj/main.o:(.text+0x1c): undefined reference"),
            None
        );
        assert_eq!(
            parse("foo.o:Core/Src/main.c:35: (.text+0x1c): undefined reference"),
            None
        );
    }

    #[test]
    fn resolve_checks() {
        use std::fs;
        use std::time::{SystemTime, UNIX_EPOCH};

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("diag_rs_{}", stamp));
        let root = base.join("root");
        let src = root.join("src");
        fs::create_dir_all(&src).unwrap();
        let inside = src.join("主 文件.c");
        let outside = base.join("outside.c");
        fs::write(&inside, "x\n").unwrap();
        fs::write(&outside, "y").unwrap();

        let expected = fs::canonicalize(&inside).unwrap();
        assert_eq!(resolve(&root, &loc("src/主 文件.c", 1, 1)), Some(expected.clone()));
        assert_eq!(
            resolve(&root, &loc(&inside.to_string_lossy(), 1, 1)),
            Some(expected)
        );
        assert_eq!(resolve(&root, &loc("../outside.c", 1, 1)), None);
        assert_eq!(resolve(&root, &loc("src/../../outside.c", 1, 1)), None);
        assert_eq!(resolve(&root, &loc("//server/share/x.c", 1, 1)), None);
        assert_eq!(resolve(&root, &loc("\\\\server\\share\\x.c", 1, 1)), None);
        assert_eq!(resolve(&root, &loc("src/missing.c", 1, 1)), None);

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let link = root.join("escape.c");
            if symlink(&outside, &link).is_ok() {
                assert_eq!(resolve(&root, &loc("escape.c", 1, 1)), None);
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::symlink_file;
            let link = root.join("escape.c");
            if symlink_file(&outside, &link).is_ok() {
                assert_eq!(resolve(&root, &loc("escape.c", 1, 1)), None);
            }
        }

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn offsets_are_char_indices_and_clamped() {
        assert_eq!(offset("abc\ndef", 1, 2), 1);
        assert_eq!(offset("abc\ndef", 2, 3), 6);
        assert_eq!(offset("abc\ndef", 1, 99), 3);
        assert_eq!(offset("abc\ndef", 99, 2), 5);
        assert_eq!(offset("abc\ndef", 99, 99), 7);
        assert_eq!(offset("abc\ndef", 0, 0), 0);
        assert_eq!(offset("你a\n好b", 2, 2), 4);
        assert_eq!(offset("ab\r\ncd", 1, 99), 2);
        assert_eq!(offset("ab\r\ncd", 2, 1), 4);
        assert_eq!(offset("a\n", 9, 9), 2);
        assert_eq!(offset("", 9, 9), 0);
    }
}
