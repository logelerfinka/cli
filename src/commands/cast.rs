use clap::{ArgGroup, Subcommand};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::client::Api;
use crate::commands::confirm;

/// The `cast` commands.
#[derive(Subcommand)]
pub enum Command {
    /// List the cast
    List,
    /// Add a character at the end of the cast
    Add {
        /// Name of the character
        character: String,
        /// Role of the character in the story
        role: String,
        /// Name of the actor
        actor: String,
    },
    /// Edit a character, by its number in `cast list`
    #[command(group(ArgGroup::new("change").args(["character", "role", "actor"]).required(true).multiple(true)))]
    Edit {
        /// Number of the character
        number: usize,
        /// New name of the character
        #[arg(long)]
        character: Option<String>,
        /// New role in the story
        #[arg(long)]
        role: Option<String>,
        /// New actor
        #[arg(long)]
        actor: Option<String>,
    },
    /// Move a character to another position
    Move {
        /// Number of the character
        number: usize,
        /// New position, from 1
        position: usize,
    },
    /// Remove a character from the cast
    Delete {
        /// Number of the character
        number: usize,
        /// Skip the confirmation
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
    members(api)?.into_iter().nth(number.wrapping_sub(1)).ok_or(format!("No character {number}."))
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

            for (index, member) in list.iter().enumerate() {
                println!("{:>3}. {}  {}  {}", index + 1, member.character, member.role, member.actor);
            }
        }
        Command::Add { character, role, actor } => {
            api.request(Method::POST, "/cast", Some(json!({ "character": character, "role": role, "actor": actor })))?;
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
        }
        Command::Move { number, position } => {
            let member: Member = find(api, number)?;

            if position == 0 {
                return Err("Positions start at 1.".to_string());
            }
            api.request(Method::PATCH, &format!("/cast/{}", member.id), Some(json!({ "position": position - 1 })))?;
        }
        Command::Delete { number, yes } => {
            let member: Member = find(api, number)?;

            if !confirm(&format!("Remove {} ({})?", member.character, member.actor), yes) {
                return Ok(());
            }
            api.request(Method::DELETE, &format!("/cast/{}", member.id), None)?;
        }
    }
    Ok(())
}
