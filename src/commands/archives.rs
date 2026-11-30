use std::fs;
use std::path::{Path, PathBuf};

use clap::Subcommand;
use reqwest::Method;
use serde::Deserialize;
use serde_json::json;

use crate::client::Api;
use crate::commands::confirm;

/// The `archives` commands.
#[derive(Subcommand)]
pub enum Command {
    /// Liste les archives
    List,
    /// Crée l'archive d'une année
    Create {
        /// Année de l'archive
        year: u16,
        /// Nom de l'archive
        name: String,
        /// Nom de l'enfant associé à l'archive
        #[arg(long)]
        kid: Option<String>,
    },
    /// Liste les photos d'une archive, numérotées
    View {
        /// Année de l'archive
        year: u16,
    },
    /// Envoie des photos dans une archive
    Upload {
        /// Année de l'archive
        year: u16,
        /// Photos à envoyer (jpg, png, gif ou webp)
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Retire des photos d'une archive, par leur numéro dans `archives view`
    Remove {
        /// Année de l'archive
        year: u16,
        /// Numéros des photos
        #[arg(required = true)]
        numbers: Vec<usize>,
        /// Ne demande pas de confirmation
        #[arg(short, long)]
        yes: bool,
    },
    /// Supprime l'archive d'une année et toutes ses photos
    Delete {
        /// Année de l'archive
        year: u16,
        /// Ne demande pas de confirmation
        #[arg(short, long)]
        yes: bool,
    },
}

/// An archive, as returned by the API.
#[derive(Deserialize)]
struct Archive {
    id: String,
    year: u16,
    name: String,
    kid: Option<String>,
}

/// A photo of an archive, as returned by the API.
#[derive(Deserialize)]
struct Item {
    id: String,
    filename: String,
    url: String,
}

/// Where to upload a photo, as returned by the API.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UploadUrl {
    upload_url: String,
    image_url: String,
}

/// Returns the MIME type of an image from its extension.
///
/// # Arguments
/// * `path` - The path of the image
///
/// # Returns
/// The MIME type, or nothing when the file is not a supported image.
fn image_mimetype(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_lowercase().as_str() {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

/// Returns the photos of the archive of a year.
///
/// # Arguments
/// * `api` - The signed API client
/// * `year` - The year of the archive
///
/// # Returns
/// The photos, in the order numbered by `archives view`, or the error message to show.
fn items(api: &Api, year: u16) -> Result<Vec<Item>, String> {
    api.fetch(Method::GET, &format!("/archives/{year}/items"), None)
}

/// Uploads one photo: asks for an upload URL, sends the file to the storage, then registers it.
///
/// # Arguments
/// * `api` - The signed API client
/// * `year` - The year of the archive
/// * `path` - The path of the photo
///
/// # Returns
/// Nothing, or the reason the photo was not added.
fn upload(api: &Api, year: u16, path: &Path) -> Result<(), String> {
    let mimetype: &str = image_mimetype(path).ok_or("format non pris en charge")?;
    let bytes: Vec<u8> = fs::read(path).map_err(|err| err.to_string())?;
    let filename: String = path.file_name().and_then(|name| name.to_str()).unwrap_or("photo").to_string();
    let target: UploadUrl = api.fetch(
        Method::POST,
        &format!("/archives/{year}/items/upload-url"),
        Some(json!({ "filename": filename, "mimetype": mimetype })),
    )?;

    api.upload(&target.upload_url, mimetype, bytes)?;
    api.request(Method::POST, &format!("/archives/{year}/items"), Some(json!({ "imageUrl": target.image_url })))?;
    Ok(())
}

/// Runs a `archives` command.
///
/// # Arguments
/// * `api` - The signed API client
/// * `command` - The command to run
///
/// # Returns
/// Nothing, or the error message to show.
pub fn run(api: &Api, command: Command) -> Result<(), String> {
    match command {
        Command::List => {
            let mut archives: Vec<Archive> = api.fetch(Method::GET, "/archives", None)?;

            archives.sort_by_key(|archive| archive.year);
            if archives.is_empty() {
                println!("Aucune archive.");
            }
            for archive in archives {
                match archive.kid {
                    Some(kid) if !kid.is_empty() => println!("{}  {} (avec {kid})", archive.year, archive.name),
                    _ => println!("{}  {}", archive.year, archive.name),
                }
            }
        }
        Command::Create { year, name, kid } => {
            api.request(
                Method::POST,
                "/archives",
                Some(json!({ "year": year, "name": name, "kid": kid.unwrap_or_default() })),
            )?;
            println!("Archive {year} créée.");
        }
        Command::View { year } => {
            let items: Vec<Item> = items(api, year)?;

            if items.is_empty() {
                println!("Aucune photo dans l'archive {year}.");
            }
            for (index, item) in items.iter().enumerate() {
                println!("{:>3}. {}  {}", index + 1, item.filename, item.url);
            }
        }
        Command::Upload { year, files } => {
            let total: usize = files.len();
            let mut failures: usize = 0;

            for (index, path) in files.iter().enumerate() {
                match upload(api, year, path) {
                    Ok(()) => println!("[{}/{total}] {} envoyée", index + 1, path.display()),
                    Err(message) => {
                        failures += 1;
                        println!("[{}/{total}] {} ignorée : {message}", index + 1, path.display());
                    }
                }
            }
            println!("{} photo(s) envoyée(s), {failures} en échec.", total - failures);
            if failures > 0 {
                return Err("Certaines photos n'ont pas été envoyées.".to_string());
            }
        }
        Command::Remove { year, numbers, yes } => {
            let items: Vec<Item> = items(api, year)?;
            let mut selected: Vec<&Item> = Vec::new();

            for number in numbers {
                let item: &Item = items
                    .get(number.wrapping_sub(1))
                    .ok_or(format!("Pas de photo n°{number} dans l'archive {year}."))?;
                selected.push(item);
            }
            if !confirm(&format!("Retirer {} photo(s) de l'archive {year} ?", selected.len()), yes) {
                return Ok(());
            }
            for item in selected {
                api.request(Method::DELETE, &format!("/archives/items/{}", item.id), None)?;
                println!("{} retirée.", item.filename);
            }
        }
        Command::Delete { year, yes } => {
            let archives: Vec<Archive> = api.fetch(Method::GET, "/archives", None)?;
            let archive: &Archive = archives
                .iter()
                .find(|archive| archive.year == year)
                .ok_or(format!("Pas d'archive pour {year}."))?;
            let count: usize = items(api, year)?.len();

            if !confirm(&format!("Supprimer l'archive {year} « {} » et ses {count} photo(s) ?", archive.name), yes) {
                return Ok(());
            }
            api.request(Method::DELETE, &format!("/archives/{}", archive.id), None)?;
            println!("Archive {year} supprimée.");
        }
    }
    Ok(())
}
