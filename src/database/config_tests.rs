use super::*;

fn user(id: u64) -> UserId {
    UserId::new(id)
}

fn config() -> Config {
    Config::new(
        GuildId::new(1),
        vec![user(10), user(11)],
        vec![user(20)],
        ChannelId::new(5),
        "world".to_string(),
    )
}

#[test]
fn default_is_empty() {
    let config = Config::default();

    assert_eq!(config.get_guid(), &GuildId::default());
    assert!(config.get_dms().is_empty());
    assert!(config.get_admins().is_empty());
    assert_eq!(config.get_foundry_status_channel(), ChannelId::default());
    assert!(config.get_world_id().is_empty());
}

#[test]
fn dm_and_admin_checks_look_at_their_own_list() {
    let config = config();

    assert!(config.check_for_dm(user(10)));
    assert!(!config.check_for_dm(user(20)));
    assert!(config.check_for_admin(user(20)));
    assert!(!config.check_for_admin(user(10)));
    assert!(!config.check_for_dm(user(99)));
}

#[test]
fn admin_access_accepts_config_admins_and_discord_administrators() {
    let config = config();

    assert!(config.has_admin_access(user(20), None));
    assert!(config.has_admin_access(user(99), Some(Permissions::ADMINISTRATOR)));
    assert!(!config.has_admin_access(user(10), Some(Permissions::SEND_MESSAGES)));
    assert!(!config.has_admin_access(user(99), None));
}

#[test]
fn dm_access_adds_configured_dms() {
    let config = config();

    assert!(config.has_dm_access(user(10), None));
    assert!(config.has_dm_access(user(20), None));
    assert!(config.has_dm_access(user(99), Some(Permissions::ADMINISTRATOR)));
    assert!(!config.has_dm_access(user(99), Some(Permissions::SEND_MESSAGES)));
}

#[test]
fn display_lists_ids() {
    let text = config().to_string();

    assert!(text.starts_with("Config Outline\nGUID: "));
    assert!(text.contains("DMs: [\n10,\n11,\n]"));
    assert!(text.contains("Admins: [\n20,\n]"));
}

#[test]
fn display_of_empty_lists() {
    let text = Config::default().to_string();

    assert!(text.contains("DMs: [\n]"));
    assert!(text.contains("Admins: [\n]"));
}

#[tokio::test]
async fn from_row_decodes_a_stored_config() {
    let db = crate::util::test_support::memory_db().await;

    sqlx::query(
        "INSERT INTO config (guid, dms, admins, foundry_status_channel, world_id)
         VALUES (7, '[1,2]', '[3]', 9, 'w')",
    )
    .execute(&db)
    .await
    .unwrap();

    let loaded: Config = sqlx::query_as("SELECT * FROM config")
        .fetch_one(&db)
        .await
        .unwrap();

    assert_eq!(
        loaded,
        Config::new(
            GuildId::new(7),
            vec![user(1), user(2)],
            vec![user(3)],
            ChannelId::new(9),
            "w".to_string()
        )
    );
}

#[tokio::test]
async fn from_row_rejects_malformed_json() {
    let db = crate::util::test_support::memory_db().await;

    sqlx::query("INSERT INTO config (guid, dms, admins) VALUES (7, 'not json', '[]')")
        .execute(&db)
        .await
        .unwrap();

    let loaded = sqlx::query_as::<_, Config>("SELECT * FROM config")
        .fetch_one(&db)
        .await;

    assert!(matches!(loaded, Err(sqlx::Error::ColumnDecode { .. })));
}
