fn clean(s: &str) -> String {
    #[derive(PartialEq)]
    enum St { N, L, B, S, C, P }
    let (mut st, mut out, mut ls, mut esc) = (St::N, String::new(), true, false);
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match st {
            St::N => {
                if ls && c == '#' { st = St::P; out.push(' '); continue; }
                if c == '/' && it.peek() == Some(&'/') { it.next(); st = St::L; out.push(' '); continue; }
                if c == '/' && it.peek() == Some(&'*') { it.next(); st = St::B; out.push(' '); continue; }
                if c == '"' { st = St::S; esc = false; out.push(' '); continue; }
                if c == '\'' { st = St::C; esc = false; out.push(' '); continue; }
                out.push(c);
                if c == '\n' { ls = true; } else if !c.is_whitespace() { ls = false; }
            }
            St::L => if c == '\n' { out.push('\n'); st = St::N; ls = true; },
            St::B => {
                if c == '*' && it.peek() == Some(&'/') { it.next(); st = St::N; out.push(' '); }
                else if c == '\n' { out.push('\n'); ls = true; }
            }
            St::S | St::C => {
                if c == '\n' { out.push('\n'); }
                if esc { esc = false; continue; }
                if c == '\\' { esc = true; continue; }
                let q = if st == St::S { '"' } else { '\'' };
                if c == q { st = St::N; out.push(' '); }
            }
            St::P => { if c == '\\' && it.peek() == Some(&'\n') { it.next(); out.push('\n'); } else if c == '\n' { out.push('\n'); st = St::N; ls = true; } }
        }
    }
    out
}
fn tokenize(s: &str) -> Vec<(String, usize)> {
    let (mut v, mut line, mut i, b) = (Vec::new(), 1usize, 0usize, s.as_bytes());
    while i < b.len() {
        let c = b[i];
        if c == b'\n' { line += 1; i += 1; }
        else if c.is_ascii_alphabetic() || c == b'_' {
            let (st, ln) = (i, line); i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
            v.push((s[st..i].to_string(), ln));
        } else if c.is_ascii_digit() {
            i += 1; while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
        } else if !(c as char).is_whitespace() { v.push(((c as char).to_string(), line)); i += 1; }
        else { i += 1; }
    }
    v
}
pub fn list(text: &str) -> Vec<(String, usize)> {
    const KW: &[&str] = &["if","else","for","while","do","switch","case","return","break","continue","goto","default","sizeof","_Alignof","_Generic","_Static_assert","__attribute__","__declspec","__asm__","asm","_Pragma"];
    let t = tokenize(&clean(text));
    let (mut r, mut i) = (Vec::new(), 0usize);
    while i + 1 < t.len() {
        let n = &t[i].0;
        let id = n.as_bytes()[0].is_ascii_alphabetic() || n.as_bytes()[0] == b'_';
        if id && t[i + 1].0 == "(" && !KW.contains(&n.as_str()) {
            let (mut j, mut d) = (i + 2, 1i32);
            while j < t.len() && d > 0 {
                if t[j].0 == "(" { d += 1; } else if t[j].0 == ")" { d -= 1; }
                j += 1;
            }
            if d == 0 && j < t.len() && t[j].0 == "{" {
                r.push((n.clone(), t[i].1));
                i = j; continue;
            }
        }
        i += 1;
    }
    r
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_functions() {
        let src = r#"#define FOO(x) { return x; }
// int fake(void) {
/* char *also_fake(int a) { */
int proto(int a);
static const char *msg = "int fake2(void) {";
void called(void);
int
main(int argc, char **argv)
{
    if (argc) { called(); }
    printf("x");
    return 0;
}
char *
helper(void)
{
    return "}";
}
"#;
        assert_eq!(list(src), vec![("main".to_string(), 8), ("helper".to_string(), 15)]);
    }
}
