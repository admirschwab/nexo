use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

// Alle Dateien von Nexo liegen in einem festen Ordner, damit `nexo` aus jedem
// Verzeichnis heraus funktioniert:
//   Windows: %LOCALAPPDATA%\nexo
//   Linux:   ~/.local/share/nexo
//   macOS:   ~/Library/Application Support/nexo
//
// Bewusst der lokale und nicht der Roaming-Ordner (%APPDATA%): Roaming-Profile
// werden in Firmennetzen auf einen Server synchronisiert. Die Identität soll
// diesen Rechner nie verlassen.
//
// Nexo speichert nur eine einzige Datei: identity.nexo. Sie enthält privaten
// Schlüssel, Nickname und Server-Adresse, alles mit dem Passwort verschlüsselt.

const APP_DIR: &str = "nexo";

pub const IDENTITY_FILE: &str = "identity.nexo";
// Zwischendatei während der Registrierung
const PENDING_IDENTITY_FILE: &str = "identity.nexo.pending";
// Zwischendatei beim Neuschreiben der Identitätsdatei
const REWRITE_IDENTITY_FILE: &str = "identity.nexo.upgrade";

pub struct Paths {
    pub identity: PathBuf,
    pub pending_identity: PathBuf,
    pub rewrite_identity: PathBuf,
}

impl Paths {
    // Ermittelt den Ordner und legt ihn an, falls es ihn noch nicht gibt
    pub fn init() -> Result<Self, Box<dyn Error>> {
        let dir = dirs::data_local_dir()
            .ok_or("Could not find the folder for application data")?
            .join(APP_DIR);

        create_private_dir(&dir)
            .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;

        Ok(Self {
            identity: dir.join(IDENTITY_FILE),
            pending_identity: dir.join(PENDING_IDENTITY_FILE),
            rewrite_identity: dir.join(REWRITE_IDENTITY_FILE),
        })
    }
}

fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;

    // Unter Linux/macOS darf nur der Besitzer in den Ordner schauen
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }

    Ok(())
}
