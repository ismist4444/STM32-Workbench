#[cfg(test)]
pub const DEFAULT: [&str; 4] = ["0x08000000", "0x10000", "0x20000000", "0x5000"];

const FLASH_START: u32 = 0x0800_0000;
const RAM_START: u32 = 0x2000_0000;
const FLASH_START_ALIGN: u32 = 1024;
const FLASH_LEN_ALIGN: u32 = 4;
const RAM_ALIGN: u32 = 8;

#[cfg(test)]
pub fn validate(fields: &[String; 4]) -> Result<[u32; 4], String> {
    validate_for(fields,crate::profile::Profile::default().device())
}
pub fn validate_for(fields: &[String; 4], chip:crate::target::Chip) -> Result<[u32; 4], String> {
    let flash_origin = parse_field("Flash 起始地址", &fields[0])?;
    let flash_size = parse_field("Flash 长度", &fields[1])?;
    let ram_origin = parse_field("RAM 起始地址", &fields[2])?;
    let ram_size = parse_field("RAM 长度", &fields[3])?;

    if flash_size == 0 {
        return Err("Flash 长度不能为 0".to_string());
    }
    if ram_size == 0 {
        return Err("RAM 长度不能为 0".to_string());
    }
    if flash_origin % FLASH_START_ALIGN != 0 {
        return Err("Flash 起始地址必须按 1KiB 对齐".to_string());
    }
    if flash_size % FLASH_LEN_ALIGN != 0 {
        return Err("Flash 长度必须是 4 字节的整数倍".to_string());
    }
    if ram_origin % RAM_ALIGN != 0 {
        return Err("RAM 起始地址必须按 8 字节对齐".to_string());
    }
    if ram_size % RAM_ALIGN != 0 {
        return Err("RAM 长度必须是 8 字节的整数倍".to_string());
    }

    let flash_end = flash_origin
        .checked_add(flash_size)
        .ok_or_else(|| "Flash 地址范围溢出".to_string())?;
    if flash_origin < FLASH_START || flash_end > FLASH_START+chip.flash {
        return Err(format!(
            "Flash 地址范围超出 {} 的 {}KiB Flash: 0x{:08X}..0x{:08X}",
            chip.name, chip.flash/1024, FLASH_START, FLASH_START+chip.flash
        ));
    }

    let ram_end = ram_origin
        .checked_add(ram_size)
        .ok_or_else(|| "RAM 地址范围溢出".to_string())?;
    if ram_origin < RAM_START || ram_end > RAM_START+chip.ram {
        return Err(format!(
            "RAM 地址范围超出 {} 的 {}KiB RAM: 0x{:08X}..0x{:08X}",
            chip.name, chip.ram/1024, RAM_START, RAM_START+chip.ram
        ));
    }

    Ok([flash_origin, flash_size, ram_origin, ram_size])
}

#[cfg(test)]
pub fn derive(script: &str, fields: &[String; 4]) -> Result<String, String> {
    derive_for(script,fields,crate::profile::Profile::default().device())
}
pub fn derive_for(script: &str, fields: &[String; 4], chip:crate::target::Chip) -> Result<String, String> {
    let [flash_origin, flash_size, ram_origin, ram_size] = validate_for(fields,chip)?;
    let estack = ram_origin
        .checked_add(ram_size)
        .ok_or_else(|| "RAM 结束地址溢出".to_string())?;

    let mut out = String::with_capacity(script.len() + 64);
    let mut flash_count = 0usize;
    let mut ram_count = 0usize;
    let mut estack_count = 0usize;
    let mut in_block_comment = false;

    for chunk in script.split_inclusive('\n') {
        let (content, ending) = split_line_parts(chunk);
        let starts_in_block_comment = in_block_comment;
        in_block_comment = scan_block_comment(content, in_block_comment);

        if !starts_in_block_comment {
            let trimmed = content.trim_start();
            let is_comment_only = trimmed.is_empty()
                || trimmed.starts_with("//")
                || trimmed.starts_with("/*")
                || trimmed.starts_with('*');

            if !is_comment_only && starts_with_ident(trimmed, "_estack") {
                estack_count += 1;
                if estack_count > 1 {
                    return Err("找到多个 _estack 定义".to_string());
                }
                let replaced = replace_estack_line(content, estack)?;
                out.push_str(&replaced);
                out.push_str(ending);
                continue;
            }

            if !is_comment_only && starts_with_ident(trimmed, "FLASH") {
                flash_count += 1;
                if flash_count > 1 {
                    return Err("找到多个 FLASH MEMORY 定义".to_string());
                }
                let replaced =
                    replace_region_line(content, "FLASH", flash_origin, flash_size)?;
                out.push_str(&replaced);
                out.push_str(ending);
                continue;
            }

            if !is_comment_only && starts_with_ident(trimmed, "RAM") {
                ram_count += 1;
                if ram_count > 1 {
                    return Err("找到多个 RAM MEMORY 定义".to_string());
                }
                let replaced = replace_region_line(content, "RAM", ram_origin, ram_size)?;
                out.push_str(&replaced);
                out.push_str(ending);
                continue;
            }
        }

        out.push_str(content);
        out.push_str(ending);
    }

    if estack_count == 0 {
        return Err("未找到 _estack 定义".to_string());
    }
    if flash_count == 0 {
        return Err("未找到 FLASH MEMORY 定义".to_string());
    }
    if ram_count == 0 {
        return Err("未找到 RAM MEMORY 定义".to_string());
    }

    Ok(out)
}

fn parse_field(label: &str, value: &str) -> Result<u32, String> {
    parse_u32(value).map_err(|e| format!("{}无效: {}", label, e))
}

fn parse_u32(s: &str) -> Result<u32, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("数值不能为空".to_string());
    }

    let (radix, digits) = if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        (16u32, rest)
    } else {
        (10u32, s)
    };

    if digits.is_empty() {
        return Err(format!("无效的数值: {}", s));
    }

    let valid = digits.bytes().all(|b| {
        if radix == 16 {
            b.is_ascii_hexdigit()
        } else {
            b.is_ascii_digit()
        }
    });
    if !valid {
        return Err(format!("无效的数值: {}", s));
    }

    u32::from_str_radix(digits, radix).map_err(|_| format!("数值超出 u32 范围: {}", s))
}

fn parse_script_number(token: &str) -> Result<u32, String> {
    let (core, multiplier) = match token.as_bytes().last().copied() {
        Some(b'K') | Some(b'k') => (&token[..token.len() - 1], 1024u32),
        Some(b'M') | Some(b'm') => (&token[..token.len() - 1], 1024u32 * 1024u32),
        _ => (token, 1u32),
    };

    let value = parse_u32(core)?;
    value
        .checked_mul(multiplier)
        .ok_or_else(|| format!("数值溢出: {}", token))
}

fn split_line_parts(chunk: &str) -> (&str, &str) {
    if let Some(content) = chunk.strip_suffix("\r\n") {
        (content, "\r\n")
    } else if let Some(content) = chunk.strip_suffix('\n') {
        (content, "\n")
    } else {
        (chunk, "")
    }
}

fn starts_with_ident(s: &str, ident: &str) -> bool {
    if let Some(rest) = s.strip_prefix(ident) {
        match rest.as_bytes().first().copied() {
            None => true,
            Some(b) => !(b.is_ascii_alphanumeric() || b == b'_'),
        }
    } else {
        false
    }
}

fn scan_block_comment(line: &str, mut in_block: bool) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0usize;

    while i + 1 < bytes.len() {
        if in_block {
            if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                in_block = false;
                i += 2;
            } else {
                i += 1;
            }
        } else if bytes[i] == b'/' && bytes[i + 1] == b'/' {
            break;
        } else if bytes[i] == b'/' && bytes[i + 1] == b'*' {
            in_block = true;
            i += 2;
        } else {
            i += 1;
        }
    }

    in_block
}

fn skip_ws(s: &str, mut i: usize) -> usize {
    let bytes = s.as_bytes();
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn tail_is_ws_or_comments(tail: &str) -> bool {
    let t = tail.trim();
    if t.is_empty() {
        return true;
    }
    if t.starts_with("//") {
        return true;
    }
    t.starts_with("/*") && t.ends_with("*/")
}

fn expect_keyword(line: &str, i: usize, keyword: &str, region: &str) -> Result<usize, String> {
    if !line[i..].starts_with(keyword) {
        return Err(format!(
            "不支持的 {} MEMORY 行格式: 缺少 {}",
            region, keyword
        ));
    }

    let end = i + keyword.len();
    if end < line.len() {
        let b = line.as_bytes()[end];
        if b.is_ascii_alphanumeric() || b == b'_' {
            return Err(format!(
                "不支持的 {} MEMORY 行格式: 关键字 {}",
                region, keyword
            ));
        }
    }

    Ok(end)
}

fn scan_literal<'a>(s: &'a str, start: usize, label: &str) -> Result<(usize, &'a str), String> {
    let bytes = s.as_bytes();
    let mut end = start;

    while end < bytes.len() {
        let b = bytes[end];
        if b.is_ascii_alphanumeric() || b == b'_' {
            end += 1;
        } else {
            break;
        }
    }

    if end == start {
        return Err(format!("不支持的 {} 格式: 缺少数值", label));
    }

    let token = &s[start..end];
    parse_script_number(token)
        .map_err(|_| format!("不支持的 {} 格式: 无法解析数值 '{}'", label, token))?;

    Ok((end, token))
}

fn replace_estack_line(line: &str, estack: u32) -> Result<String, String> {
    let start = line.len() - line.trim_start().len();
    let mut i = start;

    if !line[i..].starts_with("_estack") {
        return Err("不支持的 _estack 行格式".to_string());
    }
    i += "_estack".len();
    i = skip_ws(line, i);

    if i >= line.len() || line.as_bytes()[i] != b'=' {
        return Err("不支持的 _estack 行格式: 缺少 '='".to_string());
    }
    i += 1;
    i = skip_ws(line, i);

    let value_start = i;
    let (value_end, _) = scan_literal(line, i, "_estack")?;
    i = skip_ws(line, value_end);

    if i >= line.len() || line.as_bytes()[i] != b';' {
        return Err("不支持的 _estack 行格式: 缺少 ';'".to_string());
    }
    i += 1;

    if !tail_is_ws_or_comments(&line[i..]) {
        return Err("不支持的 _estack 行格式: 存在多余内容".to_string());
    }

    let new_value = format!("0x{:08X}", estack);
    let mut out = String::with_capacity(line.len() + 8);
    out.push_str(&line[..value_start]);
    out.push_str(&new_value);
    out.push_str(&line[value_end..]);
    Ok(out)
}

fn replace_region_line(
    line: &str,
    region: &str,
    origin: u32,
    size: u32,
) -> Result<String, String> {
    let start = line.len() - line.trim_start().len();
    let mut i = start;

    if !line[i..].starts_with(region) {
        return Err(format!("不支持的 {} MEMORY 行格式", region));
    }
    i += region.len();
    i = skip_ws(line, i);

    if i < line.len() && line.as_bytes()[i] == b'(' {
        i += 1;
        let close_rel = line[i..]
            .find(')')
            .ok_or_else(|| format!("不支持的 {} MEMORY 行格式: 缺少 ')'", region))?;
        i += close_rel + 1;
        i = skip_ws(line, i);
    }

    if i >= line.len() || line.as_bytes()[i] != b':' {
        return Err(format!("不支持的 {} MEMORY 行格式: 缺少 ':'", region));
    }
    i += 1;
    i = skip_ws(line, i);

    i = expect_keyword(line, i, "ORIGIN", region)?;
    i = skip_ws(line, i);
    if i >= line.len() || line.as_bytes()[i] != b'=' {
        return Err(format!(
            "不支持的 {} MEMORY 行格式: ORIGIN 缺少 '='",
            region
        ));
    }
    i += 1;
    i = skip_ws(line, i);

    let origin_start = i;
    let (origin_end, _) = scan_literal(line, i, region)?;
    i = skip_ws(line, origin_end);

    if i >= line.len() || line.as_bytes()[i] != b',' {
        return Err(format!(
            "不支持的 {} MEMORY 行格式: ORIGIN 缺少 ','",
            region
        ));
    }
    i += 1;
    i = skip_ws(line, i);

    i = expect_keyword(line, i, "LENGTH", region)?;
    i = skip_ws(line, i);
    if i >= line.len() || line.as_bytes()[i] != b'=' {
        return Err(format!(
            "不支持的 {} MEMORY 行格式: LENGTH 缺少 '='",
            region
        ));
    }
    i += 1;
    i = skip_ws(line, i);

    let length_start = i;
    let (length_end, _) = scan_literal(line, i, region)?;
    i = skip_ws(line, length_end);

    if !tail_is_ws_or_comments(&line[i..]) {
        return Err(format!(
            "不支持的 {} MEMORY 行格式: LENGTH 后存在多余内容",
            region
        ));
    }

    let origin_text = format!("0x{:08X}", origin);
    let size_text = format!("0x{:X}", size);

    let mut out = String::with_capacity(line.len() + 16);
    out.push_str(&line[..origin_start]);
    out.push_str(&origin_text);
    out.push_str(&line[origin_end..length_start]);
    out.push_str(&size_text);
    out.push_str(&line[length_end..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(values: [&str; 4]) -> [String; 4] {
        [
            values[0].to_string(),
            values[1].to_string(),
            values[2].to_string(),
            values[3].to_string(),
        ]
    }

    const SCRIPT: &str = concat!(
        "_estack = 0x20005000;    /* end of RAM (20 KiB) */\n",
        "\n",
        "MEMORY\n",
        "{\n",
        "  FLASH (rx)      : ORIGIN = 0x08000000, LENGTH = 64K\n",
        "  RAM (xrw)       : ORIGIN = 0x20000000, LENGTH = 20K\n",
        "}\n"
    );

    #[test]
    fn validate_accepts_default_and_decimal() {
        assert_eq!(
            validate(&fields(DEFAULT)).unwrap(),
            [0x08000000, 0x10000, 0x20000000, 0x5000]
        );
        assert_eq!(
            validate(&fields(["134217728", "65536", "536870912", "20480"])).unwrap(),
            [0x08000000, 0x10000, 0x20000000, 0x5000]
        );
        assert_eq!(
            validate(&fields(["0X08000000", "0X10000", "0X20000000", "0X5000"])).unwrap(),
            [0x08000000, 0x10000, 0x20000000, 0x5000]
        );
    }

    #[test]
    fn validate_rejects_invalid_values() {
        let mut f = fields(DEFAULT);
        f[1] = "0".to_string();
        assert!(validate(&f).unwrap_err().contains("不能为 0"));

        f = fields(DEFAULT);
        f[3] = "0".to_string();
        assert!(validate(&f).unwrap_err().contains("不能为 0"));

        f = fields(DEFAULT);
        f[0] = "0x08000001".to_string();
        assert!(validate(&f).unwrap_err().contains("1KiB"));

        f = fields(DEFAULT);
        f[1] = "0x10002".to_string();
        assert!(validate(&f).unwrap_err().contains("4 字节"));

        f = fields(DEFAULT);
        f[2] = "0x20000004".to_string();
        assert!(validate(&f).unwrap_err().contains("8 字节"));

        f = fields(DEFAULT);
        f[3] = "0x5004".to_string();
        assert!(validate(&f).unwrap_err().contains("8 字节"));

        f = fields(DEFAULT);
        f[0] = "0x0800FC00".to_string();
        f[1] = "0x800".to_string();
        assert!(validate(&f).unwrap_err().contains("超出"));

        f = fields(DEFAULT);
        f[2] = "0x20004000".to_string();
        f[3] = "0x2000".to_string();
        assert!(validate(&f).unwrap_err().contains("超出"));

        f = fields(DEFAULT);
        f[0] = "0xFFFFFC00".to_string();
        f[1] = "0x400".to_string();
        assert!(validate(&f).unwrap_err().contains("溢出"));

        f = fields(DEFAULT);
        f[2] = "0xFFFFFFF8".to_string();
        f[3] = "0x8".to_string();
        assert!(validate(&f).unwrap_err().contains("溢出"));

        f = fields(DEFAULT);
        f[0] = "0xGG".to_string();
        assert!(validate(&f).unwrap_err().contains("无效"));
    }

    #[test]
    fn derive_replaces_values_and_preserves_rest() {
        let out = derive(SCRIPT, &fields(DEFAULT)).unwrap();
        let expected = concat!(
            "_estack = 0x20005000;    /* end of RAM (20 KiB) */\n",
            "\n",
            "MEMORY\n",
            "{\n",
            "  FLASH (rx)      : ORIGIN = 0x08000000, LENGTH = 0x10000\n",
            "  RAM (xrw)       : ORIGIN = 0x20000000, LENGTH = 0x5000\n",
            "}\n"
        );
        assert_eq!(out, expected);
    }

    #[test]
    fn derive_updates_custom_fields() {
        let out = derive(
            SCRIPT,
            &fields(["0x08000400", "0x8000", "0x20000100", "0x4000"]),
        )
        .unwrap();

        assert!(out.contains("_estack = 0x20004100;    /* end of RAM (20 KiB) */"));
        assert!(out.contains("FLASH (rx)      : ORIGIN = 0x08000400, LENGTH = 0x8000"));
        assert!(out.contains("RAM (xrw)       : ORIGIN = 0x20000100, LENGTH = 0x4000"));
        assert!(out.contains("\nMEMORY\n{\n"));
    }

    #[test]
    fn derive_preserves_crlf() {
        let script = concat!(
            "_estack = 0x20005000;\r\n",
            "FLASH (rx) : ORIGIN = 0x08000000, LENGTH = 64K\r\n",
            "RAM (xrw) : ORIGIN = 0x20000000, LENGTH = 20K\r\n"
        );
        let out = derive(script, &fields(DEFAULT)).unwrap();
        let expected = concat!(
            "_estack = 0x20005000;\r\n",
            "FLASH (rx) : ORIGIN = 0x08000000, LENGTH = 0x10000\r\n",
            "RAM (xrw) : ORIGIN = 0x20000000, LENGTH = 0x5000\r\n"
        );
        assert_eq!(out, expected);
    }

    #[test]
    fn derive_rejects_unsupported_formats() {
        let bad_estack = concat!(
            "_estack = 0x20005000 + 0x10;\n",
            "FLASH (rx) : ORIGIN = 0x08000000, LENGTH = 64K\n",
            "RAM (xrw) : ORIGIN = 0x20000000, LENGTH = 20K\n"
        );
        assert!(derive(bad_estack, &fields(DEFAULT))
            .unwrap_err()
            .contains("不支持"));

        let bad_flash = SCRIPT.replace("ORIGIN = 0x08000000", "ORIGIN = FLASH_START");
        assert!(derive(&bad_flash, &fields(DEFAULT))
            .unwrap_err()
            .contains("无法解析"));

        let duplicate = format!("{}\n_estack = 0x20005000;\n", SCRIPT);
        assert!(derive(&duplicate, &fields(DEFAULT))
            .unwrap_err()
            .contains("多个"));

        let missing = concat!(
            "MEMORY\n",
            "{\n",
            "  FLASH (rx) : ORIGIN = 0x08000000, LENGTH = 64K\n",
            "}\n"
        );
        assert!(derive(missing, &fields(DEFAULT))
            .unwrap_err()
            .contains("未找到"));
    }
}
