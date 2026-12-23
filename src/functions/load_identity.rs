use crate::models::encrypted_identity::{EncryptedIdentity, KdfParams, MAGIC};
use std::fs;
use std::path::Path;

// Obergrenzen für die Argon2-Parameter aus der Datei. Eine manipulierte Datei
// soll den Rechner nicht mit riesigen Werten lahmlegen können.
const MAX_MEMORY_KIB: u32 = 1024 * 1024;
const MAX_ITERATIONS: u32 = 64;
const MAX_PARALLELISM: u32 = 16;

pub fn load_identity(
    path: &Path,
) -> Result<EncryptedIdentity, Box<dyn std::error::Error>> {
    let data = fs::read(path)?;

    let data = data
        .strip_prefix(MAGIC)
        .ok_or("Unknown identity file format")?;

    // 3 × u32 + Salt + Nonce
    if data.len() < 12 + 16 + 24 + 1 {
        return Err("Identity file is corrupted".into());
    }

    let read_u32 = |offset: usize| {
        u32::from_le_bytes([data[offset], data[offset + 1], data[offset + 2], data[offset + 3]])
    };

    let kdf = KdfParams {
        memory_kib: read_u32(0),
        iterations: read_u32(4),
        parallelism: read_u32(8),
    };

    if kdf.memory_kib > MAX_MEMORY_KIB
        || kdf.iterations > MAX_ITERATIONS
        || kdf.parallelism > MAX_PARALLELISM
    {
        return Err("Identity file is corrupted".into());
    }

    let mut salt = [0u8; 16];
    salt.copy_from_slice(&data[12..28]);

    let mut nonce = [0u8; 24];
    nonce.copy_from_slice(&data[28..52]);

    Ok(EncryptedIdentity {
        kdf,
        salt,
        nonce,
        ciphertext: data[52..].to_vec(),
    })
}
