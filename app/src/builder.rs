use std::{env, ffi::OsString, fs, path::{Path, PathBuf}, process::{Command, Stdio}, time::{SystemTime, UNIX_EPOCH}};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const COMMON: [&str; 6] = [
    "-mcpu=cortex-m3", "-mthumb", "-DSTM32F103xB",
    "-ICore/Inc", "-IDrivers/CMSIS/Device/ST/STM32F1xx/Include", "-IDrivers/CMSIS/Include",
];
fn common(cfg:&crate::profile::Profile)->[&'static str;6]{
    let mut flags=COMMON;
    if cfg.device().define=="STM32F103xE"{flags[2]="-DSTM32F103xE";}
    flags
}
const CFLAGS: [&str; 7] = [
    "-std=gnu11", "-g3", "-Wall", "-Wextra",
    "-ffunction-sections", "-fdata-sections", "-fno-common",
];

pub struct NativeBuilder;

impl crate::BuildBackend for NativeBuilder {
    fn start(&mut self, request: crate::BuildRequest) -> std::sync::mpsc::Receiver<crate::BuildEvent> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut seq = 0u64;
            let mut alive = true;
            let gcc = match gcc_bin() {
                Ok(p) => p,
                Err(e) => {
                    let _ = tx.send(crate::BuildEvent {
                        job: request.job, seq: 1, line: format!("Native build setup failed: {e}"),
                        done: true, success: false, elf: None,
                    });
                    return;
                }
            };
            let result = compile(&request.project, &gcc, request.job, |line| {
                if !alive { return; }
                seq += 1;
                if tx.send(crate::BuildEvent {
                    job: request.job, seq, line: format!("{} {}", request.revision, line), done: false, success: false, elf: None,
                }).is_err() {
                    alive = false;
                }
            });
            if !alive { return; }
            seq += 1;
            match result {
                Ok(elf) => {
                    let line = format!("Native build OK: {}", elf.display());
                    let _ = tx.send(crate::BuildEvent {
                        job: request.job, seq, line, done: true, success: true, elf: Some(elf),
                    });
                }
                Err(e) => {
                    let line = format!("Native build FAILED: {e}");
                    let _ = tx.send(crate::BuildEvent {
                        job: request.job, seq, line, done: true, success: false, elf: None,
                    });
                }
            }
        });
        rx
    }
}

fn tool_path(key:&str) -> Result<PathBuf, String> {
    if let Some(p)=crate::portable::packaged_tool(key)? { return Ok(p); }
    let root = crate::portable::base()?;
    let cfg = root.join("local.tools.json");
    let raw = fs::read_to_string(&cfg).map_err(|e| format!("read {}: {e}", cfg.display()))?;
    let text = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let mut value = None;
    for line in text.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix(&format!("\"{key}\"")[..]) else { continue; };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix(':') else { continue; };
        let rest = rest.trim_start();
        if let Some((v, _)) = json_string(rest) { value = Some(v); break; }
    }
    let val = value.ok_or_else(|| format!("{key} missing in {}", cfg.display()))?;
    if val.trim().is_empty() { return Err(format!("{key} empty in {}", cfg.display())); }
    let p = PathBuf::from(val);
    let abs = if p.is_absolute() { p } else { root.join(p) };
    Ok(abs)
}

pub fn openocd_bin() -> Result<PathBuf,String> {
    tool_path("openocdBin")
}

pub fn gcc_bin() -> Result<PathBuf, String> {
    let abs = tool_path("gccBin")?;
    let (gcc, objcopy) = if abs.is_file() {
        (abs.clone(), abs.parent().ok_or("invalid gccBin")?.join("arm-none-eabi-objcopy.exe"))
    } else {
        (abs.join("arm-none-eabi-gcc.exe"), abs.join("arm-none-eabi-objcopy.exe"))
    };
    if !gcc.is_file() { return Err(format!("missing gcc: {}", gcc.display())); }
    if !objcopy.is_file() { return Err(format!("missing objcopy: {}", objcopy.display())); }
    Ok(gcc)
}

fn json_string(s: &str) -> Option<(String, usize)> {
    let b = s.as_bytes();
    if b.first() != Some(&b'"') { return None; }
    let mut out = String::new();
    let mut i = 1;
    while i < b.len() {
        match b[i] {
            b'"' => return Some((out, i + 1)),
            b'\\' => {
                i += 1;
                if i >= b.len() { return None; }
                match b[i] {
                    b'"' => out.push('"'), b'\\' => out.push('\\'), b'/' => out.push('/'),
                    b'b' => out.push('\u{8}'), b'f' => out.push('\u{c}'), b'n' => out.push('\n'),
                    b'r' => out.push('\r'), b't' => out.push('\t'),
                    b'u' => {
                        if i + 5 > b.len() { return None; }
                        let mut cp = u32::from_str_radix(std::str::from_utf8(&b[i + 1..i + 5]).ok()?, 16).ok()?;
                        i += 4;
                        if (0xD800..=0xDBFF).contains(&cp) && i + 7 <= b.len()
                            && b[i + 1] == b'\\' && b[i + 2] == b'u'
                        {
                            let lo = u32::from_str_radix(std::str::from_utf8(&b[i + 3..i + 7]).ok()?, 16).ok()?;
                            if (0xDC00..=0xDFFF).contains(&lo) {
                                cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                                i += 6;
                            }
                        }
                        out.push(char::from_u32(cp)?);
                    }
                    _ => return None,
                }
                i += 1;
            }
            _ => {
                let c = s[i..].chars().next()?;
                out.push(c);
                i += c.len_utf8();
            }
        }
    }
    None
}

pub fn compile(project: &Path, gcc: &Path, job: u64, mut log: impl FnMut(String)) -> Result<PathBuf, String> {
    let (gcc, objcopy) = resolve_tools(gcc)?;
    let project = absolute(project)?;
    if !project.is_dir() { return Err(format!("project not found: {}", project.display())); }
    let build_root = project.join("build");
    fs::create_dir_all(&build_root).map_err(|e| format!("create {}: {e}", build_root.display()))?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| format!("clock: {e}"))?.as_nanos();
    let out = build_root.join(format!("job-{job}-{stamp}"));
    fs::create_dir(&out).map_err(|e| format!("create fresh output {}: {e}", out.display()))?;

    let inputs = capture_inputs(&project)?;
    let fp = fingerprint(&project, &inputs.all)?;
    log(format!(
        "project_id={} job={} fingerprint={} c={} s={} headers={} ld={}",
        project.display(), job, fp, inputs.c.len(), inputs.s.len(), inputs.headers.len(), inputs.ld
    ));
    log(format!("output_dir={}", out.display()));

    let flags=inputs.profile.flags(&project)?;
    log(format!("Profile {} {:?}", if inputs.profile.debug {"Debug"}else{"Release"},flags));
    let mut objects = Vec::new();
    let device=inputs.profile.device();
    log(format!("Target {} / {} / {}",device.name,device.define,inputs.profile.probe_name()));
    let mut files=inputs.c.clone();
    if let Some(m)=&inputs.profile.pins{
        let path=out.join("wb_gpio.c");
        fs::write(&path,crate::pins::generate(m,inputs.profile.clocks)?).map_err(|e|e.to_string())?;
        files.push(rel(&project,&path));
    }
    for (idx, rel) in files.iter().enumerate() {
        let obj = out.join(object_name(idx, rel));
        let mut args: Vec<OsString> = common(&inputs.profile).iter().map(|s| OsString::from(*s)).collect();
        args.extend(flags.iter().map(OsString::from));
        args.extend(CFLAGS.iter().map(|s| OsString::from(*s)));
        for a in ["-c", rel.as_str(), "-o"] { args.push(OsString::from(a)); }
        args.push(obj.clone().into_os_string());
        run(&gcc, &args, &project, &format!("C {rel}"), &mut log)?;
        verify_nonempty(&obj, "object")?;
        objects.push(obj);
    }
    let mut assembly=inputs.s.clone();
    if device.define=="STM32F103xE" || inputs.profile.pins.is_some(){
        let startup=assembly.iter_mut().find(|s|s.eq_ignore_ascii_case("Core/Startup/startup_stm32f103xb.s")).ok_or("无法匹配模板启动文件")?;
        let mut asm=fs::read_to_string(project.join(&*startup)).map_err(|e|e.to_string())?;
        if device.define=="STM32F103xE"{asm=crate::vectors::adapt(&asm)?;}
        if inputs.profile.pins.is_some(){
            if asm.lines().filter(|l|l.trim()=="bl main").count()!=1{return Err("无法定位唯一 main 入口".into())}
            asm=asm.lines().map(|l|if l.trim()=="bl main"{"  bl wb_gpio_init\n  bl main"}else{l}).collect::<Vec<_>>().join("\n")+"\n";
        }
        let file=out.join("wb_startup.s");
        fs::write(&file,asm).map_err(|e|e.to_string())?;
        *startup=rel(&project,&file);
    }
    for (offset, rel) in assembly.iter().enumerate() {
        let obj = out.join(object_name(files.len() + offset, rel));
        let mut args: Vec<OsString> = common(&inputs.profile).iter().map(|s| OsString::from(*s)).collect();
        for a in ["-g3", "-x", "assembler-with-cpp", "-c", rel.as_str(), "-o"] {
            args.push(OsString::from(a));
        }
        args.push(obj.clone().into_os_string());
        run(&gcc, &args, &project, &format!("ASM {rel}"), &mut log)?;
        verify_nonempty(&obj, "object")?;
        objects.push(obj);
    }

    let stem=if inputs.profile.output.is_empty(){"firmware"}else{&inputs.profile.output};
    let elf = out.join(format!("{stem}.elf"));
    let hex = out.join(format!("{stem}.hex"));
    let bin = out.join(format!("{stem}.bin"));
    let mut link_args: Vec<OsString> = objects.iter().map(|p| p.clone().into_os_string()).collect();
    let ld_arg=if let Some(fields)=&inputs.profile.regions(){
        let base=fs::read_to_string(project.join(&inputs.ld)).map_err(|e|e.to_string())?;
        let derived=crate::layout_map::derive_for(&base,fields,device)?;
        let file=out.join("target.ld");
        fs::write(&file,derived).map_err(|e|e.to_string())?;
        log(format!("IROM {} + {}  IRAM {} + {}",fields[0],fields[1],fields[2],fields[3]));
        format!("-T{}",rel(&project,&file))
    }else{format!("-T{}",inputs.ld)};
    for a in ["-mcpu=cortex-m3", "-mthumb", &ld_arg, "-Wl,--gc-sections"] {
        link_args.push(OsString::from(a));
    }
    link_args.push(OsString::from(format!("-Wl,-Map={}", out.join(format!("{stem}.map")).display())));
    for a in ["-Wl,--print-memory-usage", "-Wl,--no-warn-rwx-segments", "-specs=nano.specs", "-o"] {
        link_args.push(OsString::from(a));
    }
    link_args.push(elf.clone().into_os_string());
    local_runtime(&gcc, &project, &out, &mut link_args)?;
    run(&gcc, &link_args, &project, &format!("LINK {stem}.elf"), &mut log)?;
    verify_nonempty(&elf, "ELF")?;

    let hex_args = vec![
        OsString::from("-O"), OsString::from("ihex"),
        elf.clone().into_os_string(), hex.clone().into_os_string(),
    ];
    run(&objcopy, &hex_args, &project, &format!("OBJCOPY {stem}.hex"), &mut log)?;
    verify_nonempty(&hex, "HEX")?;
    let bin_args = vec![
        OsString::from("-O"), OsString::from("binary"),
        elf.clone().into_os_string(), bin.clone().into_os_string(),
    ];
    run(&objcopy, &bin_args, &project, &format!("OBJCOPY {stem}.bin"), &mut log)?;
    verify_nonempty(&bin, "BIN")?;

    let current = capture_inputs(&project)?;
    let after = fingerprint(&project, &current.all)?;
    if after != fp || current.all != inputs.all {
        return Err(format!(
            "inputs changed during build (before {fp}, after {after}); refusing to publish {}",
            out.display()
        ));
    }
    seal(&elf, &fp)?;
    log(format!("publish {stem}.elf={}", elf.display()));
    Ok(elf)
}

struct Inputs { profile:crate::profile::Profile, c: Vec<String>, s: Vec<String>, headers: Vec<String>, ld: String, all: Vec<String> }

fn capture_inputs(project: &Path) -> Result<Inputs, String> {
    let profile=crate::profile::Profile::load(project)?;
    profile.flags(project)?;
    let groups=crate::group::Groups::load(project)?;
    let mut c=sources(project,&profile,&groups)?;
    c.retain(|file|!profile.excluded(file) && !groups.excluded.contains(file));
    let extra:Vec<_>=profile.sources.split(';').map(str::trim).filter(|s|!s.is_empty()).collect();
    let s = list_dir(project, "Core/Startup", "s")?;
    if c.is_empty() { return Err(format!("no .c inputs in {}", project.join("Core/Src").display())); }
    if s.is_empty() { return Err(format!("no .s inputs in {}", project.join("Core/Startup").display())); }
    let mut hp = Vec::new();
    for d in ["Core/Inc", "Drivers/CMSIS"] {
        let dir = project.join(d);
        if !dir.is_dir() { return Err(format!("missing input directory: {}", dir.display())); }
        walk(&dir, "h", &mut hp)?;
    }
    for dir in extra { walk(&project.join(dir),"h",&mut hp)?; }
    for dir in profile.includes.split(';').map(str::trim).filter(|s|!s.is_empty()){
        walk(&project.join(dir),"h",&mut hp)?;
    }
    for dir in c.iter().filter_map(|src|Path::new(src).parent()).collect::<std::collections::BTreeSet<_>>(){
        for header in list_dir(project,&dir.to_string_lossy(),"h")? {hp.push(project.join(header));}
    }
    let mut headers: Vec<String> = hp.iter().map(|p| rel(project, p)).collect();
    headers.sort(); headers.dedup();
    let ld = "STM32F103C8_FLASH.ld".to_owned();
    if !project.join(&ld).is_file() {
        return Err(format!("missing linker script: {}", project.join(&ld).display()));
    }
    let mut all = Vec::new();
    all.extend(c.iter().cloned());
    all.extend(s.iter().cloned());
    all.extend(headers.iter().cloned());
    all.push(ld.clone());
    if project.join(".stm32-groups").is_file(){all.push(".stm32-groups".into());}
    if project.join(".target-build").is_file(){all.push(".target-build".into());}else if project.join(".pc13-build").is_file(){ all.push(".pc13-build".into()); }
    all.sort(); all.dedup();
    Ok(Inputs { profile,c, s, headers, ld, all })
}

fn list_dir(project: &Path, sub: &str, ext: &str) -> Result<Vec<String>, String> {
    let dir = project.join(sub);
    if !dir.is_dir() { return Err(format!("missing input directory: {}", dir.display())); }
    let mut v = Vec::new();
    for e in fs::read_dir(&dir).map_err(|e| format!("read_dir {}: {e}", dir.display()))? {
        let p = e.map_err(|e| format!("read_dir {}: {e}", dir.display()))?.path();
        if p.is_file() && p.extension().and_then(|x| x.to_str()) == Some(ext) {
            if p.is_symlink() || !p.canonicalize().map_err(|e|e.to_string())?.starts_with(project.canonicalize().map_err(|e|e.to_string())?){
                return Err(format!("linked source not supported: {}",p.display()));
            }
            v.push(rel(project, &p));
        }
    }
    v.sort();
    Ok(v)
}

fn walk(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) -> Result<(), String> {
    for e in fs::read_dir(dir).map_err(|e| format!("read_dir {}: {e}", dir.display()))? {
        let p = e.map_err(|e| format!("read_dir {}: {e}", dir.display()))?.path();
        if p.is_symlink() {return Err(format!("linked input not supported: {}",p.display()));}
        #[cfg(windows)] {
            use std::os::windows::fs::MetadataExt;
            if p.symlink_metadata().map_err(|e| e.to_string())?.file_attributes() & 0x400 != 0 {return Err(format!("linked input not supported: {}",p.display()));}
        }
        if p.is_dir() {
            walk(&p, ext, out)?;
        } else if p.is_file() && p.extension().and_then(|x| x.to_str()) == Some(ext) {
            out.push(p);
        }
    }
    Ok(())
}

fn rel(project: &Path, path: &Path) -> String {
    let p = path.strip_prefix(project).unwrap_or(path);
    p.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

fn fingerprint(project: &Path, files: &[String]) -> Result<String, String> {
    let mut h = 0xcbf29ce484222325u64;
    for rel in files {
        let p = project.join(rel);
        let data = fs::read(&p).map_err(|e| format!("read input {}: {e}", p.display()))?;
        feed(&mut h, rel.as_bytes());
        feed(&mut h, &(data.len() as u64).to_le_bytes());
        feed(&mut h, &data);
    }
    Ok(format!("{h:016x}"))
}

fn feed(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x100000001b3);
    }
}

fn object_name(index: usize, rel: &str) -> String {
    let stem = Path::new(rel).file_stem().and_then(|s| s.to_str()).unwrap_or("src");
    let stem: String = stem.chars().map(|c| {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }
    }).collect();
    format!("{index:04}-{stem}.o")
}

fn resolve_tools(gcc: &Path) -> Result<(PathBuf, PathBuf), String> {
    let g = if gcc.is_dir() { gcc.join("arm-none-eabi-gcc.exe") } else { gcc.to_path_buf() };
    let gcc = absolute(&g)?;
    if !gcc.is_file() { return Err(format!("gcc not found: {}", gcc.display())); }
    let objcopy = gcc.parent().ok_or("gcc path has no parent")?.join("arm-none-eabi-objcopy.exe");
    if !objcopy.is_file() { return Err(format!("objcopy not found: {}", objcopy.display())); }
    Ok((gcc, objcopy))
}

fn absolute(p: &Path) -> Result<PathBuf, String> {
    if p.is_absolute() {
        Ok(p.to_path_buf())
    } else {
        Ok(env::current_dir().map_err(|e| format!("current_dir: {e}"))?.join(p))
    }
}

fn run(program: &Path, args: &[OsString], cwd: &Path, stage: &str, log: &mut impl FnMut(String)) -> Result<(), String> {
    let args: Vec<OsString> = args.iter().map(|a| { let s = a.to_string_lossy(); let rel = |p: &Path| p.strip_prefix(cwd).ok().map(|r| r.to_string_lossy().replace('\\', "/")); if let Some(raw) = s.strip_prefix("-Wl,-Map=") { if let Some(r) = rel(Path::new(raw)) { return OsString::from(format!("-Wl,-Map={}", r)); } } else if Path::new(a.as_os_str()).is_absolute() { if let Some(r) = rel(Path::new(a.as_os_str())) { return OsString::from(r); } } a.clone() }).collect(); let args = args.as_slice(); log(format!("[{stage}] {:?} {:?}", program, args));
    let mut cmd = Command::new(program);
    cmd.args(args).current_dir(cwd)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().map_err(|e| format!("{stage}: failed to start {}: {e}", program.display()))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !stdout.trim().is_empty() { log(format!("[{stage}] stdout: {}", stdout.trim_end())); }
    if !stderr.trim().is_empty() { log(format!("[{stage}] stderr: {}", stderr.trim_end())); }
    log(format!("[{stage}] exit status: {}", out.status));
    if out.status.success() { return Ok(()); }
    let mut msg = format!("{stage} failed (exit status {})", out.status);
    if !stderr.trim().is_empty() { msg.push_str(": "); msg.push_str(stderr.trim()); }
    if !stdout.trim().is_empty() { msg.push_str(" | stdout: "); msg.push_str(stdout.trim()); }
    Err(msg)
}

fn verify_nonempty(p: &Path, what: &str) -> Result<(), String> {
    let m = fs::metadata(p).map_err(|e| format!("{what} missing at {}: {e}", p.display()))?;
    if !m.is_file() || m.len() == 0 {
        return Err(format!("{what} is empty: {}", p.display()));
    }
    Ok(())
}

fn stamp_path(elf: &Path) -> std::path::PathBuf {
    let mut s = elf.as_os_str().to_os_string();
    s.push(".stamp");
    std::path::PathBuf::from(s)
}

fn artifact_hash(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    feed(&mut h, bytes);
    format!("{:016x}", h)
}

fn seal(elf: &Path, fp: &str) -> Result<(), String> {
    let bytes = fs::read(elf).map_err(|e| format!("seal: read {}: {e}", elf.display()))?;
    let body = format!("fp {}\nbin {}\nimage {}\n", fp.trim(), artifact_hash(&bytes),artifact_hash(&fs::read(elf.with_extension("bin")).map_err(|e|e.to_string())?));
    let path = stamp_path(elf);
    fs::write(&path, body).map_err(|e| format!("seal: write {}: {e}", path.display()))
}

pub fn validate_artifact(project: &Path, elf: &Path) -> Result<(), String> {
    let bytes = fs::read(elf).map_err(|e| format!("artifact {}: {e}", elf.display()))?;
    validate_bytes(project, elf, &bytes)
}

pub fn validate_bytes(project: &Path, elf: &Path, bytes: &[u8]) -> Result<(), String> {
    if bytes.is_empty() {
        return Err(format!("artifact {} is empty", elf.display()));
    }
    if !bytes.starts_with(b"\x7fELF") {
        return Err(format!("artifact {} is not an ELF image", elf.display()));
    }
    let path = stamp_path(elf);
    let text = fs::read_to_string(&path).map_err(|e| format!("stamp {}: {e}", path.display()))?;
    let field = |key: &str| -> Option<String> {
        text.lines()
            .find_map(|line| line.strip_prefix(key).map(|v| v.trim().to_string()))
    };
    let fp = field("fp ").ok_or_else(|| format!("stamp {} lacks fp", path.display()))?;
    let bin = field("bin ").ok_or_else(|| format!("stamp {} lacks bin", path.display()))?;
    let inputs = capture_inputs(project)?;
    if fingerprint(project, &inputs.all)? != fp {
        return Err(format!("sources changed since seal of {}", elf.display()));
    }
    if artifact_hash(&bytes) != bin {
        return Err(format!("artifact {} changed since seal", elf.display()));
    }
    Ok(())
}

fn local_runtime(gcc: &Path, project: &Path, out: &Path, args: &mut Vec<OsString>) -> Result<(), String> {
    if gcc.to_string_lossy().is_ascii() {
        return Ok(());
    }

    let root = gcc.parent().and_then(Path::parent).ok_or("bad gcc path")?;
    let src1 = root.join("lib/gcc/arm-none-eabi/15.2.1/thumb/v7-m/nofp");
    let src2 = root.join("arm-none-eabi/lib/thumb/v7-m/nofp");
    let runtime = out.join("runtime");
    fs::create_dir_all(&runtime).map_err(|e| e.to_string())?;

    let groups: [(&Path, &[&str]); 2] = [
        (&src1, &["crti.o", "crtbegin.o", "crtend.o", "crtn.o", "libgcc.a"]),
        (&src2, &["crt0.o", "libc.a", "libc_nano.a", "libm.a", "libm_nano.a"]),
    ];
    for (dir, files) in groups {
        for f in files {
            fs::copy(dir.join(f), runtime.join(f)).map_err(|e| format!("{}: {}", f, e))?;
        }
    }

    let rel = out.strip_prefix(project).map_err(|e| e.to_string())?;
    let rel = rel.join("runtime").to_string_lossy().replace('\\', "/");
    // Windows ld loses non-ASCII paths to GCC startup objects even with -B.
    // Keep the installed Cortex-M3 startup order and the project startup assembly.
    let runtime_object = |name:&str| OsString::from(format!("{rel}/{name}"));
    args.splice(0..0, ["crti.o","crtbegin.o","crt0.o"].map(runtime_object));
    args.extend(["crtend.o","crtn.o"].map(runtime_object));
    args.push(OsString::from("-nostartfiles"));
    args.push(OsString::from(format!("-L{}", rel)));
    Ok(())
}

pub fn sealed_image(elf:&Path)->Result<Vec<u8>,String>{
 let data=fs::read(elf.with_extension("bin")).map_err(|e|e.to_string())?;
 let stamp=fs::read_to_string(stamp_path(elf)).map_err(|e|e.to_string())?;
 if !(8..=524288).contains(&data.len()) || !stamp.lines().any(|l|l==format!("image {}",artifact_hash(&data))) {return Err("BIN 已变化，请重新构建".into())}
 Ok(data)
}

pub fn sources(root:&Path,profile:&crate::profile::Profile,groups:&crate::group::Groups)->Result<Vec<String>,String>{
    let mut files=list_dir(root,"Core/Src","c")?;
    for dir in profile.sources.split(';').map(str::trim).filter(|s|!s.is_empty()){
        files.extend(list_dir(root,dir,"c")?);
    }
    for (path,group) in &groups.placed{
        if group.is_empty(){files.retain(|p|p!=path);}
        else if !files.contains(path) {files.push(path.clone());}
    }
    for path in &files{check_source(root,path)?;}
    Ok(files)
}
pub fn check_source(root:&Path,path:&str)->Result<(),String>{
    if !path.ends_with(".c") || path.starts_with(['-','@']) || path.contains([':', '\\']) || path.split('/').any(|x|x.is_empty()||x.starts_with('.')||x.eq_ignore_ascii_case("build")){
        return Err("请输入工程内的 C 文件相对路径，例如 BSP/input.c".into());
    }
    let mut target=root.to_owned();
    for part in path.split('/'){
        target.push(part);
        let m=target.symlink_metadata().map_err(|e|format!("{path}: {e}"))?;
        #[cfg(windows)] {
            use std::os::windows::fs::MetadataExt;
            if m.file_attributes()&0x400!=0{return Err("暂不支持符号链接".into())}
        }
        if m.is_symlink(){return Err("暂不支持符号链接".into())}
    }
    if !target.is_file(){return Err("不是有效的源文件".into())}
    Ok(())
}
pub fn dependencies(root:&Path,path:&str)->Result<Vec<String>,String>{
    check_source(root,path)?;
    let cfg=crate::profile::Profile::load(root)?;
    let flags=cfg.flags(root)?;
    let mut cmd=Command::new(gcc_bin()?);
    #[cfg(windows)] cmd.creation_flags(CREATE_NO_WINDOW);
    let out=cmd.current_dir(root).args(common(&cfg)).args(flags).args(CFLAGS)
        .args(["-MM","-MT","unit",path]).output().map_err(|e|e.to_string())?;
    if !out.status.success(){return Err(String::from_utf8_lossy(&out.stderr).into_owned())}
    let base=root.canonicalize().map_err(|e|e.to_string())?;
    let mut headers=Vec::new();
    for name in crate::deps::parse(&String::from_utf8_lossy(&out.stdout)){
        let Ok(real)=root.join(&name).canonicalize() else{continue};
        if real.starts_with(&base)&&real.is_file(){
            let key=rel(&base,&real);
            if key!=path && !headers.contains(&key){headers.push(key);}
        }
    }
    Ok(headers)
}

pub fn preview(project:&Path)->Result<crate::manifest::Plan,String>{
    let inputs=capture_inputs(project)?;
    let groups=crate::group::Groups::load(project)?;
    let mut excluded=groups.excluded;
    for file in list_dir(project,"Core/Src","c")? {
        if inputs.profile.excluded(&file) {excluded.insert(file);}
    }
    let mut flags:Vec<String>=common(&inputs.profile).iter().map(|s|s.to_string()).collect();
    flags.extend(inputs.profile.flags(project)?);
    flags.extend(CFLAGS.iter().map(|s|s.to_string()));
    let output=if inputs.profile.output.is_empty(){"firmware".into()}else{inputs.profile.output};
    Ok(crate::manifest::Plan{c:inputs.c,asm:inputs.s,ld:inputs.ld,flags,output,excluded:excluded.into_iter().collect()})
}

pub fn syntax(root: &Path, path: &Path, text: &str) -> Result<Vec<String>, String> {
    let rel = if path.is_absolute() {
        path.strip_prefix(root)
            .map_err(|_| format!("path is outside project root: {}", path.display()))?
    } else {
        path
    };
    let rel_slash = rel.to_string_lossy().replace('\\', "/");
    let parent = rel
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| ".".to_string());

    let gcc=gcc_bin()?;
    let cfg=crate::profile::Profile::load(root)?;
    let profile_flags = cfg.flags(root)?;

    let mut cmd = Command::new(&gcc);
    cmd.current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .arg("-fsyntax-only")
        .arg("-x")
        .arg("c")
        .arg("-iquote")
        .arg(parent.as_str())
        .args(common(&cfg))
        .args(profile_flags.iter().map(|s| s.as_str()))
        .args(CFLAGS)
        .args(["-fmax-errors=12","-fno-diagnostics-show-caret","-fdiagnostics-column-unit=display","-ftabstop=1"])
        .arg("-fdiagnostics-color=never")
        .arg("-");

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to start {}: {}", gcc.display(), e))?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "failed to open gcc stdin".to_string())?;
    let input = text.as_bytes().to_vec();
    let writer = std::thread::spawn(move || {
        use std::io::Write;
        let _ = stdin.write_all(&input);
    });

    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "failed to open gcc stderr".to_string())?;
    let reader = std::thread::spawn(move || {
        use std::io::Read;
        let mut stderr = stderr;
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        buf
    });

    let start = std::time::Instant::now();
    let timeout = std::time::Duration::from_secs(8);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("arm-none-eabi-gcc syntax check timed out after 8s".to_string());
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("failed to wait for arm-none-eabi-gcc: {e}"));
            }
        }
    };

    let _ = writer.join();
    let stderr_bytes = reader
        .join()
        .map_err(|_| "failed to read arm-none-eabi-gcc diagnostics".to_string())?;
    let stderr_text = String::from_utf8_lossy(&stderr_bytes);

    let mut diagnostics = Vec::new();
    for line in stderr_text.lines() {
        if line.contains("error:") || line.contains("warning:") {
            diagnostics.push(line.replace("<stdin>", &rel_slash));
        }
    }

    if !status.success() && diagnostics.is_empty() {
        let raw = stderr_text.trim();
        if raw.is_empty() {
            return Err(format!(
                "arm-none-eabi-gcc failed with {status} and no diagnostics"
            ));
        }
        return Err(format!("arm-none-eabi-gcc failed with {status}: {raw}"));
    }

    Ok(diagnostics)
}
