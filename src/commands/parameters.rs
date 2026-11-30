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
    /// Liste les textes du site
    List,
    /// Affiche un texte en entier
    Get {
        /// Texte à afficher
        key: Key,
    },
    /// Change un texte, donné en argument ou modifié dans ton éditeur
    Set {
        /// Texte à changer
        key: Key,
        /// Nouvelle valeur ; sans elle, ouvre l'éditeur ($EDITOR) sur la valeur actuelle
        value: Option<String>,
    },
}

/// The texts of the site that can be changed.
#[derive(Clone, Copy, ValueEnum)]
pub enum Key {
    /// Nom du spectacle
    ShowName,
    /// Auteur du spectacle
    ShowAuthor,
    /// Association caritative
    ShowCharity,
    /// Description du spectacle, en Markdown
    ShowDescription,
    /// Contenu de la bannière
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
    let program: &str = parts.next().ok_or("Aucun éditeur défini dans $EDITOR.")?;
    let status = process::Command::new(program)
        .args(parts)
        .arg(&path)
        .status()
        .map_err(|err| format!("Impossible d'ouvrir l'éditeur « {editor} » : {err}"))?;
    let value: String = fs::read_to_string(&path).map_err(|err| err.to_string())?;
    let _ = fs::remove_file(&path);

    if !status.success() {
        return Err("L'éditeur s'est fermé sur une erreur, rien n'a changé.".to_string());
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
                    .unwrap_or("(vide)");
                let line: &str = value.lines().next().unwrap_or("");
                let short: String = if line.chars().count() > 60 || value.lines().count() > 1 {
                    format!("{}…", line.chars().take(60).collect::<String>())
                } else {
                    line.to_string()
                };

                println!("{:<17} {short}", key.name());
            }
        }
        Command::Get { key } => match find(api, key)? {
            Some(parameter) => println!("{}", parameter.value),
            None => println!("(vide)"),
        },
        Command::Set { key, value } => {
            let existing: Option<Parameter> = find(api, key)?;
            let value: String = match value {
                Some(value) => value,
                None => edit(key, existing.as_ref().map(|parameter| parameter.value.as_str()).unwrap_or(""))?,
            };

            if existing.as_ref().is_some_and(|parameter| parameter.value == value) {
                println!("{} n'a pas changé.", key.name());
                return Ok(());
            }
            match existing {
                Some(parameter) => api.request(Method::PATCH, &format!("/parameters/{}", parameter.id), Some(json!({ "value": value })))?,
                None => api.request(Method::POST, "/parameters", Some(json!({ "key": key.name(), "value": value })))?,
            };
            println!("{} mis à jour.", key.name());
        }
    }
    Ok(())
}
