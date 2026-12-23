// Tests für die Tastenbedienung: Zeilenumbrüche mit Strg+J, Navigation mit den Pfeiltasten

use super::*;

fn app() -> App {
    let mut app = App::new("alice".to_string(), SigningKey::from_bytes(&[1; 32]), String::new());
    app.view = View::Chat("bob".to_string());
    app
}

// Über denselben Einstieg wie im Programm (Liste, Chat oder offenes Fenster)
fn press(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    app.handle_key(KeyEvent::new(code, modifiers));
}

fn ctrl_j(app: &mut App) {
    press(app, KeyCode::Char('j'), KeyModifiers::CONTROL);
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c), KeyModifiers::NONE);
    }
}

#[test]
fn ctrl_j_does_nothing_in_an_empty_field() {
    let mut app = app();

    ctrl_j(&mut app);
    ctrl_j(&mut app);

    assert_eq!(app.input, "");
    assert_eq!(app.cursor, 0);
    assert_eq!(app.input_lines(), 1);
}

#[test]
fn ctrl_j_does_nothing_after_only_spaces() {
    let mut app = app();

    type_text(&mut app, "   ");
    ctrl_j(&mut app);

    assert_eq!(app.input, "   ");
}

#[test]
fn ctrl_j_adds_a_line_after_text() {
    let mut app = app();

    type_text(&mut app, "hi");
    ctrl_j(&mut app);
    type_text(&mut app, "there");

    assert_eq!(app.input, "hi\nthere");
    assert_eq!(app.input_lines(), 2);
}

#[test]
fn ctrl_j_with_capital_j_or_as_newline_character_works_too() {
    // Manche Terminals melden Strg+J als 'J' (mit Shift) oder als das Zeichen '\n'
    let mut app = app();

    type_text(&mut app, "a");
    press(&mut app, KeyCode::Char('J'), KeyModifiers::CONTROL | KeyModifiers::SHIFT);
    type_text(&mut app, "b");
    press(&mut app, KeyCode::Char('\n'), KeyModifiers::NONE);

    assert_eq!(app.input, "a\nb\n");
}

#[test]
fn newline_character_is_ignored_in_an_empty_field() {
    let mut app = app();

    press(&mut app, KeyCode::Char('\n'), KeyModifiers::NONE);

    assert_eq!(app.input, "");
}

#[test]
fn ctrl_j_does_nothing_at_the_start_of_the_text() {
    // Vor dem Cursor steht nichts, auch wenn dahinter Text steht
    let mut app = app();

    type_text(&mut app, "hello");

    // Mit ← ganz an den Anfang (Home scrollt im Chat den Verlauf)
    for _ in 0..5 {
        press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    }
    assert_eq!(app.cursor, 0);

    ctrl_j(&mut app);

    assert_eq!(app.input, "hello");
}

#[test]
fn ctrl_j_works_in_the_middle_of_the_text() {
    let mut app = app();

    type_text(&mut app, "hello");
    press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    ctrl_j(&mut app);

    assert_eq!(app.input, "hel\nlo");
}

#[test]
fn ctrl_j_after_text_allows_several_lines_up_to_the_limit() {
    let mut app = app();

    type_text(&mut app, "a");

    for _ in 0..MAX_INPUT_LINES + 3 {
        ctrl_j(&mut app);
    }

    assert_eq!(app.input_lines(), MAX_INPUT_LINES);
    assert_eq!(app.input, format!("a{}", "\n".repeat(MAX_INPUT_LINES - 1)));
}

#[test]
fn ctrl_enter_and_alt_enter_do_nothing() {
    for modifiers in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
        let mut app = app();

        type_text(&mut app, "half a message");
        press(&mut app, KeyCode::Enter, modifiers);

        // Kein Umbruch und nicht abgeschickt
        assert_eq!(app.input, "half a message");
        assert!(app.outgoing.is_empty());
    }
}

#[test]
fn ctrl_enter_does_nothing_in_an_empty_field() {
    let mut app = app();

    press(&mut app, KeyCode::Enter, KeyModifiers::CONTROL);

    assert_eq!(app.input, "");
}

// --- Navigation mit den Pfeiltasten ---

// Nutzerliste mit Bob, Bob ist ausgewählt
fn app_with_bob() -> (App, String) {
    let mut app = App::new("alice".to_string(), SigningKey::from_bytes(&[1; 32]), String::new());
    let bob = hex::encode(SigningKey::from_bytes(&[2; 32]).verifying_key().as_bytes());

    app.handle_server_message(ServerMessage::OnlineUsers {
        users: vec![OnlineUser {
            public_key: bob.clone(),
            nickname: "bob".to_string(),
            connection_id: 1,
        }],
    });

    assert!(app.view == View::List);
    assert_eq!(app.list_state.selected(), Some(0));

    (app, bob)
}

fn press_global(app: &mut App, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

#[test]
fn right_arrow_opens_the_selected_chat() {
    let (mut app, bob) = app_with_bob();

    press_global(&mut app, KeyCode::Right);

    assert!(app.view == View::Chat(bob));
}

#[test]
fn right_arrow_does_nothing_without_users() {
    let mut app = App::new("alice".to_string(), SigningKey::from_bytes(&[1; 32]), String::new());

    press_global(&mut app, KeyCode::Right);

    assert!(app.view == View::List);
}

#[test]
fn left_arrow_in_an_empty_field_goes_back_to_the_list() {
    let (mut app, _) = app_with_bob();

    press_global(&mut app, KeyCode::Right);
    press_global(&mut app, KeyCode::Left);

    assert!(app.view == View::List);
}

#[test]
fn left_arrow_moves_the_cursor_while_there_is_text() {
    let (mut app, bob) = app_with_bob();

    press_global(&mut app, KeyCode::Right);
    type_text(&mut app, "hi");

    press_global(&mut app, KeyCode::Left);
    press_global(&mut app, KeyCode::Left);
    // Cursor am Anfang, aber das Feld ist nicht leer: bleibt im Chat
    press_global(&mut app, KeyCode::Left);

    assert!(app.view == View::Chat(bob));
    assert_eq!(app.cursor, 0);
    assert_eq!(app.input, "hi");
}

#[test]
fn a_single_space_counts_as_text() {
    let (mut app, bob) = app_with_bob();

    press_global(&mut app, KeyCode::Right);
    type_text(&mut app, " ");
    press_global(&mut app, KeyCode::Left);
    press_global(&mut app, KeyCode::Left);

    assert!(app.view == View::Chat(bob));
}

#[test]
fn left_arrow_goes_back_once_the_text_is_deleted() {
    let (mut app, _) = app_with_bob();

    press_global(&mut app, KeyCode::Right);
    type_text(&mut app, "x");
    press_global(&mut app, KeyCode::Backspace);
    press_global(&mut app, KeyCode::Left);

    assert!(app.view == View::List);
}

#[test]
fn right_and_left_arrows_go_back_and_forth() {
    let (mut app, bob) = app_with_bob();

    for _ in 0..3 {
        press_global(&mut app, KeyCode::Right);
        assert!(app.view == View::Chat(bob.clone()));

        press_global(&mut app, KeyCode::Left);
        assert!(app.view == View::List);
    }
}

#[test]
fn right_arrow_in_the_chat_still_moves_the_cursor() {
    let (mut app, bob) = app_with_bob();

    press_global(&mut app, KeyCode::Right);
    type_text(&mut app, "ab");
    press_global(&mut app, KeyCode::Left);
    press_global(&mut app, KeyCode::Right);

    assert!(app.view == View::Chat(bob));
    assert_eq!(app.cursor, 2);
}

// --- Feld "cli" in der Liste und Befehle ---

fn enter(app: &mut App) {
    press_global(app, KeyCode::Enter);
}

// Tippt einen Befehl und führt ihn mit Enter aus
fn command(app: &mut App, text: &str) {
    type_text(app, text);
    enter(app);
}

// Bob mit offenem Chat
fn app_in_chat_with_bob() -> (App, String) {
    let (mut app, bob) = app_with_bob();
    press_global(&mut app, KeyCode::Right);
    assert!(app.view == View::Chat(bob.clone()));
    (app, bob)
}

#[test]
fn letters_in_the_list_go_into_the_cli_box() {
    let (mut app, _) = app_with_bob();

    // j, k und r waren früher Tasten in der Liste
    type_text(&mut app, "jkr");

    assert_eq!(app.input, "jkr");
    assert_eq!(app.list_state.selected(), Some(0));
    assert!(!app.reconnect_requested);
}

#[test]
fn arrows_up_and_down_select_users_while_typing() {
    let (mut app, _) = app_with_bob();
    let carol = hex::encode(SigningKey::from_bytes(&[3; 32]).verifying_key().as_bytes());

    app.handle_server_message(ServerMessage::OnlineUsers {
        users: vec![
            OnlineUser { public_key: app.conversations[0].public_key.clone(), nickname: "bob".into(), connection_id: 1 },
            OnlineUser { public_key: carol, nickname: "carol".into(), connection_id: 2 },
        ],
    });

    type_text(&mut app, "/he");
    press_global(&mut app, KeyCode::Down);
    assert_eq!(app.list_state.selected(), Some(1));
    press_global(&mut app, KeyCode::Up);
    assert_eq!(app.list_state.selected(), Some(0));

    assert_eq!(app.input, "/he");
}

#[test]
fn enter_with_an_empty_cli_box_opens_the_chat() {
    let (mut app, bob) = app_with_bob();

    enter(&mut app);

    assert!(app.view == View::Chat(bob));
}

#[test]
fn right_arrow_moves_the_cursor_when_the_cli_box_has_text() {
    let (mut app, _) = app_with_bob();

    type_text(&mut app, "/h");
    press_global(&mut app, KeyCode::Left);
    press_global(&mut app, KeyCode::Right);

    assert!(app.view == View::List);
    assert_eq!(app.cursor, 2);
}

#[test]
fn help_opens_a_window_and_esc_closes_it() {
    let (mut app, _) = app_with_bob();

    command(&mut app, "/help");

    assert_eq!(app.popup, Some(Popup::Help));
    assert_eq!(app.input, "");
    assert!(app.view == View::List);

    press_global(&mut app, KeyCode::Esc);
    assert_eq!(app.popup, None);
    // Das Esc hat nur das Fenster geschlossen, nicht das Beenden vorbereitet
    assert!(!app.quit_pending);
}

#[test]
fn shortcuts_opens_its_window_and_enter_closes_it() {
    let (mut app, _) = app_with_bob();

    command(&mut app, "/shortcuts");
    assert_eq!(app.popup, Some(Popup::Shortcuts));

    enter(&mut app);
    assert_eq!(app.popup, None);
}

#[test]
fn commands_ignore_case_and_surrounding_spaces() {
    let (mut app, _) = app_with_bob();

    command(&mut app, "  /HELP ");

    assert_eq!(app.popup, Some(Popup::Help));
}

#[test]
fn open_window_takes_all_keys_except_ctrl_c() {
    let (mut app, _) = app_with_bob();

    command(&mut app, "/help");
    type_text(&mut app, "abc");
    press_global(&mut app, KeyCode::Down);
    press_global(&mut app, KeyCode::Right);

    assert_eq!(app.input, "");
    assert!(app.view == View::List);
    assert_eq!(app.popup_scroll, 1);

    app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(app.should_quit);
}

#[test]
fn unknown_command_shows_a_hint() {
    let (mut app, _) = app_with_bob();

    command(&mut app, "/nope");

    assert_eq!(app.popup, None);
    assert!(app.status.contains("/help"), "{}", app.status);
    assert_eq!(app.input, "");
}

#[test]
fn text_without_slash_in_the_cli_box_shows_a_hint() {
    let (mut app, _) = app_with_bob();

    command(&mut app, "hello");

    assert!(app.status.contains("Commands start with /"), "{}", app.status);
    assert!(app.view == View::List);
}

#[test]
fn quit_works_in_the_list_and_in_a_chat() {
    let (mut app, _) = app_with_bob();
    command(&mut app, "/quit");
    assert!(app.should_quit);

    let (mut app, _) = app_in_chat_with_bob();
    command(&mut app, "/quit");
    assert!(app.should_quit);
    assert!(app.outgoing.is_empty());
}

#[test]
fn reconnect_only_when_disconnected() {
    let (mut app, _) = app_with_bob();

    command(&mut app, "/reconnect");
    assert!(!app.reconnect_requested);
    assert_eq!(app.status, "Already connected");

    app.disconnected();
    command(&mut app, "/reconnect");
    assert!(app.reconnect_requested);
}

#[test]
fn disconnect_message_points_to_reconnect() {
    let (mut app, _) = app_with_bob();

    app.status = "New message from bob".to_string();
    app.disconnected();

    // Eine alte Meldung verdeckt den Grund nicht
    assert!(app.status.is_empty());
    assert!(app.disconnect_reason.contains("/reconnect"));
}

#[test]
fn esc_clears_the_cli_box_before_quitting() {
    let (mut app, _) = app_with_bob();

    type_text(&mut app, "/hel");
    press_global(&mut app, KeyCode::Esc);
    assert_eq!(app.input, "");
    assert!(!app.quit_pending);

    press_global(&mut app, KeyCode::Esc);
    assert!(app.quit_pending);
    press_global(&mut app, KeyCode::Esc);
    assert!(app.should_quit);
}

#[test]
fn cli_box_and_chat_draft_are_kept_apart() {
    let (mut app, bob) = app_in_chat_with_bob();

    type_text(&mut app, "draft");
    press_global(&mut app, KeyCode::Esc);

    // In der Liste ist das Feld leer, der Entwurf wartet im Chat
    assert_eq!(app.input, "");
    type_text(&mut app, "/sh");

    // Feld leeren, dann zurück in den Chat
    press_global(&mut app, KeyCode::Esc);
    press_global(&mut app, KeyCode::Right);

    assert!(app.view == View::Chat(bob));
    assert_eq!(app.input, "draft");
    assert_eq!(app.cursor, 5);
}

#[test]
fn slash_commands_in_a_chat_are_never_sent() {
    let (mut app, _) = app_in_chat_with_bob();

    command(&mut app, "/help");

    assert_eq!(app.popup, Some(Popup::Help));
    assert!(app.outgoing.is_empty());
    assert!(app.conversations[0].lines.is_empty());

    enter(&mut app);
    command(&mut app, "/typo");

    assert!(app.outgoing.is_empty());
    assert!(app.conversations[0].lines.is_empty());
    assert!(app.status.contains("Unknown command"));
}

#[test]
fn double_slash_sends_a_message_starting_with_slash() {
    let (mut app, _) = app_in_chat_with_bob();

    command(&mut app, "//shrug");

    let last = app.conversations[0].lines.last().expect("message was not added");
    assert_eq!(last.text, "/shrug");
    // Der Handshake für die Nachricht geht an den Server
    assert!(!app.outgoing.is_empty());
}

#[test]
fn normal_message_is_still_sent() {
    let (mut app, _) = app_in_chat_with_bob();

    command(&mut app, "hi bob");

    assert_eq!(app.conversations[0].lines.last().unwrap().text, "hi bob");
    assert_eq!(app.input, "");
}

#[test]
fn clear_empties_the_open_chat_only() {
    let (mut app, _) = app_in_chat_with_bob();

    command(&mut app, "one");
    command(&mut app, "two");
    assert_eq!(app.conversations[0].lines.len(), 2);

    command(&mut app, "/clear");

    assert!(app.conversations[0].lines.is_empty());
    assert!(app.view != View::List);
    // Die Sitzung bleibt bestehen
    assert!(app.conversations[0].session.is_pending());
}

#[test]
fn clear_in_the_list_does_nothing() {
    let (mut app, _) = app_in_chat_with_bob();

    command(&mut app, "hello");
    press_global(&mut app, KeyCode::Esc);
    command(&mut app, "/clear");

    assert_eq!(app.conversations[0].lines.len(), 1);
    assert!(app.status.contains("only works in a chat"), "{}", app.status);
}
