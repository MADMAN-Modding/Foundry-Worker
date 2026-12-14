use serde_json::json;
use serenity::model::{Permissions, id::GuildId};

use super::*;
use crate::util::{
    database::insert_struct,
    test_support::{GUILD, command, content, test_bot, user_option},
};

fn players(value: serde_json::Value) -> Vec<FoundryPlayer> {
    serde_json::from_value(value).unwrap()
}

#[test]
fn parse_bind_target_reads_the_user_id() {
    assert_eq!(parse_bind_target("bind_foundry:12345"), Some(12345));
}

#[test]
fn parse_bind_target_rejects_bad_ids() {
    assert_eq!(parse_bind_target("bind_foundry:abc"), None);
    assert_eq!(parse_bind_target("bind_foundry:"), None);
    assert_eq!(parse_bind_target("bind_foundry:-1"), None);
    assert_eq!(parse_bind_target("sheet:1"), None);
    assert_eq!(parse_bind_target("12345"), None);
}

#[test]
fn parse_select_value_splits_on_the_first_colon() {
    assert_eq!(parse_select_value("user:actor"), Some(("user", "actor")));
    assert_eq!(parse_select_value("a:b:c"), Some(("a", "b:c")));
    assert_eq!(parse_select_value(":x"), Some(("", "x")));
    assert_eq!(parse_select_value("nocolon"), None);
}

#[test]
fn bind_options_skip_players_without_a_character() {
    let players = players(json!([
        { "id": "u1", "name": "Alice", "character": { "_id": "a1", "name": "Bob" } },
        { "id": "u2", "name": "Bob", "character": null },
        { "id": "u3", "name": "Gamemaster" },
    ]));

    let options = serde_json::to_value(bind_options(&players)).unwrap();

    assert_eq!(options.as_array().unwrap().len(), 1);
    assert_eq!(options[0]["label"], "Alice (Bob)");
    assert_eq!(options[0]["value"], "u1:a1");
}

#[test]
fn bind_options_are_capped_at_the_discord_limit() {
    let many: Vec<_> = (0..40)
        .map(|i| {
            json!({
                "id": format!("u{i}"),
                "name": format!("P{i}"),
                "character": { "_id": format!("a{i}"), "name": format!("C{i}") },
            })
        })
        .collect();

    let options = bind_options(&players(json!(many)));

    assert_eq!(options.len(), MAX_SELECT_OPTIONS);
}

#[test]
fn bind_options_for_nobody_is_empty() {
    assert!(bind_options(&[]).is_empty());
}

#[test]
fn bound_values_round_trip_through_the_parsers() {
    let players = players(json!([
        { "id": "user", "name": "A", "character": { "_id": "actor", "name": "B" } },
    ]));
    let options = serde_json::to_value(bind_options(&players)).unwrap();
    let value = options[0]["value"].as_str().unwrap();

    assert_eq!(parse_select_value(value), Some(("user", "actor")));
}

#[test]
fn command_requires_a_user_option() {
    let command = serde_json::to_value(bind_foundry_user_command()).unwrap();

    assert_eq!(command["name"], "bind_foundry_user");
    assert_eq!(command["options"][0]["name"], "user");
    assert_eq!(command["options"][0]["required"], true);
}

#[tokio::test]
async fn binding_is_denied_for_regular_members() {
    let bot = test_bot().await;
    let interaction = command("bind_foundry_user", user_option(50), 2, 0);

    let text = content(bind_foundry_user_inner(&bot, &interaction).await);

    assert_eq!(text, "Only DMs can bind users");
}

#[tokio::test]
async fn binding_needs_a_world_id_first() {
    let bot = test_bot().await;
    let interaction = command(
        "bind_foundry_user",
        user_option(50),
        1,
        Permissions::ADMINISTRATOR.bits(),
    );

    let text = content(bind_foundry_user_inner(&bot, &interaction).await);

    assert_eq!(text, "No World Id set, run /set_world_id first");
}

#[tokio::test]
async fn dms_pass_the_permission_gate() {
    let bot = test_bot().await;
    let mut config = Config::default();
    config.set_guid(GuildId::new(GUILD));
    config.set_dms(vec![UserId::new(3)]);
    insert_struct(bot.get_db(), config).await.unwrap();

    let interaction = command("bind_foundry_user", user_option(50), 3, 0);
    let text = content(bind_foundry_user_inner(&bot, &interaction).await);

    // Past the gate, the next check is the missing world id
    assert_eq!(text, "No World Id set, run /set_world_id first");
}
