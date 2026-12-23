use std::collections::BTreeSet;

const MAX_CANDIDATES: usize = 32;

const C_KEYWORDS: &[&str] = &[
    "auto", "break", "case", "char", "const", "continue", "default", "do",
    "double", "else", "enum", "extern", "float", "for", "goto", "if",
    "inline", "int", "long", "register", "restrict", "return", "short",
    "signed", "sizeof", "static", "struct", "switch", "typedef", "union",
    "unsigned", "void", "volatile", "while", "_Alignas", "_Alignof",
    "_Atomic", "_Bool", "_Complex", "_Generic", "_Imaginary", "_Noreturn",
    "_Static_assert", "_Thread_local",
];

pub fn prefix(text: &str, caret: usize) -> Option<String> {
    let byte = char_index_to_byte(text, caret)?;

    if let Some(next) = text[byte..].chars().next() {
        if next.is_ascii_alphanumeric() || next == '_' {
            return None;
        }
    }

    let head = &text[..byte];
    let mut last: Option<(usize, usize)> = None;
    scan_identifiers(head, |start, end| {
        last = Some((start, end));
    });

    let (start, end) = last?;
    if end != head.len() || end - start < 2 {
        return None;
    }

    let ident = &head[start..end];
    if let Some(next) = text[byte..].chars().next() {
        if (next == '"' || next == '\'') && is_literal_prefix(ident.as_bytes()) {
            return None;
        }
    }

    Some(ident.to_string())
}

pub fn candidates(prefix: &str, sources: &[String]) -> Vec<String> {
    let mut set = BTreeSet::new();

    for kw in C_KEYWORDS {
        if kw.starts_with(prefix) {
            set.insert((*kw).to_string());
        }
    }

    for src in sources {
        scan_identifiers(src, |start, end| {
            let ident = &src[start..end];
            if ident.starts_with(prefix) {
                set.insert(ident.to_string());
            }
        });
    }

    set.into_iter().take(MAX_CANDIDATES).collect()
}

fn char_index_to_byte(text: &str, caret: usize) -> Option<usize> {
    let mut count = 0usize;
    for (byte, _) in text.char_indices() {
        if count == caret {
            return Some(byte);
        }
        count += 1;
    }
    if count == caret {
        Some(text.len())
    } else {
        None
    }
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_literal_prefix(bytes: &[u8]) -> bool {
    matches!(bytes, [b'L'] | [b'u'] | [b'U'] | [b'u', b'8'])
}

fn scan_identifiers<F>(src: &str, mut f: F)
where
    F: FnMut(usize, usize),
{
    let b = src.as_bytes();
    let n = b.len();
    let mut i = 0usize;

    while i < n {
        match b[i] {
            b'/' if i + 1 < n && b[i + 1] == b'/' => {
                i += 2;
                while i < n {
                    if b[i] == b'\\'
                        && i + 1 < n
                        && (b[i + 1] == b'\n' || b[i + 1] == b'\r')
                    {
                        i += 2;
                        if i < n && b[i - 1] == b'\r' && b[i] == b'\n' {
                            i += 1;
                        }
                        continue;
                    }
                    if b[i] == b'\n' || b[i] == b'\r' {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
            }
            b'/' if i + 1 < n && b[i + 1] == b'*' => {
                i += 2;
                while i < n {
                    if b[i] == b'*' && i + 1 < n && b[i + 1] == b'/' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
            }
            b'"' => {
                i += 1;
                while i < n {
                    match b[i] {
                        b'\\' => {
                            i += 1;
                            if i < n {
                                if b[i] == b'\r' && i + 1 < n && b[i + 1] == b'\n' {
                                    i += 2;
                                } else {
                                    i += 1;
                                }
                            }
                        }
                        b'"' => {
                            i += 1;
                            break;
                        }
                        _ => i += 1,
                    }
                }
            }
            b'\'' => {
                i += 1;
                while i < n {
                    match b[i] {
                        b'\\' => {
                            i += 1;
                            if i < n {
                                if b[i] == b'\r' && i + 1 < n && b[i + 1] == b'\n' {
                                    i += 2;
                                } else {
                                    i += 1;
                                }
                            }
                        }
                        b'\'' => {
                            i += 1;
                            break;
                        }
                        _ => i += 1,
                    }
                }
            }
            c if is_ident_start(c) => {
                let start = i;
                i += 1;
                while i < n && is_ident_continue(b[i]) {
                    i += 1;
                }
                let literal_prefix = i < n
                    && (b[i] == b'"' || b[i] == b'\'')
                    && is_literal_prefix(&b[start..i]);
                if !literal_prefix {
                    f(start, i);
                }
            }
            c if c.is_ascii_digit() => {
                i = scan_number(b, i);
            }
            b'.' if i + 1 < n && b[i + 1].is_ascii_digit() => {
                i = scan_number(b, i);
            }
            _ => i += 1,
        }
    }
}

fn scan_number(b: &[u8], mut i: usize) -> usize {
    let n = b.len();
    if i < n && b[i] == b'.' {
        i += 1;
    }

    while i < n {
        let c = b[i];
        if c.is_ascii_alphanumeric() || c == b'_' || c == b'.' {
            i += 1;
        } else if (c == b'+' || c == b'-')
            && i > 0
            && matches!(b[i - 1], b'e' | b'E' | b'p' | b'P')
        {
            i += 1;
        } else {
            break;
        }
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_basic_identifiers() {
        assert_eq!(prefix("int value", 9), Some("value".to_string()));
        assert_eq!(prefix("int value", 8), None);
        assert_eq!(prefix("int a", 5), None);
        assert_eq!(prefix("_x", 2), Some("_x".to_string()));
        assert_eq!(prefix("abc123", 6), Some("abc123".to_string()));
        assert_eq!(prefix("abc_123", 7), Some("abc_123".to_string()));
        assert_eq!(prefix("obj.foo", 7), Some("foo".to_string()));
    }

    #[test]
    fn prefix_rejects_numbers() {
        assert_eq!(prefix("1234", 4), None);
        assert_eq!(prefix("0xFFu", 5), None);
        assert_eq!(prefix("1.0foo", 6), None);
        assert_eq!(prefix("1abc", 4), None);
        assert_eq!(prefix("123 abc", 7), Some("abc".to_string()));
    }

    #[test]
    fn prefix_skips_strings_chars_and_comments() {
        assert_eq!(prefix("\"foo", 4), None);
        assert_eq!(prefix("\"foo\" bar", 9), Some("bar".to_string()));
        let escaped = "\"a\\\"b\" foo";
        assert_eq!(
            prefix(escaped, escaped.chars().count()),
            Some("foo".to_string())
        );
        assert_eq!(prefix("'\\'' foo", 8), Some("foo".to_string()));
        assert_eq!(prefix("/* foo", 6), None);
        assert_eq!(prefix("/* foo */ bar", 13), Some("bar".to_string()));
        assert_eq!(prefix("// foo", 6), None);
        assert_eq!(prefix("// foo\nbar", 10), Some("bar".to_string()));
    }

    #[test]
    fn prefix_handles_utf8_and_line_continuation() {
        let s = "/* é */ foo";
        assert_eq!(prefix(s, s.chars().count()), Some("foo".to_string()));
        assert_eq!(prefix("foo", 4), None);

        let s2 = "// c\\\nfoo\nbar";
        assert_eq!(prefix(s2, s2.chars().count()), Some("bar".to_string()));
    }

    #[test]
    fn candidates_sorted_dedup_and_keywords() {
        let sources = vec![
            "int main(void) { int count = 0; count++; return count; }".to_string(),
            "// count hidden\nconst char *s = \"count hidden\";".to_string(),
        ];

        assert_eq!(candidates("cou", &sources), vec!["count".to_string()]);
        assert_eq!(candidates("ret", &sources), vec!["return".to_string()]);
        assert_eq!(candidates("wh", &[]), vec!["while".to_string()]);
        assert_eq!(candidates("hid", &sources), Vec::<String>::new());
    }

    #[test]
    fn candidates_sorts_and_dedups() {
        let sources = vec!["foobar foo foo_bar foo".to_string()];
        assert_eq!(
            candidates("foo", &sources),
            vec![
                "foo".to_string(),
                "foo_bar".to_string(),
                "foobar".to_string()
            ]
        );
    }

    #[test]
    fn candidates_keyword_prefix() {
        assert_eq!(
            candidates("_A", &[]),
            vec![
                "_Alignas".to_string(),
                "_Alignof".to_string(),
                "_Atomic".to_string()
            ]
        );
    }

    #[test]
    fn candidates_limits_to_32() {
        let mut src = String::new();
        for i in 0..40 {
            src.push_str(&format!("int x{:02}; ", i));
        }
        let got = candidates("x", &[src]);
        assert_eq!(got.len(), 32);
        assert_eq!(got.first().map(String::as_str), Some("x00"));
        assert_eq!(got.last().map(String::as_str), Some("x31"));
    }

    #[test]
    fn candidates_ignores_numbers_strings_comments_and_escapes() {
        let sources = vec![
            "int a = 0xFFab; int abc = 1;".to_string(),
            "const char *s = \"\\\"hidden\"; int visible;".to_string(),
            "/* é */ int visible2; // hidden2".to_string(),
        ];

        assert_eq!(candidates("xFF", &sources), Vec::<String>::new());
        assert_eq!(candidates("abc", &sources), vec!["abc".to_string()]);
        assert_eq!(candidates("hid", &sources), Vec::<String>::new());
        assert_eq!(candidates("vis", &sources), vec!["visible".to_string(), "visible2".to_string()]);
    }
}

#[derive(Default)]
pub struct Index {
    data:BTreeSet<String>,
    headers:crate::members::Catalog,
    pending:Option<std::sync::mpsc::Receiver<(BTreeSet<String>,crate::members::Catalog)>>,
    started:bool,
}
impl Index {
    pub fn poll(&mut self,root:&std::path::Path,ctx:&eframe::egui::Context){
        if !self.started{
            self.started=true;
            let root=root.to_owned();
            let (tx,rx)=std::sync::mpsc::channel();
            self.pending=Some(rx);
            let ctx=ctx.clone();
            std::thread::spawn(move||{
                let mut data=BTreeSet::new();
                let mut headers=crate::members::Catalog::default();
                let mut bytes=0;
                crate::search::visit(&root,&[],|path,body|{
                    if path.extension().is_some_and(|e|e.eq_ignore_ascii_case("h")) && body.contains("struct") && bytes+body.len()<=4_194_304 {
                        headers.add(body);bytes+=body.len();
                    }
                    scan_identifiers(body,|a,b|{if b-a<=128 && b-a>=2{data.insert(body[a..b].to_owned());}});
                    data.len()<100_000
                });
                let _=tx.send((data,headers));ctx.request_repaint();
            });
        }
        if let Some(rx)=&self.pending{
            if let Ok((data,headers))=rx.try_recv(){self.data=data;self.headers=headers;self.pending=None;}
        }
    }
    pub fn member(&self,text:&str,end:usize)->Option<(String,Vec<String>)>{
        let head=&text[..char_index_to_byte(text,end)?];
        let before=head.trim_end_matches(|c:char|c.is_ascii_alphanumeric()||c=='_').trim_end();
        if !(before.ends_with('.')||before.ends_with("->")){return None}
        let (prefix,mut items)=self.headers.lookup(head)?;
        items.truncate(32);
        Some((prefix,items))
    }
    pub fn matches(&self,p:&str,editor:&crate::editor::Editor)->Vec<String>{
        let open:Vec<_>=editor.tabs.iter().filter(|t|t.content.len()<512000 && matches!(crate::ext_of(&t.path).as_str(),"c"|"h")).map(|t|t.content.clone()).collect();
        let mut found=candidates(p,&open);
        found.retain(|w|w!=p);
        let mut extra=self.data.range(p.to_owned()..).take_while(|w|w.starts_with(p)).collect::<Vec<_>>();
        extra.sort_by_key(|w|(!w.bytes().any(|c|c.is_ascii_lowercase()),w.len()));
        for w in extra{
            if found.len()>=32{break}
            if w!=p && !found.contains(w){found.push(w.clone());}
        }
        found
    }
}
