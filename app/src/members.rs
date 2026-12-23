use std::collections::BTreeMap;
fn id0(c: u8) -> bool { c.is_ascii_alphabetic() || c == b'_' }
fn id(c: u8) -> bool { id0(c) || c.is_ascii_digit() }
fn clean(s: &str) -> Vec<u8> {
    let (b, mut o, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            i += 2; while i < b.len() && b[i] != b'\n' { i += 1; } o.push(b' ');
        } else if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2; while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') { i += 1; }
            if i + 1 < b.len() { i += 2; } o.push(b' ');
        } else if b[i] == b'"' || b[i] == b'\'' {
            let q = b[i]; i += 1;
            while i < b.len() { if b[i] == b'\\' { i += 2; } else { let c = b[i]; i += 1; if c == q { break; } } }
            o.push(b' ');
        } else { o.push(b[i]); i += 1; }
    }
    o
}
fn toks(b: &[u8]) -> Vec<String> {
    let (mut v, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let c = b[i];
        if id0(c) {
            let s = i; i += 1; while i < b.len() && id(b[i]) { i += 1; }
            v.push(String::from_utf8_lossy(&b[s..i]).into_owned());
        } else if c.is_ascii_digit() {
            i += 1; while i < b.len() && (id(b[i]) || b[i] == b'.') { i += 1; }
        } else if c.is_ascii_whitespace() || c >= 128 { i += 1; }
        else { v.push((c as char).to_string()); i += 1; }
    }
    v
}
fn members(t: &[String]) -> Vec<String> {
    let (mut out, mut i, mut depth, mut last) = (Vec::new(), 0, 0i32, None);
    while i < t.len() {
        let s = t[i].as_str();
        if s == "{" {
            let mut d = 1; i += 1; last = None;
            while i < t.len() && d > 0 { if t[i] == "{" { d += 1; } else if t[i] == "}" { d -= 1; } i += 1; }
            continue;
        }
        match s {
            "(" | "[" => depth += 1,
            ")" | "]" => if depth > 0 { depth -= 1; },
            "," | ";" if depth == 0 => { if let Some(n) = last.take() { out.push(n); } }
            _ if depth == 0 && id0(s.as_bytes()[0]) => last = Some(s.to_string()),
            _ => {}
        }
        i += 1;
    }
    if let Some(n) = last { out.push(n); }
    out
}
fn parse_structs(t: &[String], m: &mut BTreeMap<String, Vec<String>>) {
    let mut i = 0;
    while i < t.len() {
        if t[i] == "typedef" && i + 1 < t.len() && t[i + 1] == "struct" {
            let mut j = i + 2;
            if j < t.len() && t[j] != "{" { j += 1; }
            if j < t.len() && t[j] == "{" {
                let start = j + 1; let mut d = 1; j += 1;
                while j < t.len() && d > 0 { if t[j] == "{" { d += 1; } else if t[j] == "}" { d -= 1; } if d == 0 { break; } j += 1; }
                if j < t.len() && t[j] == "}" {
                    let end = j; let mut k = j + 1;
                    while k < t.len() && t[k] != ";" && !id0(t[k].as_bytes()[0]) { k += 1; }
                    if k < t.len() && id0(t[k].as_bytes()[0]) { m.insert(t[k].clone(), members(&t[start..end])); }
                    i = k;
                }
            }
        }
        i += 1;
    }
}
fn modifier(s: &str) -> bool { matches!(s, "static" | "const" | "volatile" | "extern" | "register" | "auto" | "signed" | "unsigned" | "struct" | "typedef" | "__IO") }
fn decl(seg: &[String], m: &mut BTreeMap<String, String>) {
    if seg.iter().any(|s| s == "typedef" || s == "return" || s == "(") { return; }
    let (mut ids, mut d) = (Vec::new(), 0i32);
    for s in seg {
        let x = s.as_str();
        match x {
            "(" | "[" => d += 1,
            ")" | "]" => if d > 0 { d -= 1; },
            "=" if d == 0 => break,
            _ if d == 0 && id0(x.as_bytes()[0]) => ids.push(x),
            _ => {}
        }
    }
    if ids.len() < 2 { return; }
    let mut k = 0; while k + 1 < ids.len() && modifier(ids[k]) { k += 1; }
    if k + 1 >= ids.len() || modifier(ids[ids.len() - 1]) { return; }
    m.insert(ids[ids.len() - 1].to_string(), ids[k].to_string());
}
fn parse_vars(t: &[String], m: &mut BTreeMap<String, String>) {
    let mut i = 0;
    while i < t.len() {
        let s = i;
        while i < t.len() && t[i] != ";" && t[i] != "{" && t[i] != "}" { i += 1; }
        if i < t.len() && t[i] == ";" { decl(&t[s..i], m); }
        i += 1;
    }
}
fn builtin(s: &str) -> Option<&'static str> {
    let b = s.as_bytes();
    if b.len() == 5 && &b[..4] == b"GPIO" && (b'A'..=b'G').contains(&b[4]) { return Some("GPIO_TypeDef"); }
    if s == "RCC" { return Some("RCC_TypeDef"); }
    let num = |p: &str, lo: u8, hi: u8| { let p = p.as_bytes(); b.len() == p.len() + 1 && &b[..p.len()] == p && b[p.len()] >= lo && b[p.len()] <= hi };
    if num("ADC", b'1', b'3') { return Some("ADC_TypeDef"); } if num("USART", b'1', b'3') { return Some("USART_TypeDef"); }
    if num("TIM", b'1', b'8') { return Some("TIM_TypeDef"); } if num("SPI", b'1', b'3') { return Some("SPI_TypeDef"); }
    if num("I2C", b'1', b'2') { return Some("I2C_TypeDef"); }
    None
}
#[derive(Default)]
pub struct Catalog(BTreeMap<String,Vec<String>>);
impl Catalog {
    pub fn add(&mut self,s:&str){parse_structs(&toks(&clean(s)),&mut self.0);}
    pub fn lookup(&self,head:&str) -> Option<(String, Vec<String>)> {
    let hb = clean(head); let end = hb.len();
    if hb.last()?.is_ascii_whitespace(){return None}
    let mut pstart = end; while pstart > 0 && id(hb[pstart - 1]) { pstart -= 1; }
    let ds = pstart; let obj_end = if ds >= 1 && hb[ds - 1] == b'.' { ds - 1 }
        else if ds >= 2 && hb[ds - 2] == b'-' && hb[ds - 1] == b'>' { ds - 2 } else { return None; };
    let prefix = String::from_utf8_lossy(&hb[pstart..end]).into_owned();
    let mut i = obj_end;
    while i > 0 && hb[i - 1].is_ascii_whitespace() { i -= 1; }
    if i > 0 && hb[i - 1] == b']' { let mut d = 1; i -= 1; while i > 0 && d > 0 { i -= 1; if hb[i] == b']' { d += 1; } else if hb[i] == b'[' { d -= 1; } } }
    while i > 0 && !id(hb[i - 1]) { i -= 1; }
    let e = i; while i > 0 && id(hb[i - 1]) { i -= 1; }
    if i == e || !id0(hb[i]) { return None; }
    let obj = String::from_utf8_lossy(&hb[i..e]).into_owned();
    let (mut structs, mut vars) = (BTreeMap::new(), BTreeMap::new());
    { let s=head;
        let t = toks(&clean(s)); parse_structs(&t, &mut structs); parse_vars(&t, &mut vars);
    }
    let ty = if let Some(t) = builtin(&obj) { t.to_string() } else { vars.get(&obj)?.clone() };
    let fields = structs.get(&ty).or_else(||self.0.get(&ty))?;
    let mut out: Vec<String> = fields.iter().filter(|f| f.starts_with(&prefix)).cloned().collect();
    out.sort(); out.dedup(); Some((prefix, out))
}

}
#[cfg(test)]
fn complete(head:&str,sources:&[&str])->Option<(String,Vec<String>)>{
    let mut cat=Catalog::default();
    for s in sources {cat.add(s);}
    cat.lookup(head)
}
#[cfg(test)]
mod tests {
    use super::*;

    fn v(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn basic_and_prefix() {
        let src = "typedef struct { int a; char *name; __IO uint32_t ODR; unsigned char buf[4]; } Foo;";
        assert_eq!(complete("Foo obj; obj.", &[src]), Some((String::new(), v(&["ODR", "a", "buf", "name"]))));
        assert_eq!(complete("Foo obj; obj.b", &[src]), Some(("b".to_string(), v(&["buf"]))));
        assert_eq!(complete("Foo *ptr; ptr->na", &[src]), Some(("na".to_string(), v(&["name"]))));
    }

    #[test]
    fn cmsis_and_comments() {
        let src = "typedef struct { __IO uint32_t CR; __IO uint32_t ODR; } GPIO_TypeDef;\n// GPIO nope;\nconst char *s = \"GPIOX->ZZ\";";
        assert_eq!(complete("void f(){ GPIOC->OD", &[src]), Some(("OD".to_string(), v(&["ODR"]))));
        let src2 = "typedef struct { __IO uint32_t CR; } RCC_TypeDef; /* Foo obj; */";
        assert_eq!(complete("RCC->C", &[src2]), Some(("C".to_string(), v(&["CR"]))));
    }

    #[test]
    fn arrays_and_quotes() {
        let src = "typedef struct { int m; int n[2]; } Foo;";
        assert_eq!(complete("Foo objs[2]; objs[0].", &[src]), Some((String::new(), v(&["m", "n"]))));
        let noisy = "typedef struct { int q; } Foo; const char *t = \"Foo bad; obj.\"; // Foo z;";
        assert_eq!(complete("Foo obj; obj.", &[noisy]), Some((String::new(), v(&["q"]))));
    }
}