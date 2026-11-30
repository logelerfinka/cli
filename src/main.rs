mod client;
mod commands;
mod keys;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

use client::Api;
use commands::{archives, cast, parameters, performances};

/// Administration tool for the Logeler Finka website.
#[derive(Parser)]
#[command(version, about, arg_required_else_help = true)]
struct Cli {
    /// API URL
    #[arg(long, global = true, env = "LOGELERFINKA_API_URL", default_value = "https://api.logelerfinka.fr")]
    api: String,

    #[command(subcommand)]
    command: Command,
}

/// The top-level commands.
#[derive(Subcommand)]
enum Command {
    /// Create the administrator private key
    Initialize {
        /// Replace the existing key
        #[arg(long)]
        force: bool,
    },
    /// Print the public key, the value of ADMINISTRATOR_PUBLIC_KEY
    Key,
    /// Check the server and the mailer
    Health,
    /// Manage the archives
    #[command(subcommand, arg_required_else_help = true)]
    Archives(archives::Command),
    /// Manage the performances
    #[command(subcommand, arg_required_else_help = true)]
    Performances(performances::Command),
    /// Manage the cast
    #[command(subcommand, arg_required_else_help = true)]
    Cast(cast::Command),
    /// Manage the texts of the website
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
            println!("Private key saved in {}.", keys::create(force)?.display());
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
