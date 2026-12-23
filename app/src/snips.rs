pub const ITEMS: &[(&str, &str)] = &[
    ("if 条件", "if ($condition$) {\n    /* TODO */\n}"),
    ("if else 分支", "if ($condition$) {\n    /* TODO */\n} else {\n    /* else */\n}"),
    ("for 循环", "for (int $i$ = 0; $i$ < $n$; $i$++) {\n    /* TODO */\n}"),
    ("while 循环", "while ($condition$) {\n    /* TODO */\n}"),
    ("switch 分支", "switch ($value$) {\n    case 0:\n        /* TODO */\n        break;\n    default:\n        break;\n}"),
    ("static 静态函数", "static $type$ $name$($args$) {\n    /* TODO */\n}"),
    ("struct 结构体", "struct $name$ {\n    $fields$\n};"),
    ("include 头文件", "#include <$header$>"),
    ("define 宏", "#define $name$ $value$"),
];

pub fn insert(text: &str, start: usize, end: usize, tpl: &str) -> (String, usize, usize) {
    let c: Vec<char> = text.chars().collect(); let n = c.len();
    let (s, e) = if start <= end { (start.min(n), end.min(n)) } else { (end.min(n), start.min(n)) };
    let mut l=s;
    while l > 0 && c[l - 1] != '\n' { l -= 1; }
    let mut w = l; while w < n && (c[w] == ' ' || c[w] == '\t') { w += 1; }
    let ind = &c[l..w];
    let mut ins = Vec::new(); let (mut on, mut p0, mut ph) = (false, 0, None);
    let mut it = tpl.chars().peekable();
    while let Some(ch) = it.next() {
        if ch == '$' {
            if on && ph.is_none() { ph = Some((p0, ins.len())); }
            if !on { p0 = ins.len(); } on = !on;
        } else {
            ins.push(ch);
            if ch == '\n' && it.peek().is_some() { ins.extend_from_slice(ind); }
        }
    }
    let (r0, r1) = ph.unwrap_or((ins.len(), ins.len()));
    let mut out = Vec::with_capacity(n - (e - s) + ins.len());
    out.extend_from_slice(&c[..s]); out.extend_from_slice(&ins); out.extend_from_slice(&c[e..]);
    (out.into_iter().collect(), s + r0, s + r1)
}

pub fn toggle(text: &str, start: usize, end: usize) -> (String, usize, usize) {
    let c: Vec<char> = text.chars().collect(); let n = c.len();
    let (s, e) = if start <= end { (start.min(n), end.min(n)) } else { (end.min(n), start.min(n)) };
    let mut ls = vec![0];
    for i in 0..n { if c[i] == '\n' { ls.push(i + 1); } }
    let lo = |x: usize| ls.binary_search(&x).unwrap_or_else(|i| i.saturating_sub(1));
    let a = lo(s); let mut b = lo(e);
    if e > s && e > 0 && c[e - 1] == '\n' { b = b.saturating_sub(1); }
    let mut ps = Vec::new();
    for i in a..=b {
        let (mut p, en) = (ls[i], if i + 1 < ls.len() { ls[i + 1] - 1 } else { n });
        while p < en && (c[p] == ' ' || c[p] == '\t') { p += 1; }
        if p < en { ps.push((p, en)); }
    }
    if ps.is_empty() { return (text.to_string(), s, e); }
    let all = ps.iter().all(|&(p, en)| p + 1 < en && c[p] == '/' && c[p + 1] == '/');
    let mut ed = Vec::new();
    for &(p, en) in &ps {
        if all { let r = if p + 2 < en && c[p + 2] == ' ' { 3 } else { 2 }; ed.push((p, r, 0usize)); }
        else { ed.push((p, 0, 3usize)); }
    }
    let mut out = Vec::with_capacity(n + ps.len() * 3); let mut last = 0;
    for &(p, r, k) in &ed {
        out.extend_from_slice(&c[last..p]);
        if k > 0 { out.extend(['/', '/', ' ']); }
        last = p + r;
    }
    out.extend_from_slice(&c[last..]);
    let adj = |x: usize| {
        let mut sh = 0isize;
        for &(p, r, k) in &ed {
            if x <= p { break; }
            if x < p + r { return (p as isize + sh + k as isize) as usize; }
            sh += k as isize - r as isize;
        }
        (x as isize + sh) as usize
    };
    (out.into_iter().collect(), adj(s), adj(e))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn insert_chinese_indent_trailing_newline() {
        let (s, a, b) = insert("  甲乙\n", 2, 4, ITEMS[0].1);
        assert_eq!(s, "  if (condition) {\n      /* TODO */\n  }\n");
        assert_eq!(s.chars().skip(a).take(b - a).collect::<String>(), "condition");
    }
    #[test]
    fn toggle_chinese_column1_blank_reversible() {
        let (a, s, e) = toggle("甲\n乙\n", 0, 2);
        assert_eq!(a, "// 甲\n乙\n");
        let (b, s2, e2) = toggle(&a, s, e);
        assert_eq!((b.as_str(), s2, e2), ("甲\n乙\n", 0, 2));
        let (c, _, _) = toggle("  甲\n\n乙\n", 0, 7);
        assert_eq!(c, "  // 甲\n\n// 乙\n");
    }
}
