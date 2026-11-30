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
    /// List the archives
    List,
    /// Create the archive of a year
    Create {
        /// Year of the archive
        year: u16,
        /// Name of the archive
        name: String,
        /// Name of the kid of the archive
        #[arg(long)]
        kid: Option<String>,
    },
    /// List the photos of an archive
    View {
        /// Year of the archive
        year: u16,
    },
    /// Upload photos to an archive
    Upload {
        /// Year of the archive
        year: u16,
        /// Photos (jpg, png, gif or webp)
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Remove photos from an archive, by their number in `archives view`
    Remove {
        /// Year of the archive
        year: u16,
        /// Numbers of the photos
        #[arg(required = true)]
        numbers: Vec<usize>,
        /// Skip the confirmation
        #[arg(short, long)]
        yes: bool,
    },
    /// Delete the archive of a year and its photos
    Delete {
        /// Year of the archive
        year: u16,
        /// Skip the confirmation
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
    let mimetype: &str = image_mimetype(path).ok_or("unsupported format")?;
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
            for archive in archives {
                match archive.kid {
                    Some(kid) if !kid.is_empty() => println!("{}  {} ({kid})", archive.year, archive.name),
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
            println!("Archive {year} created.");
        }
        Command::View { year } => {
            let items: Vec<Item> = items(api, year)?;

            for (index, item) in items.iter().enumerate() {
                println!("{:>3}. {}  {}", index + 1, item.filename, item.url);
            }
        }
        Command::Upload { year, files } => {
            let total: usize = files.len();
            let mut failures: usize = 0;

            for (index, path) in files.iter().enumerate() {
                match upload(api, year, path) {
                    Ok(()) => println!("[{}/{total}] {}", index + 1, path.display()),
                    Err(message) => {
                        failures += 1;
                        println!("[{}/{total}] {}: {message}", index + 1, path.display());
                    }
                }
            }
            if failures > 0 {
                return Err(format!("{failures} of {total} photos failed."));
            }
        }
        Command::Remove { year, mut numbers, yes } => {
            let items: Vec<Item> = items(api, year)?;

            numbers.sort_unstable();
            numbers.dedup();

            let mut selected: Vec<&Item> = Vec::new();

            for number in numbers {
                let item: &Item = items.get(number.wrapping_sub(1)).ok_or(format!("No photo {number} in archive {year}."))?;
                selected.push(item);
            }
            if !confirm(&format!("Remove {} photos from archive {year}?", selected.len()), yes) {
                return Ok(());
            }
            for item in selected {
                api.request(Method::DELETE, &format!("/archives/items/{}", item.id), None)?;
            }
        }
        Command::Delete { year, yes } => {
            let archives: Vec<Archive> = api.fetch(Method::GET, "/archives", None)?;
            let archive: &Archive = archives.iter().find(|archive| archive.year == year).ok_or(format!("No archive for {year}."))?;
            let count: usize = items(api, year)?.len();

            if !confirm(&format!("Delete archive {year} \"{}\" and its {count} photos?", archive.name), yes) {
                return Ok(());
            }
            api.request(Method::DELETE, &format!("/archives/{}", archive.id), None)?;
        }
    }
    Ok(())
}
