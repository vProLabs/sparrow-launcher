//! Machine plus user bound envelope key.
//!
//! The 32 byte key is SHA-256 over a domain separation string plus stable
//! machine and user material, cached in memory for the process lifetime.
//! Linux reads `/etc/machine-id`, the dbus fallback and the hostname file.
//! Windows mixes the registry `MachineGuid` (when readable) with computer
//! and user name environment. Both platforms also mix common user and host
//! environment values, so a keyring file or DPAPI blob copied to another
//! machine or user fails to open there.
//!
//! Honest limits: this stops stolen file exfiltration, not same user
//! malware. Code already running as the user can read the same machine id
//! files and environment and derive the same key, then ask the OS store
//! for the envelope. The OS store (libsecret keyring, DPAPI user scope)
//! is the real access control, this envelope is a second layer that makes
//! offline copies useless elsewhere and forces re sign in on migration.

use sha2::{Digest, Sha256};
use std::sync::OnceLock;

static CACHED_KEY: OnceLock<[u8; 32]> = OnceLock::new();

/// Return the cached machine plus user bound key, deriving once.
pub fn machine_key() -> [u8; 32] {
    *CACHED_KEY.get_or_init(derive_key)
}

fn mix_bytes(h: &mut Sha256, tag: &[u8], value: &[u8]) {
    let trimmed: Vec<u8> = value
        .iter()
        .copied()
        .skip_while(|b| b.is_ascii_whitespace())
        .collect();
    let mut end = trimmed.len();
    while end > 0 && trimmed[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    if end == 0 {
        return;
    }
    h.update([0u8]);
    h.update(tag);
    h.update([0u8]);
    h.update(&trimmed[..end]);
}

fn mix_file(h: &mut Sha256, tag: &[u8], path: &str) {
    if let Ok(raw) = std::fs::read(path) {
        mix_bytes(h, tag, &raw);
    }
}

fn mix_env(h: &mut Sha256, tag: &[u8], name: &str) {
    if let Ok(v) = std::env::var(name) {
        mix_bytes(h, tag, v.as_bytes());
    }
}

#[cfg(target_os = "windows")]
fn machine_guid_registry() -> Vec<u8> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    const HKEY_LOCAL_MACHINE: *mut c_void = 0x80000002 as *mut c_void;
    const KEY_READ: u32 = 0x20019;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            hkey: *mut c_void,
            subkey: *const u16,
            options: u32,
            access: u32,
            out: *mut *mut c_void,
        ) -> i32;
        fn RegQueryValueExW(
            key: *mut c_void,
            name: *const u16,
            reserved: *mut u32,
            kind: *mut u32,
            data: *mut u8,
            size: *mut u32,
        ) -> i32;
        fn RegCloseKey(key: *mut c_void) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain([0]).collect()
    }

    // Any failure falls back to environment material, never an error.
    unsafe {
        let subkey = wide("SOFTWARE\\Microsoft\\Cryptography");
        let mut key: *mut c_void = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut key) != 0
            || key.is_null()
        {
            return Vec::new();
        }
        let name = wide("MachineGuid");
        let mut kind = 0u32;
        let mut size = 0u32;
        let probe = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            std::ptr::null_mut(),
            &mut size,
        );
        if probe != 0 || (kind != REG_SZ && kind != REG_EXPAND_SZ) || size == 0 || size > 512 {
            RegCloseKey(key);
            return Vec::new();
        }
        let mut raw = vec![0u8; size as usize];
        let read = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            raw.as_mut_ptr(),
            &mut size,
        );
        RegCloseKey(key);
        if read != 0 {
            return Vec::new();
        }
        let units: Vec<u16> = raw
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
        String::from_utf16_lossy(&units[..end])
            .trim()
            .as_bytes()
            .to_vec()
    }
}

fn derive_key() -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"sparrow-launcher refresh envelope key v1");
    h.update([0u8]);

    #[cfg(target_os = "linux")]
    {
        mix_file(&mut h, b"machine-id", "/etc/machine-id");
        mix_file(&mut h, b"dbus-machine-id", "/var/lib/dbus/machine-id");
        mix_file(&mut h, b"hostname-file", "/etc/hostname");
    }

    #[cfg(target_os = "windows")]
    {
        let guid = machine_guid_registry();
        mix_bytes(&mut h, b"machine-guid", &guid);
    }

    // User plus host binding on every platform. Spoofable alone, but the
    // OS store plus (on Linux) the machine id carry the real binding.
    for (tag, name) in [
        ("host", "HOSTNAME"),
        ("computer", "COMPUTERNAME"),
        ("user", "USER"),
        ("logname", "LOGNAME"),
        ("username", "USERNAME"),
        ("userdomain", "USERDOMAIN"),
        ("userprofile", "USERPROFILE"),
        ("home", "HOME"),
    ] {
        mix_env(&mut h, tag.as_bytes(), name);
    }

    let out = h.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(&out);
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_is_stable_within_process() {
        assert_eq!(machine_key(), machine_key());
    }

    #[test]
    fn key_is_nonzero() {
        assert_ne!(machine_key(), [0u8; 32]);
    }

    #[test]
    fn subkey_labels_diverge() {
        // Domain separation sanity: same input, different tag, different mix.
        let mut a = Sha256::new();
        mix_bytes(&mut a, b"tag-a", b"value");
        let mut b = Sha256::new();
        mix_bytes(&mut b, b"tag-b", b"value");
        assert_ne!(a.finalize()[..], b.finalize()[..]);
    }
}
