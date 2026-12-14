use serenity::all::ChannelId;

use super::*;
use crate::util::test_support::memory_db;

fn config(guid: u64) -> Config {
    Config::new(
        GuildId::new(guid),
        vec![UserId::new(1), UserId::new(2)],
        vec![UserId::new(3)],
        ChannelId::new(4),
        "world".to_string(),
    )
}

#[test]
fn ids_round_trip_through_json() {
    let ids = vec![UserId::new(1), UserId::new(u64::from(u32::MAX))];

    let json = ids_to_json(&ids).to_string();
    let back: Vec<UserId> = ids_from_json("dms", &json).unwrap();

    assert_eq!(back, ids);
}

#[test]
fn empty_id_lists_serialize_as_an_empty_array() {
    assert_eq!(ids_to_json::<UserId>(&[]).to_string(), "[]");
}

#[test]
fn ids_from_json_reports_the_failing_column() {
    let err = ids_from_json::<UserId>("admins", "{").unwrap_err();

    match err {
        sqlx::Error::ColumnDecode { index, .. } => assert_eq!(index, "admins"),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn ids_from_json_works_for_other_id_types() {
    let channels: Vec<ChannelId> = ids_from_json("c", "[5,6]").unwrap();

    assert_eq!(channels, vec![ChannelId::new(5), ChannelId::new(6)]);
}

#[tokio::test]
async fn load_fails_on_an_empty_table() {
    let db = memory_db().await;

    assert!(load(&db).await.is_err());
    assert!(get_all_config(&db).await.unwrap().is_empty());
}

#[tokio::test]
async fn config_round_trips() {
    let db = memory_db().await;

    insert_struct(&db, config(10)).await.unwrap();

    assert_eq!(load(&db).await.unwrap(), config(10));
}

#[tokio::test]
async fn insert_struct_replaces_the_row_for_the_same_guild() {
    let db = memory_db().await;
    let mut updated = config(10);
    updated.set_world_id("other".to_string());

    insert_struct(&db, config(10)).await.unwrap();
    insert_struct(&db, updated).await.unwrap();

    let all = get_all_config(&db).await.unwrap();

    assert_eq!(all.len(), 1);
    assert_eq!(all[0].get_world_id(), "other");
}

#[tokio::test]
async fn get_all_config_returns_every_guild() {
    let db = memory_db().await;

    insert_struct(&db, config(10)).await.unwrap();
    insert_struct(&db, config(11)).await.unwrap();

    assert_eq!(get_all_config(&db).await.unwrap().len(), 2);
}

#[tokio::test]
async fn load_config_prefers_the_stored_config() {
    let db = memory_db().await;

    insert_struct(&db, config(10)).await.unwrap();

    assert_eq!(load_config(&db, GuildId::new(99)).await, config(10));
}

#[tokio::test]
async fn load_config_falls_back_to_a_default_for_the_guild() {
    let db = memory_db().await;

    let loaded = load_config(&db, GuildId::new(99)).await;

    assert_eq!(loaded.get_guid(), &GuildId::new(99));
    assert!(loaded.get_dms().is_empty());
    assert!(loaded.get_world_id().is_empty());
}

#[tokio::test]
async fn foundry_user_round_trips() {
    let db = memory_db().await;
    let user = FoundryUser::new(UserId::new(5), "fid".to_string(), "aid".to_string());

    insert_foundry_user(&db, user).await.unwrap();

    let loaded = load_foundry_user(&db, UserId::new(5))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(loaded.get_discord_id(), &UserId::new(5));
    assert_eq!(loaded.get_foundry_id(), "fid");
    assert_eq!(loaded.get_actor_id(), "aid");
}

#[tokio::test]
async fn unbound_users_load_as_none() {
    let db = memory_db().await;

    assert!(
        load_foundry_user(&db, UserId::new(5))
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn rebinding_a_user_updates_the_existing_row() {
    let db = memory_db().await;

    for actor in ["first", "second"] {
        let user = FoundryUser::new(UserId::new(5), "fid".to_string(), actor.to_string());
        insert_foundry_user(&db, user).await.unwrap();
    }

    let loaded = load_foundry_user(&db, UserId::new(5))
        .await
        .unwrap()
        .unwrap();
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM foundry_users")
        .fetch_one(&db)
        .await
        .unwrap();

    assert_eq!(loaded.get_actor_id(), "second");
    assert_eq!(count, 1);
}

#[tokio::test]
async fn bindings_are_kept_per_discord_user() {
    let db = memory_db().await;

    for (id, actor) in [(1, "a"), (2, "b")] {
        let user = FoundryUser::new(UserId::new(id), "fid".to_string(), actor.to_string());
        insert_foundry_user(&db, user).await.unwrap();
    }

    let second = load_foundry_user(&db, UserId::new(2))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(second.get_actor_id(), "b");
}
