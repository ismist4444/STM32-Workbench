//! 断点/监视项校验与 MI 断点描述（仅标准库）。

pub fn breakpoint(s: &str) -> Result<String, String> {
    if let Some((p, l)) = s.split_once(':') {
        if !is_path(p) { return Err("非法相对路径".into()); }
        if l.parse::<u32>().is_err() || l.is_empty() || !l.bytes().all(|b| b.is_ascii_digit()) || l.bytes().all(|b| b == b'0') {
            return Err("行号须为正整数".into());
        }
        return Ok(s.into());
    }
    if is_ident(s) { Ok(s.into()) } else { Err("须为C标识符或 路径:行号".into()) }
}

pub fn variable(s: &str) -> Result<String, String> {
    if s.is_empty() || is_ident(s) { Ok(s.into()) } else { Err("监视项仅支持C标识符或留空".into()) }
}

pub fn describe(b: &str) -> String {
    let g = |k: &str| crate::mi::field(b, k).unwrap_or_else(|| "?".into());
    format!("{} in {} at {}:{}", g("addr"), g("func"), g("file"), g("line"))
}

fn is_ident(s: &str) -> bool {
    let mut it = s.bytes();
    matches!(it.next(), Some(b) if b.is_ascii_alphabetic() || b == b'_')
        && it.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn is_path(p: &str) -> bool {
    !p.is_empty() && p != "." && !p.starts_with('/') && !p.ends_with('/') && !p.contains("..")
        && p.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bp() {
        assert_eq!(breakpoint("main"), Ok("main".to_string()));
        assert_eq!(breakpoint("Core/Src/main.c:15"), Ok("Core/Src/main.c:15".to_string()));
        for bad in ["", "/etc/passwd:1", "../a.c:1", "a.c:0", "a.c:x", "a.c:1:2", "-g", "a b:1", "a\\b:1", "a.c:"] {
            assert!(breakpoint(bad).is_err(), "{}", bad);
        }
    }

    #[test]
    fn var() {
        assert_eq!(variable(""), Ok(String::new()));
        assert_eq!(variable("g_cnt"), Ok("g_cnt".to_string()));
        for bad in ["1a", "a.b", "p->x", "a+1", "*p", "x[0]", "f()", "a b", "a;b", "a\"b"] {
            assert!(variable(bad).is_err(), "{}", bad);
        }
    }

    #[test]
    fn desc() {
        let l = r#"^done,bkpt={number="1",type="breakpoint",addr="0x08000100",func="main",file="Core/Src/main.c",line="15"}"#;
        assert_eq!(describe(l), "0x08000100 in main at Core/Src/main.c:15");
    }
}
