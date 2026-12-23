#[cfg(windows)]
mod cng {
    use std::ffi::c_void;
    pub type Handle = *mut c_void;
    pub type NtStatus = i32;
    pub const SHA256_ALG: [u16; 7] = [0x53, 0x48, 0x41, 0x32, 0x35, 0x36, 0];
    #[link(name = "bcrypt")]
    #[allow(non_snake_case)]
    extern "system" {
        pub fn BCryptOpenAlgorithmProvider(ph: *mut Handle, alg: *const u16, imp: *const u16, flags: u32) -> NtStatus;
        pub fn BCryptCloseAlgorithmProvider(h: Handle, flags: u32) -> NtStatus;
        pub fn BCryptHash(h: Handle, secret: *mut u8, secret_len: u32, input: *mut u8, input_len: u32, output: *mut u8, output_len: u32) -> NtStatus;
    }
}

#[cfg(windows)]
fn cng_hash(data: &[u8], out: &mut [u8; 32]) -> Result<(), String> {
    use cng::*;
    let len = u32::try_from(data.len()).map_err(|_| "input exceeds u32 length".to_string())?;
    let mut algo: Handle = std::ptr::null_mut();
    unsafe {
        let st = BCryptOpenAlgorithmProvider(&mut algo, SHA256_ALG.as_ptr(), std::ptr::null(), 0);
        if st < 0 { return Err(format!("BCryptOpenAlgorithmProvider failed: 0x{:08X}", st as u32)); }
        if algo.is_null() { return Err("BCryptOpenAlgorithmProvider returned null handle".to_string()); }
        let hr = BCryptHash(algo, std::ptr::null_mut(), 0, data.as_ptr() as *mut u8, len, out.as_mut_ptr(), 32);
        let cr = BCryptCloseAlgorithmProvider(algo, 0);
        if hr < 0 { return Err(format!("BCryptHash failed: 0x{:08X}", hr as u32)); }
        if cr < 0 { return Err(format!("BCryptCloseAlgorithmProvider failed: 0x{:08X}", cr as u32)); }
    }
    Ok(())
}

#[cfg(not(windows))]
fn cng_hash(_data: &[u8], _out: &mut [u8; 32]) -> Result<(), String> {
    Err("SHA-256 requires Windows CNG (bcrypt.dll)".to_string())
}

pub fn sha256(data: &[u8]) -> Result<String, String> {
    let mut digest = [0u8; 32];
    cng_hash(data, &mut digest)?;
    let mut hex = String::with_capacity(64);
    for byte in digest {
        hex.push_str(&format!("{:02x}", byte));
    }
    Ok(hex)
}

#[cfg(test)]
mod tests {
    use super::sha256;

    #[test]
    fn known_answers() {
        if cfg!(windows) {
            assert_eq!(sha256(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
            assert_eq!(sha256(b"").unwrap(), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        } else {
            assert!(sha256(b"abc").is_err());
        }
    }
}
