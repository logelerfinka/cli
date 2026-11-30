use chrono::{DateTime, Datelike, NaiveDate, Utc, Weekday};
use clap::{ArgGroup, Subcommand};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::client::Api;
use crate::commands::confirm;

/// The `performances` commands.
#[derive(Subcommand)]
pub enum Command {
    /// List the performances
    List,
    /// Add a performance on a Friday, Saturday or Sunday
    Add {
        /// Date of the performance (YYYY-MM-DD)
        date: NaiveDate,
    },
    /// Change the state of a performance
    #[command(group(ArgGroup::new("booking").args(["booked", "free"])), group(ArgGroup::new("visibility").args(["active", "inactive"])), group(ArgGroup::new("change").args(["booked", "free", "active", "inactive"]).required(true).multiple(true)))]
    Set {
        /// Date of the performance (YYYY-MM-DD)
        date: NaiveDate,
        /// Mark the performance as booked
        #[arg(long)]
        booked: bool,
        /// Mark the performance as not booked
        #[arg(long)]
        free: bool,
        /// Show the performance on the website
        #[arg(long)]
        active: bool,
        /// Hide the performance from the website
        #[arg(long)]
        inactive: bool,
    },
    /// Delete a performance
    Delete {
        /// Date of the performance (YYYY-MM-DD)
        date: NaiveDate,
        /// Skip the confirmation
        #[arg(short, long)]
        yes: bool,
    },
}

/// A performance, as returned by the API.
#[derive(Deserialize)]
struct Performance {
    id: String,
    date: DateTime<Utc>,
    booked: bool,
    active: bool,
}

/// The list of performances, as returned by the API.
#[derive(Deserialize)]
struct Performances {
    performances: Vec<Performance>,
}

/// Returns all performances.
///
/// # Arguments
/// * `api` - The signed API client
///
/// # Returns
/// The performances sorted by date, or the error message to show.
fn performances(api: &Api) -> Result<Vec<Performance>, String> {
    let mut list: Vec<Performance> = api.fetch::<Performances>(Method::GET, "/performances", None)?.performances;

    list.sort_by_key(|performance| performance.date);
    Ok(list)
}

/// Returns the performance of a date.
///
/// # Arguments
/// * `api` - The signed API client
/// * `date` - The date of the performance
///
/// # Returns
/// The performance, or the error message to show when there is none that day.
fn find(api: &Api, date: NaiveDate) -> Result<Performance, String> {
    performances(api)?
        .into_iter()
        .find(|performance| performance.date.date_naive() == date)
        .ok_or(format!("No performance on {date}."))
}

/// Runs a `performances` command.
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
            let list: Vec<Performance> = performances(api)?;

            for performance in list {
                let date: NaiveDate = performance.date.date_naive();
                let booking: &str = if performance.booked { "booked" } else { "free" };
                let visibility: &str = if performance.active { "" } else { ", hidden" };

                println!("{date}  {}  {booking}{visibility}", date.weekday());
            }
        }
        Command::Add { date } => {
            if !matches!(date.weekday(), Weekday::Fri | Weekday::Sat | Weekday::Sun) {
                return Err(format!("{date} is not a Friday, Saturday or Sunday."));
            }
            api.request(Method::POST, "/performances", Some(json!({ "date": format!("{date}T00:00:00.000Z") })))?;
        }
        Command::Set {
            date,
            booked,
            free,
            active,
            inactive,
        } => {
            let performance: Performance = find(api, date)?;
            let mut changes: Map<String, Value> = Map::new();

            if booked || free {
                changes.insert("booked".to_string(), Value::Bool(booked));
            }
            if active || inactive {
                changes.insert("active".to_string(), Value::Bool(active));
            }
            api.request(Method::PATCH, &format!("/performances/{}", performance.id), Some(Value::Object(changes)))?;
        }
        Command::Delete { date, yes } => {
            let performance: Performance = find(api, date)?;

            if !confirm(&format!("Delete the performance of {date}?"), yes) {
                return Ok(());
            }
            api.request(Method::DELETE, &format!("/performances/{}", performance.id), None)?;
        }
    }
    Ok(())
}
