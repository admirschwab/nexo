# Nexo

**A privacy-focused, end-to-end encrypted messenger for the terminal, written in Rust.**

Messages are encrypted on your computer before they leave it. The server only passes them on and
never sees their content. It stores just what it needs to connect people:

* your **public key**
* your **nickname**

While you are connected, it also knows that you are **online** and, while it passes a message on,
who it is from and who it is for. None of this is written to disk.

There is no chat history: not on the server, and not on your computer. Messages only reach people
who are online, and once you close Nexo, the conversation is gone.

## Features

* End-to-end encryption with a fresh key for every session
* Safety numbers: compare a 60-digit number with your contact (by phone or in person) to make sure
  nobody, not even the server, is listening in
* Lost, replayed or reordered messages are detected
* Your private key is stored encrypted with your password
* No accounts, e-mail addresses or phone numbers: your identity is a key pair
* No message storage, no chat history, no cloud sync
* Delete your account at any time with `nexo unregister`: the server forgets your public key and nickname
* Multi-line messages (up to 5 lines and 1000 characters)
* Reconnect with `/reconnect` if the connection drops, without entering your password again
* Emoji support

## Installation

### Windows

Open PowerShell and run:

```powershell
irm https://raw.githubusercontent.com/admirschwab/nexo-cli/main/install.ps1 | iex
```

This downloads `nexo.exe` from the latest release, verifies its SHA-256 checksum, installs it to
`%LOCALAPPDATA%\Programs\nexo` and adds it to your PATH. No administrator rights are needed.
Afterwards, `nexo` works in any terminal.

Use [Windows Terminal](https://aka.ms/terminal): the old console window cannot show emojis.

### macOS and Linux

Open a terminal and run:

```sh
curl -fsSL https://raw.githubusercontent.com/admirschwab/nexo-cli/main/install.sh | sh
```

This downloads the right `nexo` for your system (macOS Apple Silicon / Intel, Linux x86_64) from the
latest release, verifies its SHA-256 checksum and installs it to `~/.local/bin`. No administrator
rights are needed. If that folder is not in your PATH yet, the script shows the line to add.
To install somewhere else, set `NEXO_INSTALL_DIR`:

```sh
curl -fsSL https://raw.githubusercontent.com/admirschwab/nexo-cli/main/install.sh | NEXO_INSTALL_DIR=~/bin sh
```

Use the same variable for `uninstall.sh`.

### From source (any platform)

With [Rust](https://rustup.rs) 1.88 or newer installed:

```sh
cargo install --git https://github.com/admirschwab/nexo-cli
```

### Updating

Run the install command for your system again. Your identity is not touched. Check the installed version with
`nexo --version`.

A server can require a minimum version. If yours is too old, Nexo tells you when you log in and
shows the command to update.

### Uninstalling

On Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/admirschwab/nexo-cli/main/uninstall.ps1 | iex
```

On macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/admirschwab/nexo-cli/main/uninstall.sh | sh
```

This removes the program but keeps your identity (see [Files](#files)), so your account on the
server still exists. To delete your account completely, run `nexo unregister` **before**
uninstalling.

Installed from source? Remove it with `cargo uninstall nexo-cli`.

## Getting started

```sh
nexo register
```

Choose a nickname (3–20 characters: letters, digits, `_` or `-`), enter the address of your Nexo
server (e.g. `https://chat.example.com`) and a password with at least 8 characters.

```sh
nexo login
```

Enter your password, pick someone from the list of online users and start chatting.
Type `/help` for all commands and `/shortcuts` for all keyboard shortcuts.

## Terminal commands

| Command | Description |
|---|---|
| `nexo register` | Create a new identity and register it on a server |
| `nexo login` | Log in and chat |
| `nexo passwd` | Change your password |
| `nexo server` | Show the server address |
| `nexo server <url>` | Change the server address (e.g. if the server moved) |
| `nexo unregister` | Permanently delete your identity from the server and this computer |
| `nexo --version` | Show the installed version |

## Commands in Nexo

Type these in the **cli** box below the user list, or in the message box of a chat, and press
`Enter`:

| Command | Description |
|---|---|
| `/help` | Show all commands and how to report a bug |
| `/shortcuts` | Show all keyboard shortcuts |
| `/clear` | Clear the history of the open chat (only on this computer, the chat stays encrypted) |
| `/reconnect` | Reconnect after the connection dropped |
| `/quit` | Quit Nexo |

In a chat, a message that starts with `/` is a command and is never sent. To send a message that
starts with `/`, type `//` (one `/` is removed). Help and shortcuts open in a window: close it
with `Esc` or `Enter`, scroll with `↑` / `↓`.

## Keyboard shortcuts

`/shortcuts` shows these in Nexo too.

**User list**

| Key | Action |
|---|---|
| `↑` / `↓` | Select a user |
| `Enter` or `→` | Open the chat (when the cli box is empty) |
| `Enter` | Run the command in the cli box |
| `Esc` | Clear the cli box |
| `Esc`, then `Esc` again | Quit (when the cli box is empty) |
| `Ctrl+C` | Quit |

**Chat**

| Key | Action |
|---|---|
| `Enter` | Send the message (or run a `/command`) |
| `Ctrl+J` | New line (up to 5 lines, only after some text) |
| `←` / `→` / `↑` / `↓` | Move the cursor in the message |
| `←` (message box empty) | Back to the user list |
| `Ctrl+←` / `Ctrl+→` | Jump to the previous / next word |
| `Backspace` / `Del` | Delete the character before / after the cursor |
| `Alt+Backspace` / `Ctrl+Del` | Delete the word before / after the cursor |
| `PgUp` / `PgDn` | Scroll the chat by one line |
| `Home` / `End` | Jump to the oldest / newest messages |
| `Esc` | Back to the user list |
| `Ctrl+C` | Quit |

`Ctrl+J` works in every terminal on every system. `Alt+Backspace` needs a terminal that passes the Alt
key on. On macOS the Option key must act as Meta/Esc+ (Terminal: *Settings → Profiles → Keyboard →
Use Option as Meta key*; iTerm2: *Profiles → Keys → Left Option key: Esc+*).

On a Mac keyboard without `Home`, `End`, `PgUp`, `PgDn` and `Del`, use `Fn` with the arrow keys
and `Backspace`.

If the person you are chatting with is offline, the message box turns red and nothing is sent.

### Connection lost

If the connection to the server drops (e.g. Wi-Fi gone, server restarted), Nexo shows a short message with the time
and goes back to the user list. Type `/reconnect` to reconnect. Your chats stay open, but every chat starts a
new encrypted session with fresh keys: messages that were still waiting for the key exchange are not
sent.

## Security

* **Identity:** an Ed25519 key pair, created on your computer. The private key never leaves it.
* **Login:** the server sends a random challenge, Nexo signs it. No password is sent to the server.
* **Messages:** for every chat session, both sides create a fresh X25519 key and sign it with their
  identity key. The shared chat key is derived from both (Diffie-Hellman + HKDF-SHA256). Messages
  are encrypted with XChaCha20-Poly1305 and padded to fixed sizes, so their length does not reveal
  how long the text is.
* **No old messages:** session keys only exist in memory. Once Nexo is closed, past messages can't
  be decrypted, not even with your identity file and password.
* **Identity file:** encrypted with XChaCha20-Poly1305, the key is derived from your password with
  Argon2id (64 MiB). Without the password, the file reveals neither your nickname nor your server.
* **Safety numbers:** the server could, in theory, hand out a wrong public key. Comparing the safety
  number shown in the chat with your contact rules that out.

Use a server with `https://`. Over plain `http://`, messages stay end-to-end encrypted, but anyone
on the network can see who talks to whom and when. Nexo shows a warning in that case.

### Limits

Nexo is deliberately simple. Know what it does **not** protect against:

* **One key per session, no ratchet.** A session uses one chat key for all messages in both
  directions, until one side closes Nexo or reconnects. Messengers like Signal change the key with
  every message (a "ratchet"), Nexo does not. If someone gets hold of the chat key while a session
  is running (e.g. by reading the memory of your computer), they can decrypt every message of that
  session that they recorded, earlier ones included. Messages of other sessions stay safe: every
  session has its own key, and it is never stored. To limit this, close Nexo when you are done
  chatting.
* **Metadata.** The server cannot read messages, but it sees who sends a message to whom, when,
  and roughly how big it is (messages are padded to fixed sizes). It does not store this. If you
  don't trust the server operator, run your own server.
* **Your computer.** Malware on your computer, or on your contact's, can read messages as they are
  typed and shown. Encryption cannot help there.
* **Your identity file and password.** Whoever has both can log in as you, but can't read your
  past messages. If you think your password is known, change it with `nexo passwd`. If the file
  might be copied too, run `nexo unregister` and register again.
* **Unchecked safety numbers.** Compare the safety number with each contact once (see above).
  Until you do, a dishonest server could hand out a wrong public key.

## Files

Nexo keeps its data in one folder, so `nexo` works from any directory:

* Windows: `%LOCALAPPDATA%\nexo`
* Linux: `~/.local/share/nexo`
* macOS: `~/Library/Application Support/nexo`

On Windows, the local folder is used on purpose (not the roaming `%APPDATA%`), so your identity is
never synced to other machines.

The folder contains a single file, `identity.nexo`: your private key, nickname and server address,
all encrypted with your password.

## Architecture

Nexo consists of two Rust projects:

* [`nexo-cli`](https://github.com/admirschwab/nexo-cli) (this repository): the client, binary `nexo`
* [`nexo-server`](https://github.com/admirschwab/nexo-server): a minimal directory and relay server

The server acts as a **directory and relay**, not as a message archive. See its README for how to
run your own.

## Development

Run the tests with:

```sh
cargo test
```

They cover the encryption (padding, key exchange, signatures, safety numbers), the chat sessions
(handshake, replayed, lost and reordered messages, retries) and the identity file.

The version is set in `Cargo.toml`. Releases are built by GitHub Actions when a matching version
tag is pushed:

```sh
# after setting version = "x.y.z" in Cargo.toml and running cargo test
git tag vx.y.z
git push origin vx.y.z
```

The workflow runs all tests on Windows, macOS and Linux, then builds `nexo` for Windows (x86_64),
macOS (Apple Silicon and Intel) and Linux (x86_64) and publishes them with SHA-256 checksums. It
fails, and publishes nothing, if a test fails or the tag does not match the version in
`Cargo.toml`. A version tag can only be used once: after a failed release, fix the problem, raise
the version and push a new tag.

## Contact and bug reports

Found a bug or have an idea? Open an issue at
[github.com/admirschwab/nexo-cli/issues](https://github.com/admirschwab/nexo-cli/issues) and mention your
version (`nexo --version`). Maintainer: [@admirschwab](https://github.com/admirschwab).

## Project status

Nexo is under active development and intentionally kept small. Groups, file sharing, message
history, reactions, read receipts and cloud sync are not part of the design.
