// Tests für das Eingabefeld im Chat: Zeilenumbrüche mit Strg+J

use super::*;

fn app() -> App {
    let mut app = App::new("alice".to_string(), SigningKey::from_bytes(&[1; 32]), String::new());
    app.view = View::Chat("bob".to_string());
    app
}

fn press(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    app.handle_chat_key(KeyEvent::new(code, modifiers));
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
