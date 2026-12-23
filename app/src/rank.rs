pub fn score(path: &str, body: &str, question: &str, current: &str) -> i32 {
    let (name, stem) = parts(path);
    let q = question.to_ascii_lowercase();
    let qb = q.as_bytes();
    let mut s = 0i32;
    let mut relevant = false;

    // Filename or stem mentioned by the question.
    if !name.is_empty() && token_in(qb, name.as_bytes()) {
        s += 120;
        relevant = true;
    } else if stem.len() >= 2 && token_in(qb, stem.as_bytes()) {
        s += 70;
        relevant = true;
    }

    // Direct #includes in the current file.
    let incs = includes(current);
    if incs.iter().any(|inc| inc == &name) {
        s += 90;
        relevant = true;
    }

    // Same-named .c/.h pairing.
    let cur = current.trim();
    let cur_is_path = !cur.is_empty()
        && !cur.contains('\n')
        && !cur.contains('\r')
        && !cur.contains('#')
        && !cur.contains('{')
        && !cur.contains(';')
        && cur.len() < 400;

    if cur_is_path {
        let (cname, cstem) = parts(cur);
        if cstem == stem {
            let a = ext(&name);
            let b = ext(&cname);
            if (a == "c" && b == "h") || (a == "h" && b == "c") {
                s += 80;
                relevant = true;
            }
        }
    }

    if let Some(cp) = counterpart(&name) {
        if token_in_ci(current.as_bytes(), cp.as_bytes()) {
            s += 30;
            relevant = true;
        }
    }

    // C symbols mentioned in the question and present in the body.
    let mut hits = 0i32;
    let syms = symbols(question);
    for sym in syms.iter().take(8) {
        if token_in(body.as_bytes(), sym.as_bytes()) {
            s += 14;
            hits += 1;
            relevant = true;
        }
    }
    if hits > 1 {
        s += (hits - 1) * 3;
    }

    // De-prioritize CMSIS/driver code unless something makes it relevant.
    let lp = path.to_ascii_lowercase();
    let engine = lp.contains("cmsis")
        || lp.contains("core_cm")
        || lp.contains("hal_driver")
        || lp.contains("ll_driver")
        || lp.split(|c| c == '/' || c == '\\').any(|seg| {
            seg == "driver" || seg == "drivers" || seg == "cmsis" || seg == "hal_driver"
        });
    if engine {
        let q_engine = q.contains("cmsis")
            || q.contains("driver")
            || q.contains("hal_")
            || q.contains("ll_");
        if !relevant && !q_engine {
            s -= 50;
        }
    }

    s
}

fn parts(path: &str) -> (String, String) {
    let base = path.rsplit(|c| c == '/' || c == '\\').next().unwrap_or(path);
    let name = base.to_ascii_lowercase();
    let stem = match name.rsplit_once('.') {
        Some((s, _)) if !s.is_empty() => s.to_string(),
        _ => name.clone(),
    };
    (name, stem)
}

fn ext(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((_, e)) => e,
        None => "",
    }
}

fn counterpart(name: &str) -> Option<String> {
    if let Some(stem) = name.strip_suffix(".c") {
        Some(format!("{}.h", stem))
    } else if let Some(stem) = name.strip_suffix(".h") {
        Some(format!("{}.c", stem))
    } else {
        None
    }
}

fn includes(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in src.lines() {
        let t = line.trim_start();
        if !t.starts_with('#') {
            continue;
        }
        let t2 = t[1..].trim_start();
        if !t2.starts_with("include") {
            continue;
        }
        let rest = t2[7..].trim_start();
        let (open, close) = if rest.starts_with('"') {
            ('"', '"')
        } else if rest.starts_with('<') {
            ('<', '>')
        } else {
            continue;
        };
        let _ = open;
        let r = &rest[1..];
        if let Some(i) = r.find(close) {
            let inc = &r[..i];
            let base = inc.rsplit(|c| c == '/' || c == '\\').next().unwrap_or(inc);
            if !base.is_empty() {
                out.push(base.to_ascii_lowercase());
            }
        }
    }
    out
}

fn symbols(q: &str) -> Vec<&str> {
    let b = q.as_bytes();
    let mut out: Vec<&str> = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        if b[i].is_ascii_alphabetic() || b[i] == b'_' {
            let st = i;
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let tok = &q[st..i];
            if tok.len() >= 3
                && tok.len() <= 48
                && !stop(tok)
                && !out.iter().any(|x| x.eq_ignore_ascii_case(tok))
            {
                out.push(tok);
            }
        } else {
            i += 1;
        }
    }
    out
}

fn stop(t: &str) -> bool {
    const S: &[&str] = &[
        "the", "and", "for", "with", "from", "this", "that", "what", "how", "why",
        "where", "which", "file", "files", "function", "code", "source", "include",
        "define", "please", "show", "find", "need", "using", "about", "into", "when",
        "have", "does", "should", "main", "int", "void", "char", "return", "static",
        "stm32", "value", "values",
    ];
    S.iter().any(|w| w.eq_ignore_ascii_case(t))
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn token_in(hay: &[u8], needle: &[u8]) -> bool {
    let n = needle.len();
    if n == 0 || n > hay.len() {
        return false;
    }
    let mut i = 0usize;
    while i + n <= hay.len() {
        if &hay[i..i + n] == needle {
            let before = i == 0 || !is_ident_byte(hay[i - 1]);
            let after = i + n == hay.len() || !is_ident_byte(hay[i + n]);
            if before && after {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn token_in_ci(hay: &[u8], needle_lower: &[u8]) -> bool {
    let n = needle_lower.len();
    if n == 0 || n > hay.len() {
        return false;
    }
    let mut i = 0usize;
    while i + n <= hay.len() {
        let mut ok = true;
        for j in 0..n {
            if hay[i + j].to_ascii_lowercase() != needle_lower[j] {
                ok = false;
                break;
            }
        }
        if ok {
            let before = i == 0 || !is_ident_byte(hay[i - 1]);
            let after = i + n == hay.len() || !is_ident_byte(hay[i + n]);
            if before && after {
                return true;
            }
        }
        i += 1;
    }
    false
}
