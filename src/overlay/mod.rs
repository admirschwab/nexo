mod app;
mod render;

use crate::config::Config;
use crate::functions::connect::{connect, Connection};
use crate::models::protocol::ServerMessage;
use app::App;
use ed25519_dalek::SigningKey;
use futures_util::{SinkExt, StreamExt};
use ratatui::crossterm::event::{Event, EventStream, KeyEventKind};
use render::render;
use std::{error::Error, mem, time::Duration};
use tokio::time::{interval, sleep_until, timeout, Instant, MissedTickBehavior};
use tokio_tungstenite::tungstenite::Message;

// Der Server schickt alle 20 Sekunden ein Ping. Kommt so lange gar nichts,
// ist die Verbindung tot (z. B. WLAN weg), auch wenn TCP das noch nicht bemerkt hat.
const SERVER_TIMEOUT: Duration = Duration::from_secs(60);

// So oft wird geprüft, ob ein Handshake unbeantwortet geblieben ist
const TICK_INTERVAL: Duration = Duration::from_secs(1);

// Solange wartet der Reconnect höchstens. Die Oberfläche steht in der Zeit still.
const RECONNECT_TIMEOUT: Duration = Duration::from_secs(15);

// Startet das Vollbild-Overlay nach dem Login.
// Läuft, bis der Nutzer es beendet; danach wird die Verbindung geschlossen
// und alle Chats sind weg. Reißt die Verbindung ab, kann sie mit r neu
// aufgebaut werden (mit demselben Schlüssel, ohne erneute Passworteingabe).
pub async fn run_overlay(
    connection: Connection,
    nickname: String,
    signing_key: SigningKey,
    server: String,
) -> Result<(), Box<dyn Error>> {
    let (mut ws_sender, mut ws_receiver) = connection.split();

    let mut app = App::new(nickname, signing_key, server);
    let mut events = EventStream::new();
    let mut last_seen = Instant::now();

    let mut ticker = interval(TICK_INTERVAL);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);

    // Stellt das Terminal auch bei einem Panic wieder her
    let mut terminal = ratatui::init();

    let result: Result<(), Box<dyn Error>> = loop {
        if let Err(error) = terminal.draw(|frame| render(frame, &mut app)) {
            break Err(error.into());
        }

        tokio::select! {
            event = events.next() => match event {
                // Unter Windows kommen Tasten auch beim Loslassen an
                Some(Ok(Event::Key(key))) if key.kind == KeyEventKind::Press => {
                    app.handle_key(key);
                }
                Some(Ok(_)) => {}
                Some(Err(error)) => break Err(error.into()),
                None => break Ok(()),
            },

            message = ws_receiver.next(), if app.connected => {
                last_seen = Instant::now();

                match message {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(message) = serde_json::from_str::<ServerMessage>(&text) {
                            app.handle_server_message(message);
                        }
                    }
                    // Sauber geschlossen, z. B. bei einem Neustart des Servers
                    Some(Ok(Message::Close(_))) => {
                        app.disconnected("the server closed the connection");
                    }
                    Some(Err(error)) => app.disconnected(&format!("network error ({error})")),
                    // Ohne Close-Nachricht beendet, z. B. von einem Proxy dazwischen
                    None => app.disconnected("the connection was closed without notice"),
                    // Pings beantwortet tungstenite selbst
                    Some(Ok(_)) => {}
                }
            },

            _ = sleep_until(last_seen + SERVER_TIMEOUT), if app.connected => {
                app.disconnected("no response from the server for 60 seconds");
            },

            _ = ticker.tick() => app.tick(),
        }

        if app.reconnect_requested {
            app.reconnecting();

            // "Reconnecting ..." anzeigen, bevor die Schleife auf den Server wartet
            if let Err(error) = terminal.draw(|frame| render(frame, &mut app)) {
                break Err(error.into());
            }

            let config = Config {
                server: app.server.clone(),
            };

            // Derselbe Login wie bei `nexo login`: TLS-Prüfung und Challenge-Response
            match timeout(RECONNECT_TIMEOUT, connect(&config, app.signing_key())).await {
                Ok(Ok((connection, _))) => {
                    // Die alte Verbindung wird damit geschlossen
                    (ws_sender, ws_receiver) = connection.split();
                    last_seen = Instant::now();
                    app.reconnected();
                }
                Ok(Err(error)) => app.reconnect_failed(&error.to_string()),
                Err(_) => app.reconnect_failed("no answer from the server"),
            }
        }

        // Alles verschicken, was beim Verarbeiten angefallen ist
        for message in mem::take(&mut app.outgoing) {
            if !app.connected {
                break;
            }

            let Ok(text) = serde_json::to_string(&message) else {
                continue;
            };

            if let Err(error) = ws_sender.send(Message::text(text)).await {
                app.disconnected(&format!("could not send ({error})"));
            }
        }

        if app.should_quit {
            break Ok(());
        }
    };

    ratatui::restore();

    // Verbindung schließen: Der Server nimmt uns aus der Online-Liste
    let _ = ws_sender.close().await;

    result
}
