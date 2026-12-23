// Inhalt der Fenster für /help und /shortcuts

use crate::models::protocol::CLIENT_VERSION;
use ratatui::{style::Stylize, text::Line};

pub const GITHUB_URL: &str = "https://github.com/admirschwab";
pub const ISSUES_URL: &str = "https://github.com/admirschwab/nexo-cli/issues";

// (Befehl, Beschreibung)
pub const COMMANDS: [(&str, &str); 5] = [
    ("/help", "Show this help"),
    ("/shortcuts", "Show all keyboard shortcuts"),
    ("/clear", "Clear the history of the open chat (only on this computer)"),
    ("/reconnect", "Reconnect after the connection dropped"),
    ("/quit", "Quit Nexo"),
];

// (Taste, Aktion), getrennt nach Ansicht
const LIST_SHORTCUTS: [(&str, &str); 6] = [
    ("↑ / ↓", "Select a user"),
    ("Enter or →", "Open the chat (when the cli box is empty)"),
    ("Enter", "Run the command in the cli box"),
    ("Esc", "Clear the cli box"),
    ("Esc, Esc", "Quit (when the cli box is empty)"),
    ("Ctrl+C", "Quit"),
];

const CHAT_SHORTCUTS: [(&str, &str); 12] = [
    ("Enter", "Send the message (or run a /command)"),
    ("Ctrl+J", "New line (up to 5 lines, only after some text)"),
    ("← → ↑ ↓", "Move the cursor in the message"),
    ("←", "Back to the user list (when the message box is empty)"),
    ("Ctrl+← / Ctrl+→", "Jump to the previous / next word"),
    ("Backspace / Del", "Delete the character before / after the cursor"),
    ("Alt+Backspace", "Delete the word before the cursor"),
    ("Ctrl+Del", "Delete the word after the cursor"),
    ("PgUp / PgDn", "Scroll the chat by one line"),
    ("Home / End", "Jump to the oldest / newest messages"),
    ("Esc", "Back to the user list"),
    ("Ctrl+C", "Quit"),
];

const POPUP_SHORTCUTS: [(&str, &str); 2] = [
    ("↑ / ↓, PgUp / PgDn", "Scroll this window"),
    ("Esc or Enter", "Close this window"),
];

fn heading(text: &'static str) -> Line<'static> {
    Line::from(text.bold())
}

// Zwei Spalten: links fest breit, rechts die Erklärung
fn rows(entries: &[(&'static str, &'static str)], width: usize) -> Vec<Line<'static>> {
    entries
        .iter()
        .map(|(left, right)| {
            Line::from(vec![
                format!("  {left:<width$}  ").cyan(),
                (*right).into(),
            ])
        })
        .collect()
}

pub fn help_lines() -> Vec<Line<'static>> {
    let mut lines = vec![heading("Commands")];

    lines.extend(rows(&COMMANDS, 11));
    lines.extend([
        Line::default(),
        Line::from("Type a command in the cli box of the user list, or in the message box of a chat."),
        Line::from("In a chat, a message that starts with / is a command and is never sent."),
        Line::from("To send a message that starts with /, type // (one / is removed)."),
        Line::default(),
        heading("Contact and bug reports"),
        Line::from(vec!["  GitHub       ".cyan(), GITHUB_URL.into()]),
        Line::from(vec!["  Report a bug ".cyan(), ISSUES_URL.into()]),
        Line::default(),
        Line::from(format!("Nexo {CLIENT_VERSION}. Please mention the version in bug reports.").dark_gray()),
    ]);

    lines
}

pub fn shortcuts_lines() -> Vec<Line<'static>> {
    let mut lines = vec![heading("User list")];

    lines.extend(rows(&LIST_SHORTCUTS, 18));
    lines.push(Line::default());
    lines.push(heading("Chat"));
    lines.extend(rows(&CHAT_SHORTCUTS, 18));
    lines.push(Line::default());
    lines.push(heading("This window"));
    lines.extend(rows(&POPUP_SHORTCUTS, 18));

    lines
}
