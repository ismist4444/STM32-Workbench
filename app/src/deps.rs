fn flatten(text: &str) -> String {
    let mut s = String::with_capacity(text.len());
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' && matches!(it.peek().copied(), Some('\n') | Some('\r')) {
            if it.next() == Some('\r') && it.peek() == Some(&'\n') { it.next(); }
            s.push(' ');
        } else { s.push(c); }
    }
    s
}

pub fn parse(text: &str) -> Vec<String> {
    let s = flatten(text);
    let split = s.char_indices().find(|&(i, c)| {
        c == ':' && s[i + 1..].chars().next().map_or(true, char::is_whitespace)
    });
    let rest = match split { Some((i, _)) => &s[i + 1..], None => return Vec::new() };
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut first = true;
    let mut it = rest.chars().peekable();
    while let Some(c) = it.next() {
        if c.is_whitespace() {
            if has {
                if !first && !out.contains(&cur) { out.push(cur.clone()); }
                first = false;
                cur.clear();
                has = false;
            }
        } else if c == '\\' {
            if let Some(&n) = it.peek() {
                if n == ' ' || n == '\t' || n == '#' {
                    it.next();
                    cur.push(n);
                } else { cur.push('\\'); }
            } else { cur.push('\\'); }
            has = true;
        } else if c == '$' {
            if it.peek() == Some(&'$') { it.next(); }
            cur.push('$');
            has = true;
        } else {
            cur.push(c);
            has = true;
        }
    }
    if has && !first && !out.contains(&cur) { out.push(cur); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_make_deps() {
        let s = "unit.o: src.c \\\r\n  C:\\a\\b.h \\\r\n  dir\\ with\\ space\\#x$$y.h \\\n  非ascii/路径.h C:\\a\\b.h\r\n";
        assert_eq!(parse(s), vec!["C:\\a\\b.h", "dir with space#x$y.h", "非ascii/路径.h"]);
    }
    #[test]
    fn no_rule_and_no_panic() {
        assert!(parse("nothing").is_empty());
        assert_eq!(parse("t:"), Vec::<String>::new());
    }
}
