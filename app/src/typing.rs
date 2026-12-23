use crate::highlight::in_code;

pub fn edit(text: &str, start: usize, end: usize, key: char) -> Option<(String, usize, usize)> {
    if start > end { return None; }
    if !"()[]{}\"'\n\u{8}".contains(key) { return None; }
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    if end > n { return None; }
    let bs = byte_idx(text, start)?;
    let be = byte_idx(text, end)?;

    if key == '\n' {
        let prev = if start > 0 { Some(chars[start - 1]) } else { None };
        let next = if end < n { Some(chars[end]) } else { None };
        let mut line_start = start;
        while line_start > 0 && chars[line_start - 1] != '\n' { line_start -= 1; }
        let mut i = line_start;
        while i < start && (chars[i] == ' ' || chars[i] == '\t') { i += 1; }
        let indent: String = chars[line_start..i].iter().collect();
        let inner = if prev == Some('{') { format!("{}    ", indent) } else { indent.clone() };
        let insert = if prev == Some('{') && next == Some('}') {
            format!("\n{}\n{}", inner, indent)
        } else {
            format!("\n{}", inner)
        };
        let cursor = start + 1 + inner.chars().count();
        let new = format!("{}{}{}", &text[..bs], insert, &text[be..]);
        return Some((new, cursor, cursor));
    }

    if key == '\u{8}' {
        if start != end || start == 0 || start >= n { return None; }
        let a = chars[start - 1];
        let b = chars[start];
        let paired = matches!((a, b), ('(', ')') | ('[', ']') | ('{', '}') | ('\'', '\'') | ('"', '"'));
        if !paired { return None; }
        let b0 = byte_idx(text, start - 1)?;
        let b1 = byte_idx(text, start + 1)?;
        return Some((format!("{}{}", &text[..b0], &text[b1..]), start - 1, start - 1));
    }

    let opener = matches!(key, '(' | '[' | '{');
    let quote = key == '"' || key == '\'';
    let closer = matches!(key, ')' | ']' | '}');
    if !opener && !quote && !closer { return None; }

    if start != end {
        if !(opener || quote) { return None; }
        if !in_code(&text[..bs]) { return None; }
        let close = if quote { key } else { matching(key).unwrap() };
        let new = format!("{}{}{}{}{}", &text[..bs], key, &text[bs..be], close, &text[be..]);
        return Some((new, start + 1, end + 1));
    }

    let next = chars.get(start).copied();
    if next == Some(key) && (closer || quote) {
        return Some((text.to_string(), start + 1, start + 1));
    }

    if opener || quote {
        if !in_code(&text[..bs]) { return None; }
        if !next_ok(next) { return None; }
        let close = if quote { key } else { matching(key).unwrap() };
        let new = format!("{}{}{}{}", &text[..bs], key, close, &text[bs..]);
        return Some((new, start + 1, start + 1));
    }

    None
}

fn matching(c: char) -> Option<char> {
    match c { '(' => Some(')'), '[' => Some(']'), '{' => Some('}'), _ => None }
}

fn next_ok(c: Option<char>) -> bool {
    match c {
        None => true,
        Some(c) => c.is_whitespace() || ")]},;:.".contains(c),
    }
}

fn byte_idx(s: &str, ci: usize) -> Option<usize> {
    let mut k = 0;
    for (b, _) in s.char_indices() {
        if k == ci { return Some(b); }
        k += 1;
    }
    if k == ci { Some(s.len()) } else { None }
}

#[cfg(test)]
mod tests {
    use super::edit;

    #[test]
    fn chinese_selection_and_pairs() {
        assert_eq!(edit("中文", 0, 2, '('), Some(("(中文)".into(),1,3)));
        assert_eq!(edit("中文()",3,3,')'),Some(("中文()".into(),4,4)));
        assert_eq!(edit("中[]",2,2,'\u{8}'),Some(("中".into(),1,1)));
        assert_eq!(edit("// 中",4,4,'('),None);
        assert_eq!(edit("/* 中文",5,5,'{'),None);
    }

    #[test]
    fn indentation_and_line_break() {
        assert_eq!(edit("    {}",5,5,'\n'),Some(("    {\n        \n    }".into(),14,14)));
        assert_eq!(edit("\t中文",3,3,'\n'),Some(("\t中文\n\t".into(),5,5)));
    }
}
