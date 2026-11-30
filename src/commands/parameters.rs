use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

use clap::{Subcommand, ValueEnum};
use reqwest::Method;
use serde::Deserialize;
use serde_json::json;

use crate::client::Api;

/// The `parameters` commands.
#[derive(Subcommand)]
pub enum Command {
    /// List the texts
    List,
    /// Print a text
    Get {
        /// Key of the text
        key: Key,
    },
    /// Set a text
    Set {
        /// Key of the text
        key: Key,
        /// New value, edited in $EDITOR when omitted
        value: Option<String>,
    },
}

/// The texts of the site that can be changed.
#[derive(Clone, Copy, ValueEnum)]
pub enum Key {
    /// Name of the show
    ShowName,
    /// Author of the show
    ShowAuthor,
    /// Charity of the show
    ShowCharity,
    /// Description of the show, in Markdown
    ShowDescription,
    /// Content of the banner
    BannerContent,
}

impl Key {
    /// Returns the key of the parameter on the server.
    ///
    /// # Returns
    /// The key, such as `show-name`.
    fn name(self) -> &'static str {
        match self {
            Key::ShowName => "show-name",
            Key::ShowAuthor => "show-author",
            Key::ShowCharity => "show-charity",
            Key::ShowDescription => "show-description",
            Key::BannerContent => "banner-content",
        }
    }
}

/// A text of the site, as returned by the API.
#[derive(Deserialize)]
struct Parameter {
    id: String,
    key: String,
    value: String,
}

/// Returns the parameter of a key.
///
/// # Arguments
/// * `api` - The signed API client
/// * `key` - The key of the parameter
///
/// # Returns
/// The parameter, nothing when it was never set, or the error message to show.
fn find(api: &Api, key: Key) -> Result<Option<Parameter>, String> {
    let parameters: Vec<Parameter> = api.fetch(Method::GET, "/parameters", None)?;

    Ok(parameters.into_iter().find(|parameter| parameter.key == key.name()))
}

/// Opens the editor of the user on a value.
///
/// # Arguments
/// * `key` - The key of the parameter, used to name the temporary file
/// * `current` - The value to start from
///
/// # Returns
/// The edited value, or the error message to show.
fn edit(key: Key, current: &str) -> Result<String, String> {
    let editor: String = env::var("VISUAL")
        .or_else(|_| env::var("EDITOR"))
        .unwrap_or_else(|_| if cfg!(windows) { "notepad".to_string() } else { "nano".to_string() });
    let path: PathBuf = env::temp_dir().join(format!("logelerfinka-{}-{}.md", key.name(), process::id()));

    fs::write(&path, current).map_err(|err| err.to_string())?;
    let mut parts = editor.split_whitespace();
    let program: &str = parts.next().ok_or("$EDITOR is empty.")?;
    let status = process::Command::new(program)
        .args(parts)
        .arg(&path)
        .status()
        .map_err(|err| format!("Cannot open {editor}: {err}"))?;
    let value: String = fs::read_to_string(&path).map_err(|err| err.to_string())?;
    let _ = fs::remove_file(&path);

    if !status.success() {
        return Err(format!("{editor} failed."));
    }
    Ok(value.trim_end().to_string())
}

/// Runs a `parameters` command.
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
            let parameters: Vec<Parameter> = api.fetch(Method::GET, "/parameters", None)?;

            for key in Key::value_variants() {
                let value: &str = parameters
                    .iter()
                    .find(|parameter| parameter.key == key.name())
                    .map(|parameter| parameter.value.as_str())
                    .unwrap_or("");
                let line: &str = value.lines().next().unwrap_or("");
                let short: String = if line.chars().count() > 60 || value.lines().count() > 1 {
                    format!("{}…", line.chars().take(60).collect::<String>())
                } else {
                    line.to_string()
                };

                println!("{:<17} {short}", key.name());
            }
        }
        Command::Get { key } => {
            if let Some(parameter) = find(api, key)? {
                println!("{}", parameter.value);
            }
        }
        Command::Set { key, value } => {
            let existing: Option<Parameter> = find(api, key)?;
            let value: String = match value {
                Some(value) => value,
                None => edit(key, existing.as_ref().map(|parameter| parameter.value.as_str()).unwrap_or(""))?,
            };

            if existing.as_ref().is_some_and(|parameter| parameter.value == value) {
                return Ok(());
            }
            match existing {
                Some(parameter) => api.request(Method::PATCH, &format!("/parameters/{}", parameter.id), Some(json!({ "value": value })))?,
                None => api.request(Method::POST, "/parameters", Some(json!({ "key": key.name(), "value": value })))?,
            };
        }
    }
    Ok(())
}
