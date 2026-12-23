use super::*;

// Ein Gesprächsteilnehmer mit seiner Sitzung zum jeweils anderen
struct Peer {
    key: SigningKey,
    session: Session,
}

impl Peer {
    fn new(seed: u8) -> Self {
        Self {
            key: SigningKey::from_bytes(&[seed; 32]),
            session: Session::None,
        }
    }

    fn public(&self) -> VerifyingKey {
        self.key.verifying_key()
    }

    fn send(&mut self, to: &Peer, text: &str) -> Vec<PeerMessage> {
        self.session
            .send_text(&self.key, &to.public(), Zeroizing::new(text.to_string()))
            .unwrap()
    }

    // Stellt einen Handshake zu und gibt zurück, was der Empfänger zurückschickt
    fn receive_handshake(&mut self, from: &Peer, message: &PeerMessage) -> Result<Vec<PeerMessage>, Box<dyn Error>> {
        let (role, ephemeral_key, signature) = match message {
            PeerMessage::HandshakeInit { ephemeral_key, signature } => {
                (HandshakeRole::Init, ephemeral_key, signature)
            }
            PeerMessage::HandshakeReply { ephemeral_key, signature } => {
                (HandshakeRole::Reply, ephemeral_key, signature)
            }
            PeerMessage::Text { .. } => panic!("expected a handshake"),
        };

        self.session
            .receive_handshake(role, &self.key, &from.public(), ephemeral_key, signature)
    }

    fn receive_text(&mut self, from: &Peer, message: &PeerMessage) -> ReceivedText {
        let PeerMessage::Text { nonce, ciphertext } = message else {
            panic!("expected a text message");
        };

        self.session.receive_text(&self.key, &from.public(), nonce, ciphertext)
    }

    // Erwartet eine lesbare Nachricht und gibt (Text, verlorene Nachrichten) zurück
    fn read(&mut self, from: &Peer, message: &PeerMessage) -> (String, u64) {
        match self.receive_text(from, message) {
            ReceivedText::Text { text, lost } => (text, lost),
            ReceivedText::NoSession(_) => panic!("expected text, got NoSession"),
            ReceivedText::Invalid => panic!("expected text, got Invalid"),
        }
    }

    // Lässt den laufenden Handshake so alt aussehen, dass er abgelaufen ist
    fn expire_handshake(&mut self) {
        let Session::Pending { sent_at, .. } = &mut self.session else {
            panic!("no pending handshake");
        };

        *sent_at = Instant::now()
            .checked_sub(HANDSHAKE_TIMEOUT + Duration::from_secs(1))
            .unwrap();
    }

    fn check_timeout(&mut self, peer: &Peer) -> HandshakeTimeout {
        self.session.check_timeout(&self.key, &peer.public()).unwrap()
    }
}

// Eine Nachricht so kopieren, wie sie über das Netz geht (erneut einspielen)
fn copy(message: &PeerMessage) -> PeerMessage {
    serde_json::from_str(&serde_json::to_string(message).unwrap()).unwrap()
}

fn single(mut messages: Vec<PeerMessage>) -> PeerMessage {
    assert_eq!(messages.len(), 1, "expected exactly one message");
    messages.remove(0)
}

// Alice schreibt zuerst, Bob antwortet auf den Handshake. Gibt Alices erste
// Nachricht zurück (noch nicht bei Bob zugestellt).
fn establish(alice: &mut Peer, bob: &mut Peer, first_text: &str) -> PeerMessage {
    let init = single(alice.send(bob, first_text));
    let reply = single(bob.receive_handshake(alice, &init).unwrap());

    single(alice.receive_handshake(bob, &reply).unwrap())
}

#[test]
fn first_message_starts_a_handshake_and_arrives_after_it() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    let init = single(alice.send(&bob, "hi"));
    assert!(matches!(init, PeerMessage::HandshakeInit { .. }));
    assert!(alice.session.is_pending());

    let reply = single(bob.receive_handshake(&alice, &init).unwrap());
    assert!(matches!(reply, PeerMessage::HandshakeReply { .. }));
    assert!(bob.session.is_established());

    let text = single(alice.receive_handshake(&bob, &reply).unwrap());
    assert!(alice.session.is_established());

    assert_eq!(bob.read(&alice, &text), ("hi".to_string(), 0));
}

#[test]
fn messages_written_during_the_handshake_are_queued_in_order() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    let init = single(alice.send(&bob, "one"));
    assert!(alice.send(&bob, "two").is_empty());
    assert!(alice.send(&bob, "three").is_empty());

    let reply = single(bob.receive_handshake(&alice, &init).unwrap());
    let texts = alice.receive_handshake(&bob, &reply).unwrap();

    let received: Vec<String> = texts.iter().map(|text| bob.read(&alice, text).0).collect();
    assert_eq!(received, ["one", "two", "three"]);

    // Danach geht es mit der nächsten Nummer weiter
    let next = single(alice.send(&bob, "four"));
    assert_eq!(bob.read(&alice, &next), ("four".to_string(), 0));
}

#[test]
fn established_session_works_in_both_directions() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    let first = establish(&mut alice, &mut bob, "hi bob");
    assert_eq!(bob.read(&alice, &first).0, "hi bob");

    let answer = single(bob.send(&alice, "hi alice"));
    assert_eq!(alice.read(&bob, &answer), ("hi alice".to_string(), 0));
}

#[test]
fn simultaneous_start_needs_no_reply() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    let alice_init = single(alice.send(&bob, "from alice"));
    let bob_init = single(bob.send(&alice, "from bob"));

    // Beide haben schon einen eigenen Handshake laufen: Jeder berechnet den Schlüssel
    // direkt und schickt seine wartende Nachricht statt einer Antwort
    let alice_text = single(alice.receive_handshake(&bob, &bob_init).unwrap());
    let bob_text = single(bob.receive_handshake(&alice, &alice_init).unwrap());

    assert!(matches!(alice_text, PeerMessage::Text { .. }));
    assert!(matches!(bob_text, PeerMessage::Text { .. }));

    assert_eq!(bob.read(&alice, &alice_text).0, "from alice");
    assert_eq!(alice.read(&bob, &bob_text).0, "from bob");
}

#[test]
fn replayed_message_is_rejected() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    let first = establish(&mut alice, &mut bob, "pay 10 €");
    let replay = copy(&first);

    assert_eq!(bob.read(&alice, &first).0, "pay 10 €");
    assert!(matches!(bob.receive_text(&alice, &replay), ReceivedText::Invalid));
}

#[test]
fn lost_messages_are_counted_and_late_ones_rejected() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    let first = establish(&mut alice, &mut bob, "1");
    let second = single(alice.send(&bob, "2"));
    let third = single(alice.send(&bob, "3"));
    let fourth = single(alice.send(&bob, "4"));

    assert_eq!(bob.read(&alice, &first), ("1".to_string(), 0));
    // Nummer 2 und 3 fehlen
    assert_eq!(bob.read(&alice, &fourth), ("4".to_string(), 2));
    // Kommen sie später doch noch an, sind sie zu alt
    assert!(matches!(bob.receive_text(&alice, &second), ReceivedText::Invalid));
    assert!(matches!(bob.receive_text(&alice, &third), ReceivedText::Invalid));
}

#[test]
fn message_from_an_old_session_is_rejected_after_rekeying() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    let first = establish(&mut alice, &mut bob, "old session");
    assert_eq!(bob.read(&alice, &first).0, "old session");

    let old = single(alice.send(&bob, "still old"));

    // Bob verbindet sich neu, beide verwerfen ihre Schlüssel und handeln neu aus
    alice.session.reset();
    bob.session.reset();

    let new_first = establish(&mut alice, &mut bob, "new session");
    assert_eq!(bob.read(&alice, &new_first).0, "new session");

    assert!(matches!(bob.receive_text(&alice, &old), ReceivedText::Invalid));
}

#[test]
fn text_without_session_triggers_a_new_handshake() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    let first = establish(&mut alice, &mut bob, "hi");

    // Bob hat neu gestartet und kennt den Schlüssel nicht mehr
    bob.session.reset();

    let ReceivedText::NoSession(messages) = bob.receive_text(&alice, &first) else {
        panic!("expected NoSession");
    };

    let init = single(messages);
    assert!(matches!(init, PeerMessage::HandshakeInit { .. }));
    assert!(bob.session.is_pending());

    // Alice nimmt den neuen Beginn an, beide haben wieder eine gemeinsame Sitzung
    let reply = single(alice.receive_handshake(&bob, &init).unwrap());
    assert!(bob.receive_handshake(&alice, &reply).unwrap().is_empty());

    let again = single(alice.send(&bob, "again"));
    assert_eq!(bob.read(&alice, &again).0, "again");
}

#[test]
fn text_during_pending_handshake_is_rejected() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    let first = establish(&mut alice, &mut bob, "hi");
    bob.session.reset();
    bob.send(&alice, "pending");

    assert!(matches!(bob.receive_text(&alice, &first), ReceivedText::Invalid));
}

#[test]
fn unexpected_reply_is_ignored() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);
    let mut carol = Peer::new(3);

    let init = single(alice.send(&bob, "hi"));
    let reply = single(bob.receive_handshake(&alice, &init).unwrap());
    let text = single(alice.receive_handshake(&bob, &reply).unwrap());

    // Dieselbe Antwort noch einmal: Alice wartet auf keine, die Sitzung bleibt
    assert!(alice.receive_handshake(&bob, &copy(&reply)).unwrap().is_empty());
    assert_eq!(bob.read(&alice, &text).0, "hi");

    // Carol hat gar keine Sitzung mit Bob angefangen
    assert!(carol.receive_handshake(&bob, &copy(&reply)).unwrap().is_empty());
    assert!(matches!(carol.session, Session::None));
}

#[test]
fn reply_to_an_earlier_attempt_is_ignored() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    let first_init = single(alice.send(&bob, "hi"));
    let late_reply = single(bob.receive_handshake(&alice, &first_init).unwrap());

    // Die Antwort kommt nicht rechtzeitig: Alice versucht es mit frischem Schlüssel
    alice.expire_handshake();
    let HandshakeTimeout::Retry(messages) = alice.check_timeout(&bob) else {
        panic!("expected a retry");
    };
    let second_init = single(messages);

    // Die verspätete Antwort auf den ersten Versuch passt nicht mehr
    assert!(alice.receive_handshake(&bob, &late_reply).unwrap().is_empty());
    assert!(alice.session.is_pending());

    // Die Antwort auf den zweiten Versuch wird angenommen, die Nachricht geht raus
    let reply = single(bob.receive_handshake(&alice, &second_init).unwrap());
    let text = single(alice.receive_handshake(&bob, &reply).unwrap());

    assert_eq!(bob.read(&alice, &text).0, "hi");
}

#[test]
fn handshake_for_someone_else_is_rejected() {
    let mut alice = Peer::new(1);
    let bob = Peer::new(2);
    let mut carol = Peer::new(3);

    // Der Server leitet Alices Handshake an Bob stattdessen an Carol weiter
    let init = single(alice.send(&bob, "for bob"));

    assert!(carol.receive_handshake(&alice, &init).is_err());
    assert!(matches!(carol.session, Session::None));
}

#[test]
fn handshake_with_forged_sender_is_rejected() {
    let mut mallory = Peer::new(3);
    let alice = Peer::new(1);
    let mut bob = Peer::new(2);

    // Mallory signiert selbst, gibt die Nachricht aber als Alices aus
    let init = single(mallory.send(&bob, "i am alice"));

    assert!(bob.receive_handshake(&alice, &init).is_err());
    assert!(matches!(bob.session, Session::None));
}

#[test]
fn reply_cannot_be_used_as_init() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);
    let mut carol = Peer::new(3);

    let init = single(alice.send(&bob, "hi"));
    let PeerMessage::HandshakeReply { ephemeral_key, signature } =
        single(bob.receive_handshake(&alice, &init).unwrap())
    else {
        panic!("expected a reply");
    };

    // Bobs Antwort an Alice als neuen Beginn ausgeben
    let forged = PeerMessage::HandshakeInit { ephemeral_key, signature };

    assert!(alice.receive_handshake(&bob, &forged).is_err());
    assert!(carol.receive_handshake(&bob, &forged).is_err());
}

#[test]
fn malformed_handshake_is_rejected() {
    let alice = Peer::new(1);
    let mut bob = Peer::new(2);

    for (ephemeral_key, signature) in [
        ("not hex", "00"),
        ("00", &*"00".repeat(64)),
        (&*"00".repeat(32), "not hex"),
        (&*"00".repeat(32), "00"),
    ] {
        let message = PeerMessage::HandshakeInit {
            ephemeral_key: ephemeral_key.to_string(),
            signature: signature.to_string(),
        };

        assert!(bob.receive_handshake(&alice, &message).is_err());
    }

    assert!(matches!(bob.session, Session::None));
}

#[test]
fn malformed_text_is_rejected() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    let first = establish(&mut alice, &mut bob, "hi");
    let PeerMessage::Text { nonce, ciphertext } = &first else {
        panic!("expected text");
    };

    for (nonce, ciphertext) in [
        ("not hex", ciphertext.as_str()),
        ("00", ciphertext.as_str()),
        (nonce.as_str(), "not hex"),
        (nonce.as_str(), ""),
    ] {
        assert!(matches!(
            bob.session.receive_text(&bob.key, &alice.public(), nonce, ciphertext),
            ReceivedText::Invalid
        ));
    }

    // Die echte Nachricht ist danach noch lesbar
    assert_eq!(bob.read(&alice, &first).0, "hi");
}

#[test]
fn handshake_is_retried_and_finally_given_up() {
    let mut alice = Peer::new(1);
    let bob = Peer::new(2);

    alice.send(&bob, "one");
    alice.send(&bob, "two");

    // Vor Ablauf der Wartezeit passiert nichts
    assert!(matches!(alice.check_timeout(&bob), HandshakeTimeout::Waiting));

    for _ in 1..MAX_HANDSHAKE_ATTEMPTS {
        alice.expire_handshake();
        assert!(matches!(alice.check_timeout(&bob), HandshakeTimeout::Retry(_)));
        assert!(alice.session.is_pending());
    }

    alice.expire_handshake();
    assert!(matches!(alice.check_timeout(&bob), HandshakeTimeout::GaveUp(2)));
    assert!(matches!(alice.session, Session::None));
}

#[test]
fn check_timeout_does_nothing_without_pending_handshake() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    assert!(matches!(alice.check_timeout(&bob), HandshakeTimeout::Waiting));

    establish(&mut alice, &mut bob, "hi");

    assert!(matches!(alice.check_timeout(&bob), HandshakeTimeout::Waiting));
}

#[test]
fn reset_reports_lost_queued_messages() {
    let mut alice = Peer::new(1);
    let mut bob = Peer::new(2);

    alice.send(&bob, "one");
    alice.send(&bob, "two");
    assert_eq!(alice.session.reset(), 2);
    assert!(matches!(alice.session, Session::None));

    establish(&mut alice, &mut bob, "hi");
    assert_eq!(alice.session.reset(), 0);
}
