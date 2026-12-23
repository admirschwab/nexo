use crate::models::encrypted_identity::EncryptedIdentity;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

// Schreibt die Identität in eine neue Datei. Eine vorhandene
// Datei wird nie überschrieben, damit kein Schlüssel versehentlich verloren geht.
pub fn save_identity(
    path: &Path,
    identity: &EncryptedIdentity,
) -> Result<(), Box<dyn std::error::Error>> {
    let data = [
        EncryptedIdentity::header(&identity.kdf, &identity.salt, &identity.nonce),
        identity.ciphertext.clone(),
    ]
        .concat();

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);

    // Unter Linux/macOS darf nur der Besitzer die Datei lesen
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let mut file = options.open(path)?;

    file.write_all(&data)?;

    // Sicherstellen, dass die Daten wirklich auf der Platte liegen
    file.sync_all()?;

    Ok(())
}
