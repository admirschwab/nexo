// Zeichnet die Oberfläche in ein Test-Terminal und prüft, was zu sehen ist

use super::*;
use crate::models::protocol::{OnlineUser, ServerMessage};
use ed25519_dalek::SigningKey;
use ratatui::{
    backend::TestBackend,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    Terminal,
};

fn app_with_bob() -> App {
    let mut app = App::new("alice".to_string(), SigningKey::from_bytes(&[1; 32]), "https://chat.example.com".to_string());

    app.handle_server_message(ServerMessage::OnlineUsers {
        users: vec![OnlineUser {
            public_key: hex::encode(SigningKey::from_bytes(&[2; 32]).verifying_key().as_bytes()),
            nickname: "bob".to_string(),
            connection_id: 1,
        }],
    });

    app
}

fn type_command(app: &mut App, text: &str) {
    for c in text.chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }

    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
}

// Bildschirminhalt als Text, Zeile für Zeile
fn screen(app: &mut App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| render(frame, app)).unwrap();

    let buffer = terminal.backend().buffer();

    (0..height)
        .map(|y| (0..width).map(|x| buffer[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn list_shows_cli_box_and_short_footer() {
    let mut app = app_with_bob();
    let text = screen(&mut app, 100, 30);

    assert!(text.contains(" cli "), "{text}");
    assert!(text.contains("/help for help"), "{text}");
    // Die alte Zeile mit allen Tastenkürzeln ist weg
    assert!(!text.contains("open chat"), "{text}");
    assert!(!text.contains("Esc Esc quit"), "{text}");
}

#[test]
fn chat_footer_is_short_too() {
    let mut app = app_with_bob();
    app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));

    let text = screen(&mut app, 100, 30);

    assert!(text.contains(" Message "), "{text}");
    assert!(text.contains("/help for help"), "{text}");
    assert!(!text.contains("PgUp/PgDn"), "{text}");
}

#[test]
fn help_window_shows_commands_and_contact() {
    let mut app = app_with_bob();
    type_command(&mut app, "/help");

    let text = screen(&mut app, 120, 40);

    for expected in ["Help", "/shortcuts", "/clear", "/reconnect", "/quit", "https://github.com/admirschwab"] {
        assert!(text.contains(expected), "missing {expected:?}:\n{text}");
    }
}

#[test]
fn shortcuts_window_shows_the_shortcuts() {
    let mut app = app_with_bob();
    type_command(&mut app, "/shortcuts");

    let text = screen(&mut app, 120, 50);

    for expected in ["Keyboard shortcuts", "Ctrl+J", "PgUp / PgDn", "Esc or Enter"] {
        assert!(text.contains(expected), "missing {expected:?}:\n{text}");
    }
}

#[test]
fn small_terminal_does_not_crash_and_window_scrolls() {
    let mut app = app_with_bob();
    type_command(&mut app, "/shortcuts");

    for (width, height) in [(40, 12), (20, 8), (5, 3), (1, 1)] {
        screen(&mut app, width, height);
    }

    // Weiter scrollen als möglich wird beim Zeichnen begrenzt
    for _ in 0..100 {
        app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    }

    let text = screen(&mut app, 60, 15);
    assert!(app.popup_scroll < 100);
    assert!(text.contains("scroll"), "{text}");
}
