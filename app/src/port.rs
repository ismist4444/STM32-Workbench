// port.rs — Windows 串口辅助模块（Rust 2021，windows 0.58）
use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use windows::Win32::Devices::Communication::{
    GetCommState, SetCommState, SetCommTimeouts, COMMTIMEOUTS, DCB,
};
use windows::Win32::Foundation::HANDLE;

#[link(name = "kernel32")]
extern "system" {
    fn QueryDosDeviceW(lpDeviceName: *const u16, lpTargetPath: *mut u16, ucchMax: u32) -> u32;
}

fn parse_com(name: &str) -> Option<u16> {
    let digits = name.strip_prefix("COM")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if digits.len() > 1 && digits.starts_with('0') {
        return None;
    }
    let n: u16 = digits.parse().ok()?;
    (1..=256).contains(&n).then_some(n)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn open(name: &str, baud: u32) -> Result<File, String> {
    let n = parse_com(name).ok_or_else(|| "串口名无效：仅支持 COM1..COM256".to_string())?;
    if baud == 0 {
        return Err("波特率无效：不能为 0".to_string());
    }

    let path = format!(r"\\.\COM{}", n);
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(&path)
        .map_err(|e| format!("打开串口 {} 失败: {}", name, e))?;

    unsafe {
        let h: HANDLE = HANDLE(file.as_raw_handle());

        let mut dcb: DCB = std::mem::zeroed();
        dcb.DCBlength = std::mem::size_of::<DCB>() as u32;
        GetCommState(h, &mut dcb)
            .map_err(|e| format!("读取串口 {} 配置失败: {}", name, e))?;

        dcb.DCBlength = std::mem::size_of::<DCB>() as u32;
        dcb.BaudRate = baud;
        dcb._bitfield = 1; // 仅 fBinary；禁用 DTR/RTS/流控
        dcb.ByteSize = 8;
        dcb.Parity = windows::Win32::Devices::Communication::NOPARITY; // NOPARITY
        dcb.StopBits = windows::Win32::Devices::Communication::ONESTOPBIT; // ONESTOPBIT
        SetCommState(h, &dcb)
            .map_err(|e| format!("设置串口 {} 配置失败: {}", name, e))?;

        let timeouts = COMMTIMEOUTS {
            ReadIntervalTimeout: 25,
            ReadTotalTimeoutMultiplier: 0,
            ReadTotalTimeoutConstant: 25,
            WriteTotalTimeoutMultiplier: 0,
            WriteTotalTimeoutConstant: 500,
        };
        SetCommTimeouts(h, &timeouts)
            .map_err(|e| format!("设置串口 {} 超时失败: {}", name, e))?;
    }

    Ok(file)
}

pub fn list() -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = [0u16; 260];

    for n in 1..=256u16 {
        let name = format!("COM{}", n);
        let wname = wide(&name);
        let ok = unsafe {
            QueryDosDeviceW(wname.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) != 0
        };
        if ok {
            out.push(name);
        }
    }

    out
}

#[test]
fn names(){
 for bad in ["", "COM0","COM01","COM257","COM1/","COM1 ","LOOP"]{assert!(parse_com(bad).is_none());}
 assert_eq!(parse_com("COM256"),Some(256));
}
