use std::path::Path;
use std::process::Command;

const RAM_START: u64 = 0x2000_0000;
const RAM_LIMIT: u64 = 0x3000_0000;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct Report {
    pub flash_base:u64,pub ram_base:u64,
    pub flash_cap:u64,
    pub ram_cap:u64,
    pub flash: u64,
    pub ram: u64,
    pub data: u64,
    pub bss: u64,
    pub reserve: u64,
    pub sections: Vec<(String,u64,u64)>,
    pub symbols: Vec<(String, u64, u64)>,
}

pub fn read(elf: &Path) -> Result<Report, String> {
    let map_path = elf.with_extension("map");
    let bin_path = elf.with_extension("bin");

    if !elf.is_file() {
        return Err(format!("missing elf: {}", elf.display()));
    }
    if !map_path.is_file() {
        return Err(format!("missing map: {}", map_path.display()));
    }
    if !bin_path.is_file() {
        return Err(format!("missing bin: {}", bin_path.display()));
    }

    let map_text = std::fs::read_to_string(&map_path)
        .map_err(|e| format!("read {}: {}", map_path.display(), e))?;
    let (data, bss, reserve, ram, sections) = parse_map(&map_text)?;

    let flash = std::fs::metadata(&bin_path)
        .map_err(|e| format!("stat {}: {}", bin_path.display(), e))?
        .len();

    let gcc = crate::builder::gcc_bin().map_err(|e| format!("gcc_bin: {}", e))?;
    let nm = gcc
        .parent()
        .ok_or_else(|| format!("invalid gcc path: {}", gcc.display()))?
        .join("arm-none-eabi-nm.exe");
    if !nm.is_file() {
        return Err(format!("missing nm: {}", nm.display()));
    }

    let dir = match elf.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let file_name = elf
        .file_name()
        .ok_or_else(|| format!("invalid elf path: {}", elf.display()))?;

    let mut cmd = Command::new(&nm);
    cmd.current_dir(dir)
        .arg("-S")
        .arg("--size-sort")
        .arg("--radix=x")
        .arg(file_name);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("run {}: {}", nm.display(), e))?;
    if !output.status.success() {
        return Err(format!(
            "nm failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let symbols = top_symbols(&stdout, usize::MAX)?;

    Ok(Report {
        flash_base:region(&map_text,"FLASH").map_or(0x08000000,|v|v.0),ram_base:region(&map_text,"RAM").map_or(RAM_START,|v|v.0),
        flash_cap:region(&map_text,"FLASH").map_or(65536,|v|v.1),
        ram_cap:region(&map_text,"RAM").map_or(20480,|v|v.1),
        flash,
        ram,
        data,
        bss,
        reserve,
        sections,
        symbols,
    })
}

fn region(text:&str,name:&str)->Option<(u64,u64)>{
    for line in text.split("Linker script and memory map").next()?.lines(){
        let mut cols=line.split_whitespace();
        if cols.next()==Some(name){return Some((map_hex(cols.next()?)?,map_hex(cols.next()?)?))}
    }
    None
}
fn parse_map(text: &str) -> Result<(u64, u64, u64, u64, Vec<(String,u64,u64)>), String> {
    let mut in_map = false;
    let mut pending: Option<String> = None;
    let mut sections: Vec<(String, u64, u64)> = Vec::new();

    for raw in text.lines() {
        let line = raw.trim_end();

        if !in_map {
            if line.trim() == "Linker script and memory map" {
                in_map = true;
            }
            continue;
        }
        if line.trim() == "Cross Reference Table" {
            break;
        }

        let indented = line.starts_with(' ') || line.starts_with('\t');

        if let Some(name) = pending.take() {
            if let Some((addr, size)) = parse_map_addr_size(line) {
                sections.push((name, addr, size));
                continue;
            }
        }

        if indented || line.trim().is_empty() {
            continue;
        }

        let mut parts = line.split_whitespace();
        let name = match parts.next() {
            Some(n) if n.starts_with('.') && n.len() > 1 => n,
            _ => continue,
        };
        let rest: Vec<&str> = parts.collect();
        let nums: Vec<u64> = rest.iter().filter_map(|t| map_hex(t)).collect();

        if nums.len() >= 2 {
            sections.push((name.to_string(), nums[0], nums[1]));
            continue;
        }
        if nums.is_empty() {
            pending = Some(name.to_string());
        }
    }

    if !in_map {
        return Err("map: missing 'Linker script and memory map'".into());
    }
    if sections.is_empty() {
        return Err("map: no top-level sections".into());
    }

    let mut data = None;
    let mut bss = None;
    let mut reserve = None;
    let ram_start=region(text,"RAM").map_or(RAM_START,|v|v.0);
    let mut ram_end = ram_start;

    for (name, addr, size) in &sections {
        match name.as_str() {
            ".data" => data = Some(*size),
            ".bss" => bss = Some(*size),
            "._user_heap_stack" => reserve = Some(*size),
            _ => {}
        }
        if *addr >= ram_start && *addr < RAM_LIMIT {
            let end = addr
                .checked_add(*size)
                .ok_or_else(|| format!("map: overflow in {}", name))?;
            if end > ram_end {
                ram_end = end;
            }
        }
    }

    let data = data.ok_or_else(|| "map: .data section not found".to_string())?;
    let bss = bss.ok_or_else(|| "map: .bss section not found".to_string())?;
    let reserve = reserve.unwrap_or(0);
    Ok((data, bss, reserve, ram_end - ram_start, sections))
}

fn parse_map_addr_size(line: &str) -> Option<(u64, u64)> {
    let mut nums = line.split_whitespace().filter_map(map_hex);
    let addr = nums.next()?;
    let size = nums.next()?;
    Some((addr, size))
}

fn map_hex(s: &str) -> Option<u64> {
    let t = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))?;
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(t, 16).ok()
}

fn top_symbols(stdout: &str, limit: usize) -> Result<Vec<(String, u64, u64)>, String> {
    let mut syms = parse_nm(stdout);
    if syms.is_empty() {
        return Err("nm: no symbols parsed".into());
    }
    syms.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.0.cmp(&b.0))
    });
    syms.truncate(limit);
    Ok(syms)
}

fn parse_nm(stdout: &str) -> Vec<(String, u64, u64)> {
    let mut syms = Vec::new();
    for line in stdout.lines() {
        let mut it = line.split_whitespace();
        let addr = match it.next().and_then(nm_hex) {
            Some(v) => v,
            None => continue,
        };
        let size = match it.next().and_then(nm_hex) {
            Some(v) => v,
            None => continue,
        };
        if it.next().is_none() {
            continue;
        }
        let rest: Vec<&str> = it.collect();
        if rest.is_empty() {
            continue;
        }
        syms.push((rest.join(" "), size, addr));
    }
    syms
}

fn nm_hex(s: &str) -> Option<u64> {
    let t = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(t, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_map_and_skips_discarded() {
        let map = concat!(
            "Discarded input sections\n",
            "\n",
            " .data          0x20000000      0x400 discarded.o\n",
            " .bss           0x20000400      0x800 discarded2.o\n",
            "\n",
            "Memory Configuration\n",
            "\n",
            "Name             Origin             Length             Attributes\n",
            "FLASH           0x08000000         0x00010000         xr\n",
            "RAM             0x20000000         0x00005000         xrw\n",
            "\n",
            "Linker script and memory map\n",
            "\n",
            "LOAD build/pc13.elf\n",
            "\n",
            ".isr_vector     0x08000000      0x188\n",
            "                0x08000000                . = ALIGN (4)\n",
            " *(.isr_vector)\n",
            " .isr_vector    0x08000000      0x188 startup.o\n",
            "\n",
            ".text           0x08000188     0x1000\n",
            " *(.text)\n",
            " .text          0x08000188       0x40 main.o\n",
            "                0x08000188                main\n",
            " .a_very_long_input_section_name\n",
            "                0x080001c8       0x10 main.o\n",
            "\n",
            ".data           0x20000000       0x24 load address 0x08001188\n",
            "                0x20000000                _sdata = .\n",
            " *(.data)\n",
            " .data          0x20000000       0x24 main.o\n",
            "                0x20000024                _edata = .\n",
            "\n",
            ".bss            0x20000024      0x120\n",
            "                0x20000024                _sbss = .\n",
            " *(.bss)\n",
            " .bss           0x20000024      0x120 main.o\n",
            "                0x20000144                _ebss = .\n",
            "\n",
            "._user_heap_stack\n",
            "                0x20000148       0x600\n",
            "                0x20000148                . = ALIGN (8)\n",
            "                0x20000248                . = . + _Min_Heap_Size\n",
            "                0x20000648                . = . + _Min_Stack_Size\n",
            "\n",
            "/DISCARD/       0x00000000        0x0\n",
            " *(.ARM.exidx*)\n",
        );

        let (data, bss, reserve, ram, _) = parse_map(map).unwrap();
        assert_eq!(data, 0x24);
        assert_eq!(bss, 0x120);
        assert_eq!(reserve, 0x600);
        assert_eq!(ram, 0x748);
    }

    #[test]
    fn ram_uses_highest_allocated_end() {
        let map = concat!(
            "Linker script and memory map\n",
            "\n",
            ".data 0x20000000 0x10\n",
            ".bss 0x20000010 0x20\n",
            "._user_heap_stack\n",
            "                0x20000030 0x100\n",
            ".noinit 0x20000200 0x40\n",
        );
        let (data, bss, reserve, ram, _) = parse_map(map).unwrap();
        assert_eq!((data, bss, reserve), (0x10, 0x20, 0x100));
        assert_eq!(ram, 0x240);
    }

    #[test]
    fn map_missing_header_is_error() {
        assert!(parse_map("Memory Configuration\n").is_err());
    }

    #[test]
    fn nm_picks_largest() {
        let out = concat!(
            "08000000 00000188 T g_pfnVectors\n",
            "08000188 00000040 t main\n",
            "20000000 00000024 D counter\n",
            "00000000 00000000 W weak_sym\n",
            "                 U printf\n",
            "08000b00 0x00000100 T big_func\n",
        );
        let syms = top_symbols(out, 12).unwrap();
        assert_eq!(syms.len(), 5);
        assert_eq!(syms[0], ("g_pfnVectors".to_string(), 0x188, 0x0800_0000));
        assert_eq!(syms[1], ("big_func".to_string(), 0x100, 0x0800_0b00));
        assert_eq!(syms[2], ("main".to_string(), 0x40, 0x0800_0188));
    }

    #[test]
    fn nm_limits_to_12() {
        let mut out = String::new();
        for i in 1..=20u64 {
            out.push_str(&format!("08000000 {:08x} T f{}\n", i, i));
        }
        let syms = top_symbols(&out, 12).unwrap();
        assert_eq!(syms.len(), 12);
        assert_eq!(syms[0].0.as_str(), "f20");
        assert_eq!(syms[11].0.as_str(), "f9");
        assert_eq!(syms[0].1, 20);
    }

    #[test]
    fn missing_elf_is_error() {
        let elf = std::env::temp_dir()
            .join(format!("pc13_analysis_missing_{}_a.elf", std::process::id()));
        let err = read(&elf).unwrap_err();
        assert!(err.contains("missing"), "{}", err);
    }

    #[test]
    fn missing_map_and_bin_are_errors() {
        let dir = std::env::temp_dir()
            .join(format!("pc13_analysis_missing_{}_b", std::process::id()));

        std::fs::create_dir(&dir).unwrap();
        let elf = dir.join("pc13.elf");
        std::fs::write(&elf, b"elf").unwrap();

        let err = read(&elf).unwrap_err();
        assert!(err.contains("map"), "{}", err);

        std::fs::write(dir.join("pc13.map"), b"Linker script and memory map\n").unwrap();
        let err = read(&elf).unwrap_err();
        assert!(err.contains("bin"), "{}", err);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
