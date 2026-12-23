use crate::chat::{
    crypto::{safety_number, HandshakeRole},
    session::{HandshakeTimeout, ReceivedText, Session},
};
use crate::models::{
    peer_message::PeerMessage,
    protocol::{ClientMessage, OnlineUser, ServerMessage},
};
use ed25519_dalek::{SigningKey, VerifyingKey};
use ratatui::{
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    widgets::ListState,
};
use std::cell::Cell;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
use zeroize::{Zeroize, Zeroizing};

// Weitere Zeichen werden bei der Eingabe ignoriert
pub const MAX_INPUT_LENGTH: usize = 1000;

// Zeilen pro Nachricht (Strg+J). Gilt auch für empfangene Nachrichten,
// damit niemand den Verlauf mit Leerzeilen fluten kann.
pub const MAX_INPUT_LINES: usize = 5;

pub enum LineKind {
    Own,
    Peer,
    System,
}

pub struct ChatLine {
    pub time: String,
    pub kind: LineKind,
    pub text: String,
}

// Der Verlauf soll nach dem Beenden nicht im Arbeitsspeicher zurückbleiben
impl Drop for ChatLine {
    fn drop(&mut self) {
        self.text.zeroize();
    }
}

// Ein Eintrag in der Liste: ein Nutzer, der online ist, oder ein Chat mit
// jemandem, der inzwischen offline ist (ausgegraut bis Nexo beendet wird)
pub struct Conversation {
    pub nickname: String,
    pub public_key: String,
    pub verifying_key: VerifyingKey,
    pub online: bool,
    // Verbindung des Partners, zu der die aktuelle Sitzung gehört
    connection_id: u64,
    // Verlauf, nur im Arbeitsspeicher
    pub lines: Vec<ChatLine>,
    pub unread: usize,
    pub session: Session,
    // Aus beiden Public Keys berechnet, zum Vergleichen am Telefon oder persönlich
    pub safety_number: String,
}

impl Conversation {
    fn push(&mut self, kind: LineKind, text: String) {
        self.lines.push(ChatLine {
            time: chrono::Local::now().format("%H:%M").to_string(),
            kind,
            text,
        });
    }

    fn system(&mut self, text: String) {
        self.push(LineKind::System, text);
    }

    // Wie `system`, aber nicht noch einmal, wenn dieselbe Meldung schon die letzte
    // Zeile ist (z. B. wenn man mehrmals an einen Offline-Partner schreibt)
    fn system_once(&mut self, text: String) {
        let repeated = self
            .lines
            .last()
            .is_some_and(|line| matches!(line.kind, LineKind::System) && line.text == text);

        if !repeated {
            self.system(text);
        }
    }
}

#[derive(PartialEq)]
pub enum View {
    List,
    // Offener Chat, identifiziert über den Public Key
    Chat(String),
}

// Fenster über der aktuellen Ansicht, geöffnet mit /help bzw. /shortcuts
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Popup {
    Help,
    Shortcuts,
}

// Zustand des Overlays
pub struct App {
    pub nickname: String,
    pub public_key: String,
    pub server: String,
    signing_key: SigningKey,
    pub connected: bool,
    pub conversations: Vec<Conversation>,
    pub list_state: ListState,
    pub view: View,
    // Eingabe der aktuellen Ansicht: in der Liste das Feld "cli" für Befehle,
    // im Chat der Nachrichtenentwurf
    pub input: String,
    // Position des Cursors in `input` (Byte-Index, immer an einer Zeichengrenze)
    pub cursor: usize,
    // Eingabe der anderen Ansicht. Beim Wechsel zwischen Liste und Chat werden
    // `input` und `parked_input` getauscht (ohne Kopie), so bleibt der Entwurf im
    // Chat stehen und beide Felder nutzen dieselbe Bearbeitung.
    parked_input: String,
    parked_cursor: usize,
    // Offenes Fenster (/help, /shortcuts) und wie weit darin gescrollt ist
    pub popup: Option<Popup>,
    pub popup_scroll: usize,
    // Erste sichtbare Spalte der Eingabe, wenn eine Zeile länger als das Feld ist
    // (gilt für alle Zeilen gleich). Wird beim Zeichnen angepasst, damit der
    // Cursor sichtbar bleibt.
    pub input_scroll: Cell<usize>,
    // Oberste sichtbare Zeile des Verlaufs im offenen Chat.
    // None: ganz unten, neue Nachrichten rutschen automatisch nach.
    pub chat_scroll: Option<usize>,
    // Neue Nachrichten, seit hochgescrollt wurde (für den Hinweis unten im Verlauf)
    pub unseen: usize,
    // Zeilen des Verlaufs und Höhe des Felds beim letzten Zeichnen.
    // Daraus ergibt sich, wie weit gescrollt werden kann.
    pub chat_lines: Cell<usize>,
    pub chat_height: Cell<usize>,
    pub status: String,
    // Warum und wann die Verbindung abgerissen ist. Bleibt stehen, auch wenn
    // `status` beim Wechseln der Ansicht geleert wird.
    pub disconnect_reason: String,
    pub should_quit: bool,
    // Esc in der Liste wurde einmal gedrückt: Ein zweites Esc beendet Nexo
    pub quit_pending: bool,
    // Nach einem Abriss der eigenen Verbindung: Bis die neue Online-Liste da ist,
    // schreibt niemand "went offline" oder "back online" in die Chats. Die Partner
    // sind nicht gegangen, nur die eigene Verbindung fehlt.
    resync: bool,
    // Nach einem Abriss mit /reconnect angefordert (die Ereignisschleife baut die Verbindung neu auf)
    pub reconnect_requested: bool,
    // Nachrichten, die an den Server gehen sollen (die Ereignisschleife verschickt sie)
    pub outgoing: Vec<ClientMessage>,
}

impl App {
    pub fn new(nickname: String, signing_key: SigningKey, server: String) -> Self {
        Self {
            nickname,
            public_key: hex::encode(signing_key.verifying_key().to_bytes()),
            server,
            signing_key,
            connected: true,
            conversations: Vec::new(),
            list_state: ListState::default(),
            view: View::List,
            // Platz für die längste erlaubte Eingabe (bis zu 4 Bytes pro Zeichen).
            // So wird der Puffer beim Tippen nie umkopiert und es bleiben
            // keine alten Kopien der Eingabe im Speicher liegen.
            input: String::with_capacity(MAX_INPUT_LENGTH * 4),
            cursor: 0,
            parked_input: String::with_capacity(MAX_INPUT_LENGTH * 4),
            parked_cursor: 0,
            popup: None,
            popup_scroll: 0,
            input_scroll: Cell::new(0),
            chat_scroll: None,
            unseen: 0,
            chat_lines: Cell::new(0),
            chat_height: Cell::new(0),
            status: String::new(),
            disconnect_reason: String::new(),
            should_quit: false,
            quit_pending: false,
            resync: false,
            reconnect_requested: false,
            outgoing: Vec::new(),
        }
    }

    pub fn signing_key(&self) -> &SigningKey {
        &self.signing_key
    }

    pub fn online_count(&self) -> usize {
        self.conversations
            .iter()
            .filter(|conversation| conversation.online)
            .count()
    }

    pub fn open_conversation(&self) -> Option<&Conversation> {
        match &self.view {
            View::Chat(public_key) => self.find(public_key).map(|index| &self.conversations[index]),
            View::List => None,
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('c') && key.modifiers == KeyModifiers::CONTROL {
            self.should_quit = true;
            return;
        }

        // Ein offenes Fenster nimmt alle Tasten, bis es geschlossen wird
        if self.popup.is_some() {
            self.handle_popup_key(key);
            return;
        }

        // Nur ein zweites Esc in der Liste beendet Nexo, jede andere Taste bricht ab
        if !(key.code == KeyCode::Esc && self.view == View::List) {
            self.quit_pending = false;
        }

        match self.view {
            View::List => self.handle_list_key(key),
            View::Chat(_) => self.handle_chat_key(key),
        }
    }

    fn handle_popup_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Enter => self.popup = None,
            // Wie weit gescrollt werden kann, begrenzt das Zeichnen
            KeyCode::Up => self.popup_scroll = self.popup_scroll.saturating_sub(1),
            KeyCode::Down => self.popup_scroll += 1,
            KeyCode::PageUp => self.popup_scroll = self.popup_scroll.saturating_sub(10),
            KeyCode::PageDown => self.popup_scroll += 10,
            KeyCode::Home => self.popup_scroll = 0,
            _ => {}
        }
    }

    // Liste: ↑/↓ wählen einen Nutzer, alles Getippte landet im Feld "cli"
    fn handle_list_key(&mut self, key: KeyEvent) {
        match key.code {
            // Esc leert zuerst das Feld, danach beendet Esc Esc Nexo
            KeyCode::Esc if !self.input.is_empty() => self.clear_input(),
            KeyCode::Esc if self.quit_pending => self.should_quit = true,
            KeyCode::Esc => self.quit_pending = true,
            KeyCode::Up => self.list_state.select_previous(),
            KeyCode::Down => self.list_state.select_next(),
            // Leeres Feld: Enter öffnet den Chat, sonst wird der Befehl ausgeführt
            KeyCode::Enter if self.input.trim().is_empty() => {
                self.clear_input();
                self.open_selected_chat();
            }
            KeyCode::Enter => {
                let command = self.input.trim().to_string();
                self.clear_input();
                self.run_command(&command);
            }
            // → öffnet den Chat wie Enter, solange im Feld nichts steht
            KeyCode::Right if self.input.is_empty() => self.open_selected_chat(),
            _ => self.edit_input(key),
        }
    }

    fn open_selected_chat(&mut self) {
        let selected = self
            .list_state
            .selected()
            .and_then(|index| self.conversations.get_mut(index));

        let Some(conversation) = selected else {
            return;
        };

        conversation.unread = 0;
        let public_key = conversation.public_key.clone();

        self.set_view(View::Chat(public_key));
        self.status.clear();
        // Ein Chat öffnet immer bei den neuesten Nachrichten
        self.chat_scroll = None;
        self.unseen = 0;
    }

    fn handle_chat_key(&mut self, key: KeyEvent) {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        match key.code {
            KeyCode::Esc => self.leave_chat(),
            // ← bei leerem Feld zurück zur Liste. Steht etwas im Feld (auch nur ein
            // Leerzeichen), bewegt ← wie gewohnt den Cursor.
            KeyCode::Left if self.input.is_empty() => self.leave_chat(),
            // Zeilenumbruch nur mit Strg+J (das Steuerzeichen für einen Zeilenumbruch).
            // Manche Terminals melden Strg+J als das Zeichen '\n', das ist dieselbe Taste.
            // Alt+Enter und Strg+Enter tun nichts, damit eine halbe Nachricht nicht
            // versehentlich abgeschickt wird.
            KeyCode::Enter if alt || control => {}
            KeyCode::Char('j' | 'J') if control && !alt => self.insert_newline(),
            KeyCode::Char('\n') => self.insert_newline(),
            KeyCode::Enter => self.submit_chat_input(),
            // Pfeiltasten bewegen nur den Cursor, gescrollt wird mit PgUp/PgDn, Home und End
            KeyCode::PageUp => self.scroll_up(1),
            KeyCode::PageDown => self.scroll_down(1),
            KeyCode::Home => self.scroll_to_top(),
            KeyCode::End => self.scroll_to_bottom(),
            KeyCode::Up => self.cursor = self.line_above(),
            KeyCode::Down => self.cursor = self.line_below(),
            _ => self.edit_input(key),
        }
    }

    // Bearbeiten der Eingabe, gleich in der Liste und im Chat.
    // Der Puffer hat Platz für die längste Eingabe: Einfügen und Löschen
    // verschieben nur innerhalb des Puffers, es entstehen keine Kopien.
    fn edit_input(&mut self, key: KeyEvent) {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        match key.code {
            KeyCode::Left if control => self.cursor = self.previous_word(),
            KeyCode::Right if control => self.cursor = self.next_word(),
            KeyCode::Left => self.cursor = self.previous_boundary(),
            KeyCode::Right => self.cursor = self.next_boundary(),
            KeyCode::Backspace if alt => {
                let start = self.previous_word();
                self.input.replace_range(start..self.cursor, "");
                self.cursor = start;
            }
            // Löscht ein ganzes sichtbares Zeichen. Viele Emojis bestehen aus mehreren
            // Teilen (z. B. 👍🏽 oder 👨‍👩‍👧), die sonst einzeln gelöscht würden.
            KeyCode::Backspace => {
                let start = self.previous_boundary();
                self.input.replace_range(start..self.cursor, "");
                self.cursor = start;
            }
            KeyCode::Delete if control => {
                let end = self.next_word();
                self.input.replace_range(self.cursor..end, "");
            }
            KeyCode::Delete => {
                let end = self.next_boundary();
                self.input.replace_range(self.cursor..end, "");
            }
            // AltGr-Zeichen (z. B. @ auf deutscher Tastatur) kommen als Strg+Alt an.
            // Umbrüche fügt nur Strg+J im Chat ein.
            KeyCode::Char(c) if key.modifiers != KeyModifiers::CONTROL && !c.is_control() => {
                self.insert(c)
            }
            _ => {}
        }
    }

    // Wechselt die Ansicht. Zwischen Liste und Chat werden dabei die Eingaben getauscht.
    fn set_view(&mut self, view: View) {
        if (self.view == View::List) != (view == View::List) {
            std::mem::swap(&mut self.input, &mut self.parked_input);
            std::mem::swap(&mut self.cursor, &mut self.parked_cursor);
            self.input_scroll.set(0);
        }

        self.view = view;
    }

    // Überschreibt die Eingabe mit Nullen, der Puffer bleibt erhalten
    fn clear_input(&mut self) {
        self.input.zeroize();
        self.cursor = 0;
        self.input_scroll.set(0);
    }

    // Zurück zur Nutzerliste. Der Entwurf bleibt stehen.
    fn leave_chat(&mut self) {
        self.set_view(View::List);
        self.status.clear();
    }

    // --- Befehle ---

    // Führt einen Befehl aus dem Feld "cli" oder dem Chat aus
    fn run_command(&mut self, command: &str) {
        self.status.clear();

        match command.to_lowercase().as_str() {
            "/help" => self.open_popup(Popup::Help),
            "/shortcuts" => self.open_popup(Popup::Shortcuts),
            "/clear" => self.clear_chat(),
            "/reconnect" if self.connected => self.status = "Already connected".to_string(),
            "/reconnect" => self.reconnect_requested = true,
            "/quit" => self.should_quit = true,
            other if other.starts_with('/') => {
                self.status = "Unknown command. Type /help for all commands.".to_string()
            }
            _ => self.status = "Commands start with /. Type /help for help.".to_string(),
        }
    }

    fn open_popup(&mut self, popup: Popup) {
        self.popup = Some(popup);
        self.popup_scroll = 0;
    }

    // /clear: leert den Verlauf des offenen Chats, nur auf diesem Rechner.
    // Die Sitzung bleibt bestehen, der Partner merkt nichts.
    fn clear_chat(&mut self) {
        let index = match &self.view {
            View::Chat(public_key) => self.find(public_key),
            View::List => None,
        };

        let Some(index) = index else {
            self.status = "/clear only works in a chat".to_string();
            return;
        };

        // ChatLine überschreibt ihren Text beim Freigeben mit Nullen
        self.conversations[index].lines.clear();
        self.chat_scroll = None;
        self.unseen = 0;
        self.status = "Chat history cleared (only on this computer)".to_string();
    }

    // Ein Umbruch nur, wenn vor dem Cursor schon Text steht (nicht nur Leerzeichen
    // oder Umbrüche). Leere Zeilen am Anfang einer Nachricht gibt es so nicht.
    fn insert_newline(&mut self) {
        if self.input[..self.cursor].trim().is_empty() {
            return;
        }

        if self.input_lines() < MAX_INPUT_LINES {
            self.insert('\n');
        }
    }

    fn insert(&mut self, c: char) {
        if self.input.chars().count() < MAX_INPUT_LENGTH {
            self.input.insert(self.cursor, c);
            self.cursor += c.len_utf8();
        }
    }

    pub fn input_lines(&self) -> usize {
        self.input.matches('\n').count() + 1
    }

    // ↑: in die Zeile darüber, möglichst in dieselbe Spalte
    fn line_above(&self) -> usize {
        let start = line_start(&self.input, self.cursor);

        if start == 0 {
            return self.cursor;
        }

        let column = columns(&self.input[start..self.cursor]);
        let above = line_start(&self.input, start - 1);

        position_at_column(&self.input, above, start - 1, column)
    }

    // ↓: in die Zeile darunter, möglichst in dieselbe Spalte
    fn line_below(&self) -> usize {
        let Some(end) = self.input[self.cursor..].find('\n').map(|index| self.cursor + index) else {
            return self.cursor;
        };

        let column = columns(&self.input[line_start(&self.input, self.cursor)..self.cursor]);
        let below = end + 1;
        let below_end = self.input[below..]
            .find('\n')
            .map_or(self.input.len(), |index| below + index);

        position_at_column(&self.input, below, below_end, column)
    }

    // Weiteste Position: die letzte Zeile steht ganz unten
    fn max_scroll(&self) -> usize {
        self.chat_lines.get().saturating_sub(self.chat_height.get())
    }

    fn scroll_up(&mut self, lines: usize) {
        let max = self.max_scroll();

        // Alles passt ins Feld, es gibt nichts zu scrollen
        if max == 0 {
            return;
        }

        let top = self.chat_scroll.unwrap_or(max).min(max);
        self.chat_scroll = Some(top.saturating_sub(lines));
    }

    fn scroll_down(&mut self, lines: usize) {
        let Some(top) = self.chat_scroll else {
            return;
        };

        if top + lines >= self.max_scroll() {
            self.scroll_to_bottom();
        } else {
            self.chat_scroll = Some(top + lines);
        }
    }

    fn scroll_to_top(&mut self) {
        if self.max_scroll() > 0 {
            self.chat_scroll = Some(0);
        }
    }

    fn scroll_to_bottom(&mut self) {
        self.chat_scroll = None;
        self.unseen = 0;
    }

    // Anfang des sichtbaren Zeichens vor dem Cursor
    fn previous_boundary(&self) -> usize {
        self.input[..self.cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(index, _)| index)
    }

    // Ende des sichtbaren Zeichens nach dem Cursor
    fn next_boundary(&self) -> usize {
        self.input[self.cursor..]
            .graphemes(true)
            .next()
            .map_or(self.cursor, |grapheme| self.cursor + grapheme.len())
    }

    // Strg+←: an den Anfang des aktuellen oder vorigen Worts
    fn previous_word(&self) -> usize {
        let mut position = self.cursor;
        let mut in_word = false;

        for (index, grapheme) in self.input[..self.cursor].grapheme_indices(true).rev() {
            let space = is_space(grapheme);

            if space && in_word {
                break;
            }

            in_word |= !space;
            position = index;
        }

        position
    }

    // Strg+→: an den Anfang des nächsten Worts (oder ans Ende)
    fn next_word(&self) -> usize {
        let mut after_space = false;

        for (index, grapheme) in self.input[self.cursor..].grapheme_indices(true) {
            let space = is_space(grapheme);

            if !space && after_space {
                return self.cursor + index;
            }

            after_space |= space;
        }

        self.input.len()
    }

    // Enter im Chat: Was mit / beginnt, ist ein Befehl und wird nie verschickt.
    // Mit // beginnt eine Nachricht, die mit / anfängt (ein / wird entfernt).
    fn submit_chat_input(&mut self) {
        let trimmed = self.input.trim();

        if trimmed.starts_with('/') && !trimmed.starts_with("//") {
            let command = trimmed.to_string();
            self.clear_input();
            self.run_command(&command);
            return;
        }

        let text = trimmed.strip_prefix('/').filter(|_| trimmed.starts_with("//")).unwrap_or(trimmed);

        self.send_message(Zeroizing::new(text.to_string()));
    }

    fn send_message(&mut self, text: Zeroizing<String>) {
        if text.is_empty() {
            return;
        }

        let View::Chat(public_key) = &self.view else {
            return;
        };

        let Some(index) = self.find(public_key) else {
            return;
        };

        let conversation = &mut self.conversations[index];

        if !conversation.online {
            conversation.system_once(format!(
                "{} is offline, message not sent",
                conversation.nickname
            ));
            return;
        }

        // Überschreibt die Eingabe mit Nullen, der Puffer bleibt erhalten
        self.input.zeroize();
        self.cursor = 0;
        self.input_scroll.set(0);

        match conversation.session.send_text(
            &self.signing_key,
            &conversation.verifying_key,
            text.clone(),
        ) {
            Ok(messages) => {
                conversation.push(LineKind::Own, text.to_string());
                // Nach dem Senden die eigene Nachricht zeigen
                self.chat_scroll = None;
                self.unseen = 0;
                queue(&mut self.outgoing, &conversation.public_key, messages);
            }
            Err(error) => conversation.system(format!("Could not send message: {error}")),
        }
    }

    pub fn handle_server_message(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::OnlineUsers { users } => {
                self.set_online_users(users);
                self.resync = false;
            }
            ServerMessage::Received { from, payload } => self.receive(from, payload),
            ServerMessage::NotDelivered { to } => {
                if let Some(index) = self.find(&to) {
                    let conversation = &mut self.conversations[index];

                    conversation.system_once(format!(
                        "{} is offline, message not delivered",
                        conversation.nickname
                    ));
                }
            }
            ServerMessage::RateLimited { to } => {
                if let Some(index) = self.find(&to) {
                    let conversation = &mut self.conversations[index];

                    conversation.system("Slow down, message not delivered".to_string());

                    // War es der Handshake, würde die Sitzung sonst ewig warten
                    if conversation.session.is_pending() {
                        let dropped = conversation.session.reset();

                        if dropped > 0 {
                            conversation.system(format!("{dropped} message(s) could not be delivered"));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn receive(&mut self, from: String, payload: String) {
        // Nachrichten von Unbekannten (nicht in der Liste) werden ignoriert
        let Some(index) = self.find(&from) else {
            return;
        };

        let Ok(message) = serde_json::from_str::<PeerMessage>(&payload) else {
            return;
        };

        let role = match message {
            PeerMessage::HandshakeReply { .. } => HandshakeRole::Reply,
            _ => HandshakeRole::Init,
        };

        let viewing = self.view == View::Chat(from.clone());
        let conversation = &mut self.conversations[index];

        match message {
            PeerMessage::HandshakeInit {
                ephemeral_key,
                signature,
            }
            | PeerMessage::HandshakeReply {
                ephemeral_key,
                signature,
            } => match conversation.session.receive_handshake(
                role,
                &self.signing_key,
                &conversation.verifying_key,
                &ephemeral_key,
                &signature,
            ) {
                Ok(messages) => queue(&mut self.outgoing, &from, messages),
                Err(_) => conversation.system(format!(
                    "Warning: invalid key exchange from {} was ignored",
                    conversation.nickname
                )),
            },

            PeerMessage::Text { nonce, ciphertext } => match conversation.session.receive_text(
                &self.signing_key,
                &conversation.verifying_key,
                &nonce,
                &ciphertext,
            ) {
                ReceivedText::Text { mut text, lost } => {
                    sanitize(&mut text);

                    // Der Server hat Nachrichten verworfen oder nicht zugestellt
                    if lost > 0 {
                        conversation.system(format!(
                            "{lost} message(s) from {} got lost on the way",
                            conversation.nickname
                        ));
                    }

                    conversation.push(LineKind::Peer, text);

                    // Hochgescrollt: Der Ausschnitt bleibt stehen, unten erscheint ein Hinweis
                    if viewing && self.chat_scroll.is_some() {
                        self.unseen += 1;
                    }

                    if !viewing {
                        conversation.unread += 1;
                        self.status = format!("New message from {}", conversation.nickname);
                    }
                }
                ReceivedText::NoSession(messages) => {
                    conversation.system(format!(
                        "A message from {} could not be decrypted, setting up a new encrypted session",
                        conversation.nickname
                    ));
                    queue(&mut self.outgoing, &from, messages);
                }
                ReceivedText::Invalid => conversation.system(format!(
                    "Warning: a message from {} could not be decrypted",
                    conversation.nickname
                )),
            },
        }
    }

    // Wird regelmäßig aufgerufen: wiederholt unbeantwortete Handshakes
    pub fn tick(&mut self) {
        if !self.connected {
            return;
        }

        for conversation in &mut self.conversations {
            if !conversation.online || !conversation.session.is_pending() {
                continue;
            }

            match conversation
                .session
                .check_timeout(&self.signing_key, &conversation.verifying_key)
            {
                Ok(HandshakeTimeout::Waiting) => {}
                Ok(HandshakeTimeout::Retry(messages)) => {
                    queue(&mut self.outgoing, &conversation.public_key, messages);
                }
                Ok(HandshakeTimeout::GaveUp(dropped)) => {
                    conversation.system(format!(
                        "Could not set up an encrypted session with {}",
                        conversation.nickname
                    ));

                    if dropped > 0 {
                        conversation.system(format!("{dropped} message(s) could not be delivered"));
                    }
                }
                Err(error) => {
                    let dropped = conversation.session.reset();

                    conversation.system(format!("Key exchange failed: {error}"));

                    if dropped > 0 {
                        conversation.system(format!("{dropped} message(s) could not be delivered"));
                    }
                }
            }
        }
    }

    // Mit der Uhrzeit lässt sich ein Abriss z. B. einem Neustart des Servers oder
    // der eigenen Leitung zuordnen. Alle Sitzungsschlüssel werden dabei verworfen
    // (die Partner gelten als offline).
    pub fn disconnected(&mut self) {
        self.connected = false;
        self.resync = true;
        self.set_online_users(Vec::new());
        self.set_view(View::List);
        // Eine alte Meldung würde den Grund sonst verdecken
        self.status.clear();
        self.disconnect_reason = format!(
            "Connection to server lost at {}. Type /reconnect to reconnect.",
            chrono::Local::now().format("%H:%M:%S")
        );
    }

    pub fn reconnecting(&mut self) {
        self.reconnect_requested = false;
        self.status.clear();
        self.disconnect_reason = "Reconnecting ...".to_string();
    }

    pub fn reconnect_failed(&mut self) {
        self.disconnect_reason = format!(
            "Reconnect failed at {}. Type /reconnect to try again.",
            chrono::Local::now().format("%H:%M:%S")
        );
    }

    // Neue Verbindung, der Server schickt gleich die Online-Liste. Die Sitzungen
    // wurden beim Abriss verworfen, mit jedem Partner wird neu ausgehandelt.
    pub fn reconnected(&mut self) {
        self.connected = true;
        self.disconnect_reason.clear();
        self.status = "Reconnected".to_string();
    }

    fn find(&self, public_key: &str) -> Option<usize> {
        self.conversations
            .iter()
            .position(|conversation| conversation.public_key == public_key)
    }

    fn set_online_users(&mut self, users: Vec<OnlineUser>) {
        // Auswahl beim selben Eintrag halten, auch wenn sich die Liste ändert
        let selected_key = self
            .list_state
            .selected()
            .and_then(|index| self.conversations.get(index))
            .map(|conversation| conversation.public_key.clone());

        // Nach einem eigenen Verbindungsabriss keine Meldungen über die Partner
        let quiet = self.resync;

        for conversation in &mut self.conversations {
            let current = users
                .iter()
                .find(|user| user.public_key == conversation.public_key);

            let online = current.is_some();

            // Neu verbunden, ohne dazwischen offline gewesen zu sein:
            // Der Partner hat seine Schlüssel verloren, also neu aushandeln
            if let Some(user) = current {
                if conversation.online && user.connection_id != conversation.connection_id {
                    let dropped = conversation.session.reset();

                    if !conversation.lines.is_empty() && !quiet {
                        conversation.system(format!("{} reconnected", conversation.nickname));
                    }

                    if dropped > 0 {
                        conversation.system(format!("{dropped} message(s) could not be delivered"));
                    }
                }

                conversation.connection_id = user.connection_id;
            }

            if conversation.online && !online {
                conversation.online = false;

                // Schlüssel dieser Sitzung verwerfen
                let dropped = conversation.session.reset();

                if !conversation.lines.is_empty() && !quiet {
                    conversation.system(format!("{} went offline", conversation.nickname));
                }

                if dropped > 0 {
                    conversation.system(format!("{dropped} message(s) could not be delivered"));
                }
            } else if !conversation.online && online {
                conversation.online = true;

                if !conversation.lines.is_empty() && !quiet {
                    conversation.system(format!("{} is back online", conversation.nickname));
                }
            }
        }

        for user in users {
            if user.public_key == self.public_key || self.find(&user.public_key).is_some() {
                continue;
            }

            let Some(verifying_key) = parse_verifying_key(&user.public_key) else {
                continue;
            };

            let safety_number = safety_number(&self.signing_key.verifying_key(), &verifying_key);

            self.conversations.push(Conversation {
                nickname: user.nickname,
                public_key: user.public_key,
                verifying_key,
                online: true,
                connection_id: user.connection_id,
                lines: Vec::new(),
                unread: 0,
                session: Session::None,
                safety_number,
            });
        }

        // Offline ohne Verlauf braucht niemand in der Liste
        self.conversations
            .retain(|conversation| conversation.online || !conversation.lines.is_empty());

        // Online zuerst, dann alphabetisch
        self.conversations.sort_by_key(|conversation| {
            (!conversation.online, conversation.nickname.to_lowercase())
        });

        let chat_gone = match &self.view {
            View::Chat(public_key) => self.find(public_key).is_none(),
            View::List => false,
        };

        if chat_gone {
            self.set_view(View::List);
        }

        let index = selected_key
            .and_then(|key| self.find(&key))
            .or(if self.conversations.is_empty() { None } else { Some(0) });

        self.list_state.select(index);
    }
}

// Eine angefangene Eingabe soll nach dem Beenden nicht im Speicher zurückbleiben
impl Drop for App {
    fn drop(&mut self) {
        self.input.zeroize();
    }
}

fn is_space(grapheme: &str) -> bool {
    grapheme.chars().all(char::is_whitespace)
}

// Breite auf dem Bildschirm, Zeichen für Zeichen gezählt (wie beim Anzeigen)
pub fn columns(text: &str) -> usize {
    text.graphemes(true).map(|grapheme| grapheme.width()).sum()
}

// Anfang der Zeile, in der `position` liegt
pub fn line_start(text: &str, position: usize) -> usize {
    text[..position].rfind('\n').map_or(0, |index| index + 1)
}

// Position in der Zeile `start..end`, die der Spalte `column` am nächsten liegt,
// ohne über sie hinauszugehen (nie mitten in einem Emoji)
fn position_at_column(text: &str, start: usize, end: usize, column: usize) -> usize {
    let mut width = 0;

    for (index, grapheme) in text[start..end].grapheme_indices(true) {
        width += grapheme.width();

        if width > column {
            return start + index;
        }
    }

    end
}

// Empfangener Text: Steuerzeichen entfernen, nur Zeilenumbrüche bleiben. Sonst
// könnte ein manipulierter Client z. B. Escape-Sequenzen ans Terminal schicken.
// Zeilen über MAX_INPUT_LINES hinaus werden an die letzte erlaubte angehängt.
// Beides passiert im selben Puffer, es bleiben keine Kopien zurück.
fn sanitize(text: &mut String) {
    text.retain(|c| c == '\n' || !c.is_control());

    let extra: Vec<usize> = text
        .match_indices('\n')
        .skip(MAX_INPUT_LINES - 1)
        .map(|(index, _)| index)
        .collect();

    for index in extra {
        text.replace_range(index..index + 1, " ");
    }
}

fn queue(outgoing: &mut Vec<ClientMessage>, to: &str, messages: Vec<PeerMessage>) {
    for message in messages {
        if let Ok(payload) = serde_json::to_string(&message) {
            outgoing.push(ClientMessage::Send {
                to: to.to_string(),
                payload,
            });
        }
    }
}

fn parse_verifying_key(public_key: &str) -> Option<VerifyingKey> {
    let bytes: [u8; 32] = hex::decode(public_key).ok()?.try_into().ok()?;

    VerifyingKey::from_bytes(&bytes).ok()
}

#[cfg(test)]
mod tests;
