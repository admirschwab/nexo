use super::app::{columns, line_start, App, Conversation, LineKind, Popup, MAX_INPUT_LENGTH};
use super::help::{help_lines, shortcuts_lines};
use crate::models::protocol::CLIENT_VERSION;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
use ratatui::{
    layout::{Constraint, Layout, Margin, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Clear, List, ListItem, Padding, Paragraph},
    Frame,
};

// Ist weniger Platz für den Text, werden umbrochene Zeilen nicht eingerückt
const MIN_TEXT_WIDTH: usize = 10;

pub fn render(frame: &mut Frame, app: &mut App) {
    let [header_area, main_area, footer_area] = Layout::vertical([
        Constraint::Length(5),
        Constraint::Min(6),
        Constraint::Length(2),
    ])
        .areas(frame.area());

    render_header(frame, app, header_area);

    match app.open_conversation() {
        Some(conversation) => render_chat(frame, app, conversation, main_area),
        None => render_list(frame, app, main_area),
    }

    // Fußzeile: eine Meldung (falls es eine gibt) und der Hinweis auf /help.
    // Alle Tastenkürzel zeigt /shortcuts.
    let message = if app.quit_pending {
        Line::from("Press Esc again to quit".yellow())
    } else if !app.status.is_empty() {
        Line::from(app.status.clone().yellow())
    } else if !app.connected {
        Line::from(app.disconnect_reason.clone().red())
    } else {
        Line::default()
    };

    let footer = Paragraph::new(vec![message, Line::from("/help for help".dark_gray())]);

    frame.render_widget(footer, footer_area.inner(Margin::new(1, 0)));

    if let Some(popup) = app.popup {
        render_popup(frame, app, popup);
    }
}

// Fenster für /help und /shortcuts, mittig über der aktuellen Ansicht
fn render_popup(frame: &mut Frame, app: &mut App, popup: Popup) {
    let (title, lines) = match popup {
        Popup::Help => (" Help ", help_lines()),
        Popup::Shortcuts => (" Keyboard shortcuts ", shortcuts_lines()),
    };

    let screen = frame.area();
    let content_width = lines.iter().map(Line::width).max().unwrap_or(0);

    // Rahmen + eine Spalte Abstand auf jeder Seite
    let width = (content_width as u16 + 4).min(screen.width.saturating_sub(2));
    let height = (lines.len() as u16 + 2).min(screen.height.saturating_sub(2));

    let area = Rect {
        x: screen.x + (screen.width - width) / 2,
        y: screen.y + (screen.height - height) / 2,
        width,
        height,
    };

    // Passt nicht alles ins Fenster, lässt es sich scrollen
    let max_scroll = lines.len().saturating_sub(height.saturating_sub(2) as usize);
    app.popup_scroll = app.popup_scroll.min(max_scroll);

    let hint = if max_scroll > 0 {
        " ↑/↓ scroll · Esc close "
    } else {
        " Esc close "
    };

    let block = Block::bordered()
        .title(title.bold())
        .title_bottom(Line::from(hint.dark_gray()).right_aligned())
        .padding(Padding::horizontal(1))
        .border_style(Style::new().fg(Color::Cyan));

    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .scroll((app.popup_scroll.min(u16::MAX as usize) as u16, 0)),
        area,
    );
}

// Kopfbereich: wer bin ich
fn render_header(frame: &mut Frame, app: &App, area: Rect) {
    let connection = if app.connected {
        Span::styled("● connected", Style::new().fg(Color::Green))
    } else {
        Span::styled("○ disconnected", Style::new().fg(Color::Red))
    };

    let header = Paragraph::new(vec![
        Line::from(vec!["Logged in as: ".dark_gray(), app.nickname.clone().bold()]),
        Line::from(vec!["Public key:   ".dark_gray(), app.public_key.clone().into()]),
        Line::from(vec![
            "Server:       ".dark_gray(),
            app.server.clone().into(),
            "  ".into(),
            connection,
        ]),
    ])
        .block(Block::bordered().title(format!(" Nexo {CLIENT_VERSION} ").bold()));

    frame.render_widget(header, area);
}

// Liste: alle Online-Nutzer + ausgegraute Chats mit Nutzern, die offline sind
fn render_list(frame: &mut Frame, app: &mut App, area: Rect) {
    // Darunter das Feld "cli" für Befehle, gebaut wie das Feld "Message" im Chat
    let [area, cli_area] = Layout::vertical([Constraint::Min(3), Constraint::Length(3)]).areas(area);

    render_input(frame, app, cli_area, " cli ", Style::new(), false);

    let block = Block::bordered().title(format!(" Online ({}) ", app.online_count()));

    if app.conversations.is_empty() {
        let text = if app.connected {
            "Nobody else is online right now."
        } else {
            "Not connected."
        };

        frame.render_widget(Paragraph::new(text.dark_gray()).block(block), area);
        return;
    }

    let items: Vec<ListItem> = app
        .conversations
        .iter()
        .map(|conversation| {
            let mut spans = vec![
                format!("{:<22}", conversation.nickname).into(),
                format!("{:<16}", short_key(&conversation.public_key)).dark_gray(),
            ];

            if !conversation.online {
                spans.push("offline".into());
            } else if conversation.unread > 0 {
                spans.push(format!("● {} new", conversation.unread).yellow().bold());
            }

            let line = Line::from(spans);

            if conversation.online {
                ListItem::new(line)
            } else {
                ListItem::new(line).style(Style::new().fg(Color::DarkGray))
            }
        })
        .collect();

    let list = List::new(items)
        .block(block)
        .highlight_symbol("> ")
        .highlight_style(Style::new().add_modifier(Modifier::BOLD).fg(Color::Cyan));

    frame.render_stateful_widget(list, area, &mut app.list_state);
}

fn render_chat(frame: &mut Frame, app: &App, conversation: &Conversation, area: Rect) {
    // Das Eingabefeld wächst mit jedem Zeilenumbruch (Strg+J), plus Rahmen
    let input_lines = app.input_lines();

    let [info_area, messages_area, input_area] = Layout::vertical([
        Constraint::Length(5),
        Constraint::Min(3),
        Constraint::Length(input_lines as u16 + 2),
    ])
        .areas(area);

    // Kopf: mit wem, Sicherheitsnummer, Zustand der Verschlüsselung
    let state = if !conversation.online {
        "offline".red()
    } else if conversation.session.is_established() {
        "end-to-end encrypted".green()
    } else if conversation.session.is_pending() {
        "exchanging keys ...".yellow()
    } else {
        "encryption starts with the first message".dark_gray()
    };

    let info = Paragraph::new(vec![
        // 12 Blöcke, auf zwei Zeilen verteilt
        Line::from(vec![
            "Safety number: ".dark_gray(),
            conversation.safety_number[..35].to_string().into(),
        ]),
        Line::from(vec![
            "               ".into(),
            conversation.safety_number[36..].to_string().into(),
            "   compare by phone or in person".dark_gray(),
        ]),
        Line::from(vec!["Status:        ".dark_gray(), state]),
    ])
        .block(Block::bordered().title(format!(" Chat with {} ", conversation.nickname).bold()));

    frame.render_widget(info, info_area);

    // Verlauf: ganz unten, außer der Nutzer hat hochgescrollt
    let inner = messages_area.inner(Margin::new(1, 1));
    let lines = history_lines(conversation, inner.width as usize);
    let height = inner.height as usize;
    let max_scroll = lines.len().saturating_sub(height);

    // Für die Tasten merken, wie weit gescrollt werden kann
    app.chat_lines.set(lines.len());
    app.chat_height.set(height);

    // Ist das Fenster größer geworden, nicht über das Ende hinaus scrollen
    let scroll = app.chat_scroll.map_or(max_scroll, |top| top.min(max_scroll));

    let mut block = Block::bordered();

    if app.chat_scroll.is_some() {
        let hint = if app.unseen > 0 {
            format!(" ↓ {} new message(s) · End ", app.unseen).yellow().bold()
        } else {
            " ↑ older messages · End back to newest ".dark_gray()
        };

        block = block.title_bottom(Line::from(hint).right_aligned());
    }

    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .scroll((scroll.min(u16::MAX as usize) as u16, 0)),
        messages_area,
    );

    // Eingabezeile. Ist der Partner offline, sind Rahmen, Titel und Text rot.
    let (input_title, input_style) = if conversation.online {
        (" Message ", Style::new())
    } else {
        (" Offline, cannot send ", Style::new().fg(Color::Red))
    };

    render_input(frame, app, input_area, input_title, input_style, true);
}

// Eingabefeld (Chat: "Message", Liste: "cli") mit Cursor
fn render_input(frame: &mut Frame, app: &App, input_area: Rect, title: &str, style: Style, counter: bool) {
    let input_length = app.input.chars().count();

    // Ist eine Zeile länger als das Feld, wird nur ein Ausschnitt um den Cursor
    // angezeigt (ausgeliehen, nicht kopiert). Gerechnet wird mit der Breite auf dem
    // Bildschirm: Emojis und viele asiatische Schriftzeichen belegen zwei Spalten.
    // Abzüglich Rahmen und Einrückung bleibt eine Spalte für den Cursor frei.
    let available = input_area.width.saturating_sub(4) as usize;
    let scroll = input_scroll(app, available);

    let visible: Vec<Line> = app
        .input
        .split('\n')
        .map(|line| visible_part(line, scroll, available))
        .collect();

    // Rahmen + eine Spalte Einrückung: Der Text beginnt unter dem ersten Buchstaben des Titels
    let cursor_line = app.input[..app.cursor].matches('\n').count();
    let cursor_column = columns(&app.input[line_start(&app.input, app.cursor)..app.cursor]);
    let cursor_x = input_area.x + 2 + (cursor_column - scroll) as u16;

    let mut input_block = Block::bordered()
        .padding(Padding::left(1))
        .border_style(style)
        .title(Line::from(title).style(style));

    // Zeichenzähler rechts oben, gelb ab 900, rot am Limit
    if counter {
        let counter = format!(" {input_length}/{MAX_INPUT_LENGTH} ");

        let counter = if input_length >= MAX_INPUT_LENGTH {
            counter.red().bold()
        } else if input_length >= MAX_INPUT_LENGTH * 9 / 10 {
            counter.yellow()
        } else {
            counter.dark_gray()
        };

        input_block = input_block.title_top(Line::from(counter).right_aligned());
    }

    frame.render_widget(Paragraph::new(visible).style(style).block(input_block), input_area);

    // Ein offenes Fenster liegt darüber, der Cursor bleibt dann versteckt
    if app.popup.is_none() {
        frame.set_cursor_position((cursor_x, input_area.y + 1 + cursor_line as u16));
    }
}

// Zeilen des Verlaufs, selbst umbrochen: Folgezeilen beginnen unter dem Anfang
// des Textes, nicht unter der Uhrzeit. Der Text wird nur ausgeliehen, damit keine
// Kopien der Nachrichten im Speicher zurückbleiben.
fn history_lines<'a>(conversation: &'a Conversation, width: usize) -> Vec<Line<'a>> {
    let mut lines = Vec::new();

    for line in &conversation.lines {
        let time = format!("{} ", line.time).dark_gray();

        let (label, style) = match line.kind {
            LineKind::Own => ("you: ".cyan().bold(), Style::new()),
            LineKind::Peer => (
                format!("{}: ", conversation.nickname).magenta().bold(),
                Style::new(),
            ),
            LineKind::System => ("— ".dark_gray().italic(), Style::new().dark_gray().italic()),
        };

        let prefix_width = time.width() + label.width();

        let indent = if width >= prefix_width + MIN_TEXT_WIDTH {
            prefix_width
        } else {
            0
        };

        // Mehrzeilige Nachrichten (Strg+J): Jede weitere Zeile wird wie ein
        // Umbruch eingerückt und bekommt keine Uhrzeit. So kann eine Nachricht
        // nie wie eine eigene, eine System- oder eine Zeile von jemand anderem aussehen.
        let mut parts = line.text.split('\n').enumerate().flat_map(|(index, paragraph)| {
            let first_width = if index == 0 {
                width.saturating_sub(prefix_width)
            } else {
                width - indent
            };

            wrap(paragraph, first_width, width - indent)
        });

        let first = parts.next().unwrap_or_default();
        lines.push(Line::from(vec![time, label, Span::styled(first, style)]));

        for part in parts {
            lines.push(Line::from(vec![
                Span::raw(" ".repeat(indent)),
                Span::styled(part, style),
            ]));
        }
    }

    lines
}

// Bricht den Text an Leerzeichen um. Die erste Zeile hat `first_width` Spalten,
// alle weiteren `rest_width`. Wörter, die länger als eine Zeile sind, werden
// zwischen zwei Zeichen getrennt (nie mitten in einem Emoji).
fn wrap(text: &str, first_width: usize, rest_width: usize) -> Vec<&str> {
    let mut lines = Vec::new();
    // Beginn und Breite der aktuellen Zeile
    let mut start = 0;
    let mut width = 0;
    let mut limit = first_width.max(1);
    let mut offset = 0;

    for word in text.split_inclusive(' ') {
        // Leerzeichen am Ende dürfen über den Rand hinausgehen
        if width > 0 && width + word.trim_end().width() > limit {
            lines.push(text[start..offset].trim_end());
            start = offset;
            width = 0;
            limit = rest_width.max(1);
        }

        for (index, grapheme) in word.grapheme_indices(true) {
            let grapheme_width = grapheme.width();

            if width > 0 && width + grapheme_width > limit && grapheme != " " {
                lines.push(&text[start..offset + index]);
                start = offset + index;
                width = 0;
                limit = rest_width.max(1);
            }

            width += grapheme_width;
        }

        offset += word.len();
    }

    lines.push(text[start..].trim_end());

    lines
}

// Ab welcher Spalte die Eingabe angezeigt wird, damit der Cursor im Feld bleibt.
// Der Ausschnitt verschiebt sich nur, wenn der Cursor an den Rand stößt.
fn input_scroll(app: &App, available: usize) -> usize {
    let start = line_start(&app.input, app.cursor);
    let line_end = app.input[app.cursor..]
        .find('\n')
        .map_or(app.input.len(), |index| app.cursor + index);

    let cursor = columns(&app.input[start..app.cursor]);
    let line = columns(&app.input[start..line_end]);

    let mut scroll = app.input_scroll.get();

    // Cursor links oder rechts aus dem Feld: Ausschnitt nachziehen
    scroll = scroll.min(cursor).max(cursor.saturating_sub(available));

    // Hinten wurde gelöscht und es ist wieder Platz: Ausschnitt nach links ziehen
    scroll = scroll.min(line.saturating_sub(available));

    app.input_scroll.set(scroll);

    scroll
}

// Der sichtbare Teil einer Zeile der Eingabe ab Spalte `scroll`. Ein breites Zeichen,
// das nur halb ins Feld passt, wird durch Leerzeichen ersetzt.
fn visible_part(line: &str, scroll: usize, available: usize) -> Line<'_> {
    let mut column = 0;
    let mut padding = 0;
    let mut start = line.len();
    let mut end = line.len();

    for (index, grapheme) in line.grapheme_indices(true) {
        let grapheme_width = grapheme.width();

        if column < scroll {
            column += grapheme_width;

            if column > scroll {
                padding = column - scroll;
            }

            continue;
        }

        if start == line.len() {
            start = index;
        }

        if column + grapheme_width - scroll > available {
            end = index;
            break;
        }

        column += grapheme_width;
    }

    Line::from(vec![
        Span::raw(" ".repeat(padding)),
        Span::raw(&line[start..end.max(start)]),
    ])
}

// Kurzform des Public Keys für die Liste, z. B. "3f9a1c2e…b21e"
fn short_key(public_key: &str) -> String {
    if public_key.len() <= 12 {
        return public_key.to_string();
    }

    format!(
        "{}…{}",
        &public_key[..8],
        &public_key[public_key.len() - 4..]
    )
}


#[cfg(test)]
mod tests;
