use std::{error::Error, fmt};

use log::{Level, info, log, warn};

/// The level and text `log_result` emits for a result
pub fn result_message<V, E>(result: &Result<V, E>, message: &str) -> (Level, String)
where
    E: fmt::Display + Error,
{
    match result {
        Ok(_) => (Level::Info, message.to_string()),
        Err(e) => (Level::Warn, format!("Failed to {}: {}", message, e)),
    }
}

pub fn log_result<V, E>(result: &Result<V, E>, message: &str)
where
    E: fmt::Display + Error,
{
    let (level, text) = result_message(result, message);

    log!(level, "{}", text);
}

pub fn log_option<V>(option: &Option<V>, message: &str) {
    match option {
        Some(_) => info!("{}", message),
        None => warn!("Failed to: {}", message),
    }
}

#[cfg(test)]
#[path = "logging_tests.rs"]
mod tests;
