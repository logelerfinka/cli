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
    /// Liste les représentations
    List,
    /// Ajoute une représentation un vendredi, samedi ou dimanche
    Add {
        /// Date de la représentation (AAAA-MM-JJ)
        date: NaiveDate,
    },
    /// Change l'état d'une représentation
    #[command(group(ArgGroup::new("booking").args(["booked", "free"])), group(ArgGroup::new("visibility").args(["active", "inactive"])), group(ArgGroup::new("change").args(["booked", "free", "active", "inactive"]).required(true).multiple(true)))]
    Set {
        /// Date de la représentation (AAAA-MM-JJ)
        date: NaiveDate,
        /// Marque la représentation comme complète
        #[arg(long)]
        booked: bool,
        /// Marque la représentation comme ayant des places libres
        #[arg(long)]
        free: bool,
        /// Affiche la représentation sur le site
        #[arg(long)]
        active: bool,
        /// Masque la représentation du site
        #[arg(long)]
        inactive: bool,
    },
    /// Supprime une représentation
    Delete {
        /// Date de la représentation (AAAA-MM-JJ)
        date: NaiveDate,
        /// Ne demande pas de confirmation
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

/// Returns the French name of the weekday of a date.
///
/// # Arguments
/// * `date` - The date
///
/// # Returns
/// The name of the weekday.
fn weekday(date: NaiveDate) -> &'static str {
    match date.weekday() {
        Weekday::Mon => "lundi",
        Weekday::Tue => "mardi",
        Weekday::Wed => "mercredi",
        Weekday::Thu => "jeudi",
        Weekday::Fri => "vendredi",
        Weekday::Sat => "samedi",
        Weekday::Sun => "dimanche",
    }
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
        .ok_or(format!("Pas de représentation le {date}."))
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

            if list.is_empty() {
                println!("Aucune représentation.");
            }
            for performance in list {
                let date: NaiveDate = performance.date.date_naive();
                let booking: &str = if performance.booked { "complet" } else { "places libres" };
                let visibility: &str = if performance.active { "" } else { ", masquée" };

                println!("{date}  {:<9}{booking}{visibility}", weekday(date));
            }
        }
        Command::Add { date } => {
            if !matches!(date.weekday(), Weekday::Fri | Weekday::Sat | Weekday::Sun) {
                return Err(format!(
                    "Le {date} est un {} : une représentation doit être un vendredi, samedi ou dimanche.",
                    weekday(date)
                ));
            }
            api.request(Method::POST, "/performances", Some(json!({ "date": format!("{date}T00:00:00.000Z") })))?;
            println!("Représentation du {} {date} ajoutée.", weekday(date));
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
            println!("Représentation du {date} mise à jour.");
        }
        Command::Delete { date, yes } => {
            let performance: Performance = find(api, date)?;

            if !confirm(&format!("Supprimer la représentation du {} {date} ?", weekday(date)), yes) {
                return Ok(());
            }
            api.request(Method::DELETE, &format!("/performances/{}", performance.id), None)?;
            println!("Représentation du {date} supprimée.");
        }
    }
    Ok(())
}
