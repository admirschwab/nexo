// Inhalt von identity.nexo (Format 3):
//   "NEXO3" | Argon2-Speicher in KiB (u32) | Durchläufe (u32) | Threads (u32)
//   | Salt (16 Bytes) | Nonce (24 Bytes) | Ciphertext
// Verschlüsselt sind: privater Schlüssel (32 Bytes) | Länge des Nicknames (u16)
//   | Nickname | Server-Adresse
// Ohne Passwort verrät die Datei also weder, wem sie gehört, noch welchen Server
// man nutzt. Der Kopf wird als "associated data" mitgeprüft und kann nicht
// unbemerkt verändert werden.
//
// Formate 1 und 2 gab es nur in Entwicklungsständen vor dem ersten Release
// und werden nicht mehr gelesen.

pub const MAGIC: &[u8] = b"NEXO3";

// Parameter, mit denen aus dem Passwort der Dateischlüssel abgeleitet wird (Argon2id).
// Sie stehen in der Datei, damit sie sich später ändern lassen, ohne alte Dateien
// unlesbar zu machen.
#[derive(Clone, Copy)]
pub struct KdfParams {
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl KdfParams {
    // Für neue Dateien: 64 MiB Speicher, 3 Durchläufe
    pub const CURRENT: KdfParams = KdfParams {
        memory_kib: 64 * 1024,
        iterations: 3,
        parallelism: 1,
    };
}

pub struct EncryptedIdentity {
    pub kdf: KdfParams,
    pub salt: [u8; 16],
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
}

impl EncryptedIdentity {
    // Dateikopf, zugleich die "associated data" der Verschlüsselung
    pub fn header(kdf: &KdfParams, salt: &[u8; 16], nonce: &[u8; 24]) -> Vec<u8> {
        [
            MAGIC,
            &kdf.memory_kib.to_le_bytes(),
            &kdf.iterations.to_le_bytes(),
            &kdf.parallelism.to_le_bytes(),
            salt.as_slice(),
            nonce.as_slice(),
        ]
            .concat()
    }
}
