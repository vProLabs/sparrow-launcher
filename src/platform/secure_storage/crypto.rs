//! Application envelope for refresh tokens: encrypt then MAC from SHA-256
//! only, so no new crypto dependency is needed. SHA-256 in counter mode
//! keyed by a per value salt is the stream cipher, HMAC-SHA-256 covers the
//! full envelope, randomness comes from `getrandom`. Envelope text is
//! `v1.<salt_hex>.<nonce_hex>.<cipher_hex>.<mac_hex>`. Off machine copies
//! or edited bytes fail to open; callers treat failures as missing values.

use crate::domain::errors::{AppError, AppResult};
use sha2::{Digest, Sha256};

const VERSION: &str = "v1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 16;
const MAC_LEN: usize = 32;

fn invalid(msg: &str) -> AppError {
    AppError::InvalidInput(msg.into())
}

/// Overwrite a buffer without letting the compiler optimize the write away.
pub fn zeroize(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        // SAFETY: volatile write to valid borrowed bytes, no aliasing issue.
        unsafe {
            std::ptr::write_volatile(b, 0);
        }
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

fn derive_subkey(key: &[u8; 32], label: &[u8], salt: &[u8; SALT_LEN]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"sparrow refresh envelope v1");
    h.update([0u8]);
    h.update(label);
    h.update([0u8]);
    h.update(key);
    h.update([0u8]);
    h.update(salt);
    let mut sub = [0u8; 32];
    sub.copy_from_slice(&h.finalize());
    sub
}

fn keystream_block(enc_key: &[u8; 32], nonce: &[u8; NONCE_LEN], counter: u64) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(enc_key);
    h.update(nonce);
    h.update(counter.to_be_bytes());
    let mut block = [0u8; 32];
    block.copy_from_slice(&h.finalize());
    block
}

fn xor_stream(enc_key: &[u8; 32], nonce: &[u8; NONCE_LEN], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut counter = 0u64;
    let mut offset = 0;
    while offset < data.len() {
        let mut block = keystream_block(enc_key, nonce, counter);
        counter = counter.wrapping_add(1);
        for b in &block {
            if offset >= data.len() {
                break;
            }
            out.push(data[offset] ^ b);
            offset += 1;
        }
        zeroize(&mut block);
    }
    out
}

fn hmac_sha256(key: &[u8; 32], parts: &[&[u8]]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut padded = [0u8; BLOCK];
    padded[..32].copy_from_slice(key);
    let (mut ipad, mut opad) = ([0x36u8; BLOCK], [0x5cu8; BLOCK]);
    for i in 0..BLOCK {
        ipad[i] ^= padded[i];
        opad[i] ^= padded[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    for p in parts {
        inner.update(p);
    }
    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner.finalize());
    let mut mac = [0u8; MAC_LEN];
    mac.copy_from_slice(&outer.finalize());
    mac
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn hex_encode(bytes: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(H[(b >> 4) as usize] as char);
        s.push(H[(b & 15) as usize] as char);
    }
    s
}

fn hex_val(c: u8) -> AppResult<u8> {
    match c {
        b'0'..=b'9' => Ok(c - b'0'),
        b'a'..=b'f' | b'A'..=b'F' => Ok((c & 0xf) + 9),
        _ => Err(invalid("envelope has invalid hex")),
    }
}

fn hex_decode(s: &str) -> AppResult<Vec<u8>> {
    let b = s.as_bytes();
    if !b.len().is_multiple_of(2) {
        return Err(invalid("envelope has odd hex length"));
    }
    let mut out = Vec::with_capacity(b.len() / 2);
    let mut i = 0;
    while i < b.len() {
        out.push((hex_val(b[i])? << 4) | hex_val(b[i + 1])?);
        i += 2;
    }
    Ok(out)
}

fn random16() -> AppResult<[u8; 16]> {
    let mut buf = [0u8; 16];
    getrandom::fill(&mut buf).map_err(|e| AppError::Auth(e.to_string()))?;
    Ok(buf)
}

/// Seal plaintext into a versioned envelope string.
pub fn seal(key: &[u8; 32], plaintext: &[u8]) -> AppResult<String> {
    if plaintext.is_empty() {
        return Err(invalid("refusing to seal empty secret"));
    }
    let (salt, nonce) = (random16()?, random16()?);
    let mut enc_key = derive_subkey(key, b"enc", &salt);
    let cipher = xor_stream(&enc_key, &nonce, plaintext);
    zeroize(&mut enc_key);
    let mut mac_key = derive_subkey(key, b"mac", &salt);
    let mac = hmac_sha256(&mac_key, &[b"v1", &salt, &nonce, &cipher]);
    zeroize(&mut mac_key);
    let h = |b: &[u8]| hex_encode(b);
    let body = [h(&salt), h(&nonce), h(&cipher), h(&mac)].join(".");
    Ok(format!("{VERSION}.{body}"))
}

/// Open an envelope; wrong key, tampered bytes and bad format all error opaquely.
pub fn open(key: &[u8; 32], envelope: &str) -> AppResult<Vec<u8>> {
    if envelope.is_empty() {
        return Err(invalid("empty envelope"));
    }
    let fields: Vec<&str> = envelope.split('.').collect();
    if fields.len() != 5 {
        return Err(invalid("envelope has wrong field count"));
    }
    if fields[0] != VERSION {
        return Err(invalid("unsupported envelope version"));
    }
    let (salt, nonce, cipher, mac) = (
        hex_decode(fields[1])?,
        hex_decode(fields[2])?,
        hex_decode(fields[3])?,
        hex_decode(fields[4])?,
    );
    if salt.len() != SALT_LEN || nonce.len() != NONCE_LEN || mac.len() != MAC_LEN {
        return Err(invalid("envelope has bad field sizes"));
    }
    if cipher.is_empty() {
        return Err(invalid("envelope has empty cipher"));
    }
    let mut salt_arr = [0u8; SALT_LEN];
    salt_arr.copy_from_slice(&salt);
    let mut nonce_arr = [0u8; NONCE_LEN];
    nonce_arr.copy_from_slice(&nonce);
    let mut mac_key = derive_subkey(key, b"mac", &salt_arr);
    let expect = hmac_sha256(&mac_key, &[b"v1", &salt, &nonce, &cipher]);
    zeroize(&mut mac_key);
    if !ct_eq(&expect, &mac) {
        return Err(AppError::Auth(
            "stored secret failed integrity check".into(),
        ));
    }
    let mut enc_key = derive_subkey(key, b"enc", &salt_arr);
    let mut plain = xor_stream(&enc_key, &nonce_arr, &cipher);
    zeroize(&mut enc_key);
    if plain.is_empty() {
        zeroize(&mut plain);
        return Err(invalid("envelope opened empty"));
    }
    Ok(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY_A: [u8; 32] = [7u8; 32];

    #[test]
    fn roundtrip() {
        let env = seal(&KEY_A, b"refresh-token-abc").expect("seal");
        assert!(env.starts_with("v1."));
        assert_eq!(open(&KEY_A, &env).expect("open"), b"refresh-token-abc");
    }

    #[test]
    fn tamper_detection() {
        let mut env = seal(&KEY_A, b"refresh-token-abc").expect("seal");
        let last = env.pop().expect("nonempty");
        env.push(if last == '0' { '1' } else { '0' });
        assert!(open(&KEY_A, &env).is_err());
    }

    #[test]
    fn wrong_key_fails() {
        let env = seal(&KEY_A, b"refresh-token-abc").expect("seal");
        assert!(open(&[9u8; 32], &env).is_err());
    }

    #[test]
    fn empty_input_rejected() {
        assert!(seal(&KEY_A, b"").is_err());
        assert!(open(&KEY_A, "").is_err());
    }

    #[test]
    fn format_version_check() {
        let env = seal(&KEY_A, b"refresh-token-abc").expect("seal");
        assert!(open(&KEY_A, &env.replacen("v1.", "v0.", 1)).is_err());
        assert!(open(&KEY_A, "not-an-envelope").is_err());
    }
}
