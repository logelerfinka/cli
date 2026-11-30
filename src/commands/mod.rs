pub mod archives;
pub mod cast;
pub mod parameters;
pub mod performances;

use std::io::{self, BufRead, Write};

use reqwest::Method;

use crate::client::Api;

/// Asks a yes or no question on the terminal.
///
/// # Arguments
/// * `question` - The question to ask
/// * `yes` - Whether the user already answered yes with `--yes`
///
/// # Returns
/// True only when the user answers yes.
pub fn confirm(question: &str, yes: bool) -> bool {
    if yes {
        return true;
    }
    print!("{question} [y/N] ");
    let _ = io::stdout().flush();

    let mut answer: String = String::new();
    let _ = io::stdin().lock().read_line(&mut answer);
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

/// Checks the health of the server and of its mailer.
///
/// # Arguments
/// * `api` - The API client
///
/// # Returns
/// Nothing, or the error message to show when the server cannot be reached.
pub fn health(api: &Api) -> Result<(), String> {
    api.request(Method::GET, "/health", None)?;
    println!("server: ok");

    match api.request(Method::GET, "/health/mailer", None) {
        Ok(_) => println!("mailer: ok"),
        Err(message) => println!("mailer: {message}"),
    }
    Ok(())
}
