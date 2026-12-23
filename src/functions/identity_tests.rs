// Tests für identity.nexo: verschlüsseln, speichern, laden, entschlüsseln.
// Argon2 läuft hier mit den echten Parametern (64 MiB), deshalb wenige Durchläufe.

use crate::functions::{
    create_identity::create_identity, decrypt_identity::decrypt_identity,
    encrypt_identity::encrypt_identity, load_identity::load_identity,
    save_identity::save_identity,
};
use crate::models::{
    encrypted_identity::{EncryptedIdentity, KdfParams, MAGIC},
    identity::Identity,
};
use std::{fs, path::PathBuf};

const PASSWORD: &str = "correct horse battery";

// Eigener, leerer Ordner pro Test, wird beim Freigeben gelöscht
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).unwrap();

        let path = std::env::temp_dir().join(format!("nexo-test-{}", hex::encode(random)));
        fs::create_dir(&path).unwrap();

        Self(path)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn identity() -> (Identity, EncryptedIdentity) {
    create_identity("alice_01".to_string(), "https://chat.example.com".to_string(), PASSWORD).unwrap()
}

fn assert_same(a: &Identity, b: &Identity) {
    assert_eq!(a.signing_key.verifying_key(), b.signing_key.verifying_key());
    assert_eq!(a.nickname, b.nickname);
    assert_eq!(a.server, b.server);
}

fn file_bytes(encrypted: &EncryptedIdentity) -> Vec<u8> {
    [
        EncryptedIdentity::header(&encrypted.kdf, &encrypted.salt, &encrypted.nonce),
        encrypted.ciphertext.clone(),
    ]
        .concat()
}

#[test]
fn identity_survives_save_and_load() {
    let dir = TempDir::new();
    let path = dir.file("identity.nexo");
    let (identity, encrypted) = identity();

    save_identity(&path, &encrypted).unwrap();

    let loaded = decrypt_identity(&load_identity(&path).unwrap(), PASSWORD).unwrap();

    assert_same(&identity, &loaded);
}

#[test]
fn file_starts_with_magic_and_reveals_nothing() {
    let dir = TempDir::new();
    let path = dir.file("identity.nexo");
    let (identity, encrypted) = identity();

    save_identity(&path, &encrypted).unwrap();
    let data = fs::read(&path).unwrap();

    assert!(data.starts_with(MAGIC));

    let contains = |needle: &[u8]| data.windows(needle.len()).any(|window| window == needle);

    assert!(!contains(identity.nickname.as_bytes()));
    assert!(!contains(identity.server.as_bytes()));
    assert!(!contains(identity.signing_key.as_bytes()));
    assert!(!contains(identity.signing_key.verifying_key().as_bytes()));
}

#[test]
fn wrong_password_is_rejected() {
    let (_, encrypted) = identity();

    assert!(decrypt_identity(&encrypted, "wrong password").is_err());
    assert!(decrypt_identity(&encrypted, "").is_err());
}

#[test]
fn every_encryption_uses_fresh_salt_and_nonce() {
    let (identity, first) = identity();
    let second = encrypt_identity(&identity, PASSWORD).unwrap();

    assert_ne!(first.salt, second.salt);
    assert_ne!(first.nonce, second.nonce);
    assert_ne!(first.ciphertext, second.ciphertext);
}

#[test]
fn unicode_nickname_and_empty_server_survive() {
    // Der Nickname wird beim Registrieren geprüft, die Datei selbst muss aber
    // beliebiges UTF-8 und jede Länge vertragen
    let identity = Identity {
        nickname: "äöü 👋".to_string(),
        server: String::new(),
        ..identity().0
    };

    let decrypted = decrypt_identity(&encrypt_identity(&identity, PASSWORD).unwrap(), PASSWORD).unwrap();

    assert_same(&identity, &decrypted);
}

#[test]
fn tampered_file_is_rejected() {
    let dir = TempDir::new();
    let (_, encrypted) = identity();
    let original = file_bytes(&encrypted);

    // Ein Byte im Salt, in der Nonce und im Ciphertext. Der Kopf wird mitgeprüft,
    // eine Änderung dort macht die Datei also genauso unlesbar.
    let salt_offset = MAGIC.len() + 12;
    let nonce_offset = salt_offset + 16;

    for (index, offset) in [salt_offset, nonce_offset, original.len() - 1].into_iter().enumerate() {
        let mut tampered = original.clone();
        tampered[offset] ^= 1;

        let path = dir.file(&format!("tampered-{index}.nexo"));
        fs::write(&path, &tampered).unwrap();

        assert!(decrypt_identity(&load_identity(&path).unwrap(), PASSWORD).is_err());
    }
}

#[test]
fn changed_kdf_parameters_are_rejected() {
    // Wer die Argon2-Parameter in der Datei herabsetzt, um das Passwort schneller
    // zu raten, macht sie damit unlesbar
    let (_, encrypted) = identity();

    let weakened = EncryptedIdentity {
        kdf: KdfParams {
            iterations: 1,
            ..encrypted.kdf
        },
        ciphertext: encrypted.ciphertext.clone(),
        ..encrypted
    };

    assert!(decrypt_identity(&weakened, PASSWORD).is_err());
}

#[test]
fn excessive_kdf_parameters_are_rejected_before_hashing() {
    let dir = TempDir::new();
    let (_, encrypted) = identity();

    for kdf in [
        KdfParams { memory_kib: u32::MAX, ..KdfParams::CURRENT },
        KdfParams { iterations: u32::MAX, ..KdfParams::CURRENT },
        KdfParams { parallelism: u32::MAX, ..KdfParams::CURRENT },
    ] {
        let path = dir.file("huge.nexo");
        let _ = fs::remove_file(&path);

        fs::write(&path, file_bytes(&EncryptedIdentity { kdf, ciphertext: encrypted.ciphertext.clone(), ..encrypted })).unwrap();

        assert!(load_identity(&path).is_err());
    }
}

#[test]
fn unknown_or_truncated_file_is_rejected() {
    let dir = TempDir::new();
    let (_, encrypted) = identity();
    let valid = file_bytes(&encrypted);

    let cases: [(&str, Vec<u8>); 5] = [
        ("empty", Vec::new()),
        ("old-format-1", [b"NEXO1".as_slice(), &valid[MAGIC.len()..]].concat()),
        ("old-format-2", [b"NEXO2".as_slice(), &valid[MAGIC.len()..]].concat()),
        ("magic-only", MAGIC.to_vec()),
        ("header-only", valid[..MAGIC.len() + 12 + 16 + 24].to_vec()),
    ];

    for (name, data) in cases {
        let path = dir.file(name);
        fs::write(&path, data).unwrap();

        assert!(load_identity(&path).is_err(), "{name} should be rejected");
    }
}

#[test]
fn truncated_ciphertext_is_rejected() {
    let (_, encrypted) = identity();

    let truncated = EncryptedIdentity {
        ciphertext: encrypted.ciphertext[..encrypted.ciphertext.len() - 1].to_vec(),
        ..encrypted
    };

    assert!(decrypt_identity(&truncated, PASSWORD).is_err());
}

#[test]
fn existing_file_is_never_overwritten() {
    let dir = TempDir::new();
    let path = dir.file("identity.nexo");
    let (identity, encrypted) = identity();
    let (_, other) = self::identity();

    save_identity(&path, &encrypted).unwrap();

    assert!(save_identity(&path, &other).is_err());

    let loaded = decrypt_identity(&load_identity(&path).unwrap(), PASSWORD).unwrap();
    assert_same(&identity, &loaded);
}
