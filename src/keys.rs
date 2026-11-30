use std::fs;
use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::SigningKey;

/// Returns the path of the private key file.
///
/// # Returns
/// `logelerfinka/key` in the configuration folder of the user, or the error message to show.
pub fn key_path() -> Result<PathBuf, String> {
    let folder: PathBuf = dirs::config_dir().ok_or("Dossier de configuration introuvable.")?;

    Ok(folder.join("logelerfinka").join("key"))
}

/// Returns the public key of a private key.
///
/// # Arguments
/// * `key` - The private key
///
/// # Returns
/// The public key in base64, the format of the ADMINISTRATOR_PUBLIC_KEY variable of the server.
pub fn public_key(key: &SigningKey) -> String {
    STANDARD.encode(key.verifying_key().to_bytes())
}

/// Generates a new private key and saves it, readable by the user only.
///
/// # Arguments
/// * `force` - Whether to replace an existing key
///
/// # Returns
/// The new private key, or the error message to show.
pub fn create(force: bool) -> Result<SigningKey, String> {
    let path: PathBuf = key_path()?;

    if path.exists() && !force {
        return Err(format!(
            "Une clé existe déjà dans {}. Utilise `logelerfinka key` pour afficher sa clé publique, ou `initialize --force` pour la remplacer.",
            path.display()
        ));
    }

    let mut seed: [u8; 32] = [0; 32];
    getrandom::fill(&mut seed).map_err(|err| err.to_string())?;

    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|err| err.to_string())?;
    }
    fs::write(&path, STANDARD.encode(seed)).map_err(|err| err.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|err| err.to_string())?;
    }
    Ok(SigningKey::from_bytes(&seed))
}

/// Loads the private key saved by `initialize`.
///
/// # Returns
/// The private key, or the error message to show.
pub fn load() -> Result<SigningKey, String> {
    let path: PathBuf = key_path()?;
    let content: String = fs::read_to_string(&path).map_err(|_| format!("Aucune clé dans {}. Lance d'abord `logelerfinka initialize`.", path.display()))?;
    let bytes: Vec<u8> = STANDARD
        .decode(content.trim())
        .map_err(|_| format!("La clé de {} est illisible.", path.display()))?;
    let seed: [u8; 32] = bytes.try_into().map_err(|_| format!("La clé de {} est illisible.", path.display()))?;

    Ok(SigningKey::from_bytes(&seed))
}
