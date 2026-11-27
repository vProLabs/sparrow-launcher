//! Windows backend: DPAPI around a file in the launcher config dir.

use super::*;
use std::ffi::c_void;
use std::path::PathBuf;

const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

#[repr(C)]
struct DataBlob {
    cb_data: u32,
    pb_data: *mut u8,
}

#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(
        data_in: *const DataBlob,
        description: *const u16,
        entropy: *const DataBlob,
        reserved: *mut c_void,
        prompt: *const c_void,
        flags: u32,
        data_out: *mut DataBlob,
    ) -> i32;
    fn CryptUnprotectData(
        data_in: *const DataBlob,
        description: *mut *mut u16,
        entropy: *const DataBlob,
        reserved: *mut c_void,
        prompt: *const c_void,
        flags: u32,
        data_out: *mut DataBlob,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(mem: *mut c_void) -> *mut c_void;
}

fn secure_dir() -> AppResult<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| AppError::Config("APPDATA is not set".into()))?;
    let dir = base.join("SparrowLauncher").join("secure");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn blob_path(account: &str) -> AppResult<PathBuf> {
    let safe: String = account
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe.is_empty() {
        return Err(AppError::InvalidInput("empty secure account key".into()));
    }
    Ok(secure_dir()?.join(format!("{safe}.bin")))
}

fn protect(data: &[u8]) -> AppResult<Vec<u8>> {
    let input = DataBlob {
        cb_data: data.len() as u32,
        pb_data: data.as_ptr() as *mut u8,
    };
    let mut output = DataBlob {
        cb_data: 0,
        pb_data: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err(AppError::Auth(format!(
            "DPAPI protect failed: {}",
            std::io::Error::last_os_error()
        )));
    }
    let bytes = unsafe {
        let slice = std::slice::from_raw_parts(output.pb_data, output.cb_data as usize);
        let v = slice.to_vec();
        LocalFree(output.pb_data as *mut c_void);
        v
    };
    Ok(bytes)
}

fn unprotect(data: &[u8]) -> AppResult<Vec<u8>> {
    let input = DataBlob {
        cb_data: data.len() as u32,
        pb_data: data.as_ptr() as *mut u8,
    };
    let mut output = DataBlob {
        cb_data: 0,
        pb_data: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err(AppError::Auth(format!(
            "DPAPI unprotect failed: {}",
            std::io::Error::last_os_error()
        )));
    }
    let bytes = unsafe {
        let slice = std::slice::from_raw_parts(output.pb_data, output.cb_data as usize);
        let v = slice.to_vec();
        LocalFree(output.pb_data as *mut c_void);
        v
    };
    Ok(bytes)
}

pub fn is_available() -> bool {
    true
}

pub fn store(_service: &str, account: &str, secret: &str) -> AppResult<()> {
    if secret.is_empty() {
        return Err(AppError::InvalidInput(
            "refusing to store empty secret".into(),
        ));
    }
    let path = blob_path(account)?;
    let blob = protect(secret.as_bytes())?;
    // Unique temp name + fsync + atomic rename; a predictable `.tmp` path
    // could be pre-created or swapped by another same-user process.
    crate::persistence::storage::write_bytes_atomic(&path, &blob)
}

pub fn load(_service: &str, account: &str) -> AppResult<Option<String>> {
    let path = blob_path(account)?;
    let blob = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(AppError::Io(e)),
    };
    let plain = unprotect(&blob)?;
    let s = String::from_utf8(plain)
        .map_err(|_| AppError::Auth("stored secret is not valid UTF-8".into()))?;
    Ok(if s.is_empty() { None } else { Some(s) })
}

pub fn delete(_service: &str, account: &str) -> AppResult<()> {
    let path = blob_path(account)?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(AppError::Io(e)),
    }
}
