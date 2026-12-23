use crate::functions::derive_file_key::derive_file_key;
use crate::models::{encrypted_identity::EncryptedIdentity, identity::Identity};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use ed25519_dalek::SigningKey;
use zeroize::Zeroizing;

pub fn decrypt_identity(
    encrypted: &EncryptedIdentity,
    password: &str,
) -> Result<Identity, Box<dyn std::error::Error>> {
    // Aus dem Passwort denselben Schlüssel ableiten
    let encryption_key = derive_file_key(password, &encrypted.salt, &encrypted.kdf)?;

    // Die Cipher überschreibt ihre Kopie des Schlüssels beim Freigeben
    let cipher = XChaCha20Poly1305::new_from_slice(encryption_key.as_slice())?;

    let plaintext = Zeroizing::new(cipher.decrypt(
        &XNonce::try_from(encrypted.nonce.as_slice())?,
        Payload {
            msg: &encrypted.ciphertext,
            aad: &EncryptedIdentity::header(&encrypted.kdf, &encrypted.salt, &encrypted.nonce),
        },
    )?);

    // Privater Schlüssel (32 Bytes) + Länge des Nicknames (u16)
    if plaintext.len() < 32 + 2 {
        return Err("Identity file is corrupted".into());
    }

    let (key_bytes, rest) = plaintext.split_at(32);

    let private_key: Zeroizing<[u8; 32]> = Zeroizing::new(
        key_bytes
            .try_into()
            .map_err(|_| "Invalid private key length")?,
    );

    let nickname_length = u16::from_le_bytes([rest[0], rest[1]]) as usize;
    let rest = &rest[2..];

    if rest.len() < nickname_length {
        return Err("Identity file is corrupted".into());
    }

    let (nickname, server) = rest.split_at(nickname_length);

    Ok(Identity {
        nickname: String::from_utf8(nickname.to_vec())?,
        signing_key: SigningKey::from_bytes(&private_key),
        server: String::from_utf8(server.to_vec())?,
    })
}
