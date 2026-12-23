use std::collections::BTreeSet;
const KEYWORDS: &[&str] = &[
    "auto","break","case","char","const","continue","default","do","double",
    "else","enum","extern","float","for","goto","if","inline","int","long",
    "register","restrict","return","short","signed","sizeof","static","struct","switch","typedef",
    "union","unsigned","void","volatile","while","_Alignas","_Alignof","_Atomic",
    "_Bool","_Complex","_Generic","_Imaginary","_Noreturn","_Static_assert","_Thread_local",
];
fn start(c: char) -> bool { c.is_ascii_alphabetic() || c == '_' }
fn cont(c: char) -> bool { start(c) || c.is_ascii_digit() }

pub fn token(text: &str, pos: usize) -> (usize, usize, String) {
    let c: Vec<char> = text.chars().collect();
    let p = pos.min(c.len());
    let a = if p < c.len() && cont(c[p]) { p } else if p > 0 && cont(c[p - 1]) { p - 1 } else { return (p, p, String::new()); };
    let (mut l, mut r) = (a, a + 1);
    while l > 0 && cont(c[l - 1]) { l -= 1; }
    while r < c.len() && cont(c[r]) { r += 1; }
    if start(c[l]) { (l, r, c[l..r].iter().collect()) } else { (p, p, String::new()) }
}

pub fn each(text: &str, mut visit: impl FnMut(&str, usize, usize)) {
    let c: Vec<char> = text.chars().collect();
    let (mut i, mut ln, mut col, n) = (0usize, 1usize, 1usize, c.len());
    while i < n {
        if c[i] == '/' && i + 1 < n && c[i + 1] == '/' {
            i += 2; col += 2;
            while i < n && c[i] != '\n' { i += 1; col += 1; }
        } else if c[i] == '/' && i + 1 < n && c[i + 1] == '*' {
            i += 2; col += 2;
            while i < n {
                if c[i] == '*' && i + 1 < n && c[i + 1] == '/' { i += 2; col += 2; break; }
                if c[i] == '\n' { ln += 1; col = 1; } else { col += 1; }
                i += 1;
            }
        } else if c[i] == '"' || c[i] == '\'' {
            let q = c[i]; i += 1; col += 1;
            while i < n {
                if c[i] == '\\' {
                    i += 1; col += 1;
                    if i < n { if c[i] == '\n' { ln += 1; col = 1; } else { col += 1; } i += 1; }
                } else if c[i] == q { i += 1; col += 1; break; }
                else if c[i] == '\n' { ln += 1; col = 1; i += 1; } else { i += 1; col += 1; }
            }
        } else if start(c[i]) {
            let (l0, c0, s) = (ln, col, i);
            while i < n && cont(c[i]) { i += 1; col += 1; }
            let w: String = c[s..i].iter().collect();
            visit(&w, l0, c0);
        } else if c[i].is_ascii_digit() {
            i += 1; col += 1;
            while i < n {
                let d = c[i];
                if d.is_ascii_alphanumeric() || d == '_' || d == '.' { i += 1; col += 1; }
                else if (d == '+' || d == '-') && matches!(c[i - 1], 'e' | 'E' | 'p' | 'P') { i += 1; col += 1; }
                else { break; }
            }
        } else {
            if c[i] == '\n' { ln += 1; col = 1; } else { col += 1; }
            i += 1;
        }
    }
}

pub fn completions(prefix: &str, local: &str, others: &[String]) -> Vec<String> {
    let mut a = BTreeSet::new();
    each(local, |s, _, _| if s.starts_with(prefix) { a.insert(s.to_string()); });
    let mut b = BTreeSet::new();
    for src in others { each(src, |s, _, _| if s.starts_with(prefix) { b.insert(s.to_string()); }); }
    let mut k = BTreeSet::new();
    for &w in KEYWORDS { if w.starts_with(prefix) { k.insert(w.to_string()); } }
    let mut out = Vec::new();
    for set in [&a, &b, &k] { for w in set { if !out.contains(w) { out.push(w.to_string()); } if out.len() == 80 { return out; } } }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn token_chinese() {
        assert_eq!(token("变量abc值", 3), (2, 5, "abc".into()));
        assert_eq!(token("变量abc值", 5), (2, 5, "abc".into()));
        assert_eq!(token("变量abc值", 1), (1, 1, String::new()));
        assert_eq!(token("x1", 2), (0, 2, "x1".into()));
    }
    #[test] fn skip_and_column() {
        let src = "中 abc // no1\n/* no2 */ \"x\\\"no3\" 'y' 0xFF 12abc\nok";
        let mut got = Vec::new();
        each(src, |w, l, c| got.push((w.to_string(), l, c)));
        assert_eq!(got, vec![("abc".into(), 1, 3), ("ok".into(), 3, 1)]);
    }
    #[test] fn completion_ranking() {
        let local = "ret ret_local";
        let others = vec!["ret ret_other".to_string(), "ret".to_string()];
        assert_eq!(completions("ret", local, &others), vec!["ret", "ret_local", "ret_other", "return"]);
    }
}
