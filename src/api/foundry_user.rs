use serenity::all::UserId;
use sqlx::{FromRow, Row, sqlite::SqliteRow};

use crate::getset;

getset! {
#[derive(Debug, PartialEq)]
pub struct FoundryUser {
    discord_id: UserId,
    foundry_id: String => clone,
    actor_id: String => clone
}
}

impl<'r> FromRow<'r, SqliteRow> for FoundryUser {
    fn from_row(row: &'r SqliteRow) -> Result<Self, sqlx::Error> {
        let discord_id: i64 = row.try_get("discord_id")?;
        let foundry_id: String = row.try_get("foundry_id")?;
        let actor_id: String = row.try_get("actor_id")?;

        Ok(FoundryUser::new(
            UserId::new(discord_id as u64),
            foundry_id,
            actor_id,
        ))
    }
}

#[cfg(test)]
#[path = "foundry_user_tests.rs"]
mod tests;
