use eframe::egui::{self, Color32, TextFormat};

use crate::appearance::current as palette;

fn fmt(font: &egui::FontId, color: Color32) -> TextFormat {
    TextFormat { font_id: font.clone(), color, ..Default::default() }
}

fn is_kw(w: &str) -> bool {
    matches!(w, "auto"|"break"|"case"|"char"|"const"|"continue"|"default"|"do"|"double"|"else"|"enum"|"extern"|"float"|"for"|"goto"|"if"|"inline"|"int"|"long"|"register"|"restrict"|"return"|"short"|"signed"|"sizeof"|"static"|"struct"|"switch"|"typedef"|"union"|"unsigned"|"void"|"volatile"|"while"|"_Alignas"|"_Alignof"|"_Atomic"|"_Bool"|"_Complex"|"_Generic"|"_Imaginary"|"_Noreturn"|"_Static_assert"|"_Thread_local"|"bool"|"true"|"false")
}

fn is_type(w: &str) -> bool {
    matches!(w, "int8_t"|"int16_t"|"int32_t"|"int64_t"|"uint8_t"|"uint16_t"|"uint32_t"|"uint64_t"|"intptr_t"|"uintptr_t"|"intmax_t"|"uintmax_t"|"size_t"|"ssize_t"|"ptrdiff_t"|"wchar_t"|"char16_t"|"char32_t")
}

fn ws_only(s: &str) -> bool { s.bytes().all(|b| b == b' ' || b == b'\t' || b == b'\r') }

pub fn layout(text: &str, font: &egui::FontId) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    let b = text.as_bytes();
    let (mut i, mut line_start) = (0usize, 0usize);
    let (mut run_start, mut run_color) = (0usize, palette().code_text);
    while i < b.len() {
        let start = i;
        let c = b[i];
        let color;
        if c.is_ascii_whitespace() {
            while i < b.len() && b[i].is_ascii_whitespace() { if b[i] == b'\n' { line_start = i + 1; } i += 1; }
            color = palette().code_text;
        } else if c == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            i += 2; while i < b.len() && b[i] != b'\n' { i += 1; }
            color = palette().code_com;
        } else if c == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2;
            while i < b.len() && !(b[i] == b'*' && i + 1 < b.len() && b[i + 1] == b'/') { i += 1; }
            i = (i + 2).min(b.len());
            color = palette().code_com;
        } else if c == b'#' && ws_only(&text[line_start..start]) {
            i += 1;
            while i < b.len() {
                if b[i] == b'\n' {
                    let k = if i > start && b[i - 1] == b'\r' { i - 1 } else { i };
                    if k > start && b[k - 1] == b'\\' { i += 1; continue; }
                    break;
                }
                i += 1;
            }
            color = palette().code_pre;
        } else if c == b'"' || c == b'\'' {
            let q = c; i += 1;
            while i < b.len() {
                if b[i] == b'\\' { i = (i + 2).min(b.len()); }
                else if b[i] == q { i += 1; break; }
                else if b[i] == b'\n' { break; }
                else { i += 1; }
            }
            color = palette().code_str;
        } else if c.is_ascii_digit() || (c == b'.' && i + 1 < b.len() && b[i + 1].is_ascii_digit()) {
            i += 1;
            while i < b.len() {
                let (d, p) = (b[i], b[i - 1]);
                if d.is_ascii_alphanumeric() || d == b'_' || d == b'.' || ((d == b'+' || d == b'-') && matches!(p, b'e' | b'E' | b'p' | b'P')) { i += 1; } else { break; }
            }
            color = palette().code_num;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] >= 0x80) { i += 1; }
            let w = &text[start..i];
            color = if is_kw(w) { palette().code_key } else if is_type(w) { palette().code_typ } else {
                let mut j = i; while j < b.len() && b[j].is_ascii_whitespace() { j += 1; }
                if j < b.len() && b[j] == b'(' { palette().code_fun } else { palette().code_text }
            };
        } else {
            i += if c < 0x80 { 1 } else { text[i..].chars().next().map_or(1, |ch| ch.len_utf8()) };
            color = palette().code_text;
        }
        if color != run_color {
            if start > run_start { job.append(&text[run_start..start], 0.0, fmt(font, run_color)); }
            run_start = start; run_color = color;
        }
    }
    if i > run_start || text.is_empty() { job.append(&text[run_start..i], 0.0, fmt(font, run_color)); }
    job
}

pub fn in_code(prefix: &str) -> bool {
    #[derive(Clone, Copy, PartialEq)]
    enum S { Code, Line, Block, Str, Chr }
    let b = prefix.as_bytes();
    let (mut st, mut i) = (S::Code, 0usize);
    while i < b.len() {
        let c = b[i];
        match st {
            S::Code => {
                if c == b'/' && i + 1 < b.len() && (b[i + 1] == b'/' || b[i + 1] == b'*') {
                    st = if b[i + 1] == b'/' { S::Line } else { S::Block }; i += 2;
                } else if c == b'"' { st = S::Str; i += 1; }
                else if c == b'\'' { st = S::Chr; i += 1; }
                else { i += 1; }
            }
            S::Line => { if c == b'\n' { st = S::Code; } i += 1; }
            S::Block => { if c == b'*' && i + 1 < b.len() && b[i + 1] == b'/' { st = S::Code; i += 2; } else { i += 1; } }
            S::Str | S::Chr => {
                if c == b'\\' { i += 2; }
                else if c == b'\n' || (st == S::Str && c == b'"') || (st == S::Chr && c == b'\'') { st = S::Code; i += 1; }
                else { i += 1; }
            }
        }
    }
    st == S::Code
}

#[cfg(test)]
mod tests {
    use super::*;
    fn font() -> egui::FontId { egui::FontId::monospace(14.0) }
    fn color_of(job: &egui::text::LayoutJob, needle: &str) -> Color32 {
        let pos = job.text.find(needle).unwrap();
        job.sections.iter().find(|s| s.byte_range.contains(&pos)).unwrap().format.color
    }

    #[test]
    fn lexer_categories_and_exact_text() {
        let src = "#define X 1\\\n+2\n// 注释\nint f(uint32_t a) { return 0x1.8p3f + \"a\\\"b\" + '\\n'; /* 多行\n注释 */ }\n";
        let job = layout(src, &font());
        assert_eq!(job.text, src);
        assert_eq!(job.wrap.max_width, f32::INFINITY);
        for (needle, color) in [("#define", palette().code_pre), ("int", palette().code_key), ("return", palette().code_key), ("uint32_t", palette().code_typ),
            ("f(", palette().code_fun), ("0x1.8p3f", palette().code_num), ("\"a\\\"b\"", palette().code_str), ("'\\n'", palette().code_str),
            ("// 注释", palette().code_com), ("/* 多行", palette().code_com), ("注释 */", palette().code_com)] {
            assert_eq!(color_of(&job, needle), color, "{}", needle);
        }
    }

    #[test]
    fn incomplete_input_and_in_code() {
        let bad = "/* 未闭合 \"x";
        let job = layout(bad, &font());
        assert_eq!(job.text, bad);
        assert_eq!(color_of(&job, "\"x"), palette().code_com);
        let s = "uint8_t x = \"abc";
        let j2 = layout(s, &font());
        assert_eq!((j2.text.as_str(), color_of(&j2, "\"abc")), (s, palette().code_str));
        assert!(in_code("int x = ") && in_code("x = \"a\\\"b\"") && in_code("x = \"//\""));
        assert!(in_code("/* c */ int") && in_code("// 注释\n") && in_code("") && in_code("x = 1; // ok\n"));
        assert!(in_code("char c = '\\''"));
        assert!(!in_code("int x = \"abc") && !in_code("char c = '") && !in_code("// 注释"));
        assert!(!in_code("/* 注释") && !in_code("x = '\\'"));
    }
}
