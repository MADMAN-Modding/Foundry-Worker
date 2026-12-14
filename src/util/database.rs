use serde_json::Value;
use serenity::all::{GuildId, UserId};
use sqlx::{Pool, Sqlite, sqlite::SqliteQueryResult};

use crate::{api::foundry_user::FoundryUser, database::config::Config, util::logging::log_result};

/// Serializes ids as the JSON array of integers stored in the config table
pub fn ids_to_json<I: Copy + Into<u64>>(ids: &[I]) -> Value {
    let ids: Vec<i64> = ids.iter().map(|id| (*id).into() as i64).collect();

    Value::from(ids)
}

/// Reads back the JSON array written by `ids_to_json`
pub fn ids_from_json<I: From<u64>>(column: &str, json: &str) -> Result<Vec<I>, sqlx::Error> {
    let ids: Vec<i64> = serde_json::from_str(json).map_err(|e| sqlx::Error::ColumnDecode {
        index: column.into(),
        source: Box::new(e),
    })?;

    Ok(ids.into_iter().map(|id| I::from(id as u64)).collect())
}

pub async fn insert_struct(
    db: &Pool<Sqlite>,
    config: Config,
) -> Result<SqliteQueryResult, sqlx::Error> {
    let result = sqlx::query(r#"REPLACE INTO config (guid, dms, admins, foundry_status_channel, world_id) VALUES (?1, ?2, ?3, ?4, ?5)"#)
        .bind(config.get_guid().get() as i64)
        .bind(ids_to_json(&config.get_dms()))
        .bind(ids_to_json(&config.get_admins()))
        .bind(config.get_foundry_status_channel().get() as i64)
        .bind(config.get_world_id())
        .execute(db)
        .await;

    log_result(&result, "Set Foundry Status Channel");

    result
}

pub async fn insert_foundry_user(
    db: &Pool<Sqlite>,
    user: FoundryUser,
) -> Result<SqliteQueryResult, sqlx::Error> {
    sqlx::query(
        "INSERT INTO foundry_users (discord_id, foundry_id, actor_id)
         VALUES (?, ?, ?)
         ON CONFLICT(discord_id) DO UPDATE SET
            foundry_id = excluded.foundry_id,
            actor_id = excluded.actor_id",
    )
    .bind(user.get_discord_id().get() as i64)
    .bind(user.get_foundry_id())
    .bind(user.get_actor_id())
    .execute(db)
    .await
}

// For /sheet later
pub async fn load_foundry_user(
    db: &Pool<Sqlite>,
    discord_id: UserId,
) -> Result<Option<FoundryUser>, sqlx::Error> {
    sqlx::query_as::<_, FoundryUser>(
        "SELECT discord_id, foundry_id, actor_id FROM foundry_users WHERE discord_id = ?",
    )
    .bind(discord_id.get() as i64)
    .fetch_optional(db)
    .await
}

pub async fn load(db: &Pool<Sqlite>) -> Result<Config, sqlx::Error> {
    let result = sqlx::query_as::<_, Config>(
        r#"
            SELECT * FROM config
            LIMIT 1;
        "#,
    )
    .fetch_one(db)
    .await;

    log_result(&result, "Load Config");

    result
}

/// Loads the stored config, or a default one for `guid` when nothing is stored yet
pub async fn load_config(db: &Pool<Sqlite>, guid: GuildId) -> Config {
    match load(db).await {
        Ok(config) => config,
        Err(_) => {
            let mut config = Config::default();

            config.set_guid(guid);
            config
        }
    }
}

pub async fn get_all_config(db: &Pool<Sqlite>) -> Result<Vec<Config>, sqlx::Error> {
    let result = sqlx::query_as::<_, Config>("SELECT * FROM config")
        .fetch_all(db)
        .await;

    log_result(&result, "Find any Config Data");

    result
}

#[cfg(test)]
#[path = "database_tests.rs"]
mod tests;
