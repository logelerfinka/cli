use clap::{ArgGroup, Subcommand};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::client::Api;
use crate::commands::confirm;

/// The `cast` commands.
#[derive(Subcommand)]
pub enum Command {
    /// Liste la distribution, numérotée dans l'ordre du site
    List,
    /// Ajoute un personnage à la fin de la distribution
    Add {
        /// Nom du personnage
        character: String,
        /// Place du personnage dans l'histoire
        role: String,
        /// Nom de l'acteur ou de l'actrice
        actor: String,
    },
    /// Modifie un personnage, par son numéro dans `cast list`
    #[command(group(ArgGroup::new("change").args(["character", "role", "actor"]).required(true).multiple(true)))]
    Edit {
        /// Numéro du personnage
        number: usize,
        /// Nouveau nom du personnage
        #[arg(long)]
        character: Option<String>,
        /// Nouvelle place dans l'histoire
        #[arg(long)]
        role: Option<String>,
        /// Nouvel acteur ou nouvelle actrice
        #[arg(long)]
        actor: Option<String>,
    },
    /// Déplace un personnage à une autre position
    Move {
        /// Numéro du personnage
        number: usize,
        /// Nouvelle position, à partir de 1
        position: usize,
    },
    /// Retire un personnage de la distribution
    Delete {
        /// Numéro du personnage
        number: usize,
        /// Ne demande pas de confirmation
        #[arg(short, long)]
        yes: bool,
    },
}

/// A cast member, as returned by the API.
#[derive(Deserialize)]
struct Member {
    id: String,
    character: String,
    role: String,
    actor: String,
}

/// The cast, as returned by the API.
#[derive(Deserialize)]
struct Members {
    members: Vec<Member>,
}

/// Returns the cast.
///
/// # Arguments
/// * `api` - The signed API client
///
/// # Returns
/// The cast in the order of the site, which `cast list` numbers from 1, or the error message to show.
fn members(api: &Api) -> Result<Vec<Member>, String> {
    Ok(api.fetch::<Members>(Method::GET, "/cast", None)?.members)
}

/// Returns the cast member with the given number.
///
/// # Arguments
/// * `api` - The signed API client
/// * `number` - The number of the member in `cast list`
///
/// # Returns
/// The cast member, or the error message to show when there is none with this number.
fn find(api: &Api, number: usize) -> Result<Member, String> {
    members(api)?
        .into_iter()
        .nth(number.wrapping_sub(1))
        .ok_or(format!("Pas de personnage n°{number}. Voir `cast list`."))
}

/// Runs a `cast` command.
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
            let list: Vec<Member> = members(api)?;

            if list.is_empty() {
                println!("La distribution est vide.");
            }
            for (index, member) in list.iter().enumerate() {
                println!("{:>3}. {} ({}) : {}", index + 1, member.character, member.role, member.actor);
            }
        }
        Command::Add { character, role, actor } => {
            api.request(Method::POST, "/cast", Some(json!({ "character": character, "role": role, "actor": actor })))?;
            println!("{character} ajouté à la distribution.");
        }
        Command::Edit {
            number,
            character,
            role,
            actor,
        } => {
            let member: Member = find(api, number)?;
            let mut changes: Map<String, Value> = Map::new();

            for (field, value) in [("character", character), ("role", role), ("actor", actor)] {
                if let Some(value) = value {
                    changes.insert(field.to_string(), Value::String(value));
                }
            }
            api.request(Method::PATCH, &format!("/cast/{}", member.id), Some(Value::Object(changes)))?;
            println!("{} modifié.", member.character);
        }
        Command::Move { number, position } => {
            let member: Member = find(api, number)?;

            if position == 0 {
                return Err("La position commence à 1.".to_string());
            }
            api.request(Method::PATCH, &format!("/cast/{}", member.id), Some(json!({ "position": position - 1 })))?;
            println!("{} déplacé en position {position}.", member.character);
        }
        Command::Delete { number, yes } => {
            let member: Member = find(api, number)?;

            if !confirm(&format!("Retirer {} ({}) de la distribution ?", member.character, member.actor), yes) {
                return Ok(());
            }
            api.request(Method::DELETE, &format!("/cast/{}", member.id), None)?;
            println!("{} retiré de la distribution.", member.character);
        }
    }
    Ok(())
}
