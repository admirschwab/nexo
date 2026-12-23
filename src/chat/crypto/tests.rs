use super::*;

fn signing_key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn ephemeral() -> (StaticSecret, PublicKey) {
    let secret = generate_ephemeral_secret().unwrap();
    let public = PublicKey::from(&secret);

    (secret, public)
}

fn chat_key() -> Zeroizing<[u8; 32]> {
    let (own, _) = ephemeral();
    let (_, theirs) = ephemeral();

    derive_chat_key(&own, &theirs).unwrap()
}

// --- Padding ---

#[test]
fn pad_uses_bucket_sizes() {
    // Text + 1 Byte für das 0x80
    assert_eq!(pad(b"").len(), 256);
    assert_eq!(pad(&[1; 255]).len(), 256);
    assert_eq!(pad(&[1; 256]).len(), 1024);
    assert_eq!(pad(&[1; 1023]).len(), 1024);
    assert_eq!(pad(&[1; 1024]).len(), 4096);
    assert_eq!(pad(&[1; 4095]).len(), 4096);
    // Darüber: Vielfache der größten Stufe
    assert_eq!(pad(&[1; 4096]).len(), 8192);
    assert_eq!(pad(&[1; 8191]).len(), 8192);
    assert_eq!(pad(&[1; 8192]).len(), 12288);
}

#[test]
fn unpad_reverses_pad() {
    for text in [&b""[..], b"hello", &[0xff; 300], &[1; 4096]] {
        assert_eq!(unpad(&pad(text)), Some(text));
    }
}

#[test]
fn unpad_keeps_trailing_zeros_of_the_text() {
    // Nullen am Ende des Textes gehören zum Text, nicht zum Padding
    let text = b"abc\0\0";

    assert_eq!(unpad(&pad(text)), Some(&text[..]));
}

#[test]
fn unpad_rejects_invalid_padding() {
    assert_eq!(unpad(&[]), None);
    assert_eq!(unpad(&[0; 256]), None);
    // Letztes Byte vor den Nullen ist nicht 0x80
    assert_eq!(unpad(&[b'a', 0, 0]), None);
}

// --- Verschlüsselung ---

#[test]
fn encrypt_then_decrypt_returns_counter_and_text() {
    let key = chat_key();
    let alice = signing_key(1).verifying_key();
    let bob = signing_key(2).verifying_key();

    let (nonce, ciphertext) = encrypt_text(&key, &alice, &bob, 42, "Hallo 👋").unwrap();

    assert_eq!(
        decrypt_text(&key, &alice, &bob, &nonce, &ciphertext),
        Some((42, "Hallo 👋".to_string()))
    );
}

#[test]
fn ciphertext_length_does_not_reveal_text_length() {
    let key = chat_key();
    let alice = signing_key(1).verifying_key();
    let bob = signing_key(2).verifying_key();

    let (_, short) = encrypt_text(&key, &alice, &bob, 1, "a").unwrap();
    let (_, long) = encrypt_text(&key, &alice, &bob, 1, &"a".repeat(200)).unwrap();

    assert_eq!(short.len(), long.len());
}

#[test]
fn nonce_is_fresh_for_every_message() {
    let key = chat_key();
    let alice = signing_key(1).verifying_key();
    let bob = signing_key(2).verifying_key();

    let (nonce_a, ciphertext_a) = encrypt_text(&key, &alice, &bob, 1, "same").unwrap();
    let (nonce_b, ciphertext_b) = encrypt_text(&key, &alice, &bob, 1, "same").unwrap();

    assert_ne!(nonce_a, nonce_b);
    assert_ne!(ciphertext_a, ciphertext_b);
}

#[test]
fn decrypt_rejects_message_in_the_other_direction() {
    // Eine Nachricht von Alice an Bob darf nicht als Nachricht von Bob an Alice durchgehen
    let key = chat_key();
    let alice = signing_key(1).verifying_key();
    let bob = signing_key(2).verifying_key();

    let (nonce, ciphertext) = encrypt_text(&key, &alice, &bob, 1, "hi").unwrap();

    assert_eq!(decrypt_text(&key, &bob, &alice, &nonce, &ciphertext), None);
}

#[test]
fn decrypt_rejects_other_participants() {
    let key = chat_key();
    let alice = signing_key(1).verifying_key();
    let bob = signing_key(2).verifying_key();
    let mallory = signing_key(3).verifying_key();

    let (nonce, ciphertext) = encrypt_text(&key, &alice, &bob, 1, "hi").unwrap();

    assert_eq!(decrypt_text(&key, &mallory, &bob, &nonce, &ciphertext), None);
    assert_eq!(decrypt_text(&key, &alice, &mallory, &nonce, &ciphertext), None);
}

#[test]
fn decrypt_rejects_wrong_key() {
    let alice = signing_key(1).verifying_key();
    let bob = signing_key(2).verifying_key();

    let (nonce, ciphertext) = encrypt_text(&chat_key(), &alice, &bob, 1, "hi").unwrap();

    assert_eq!(decrypt_text(&chat_key(), &alice, &bob, &nonce, &ciphertext), None);
}

#[test]
fn decrypt_rejects_tampered_message() {
    let key = chat_key();
    let alice = signing_key(1).verifying_key();
    let bob = signing_key(2).verifying_key();

    let (nonce, ciphertext) = encrypt_text(&key, &alice, &bob, 1, "hi").unwrap();

    for index in [0, ciphertext.len() / 2, ciphertext.len() - 1] {
        let mut tampered = ciphertext.clone();
        tampered[index] ^= 1;

        assert_eq!(decrypt_text(&key, &alice, &bob, &nonce, &tampered), None);
    }

    let mut tampered_nonce = nonce;
    tampered_nonce[0] ^= 1;

    assert_eq!(decrypt_text(&key, &alice, &bob, &tampered_nonce, &ciphertext), None);
    assert_eq!(decrypt_text(&key, &alice, &bob, &nonce, &ciphertext[..16]), None);
}

// --- Schlüsselableitung ---

#[test]
fn both_sides_derive_the_same_chat_key() {
    let (alice_secret, alice_public) = ephemeral();
    let (bob_secret, bob_public) = ephemeral();

    let alice_key = derive_chat_key(&alice_secret, &bob_public).unwrap();
    let bob_key = derive_chat_key(&bob_secret, &alice_public).unwrap();

    assert_eq!(*alice_key, *bob_key);
}

#[test]
fn every_session_gets_a_different_chat_key() {
    let (alice_secret, _) = ephemeral();
    let (_, bob_public) = ephemeral();
    let (_, carol_public) = ephemeral();

    assert_ne!(
        *derive_chat_key(&alice_secret, &bob_public).unwrap(),
        *derive_chat_key(&alice_secret, &carol_public).unwrap()
    );
}

#[test]
fn derive_chat_key_rejects_low_order_keys() {
    // Solche Schlüssel erzwingen ein bekanntes Ergebnis des Diffie-Hellman
    let (secret, _) = ephemeral();

    assert!(derive_chat_key(&secret, &PublicKey::from([0u8; 32])).is_none());

    let mut one = [0u8; 32];
    one[0] = 1;

    assert!(derive_chat_key(&secret, &PublicKey::from(one)).is_none());
}

// --- Handshake-Signaturen ---

#[test]
fn handshake_signature_verifies() {
    let alice = signing_key(1);
    let bob = signing_key(2).verifying_key();
    let (_, key) = ephemeral();

    let signature = sign_handshake(HandshakeRole::Init, &alice, &key, &bob, None);

    assert!(verify_handshake(
        HandshakeRole::Init,
        &alice.verifying_key(),
        &bob,
        key.as_bytes(),
        &signature,
        None,
    ));
}

#[test]
fn handshake_cannot_be_redirected_to_another_recipient() {
    let alice = signing_key(1);
    let bob = signing_key(2).verifying_key();
    let carol = signing_key(3).verifying_key();
    let (_, key) = ephemeral();

    let signature = sign_handshake(HandshakeRole::Init, &alice, &key, &bob, None);

    assert!(!verify_handshake(
        HandshakeRole::Init,
        &alice.verifying_key(),
        &carol,
        key.as_bytes(),
        &signature,
        None,
    ));
}

#[test]
fn handshake_cannot_be_attributed_to_another_sender() {
    let alice = signing_key(1);
    let bob = signing_key(2).verifying_key();
    let mallory = signing_key(3).verifying_key();
    let (_, key) = ephemeral();

    let signature = sign_handshake(HandshakeRole::Init, &alice, &key, &bob, None);

    assert!(!verify_handshake(HandshakeRole::Init, &mallory, &bob, key.as_bytes(), &signature, None));
}

#[test]
fn handshake_rejects_swapped_ephemeral_key() {
    let alice = signing_key(1);
    let bob = signing_key(2).verifying_key();
    let (_, key) = ephemeral();
    let (_, other_key) = ephemeral();

    let signature = sign_handshake(HandshakeRole::Init, &alice, &key, &bob, None);

    assert!(!verify_handshake(
        HandshakeRole::Init,
        &alice.verifying_key(),
        &bob,
        other_key.as_bytes(),
        &signature,
        None,
    ));
}

#[test]
fn handshake_roles_cannot_be_confused() {
    let alice = signing_key(1);
    let bob = signing_key(2).verifying_key();
    let (_, key) = ephemeral();
    let (_, their_key) = ephemeral();

    // Ein Beginn gilt nicht als Antwort ...
    let init = sign_handshake(HandshakeRole::Init, &alice, &key, &bob, None);

    assert!(!verify_handshake(
        HandshakeRole::Reply,
        &alice.verifying_key(),
        &bob,
        key.as_bytes(),
        &init,
        None,
    ));

    // ... und eine Antwort nicht als Beginn
    let reply = sign_handshake(HandshakeRole::Reply, &alice, &key, &bob, Some(their_key.as_bytes()));

    assert!(!verify_handshake(
        HandshakeRole::Init,
        &alice.verifying_key(),
        &bob,
        key.as_bytes(),
        &reply,
        None,
    ));
}

#[test]
fn reply_is_bound_to_the_handshake_it_answers() {
    let bob = signing_key(2);
    let alice = signing_key(1).verifying_key();
    let (_, key) = ephemeral();
    let (_, first_attempt) = ephemeral();
    let (_, second_attempt) = ephemeral();

    let reply = sign_handshake(HandshakeRole::Reply, &bob, &key, &alice, Some(first_attempt.as_bytes()));

    let verify = |in_reply_to: Option<&[u8; 32]>| {
        verify_handshake(HandshakeRole::Reply, &bob.verifying_key(), &alice, key.as_bytes(), &reply, in_reply_to)
    };

    assert!(verify(Some(first_attempt.as_bytes())));
    assert!(!verify(Some(second_attempt.as_bytes())));
    assert!(!verify(None));
}

// --- Sicherheitsnummer ---

#[test]
fn safety_number_is_the_same_on_both_sides() {
    let alice = signing_key(1).verifying_key();
    let bob = signing_key(2).verifying_key();

    assert_eq!(safety_number(&alice, &bob), safety_number(&bob, &alice));
}

#[test]
fn safety_number_has_twelve_groups_of_five_digits() {
    let number = safety_number(&signing_key(1).verifying_key(), &signing_key(2).verifying_key());
    let groups: Vec<&str> = number.split(' ').collect();

    assert_eq!(groups.len(), 12);
    assert!(groups.iter().all(|group| group.len() == 5 && group.bytes().all(|b| b.is_ascii_digit())));
}

#[test]
fn safety_number_differs_for_other_keys() {
    let alice = signing_key(1).verifying_key();
    let bob = signing_key(2).verifying_key();
    let mallory = signing_key(3).verifying_key();

    assert_ne!(safety_number(&alice, &bob), safety_number(&alice, &mallory));
}
