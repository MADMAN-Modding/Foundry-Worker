use std::fmt;

use serenity::{
    all::{ChannelId, GuildId, Permissions, UserId},
};
use sqlx::{FromRow, Row, sqlite::SqliteRow};

use crate::{getset, util::database::ids_from_json};

getset! {
/// Config Structure to Represent Row in config table
///
/// |   guid   | dms             | admins      | foundry_status_channel          | world_id                |
/// |----------|-----------------|-------------|---------------------------------|-------------------------|
/// | Guild ID | Dungeon Masters | Admin Users | Channel to Send Foundry Updates | ID of the Foundry World |
#[derive(Debug, Default, PartialEq)]
pub struct Config {
    guid: GuildId,
    dms: Vec<UserId> => clone,
    admins: Vec<UserId> => clone,
    foundry_status_channel: ChannelId => copy,
    world_id: String => clone
}
}

impl Config {
    /// Checks for user to be a DM
    pub fn check_for_dm(&self, id: UserId) -> bool {
        self.dms.contains(&id)
    }

    /// Checks for user to be an admin
    pub fn check_for_admin(&self, id: UserId) -> bool {
        self.admins.contains(&id)
    }

    /// Discord administrators and configured admins
    pub fn has_admin_access(&self, id: UserId, permissions: Option<Permissions>) -> bool {
        permissions.is_some_and(|perms| perms.contains(Permissions::ADMINISTRATOR))
            || self.check_for_admin(id)
    }

    /// Anyone with admin access, plus configured DMs
    pub fn has_dm_access(&self, id: UserId, permissions: Option<Permissions>) -> bool {
        self.has_admin_access(id, permissions) || self.check_for_dm(id)
    }
}

fn format_ids(ids: &[UserId]) -> String {
    let lines: String = ids.iter().map(|id| format!("{},\n", id.get())).collect();

    format!("[\n{}]", lines)
}

impl fmt::Display for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Config Outline\nGUID: {}\nFoundry Status Channel: {}\nDMs: {}\nAdmins: {}",
            self.guid,
            self.foundry_status_channel,
            format_ids(&self.dms),
            format_ids(&self.admins)
        )
    }
}

impl<'r> FromRow<'r, SqliteRow> for Config {
    fn from_row(row: &'r SqliteRow) -> Result<Self, sqlx::Error> {
        let guid: i64 = row.try_get("guid")?;
        let dms_json: String = row.try_get("dms")?;
        let admins_json: String = row.try_get("admins")?;
        let foundry_status_channel: i64 = row.try_get("foundry_status_channel")?;
        let world_id: String = row.try_get("world_id")?;

        Ok(Config {
            guid: GuildId::new(guid as u64),
            dms: ids_from_json("dms", &dms_json)?,
            admins: ids_from_json("admins", &admins_json)?,
            foundry_status_channel: ChannelId::new(foundry_status_channel as u64),
            world_id,
        })
    }
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
