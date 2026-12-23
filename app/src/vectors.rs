use std::collections::HashSet;

const NEW_IRQS: [&str; 17] = [
    "TIM8_BRK_IRQHandler",
    "TIM8_UP_IRQHandler",
    "TIM8_TRG_COM_IRQHandler",
    "TIM8_CC_IRQHandler",
    "ADC3_IRQHandler",
    "FSMC_IRQHandler",
    "SDIO_IRQHandler",
    "TIM5_IRQHandler",
    "SPI3_IRQHandler",
    "UART4_IRQHandler",
    "UART5_IRQHandler",
    "TIM6_IRQHandler",
    "TIM7_IRQHandler",
    "DMA2_Channel1_IRQHandler",
    "DMA2_Channel2_IRQHandler",
    "DMA2_Channel3_IRQHandler",
    "DMA2_Channel4_5_IRQHandler",
];

#[derive(Clone)]
struct Line {
    text: String,
    eol: String,
}

fn split_lines(src: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'\n' {
            let text_end = if i > start && bytes[i - 1] == b'\r' { i - 1 } else { i };
            out.push(Line {
                text: src[start..text_end].to_string(),
                eol: src[text_end..i + 1].to_string(),
            });
            start = i + 1;
        }
        i += 1;
    }

    if start < src.len() {
        out.push(Line {
            text: src[start..].to_string(),
            eol: String::new(),
        });
    }

    out
}

fn code_before_comment(s: &str) -> &str {
    let mut end = s.len();
    if let Some(p) = s.find("/*") {
        if p < end {
            end = p;
        }
    }
    if let Some(p) = s.find("//") {
        if p < end {
            end = p;
        }
    }
    &s[..end]
}

fn word_token(s: &str) -> Option<&str> {
    let code = code_before_comment(s).trim();
    if !code.starts_with(".word") {
        return None;
    }
    let rest = &code[5..];
    if rest.is_empty() {
        return None;
    }
    if !rest.chars().next()?.is_whitespace() {
        return None;
    }
    let r = rest.trim();
    let mut it = r.split_whitespace();
    let tok = it.next()?;
    if it.next().is_some() {
        return None;
    }
    Some(tok)
}

fn parse_weak(s: &str) -> Option<&str> {
    let code = code_before_comment(s).trim();
    if !code.starts_with(".weak") {
        return None;
    }
    let rest = &code[5..];
    if rest.is_empty() || !rest.chars().next()?.is_whitespace() {
        return None;
    }
    let r = rest.trim();
    let mut it = r.split_whitespace();
    let sym = it.next()?;
    if it.next().is_some() {
        return None;
    }
    Some(sym)
}

fn parse_thumb_set(s: &str) -> Option<(&str, &str)> {
    let code = code_before_comment(s).trim();
    if !code.starts_with(".thumb_set") {
        return None;
    }
    let rest = &code[10..];
    if rest.is_empty() || !rest.chars().next()?.is_whitespace() {
        return None;
    }
    let r = rest.trim();
    let comma = r.find(',')?;
    let sym = r[..comma].trim();
    let target = r[comma + 1..].trim();
    if sym.is_empty() || target.is_empty() {
        return None;
    }
    if sym.split_whitespace().count() != 1 || target.split_whitespace().count() != 1 {
        return None;
    }
    Some((sym, target))
}

fn is_vector_label(s: &str) -> bool {
    let t = s.trim();
    if !t.starts_with("g_pfnVectors:") {
        return false;
    }
    let rest = t["g_pfnVectors:".len()..].trim();
    rest.is_empty() || rest.starts_with("/*") || rest.starts_with("//")
}

fn update_boot_comment(text: &str) -> String {
    text.replace("@0x108", "@0x1E0")
        .replace("Medium Density", "High Density")
        .replace("Medium-density", "High-density")
        .replace("medium density", "high density")
}

pub fn adapt(src: &str) -> Result<String, String> {
    if src.trim().is_empty() {
        return Err("输入为空".to_string());
    }

    let mut lines = split_lines(src);

    let mut equ_indices = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let code = code_before_comment(&line.text).trim();
        if !code.starts_with(".equ") {
            continue;
        }
        let rest = &code[4..];
        if rest.is_empty() || !rest.chars().next().map(|c| c.is_whitespace()).unwrap_or(false) {
            continue;
        }
        let r = rest.trim();
        let comma = match r.find(',') {
            Some(c) => c,
            None => continue,
        };
        let sym = r[..comma].trim();
        if sym != "BootRAM" {
            continue;
        }
        let val = r[comma + 1..].trim();
        if val != "0xF108F85F" {
            return Err(format!(
                "第 {} 行的 BootRAM 魔数应为 0xF108F85F，实际为 {}",
                idx + 1,
                val
            ));
        }
        equ_indices.push(idx);
    }

    if equ_indices.len() != 1 {
        return Err(if equ_indices.is_empty() {
            "缺少 .equ BootRAM, 0xF108F85F 定义".to_string()
        } else {
            "存在多个 .equ BootRAM 定义".to_string()
        });
    }

    let equ_idx = equ_indices[0];
    {
        let text = &mut lines[equ_idx].text;
        if let Some(pos) = text.find("0xF108F85F") {
            text.replace_range(pos..pos + "0xF108F85F".len(), "0xF1E0F85F");
        } else {
            return Err("BootRAM 的 .equ 行中找不到 0xF108F85F".to_string());
        }
    }

    let label_indices: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            if is_vector_label(&l.text) {
                Some(i)
            } else {
                None
            }
        })
        .collect();

    if label_indices.len() != 1 {
        return Err(if label_indices.is_empty() {
            "缺少 g_pfnVectors: 标号".to_string()
        } else {
            "存在多个 g_pfnVectors: 标号".to_string()
        });
    }

    let label_idx = label_indices[0];
    let mut i = label_idx + 1;
    while i < lines.len() && lines[i].text.trim().is_empty(){ i+=1; }
    if i >= lines.len() {
        return Err("g_pfnVectors: 后缺少向量表条目".to_string());
    }

    for n in 1..=59usize {
        if i >= lines.len() {
            return Err(format!("向量表第 {} 个 .word 条目缺失", n));
        }
        let tok = word_token(&lines[i].text).ok_or_else(|| {
            format!(
                "向量表第 {} 个条目不是有效的 .word 行（第 {} 行）",
                n,
                i + 1
            )
        })?;
        if n < 59 {
            if tok == "USBWakeUp_IRQHandler" {
                return Err(format!(
                    "USBWakeUp_IRQHandler 出现在第 {} 个条目，期望第 59 个",
                    n
                ));
            }
        } else if tok != "USBWakeUp_IRQHandler" {
            return Err(format!(
                "向量表第 59 个 .word 必须为 USBWakeUp_IRQHandler，实际为 {}",
                tok
            ));
        }
        i += 1;
    }

    let usb_idx = i - 1;
    let zero_start_idx = usb_idx + 1;

    for k in 0..7usize {
        if i >= lines.len() {
            return Err(format!(
                "USBWakeUp_IRQHandler 之后缺少第 {} 个 .word 0",
                k + 1
            ));
        }
        match word_token(&lines[i].text) {
            Some("0") => {
                i += 1;
            }
            Some(t) => {
                return Err(format!(
                    "USBWakeUp_IRQHandler 之后的第 {} 个条目应为 .word 0，实际为 {}",
                    k + 1,
                    t
                ));
            }
            None => {
                return Err(format!(
                    "USBWakeUp_IRQHandler 之后的第 {} 个条目不是有效的 .word 0（第 {} 行）",
                    k + 1,
                    i + 1
                ));
            }
        }
    }

    let boot_idx = i;
    if boot_idx >= lines.len() {
        return Err("七个 .word 0 之后缺少 .word BootRAM".to_string());
    }

    let boot_tok = word_token(&lines[boot_idx].text).ok_or_else(|| {
        format!(
            "第 {} 行应为 .word BootRAM 条目",
            boot_idx + 1
        )
    })?;
    if boot_tok != "BootRAM" {
        return Err(format!(
            "七个 .word 0 之后应为 .word BootRAM，实际为 {}",
            boot_tok
        ));
    }

    let boot_text = &lines[boot_idx].text;
    let comment_start = boot_text.find("/*").ok_or_else(|| {
        format!(
            "第 {} 行的 .word BootRAM 缺少 /* 注释块",
            boot_idx + 1
        )
    })?;

    let mut comment_end_idx: Option<usize> = None;
    if let Some(close_rel) = boot_text[comment_start + 2..].find("*/") {
        let close_abs = comment_start + 2 + close_rel;
        if !boot_text[close_abs + 2..].trim().is_empty() {
            return Err(format!(
                "第 {} 行 BootRAM 注释结束标记后存在多余内容",
                boot_idx + 1
            ));
        }
        comment_end_idx = Some(boot_idx);
    } else {
        for j in (boot_idx + 1)..lines.len() {
            if let Some(close_rel) = lines[j].text.find("*/") {
                let after = &lines[j].text[close_rel + 2..];
                if !after.trim().is_empty() {
                    return Err(format!(
                        "第 {} 行 BootRAM 注释结束标记后存在多余内容",
                        j + 1
                    ));
                }
                comment_end_idx = Some(j);
                break;
            }
        }
    }

    let comment_end = comment_end_idx
        .ok_or_else(|| "BootRAM 的多行注释缺少 */ 结束标记".to_string())?;

    let mut aliases: Vec<(usize, usize, String)> = Vec::new();
    let mut j = comment_end + 1;
    while j < lines.len() {
        if lines[j].text.trim().is_empty() {
            j += 1;
            continue;
        }
        if lines[j].text.trim_start().starts_with("/*"){
            while j<lines.len() && !lines[j].text.contains("*/"){j+=1;}
            if j==lines.len() || !lines[j].text.trim_end().ends_with("*/"){return Err("别名区注释异常".into())}
            j+=1;
            continue;
        }
        let sym = parse_weak(&lines[j].text)
            .ok_or_else(|| format!("别名区第 {} 行应为 .weak 声明", j + 1))?;
        if j + 1 >= lines.len() {
            return Err(format!("别名 {} 缺少对应的 .thumb_set 声明", sym));
        }
        let (set_sym, target) = parse_thumb_set(&lines[j + 1].text)
            .ok_or_else(|| format!("别名 {} 后一行应为 .thumb_set 声明", sym))?;
        if set_sym != sym {
            return Err(format!(
                ".thumb_set 符号 {} 与 .weak 符号 {} 不一致",
                set_sym, sym
            ));
        }
        if target != "Default_Handler" {
            return Err(format!(
                ".thumb_set {} 的目标应为 Default_Handler，实际为 {}",
                sym, target
            ));
        }
        aliases.push((j, j + 1, sym.to_string()));
        j += 2;
    }

    if aliases.is_empty() {
        return Err("BootRAM 之后缺少 weak/thumb_set 别名段".to_string());
    }

    let mut seen: HashSet<String> = HashSet::new();
    for (_, _, sym) in &aliases {
        if !seen.insert(sym.clone()) {
            return Err(format!("别名重复: {}", sym));
        }
    }
    for h in NEW_IRQS.iter() {
        if seen.contains(*h) {
            return Err(format!("输入已包含高密度中断别名: {}", h));
        }
    }

    let usb_alias = aliases
        .iter()
        .find(|(_, _, s)| s.as_str() == "USBWakeUp_IRQHandler")
        .ok_or_else(|| {
            "别名段缺少 USBWakeUp_IRQHandler 的 weak/thumb_set 声明".to_string()
        })?;

    let usb_weak_idx = usb_alias.0;
    let usb_thumb_idx = usb_alias.1;

    let nl = if !lines[usb_idx].eol.is_empty() {
        lines[usb_idx].eol.clone()
    } else if !lines[zero_start_idx].eol.is_empty() {
        lines[zero_start_idx].eol.clone()
    } else {
        "\n".to_string()
    };

    let usb_text = &lines[usb_idx].text;
    let usb_pos = usb_text
        .find("USBWakeUp_IRQHandler")
        .ok_or_else(|| "USBWakeUp_IRQHandler 向量行中找不到符号".to_string())?;
    let word_prefix = usb_text[..usb_pos].to_string();

    let zero_text = &lines[zero_start_idx].text;
    let zero_pos = zero_text
        .find('0')
        .ok_or_else(|| "零向量行中找不到 0".to_string())?;
    let zero_prefix = zero_text[..zero_pos].to_string();

    let boot_lines: Vec<Line> = lines[boot_idx..=comment_end]
        .iter()
        .map(|l| Line {
            text: update_boot_comment(&l.text),
            eol: l.eol.clone(),
        })
        .collect();

    let mut new_vec_lines: Vec<Line> = Vec::with_capacity(17 + 44 + boot_lines.len());
    for h in NEW_IRQS.iter() {
        new_vec_lines.push(Line {
            text: format!("{}{}", word_prefix, h),
            eol: nl.clone(),
        });
    }
    for _ in 0..44usize {
        new_vec_lines.push(Line {
            text: format!("{}0", zero_prefix),
            eol: nl.clone(),
        });
    }
    new_vec_lines.extend(boot_lines);

    let usb_weak_text = lines[usb_weak_idx].text.clone();
    let usb_thumb_text = lines[usb_thumb_idx].text.clone();
    let weak_eol = if lines[usb_weak_idx].eol.is_empty() {
        nl.clone()
    } else {
        lines[usb_weak_idx].eol.clone()
    };
    let thumb_eol_orig = lines[usb_thumb_idx].eol.clone();
    let thumb_eol_nonlast = if thumb_eol_orig.is_empty() {
        nl.clone()
    } else {
        thumb_eol_orig.clone()
    };
    if thumb_eol_orig.is_empty() {
        lines[usb_thumb_idx].eol = nl.clone();
    }

    let mut alias_insert: Vec<Line> = Vec::with_capacity(NEW_IRQS.len() * 2);
    for (idx, h) in NEW_IRQS.iter().enumerate() {
        let weak = usb_weak_text.replace("USBWakeUp_IRQHandler", h);
        let thumb = usb_thumb_text.replace("USBWakeUp_IRQHandler", h);
        let is_last = idx + 1 == NEW_IRQS.len();
        let thumb_eol = if is_last && thumb_eol_orig.is_empty() {
            String::new()
        } else {
            thumb_eol_nonlast.clone()
        };
        alias_insert.push(Line {
            text: weak,
            eol: weak_eol.clone(),
        });
        alias_insert.push(Line {
            text: thumb,
            eol: thumb_eol,
        });
    }

    lines.splice(usb_thumb_idx + 1..usb_thumb_idx + 1, alias_insert);
    lines.splice(usb_idx + 1..comment_end + 1, new_vec_lines);

    let mut out = String::new();
    for l in lines {
        out.push_str(&l.text);
        out.push_str(&l.eol);
    }
    Ok(out)
}
