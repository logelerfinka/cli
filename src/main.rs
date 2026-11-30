mod client;
mod commands;
mod keys;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use ed25519_dalek::SigningKey;

use client::Api;
use commands::{archives, cast, parameters, performances};

/// Outil d'administration du site Logeler Finka.
#[derive(Parser)]
#[command(version, about, arg_required_else_help = true)]
struct Cli {
    /// Adresse de l'API
    #[arg(long, global = true, env = "LOGELERFINKA_API_URL", default_value = "https://api.logelerfinka.fr")]
    api: String,

    #[command(subcommand)]
    command: Command,
}

/// The top-level commands.
#[derive(Subcommand)]
enum Command {
    /// Crée ta clé d'administration et affiche la clé publique à mettre dans ADMINISTRATOR_PUBLIC_KEY
    Initialize {
        /// Remplace la clé existante
        #[arg(long)]
        force: bool,
    },
    /// Affiche la clé publique à mettre dans ADMINISTRATOR_PUBLIC_KEY
    Key,
    /// Vérifie que le serveur et l'envoi d'e-mails fonctionnent
    Health,
    /// Gère les archives photo
    #[command(subcommand, arg_required_else_help = true)]
    Archives(archives::Command),
    /// Gère les représentations
    #[command(subcommand, arg_required_else_help = true)]
    Performances(performances::Command),
    /// Gère la distribution
    #[command(subcommand, arg_required_else_help = true)]
    Cast(cast::Command),
    /// Gère les textes du site (nom du spectacle, bannière…)
    #[command(subcommand, arg_required_else_help = true)]
    Parameters(parameters::Command),
}

/// Creates a client that signs its requests with the saved key.
///
/// # Arguments
/// * `base` - The base URL of the API
///
/// # Returns
/// The client, or the error message to show when there is no key.
fn signed_api(base: &str) -> Result<Api, String> {
    Ok(Api::new(base, Some(keys::load()?)))
}

/// Runs the command given on the command line.
///
/// # Arguments
/// * `cli` - The parsed command line
///
/// # Returns
/// Nothing, or the error message to show.
fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Command::Initialize { force } => {
            let key: SigningKey = keys::create(force)?;

            println!("Clé privée enregistrée dans {}. Garde-la pour toi.", keys::key_path()?.display());
            println!(
                "Mets cette clé publique dans la variable ADMINISTRATOR_PUBLIC_KEY du backend, puis redéploie-le :\n\n{}",
                keys::public_key(&key)
            );
            Ok(())
        }
        Command::Key => {
            println!("{}", keys::public_key(&keys::load()?));
            Ok(())
        }
        Command::Health => commands::health(&Api::new(&cli.api, None)),
        Command::Archives(command) => archives::run(&signed_api(&cli.api)?, command),
        Command::Performances(command) => performances::run(&signed_api(&cli.api)?, command),
        Command::Cast(command) => cast::run(&signed_api(&cli.api)?, command),
        Command::Parameters(command) => parameters::run(&signed_api(&cli.api)?, command),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
