use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let icon = "assets/icon-v2/workbench.ico";
    println!("cargo:rerun-if-changed={icon}");
    println!("cargo:rerun-if-env-changed=WINDRES");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::copy(icon, out.join("workbench.ico")).unwrap();
    fs::write(out.join("workbench.rc"), "1 ICON \"workbench.ico\"\n").unwrap();
    let (mut compiler, object) = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let mut rc = Command::new("rc.exe");
        rc.args(["/nologo", "/foworkbench.res", "workbench.rc"]);
        (rc, "workbench.res")
    } else {
        let mut rc = Command::new(env::var_os("WINDRES").unwrap_or_else(|| "windres".into()));
        rc.args(["-J", "rc", "-O", "coff", "-i", "workbench.rc", "-o", "workbench.o"]);
        (rc, "workbench.o")
    };
    let status = compiler.current_dir(&out).status().expect("Windows resource compiler unavailable");
    assert!(status.success(), "Windows icon resource compilation failed");
    println!("cargo:rustc-link-arg-bin=stm32-workbench={}", out.join(object).display());
}
