//! In-house FNV-1a and CRC32, plus SHA-256 from the sha2 crate.

use sha2::{Digest, Sha256};
use std::sync::OnceLock;

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn crc_table() -> &'static [u32; 256] {
    static TABLE: OnceLock<[u32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, slot) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xedb8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
            *slot = c;
        }
        t
    })
}

fn crc_update(state: u32, bytes: &[u8]) -> u32 {
    let table = crc_table();
    let mut c = state;
    for &b in bytes {
        c = table[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    c
}

pub fn crc32(bytes: &[u8]) -> u32 {
    !crc_update(0xffff_ffff, bytes)
}

/// Streaming hasher used by the fhash binary.
pub enum StreamHash {
    Fnv(u64),
    Crc(u32),
    Sha(Sha256),
}

impl StreamHash {
    pub fn new(algo: &str) -> Self {
        match algo.to_ascii_lowercase().as_str() {
            "fnv" | "fnv1a" | "fnv1a64" => Self::Fnv(0xcbf2_9ce4_8422_2325),
            "crc" | "crc32" => Self::Crc(0xffff_ffff),
            _ => Self::Sha(Sha256::new()),
        }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::Fnv(h) => {
                for &b in bytes {
                    *h ^= b as u64;
                    *h = h.wrapping_mul(0x0100_0000_01b3);
                }
            }
            Self::Crc(c) => *c = crc_update(*c, bytes),
            Self::Sha(s) => s.update(bytes),
        }
    }

    pub fn finish_hex(self) -> String {
        match self {
            Self::Fnv(h) => format!("{:016x}", h),
            Self::Crc(c) => format!("{:08x}", !c),
            Self::Sha(s) => hex(&s.finalize()),
        }
    }
}

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let out = hasher.finalize();
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&out);
    arr
}

pub fn hex(bytes: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(H[(b >> 4) as usize] as char);
        s.push(H[(b & 0x0f) as usize] as char);
    }
    s
}
