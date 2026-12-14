use serde_json::json;
use serenity::model::id::GuildId;

use super::*;
use crate::util::{
    database::load,
    test_support::{GUILD, command, content, test_bot, user_option},
};

const ADMIN: u64 = Permissions::ADMINISTRATOR.bits();
const NONE: u64 = 0;

fn names() -> Vec<String> {
    create_commands()
        .into_iter()
        .map(|command| {
            serde_json::to_value(command).unwrap()["name"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect()
}

#[test]
fn every_command_is_registered_once() {
    let mut names = names();
    names.sort();

    assert_eq!(
        names,
        [
            "add_admin",
            "add_dm",
            "bind_foundry_user",
            "remove_admin",
            "remove_dm",
            "roll",
            "set_foundry_status_channel",
            "set_world_id",
            "sheet",
        ]
    );
}

#[test]
fn single_option_commands_have_one_required_option() {
    let command = single_option_command(
        "demo",
        "A demo",
        CommandOptionType::String,
        "thing",
        "The thing",
    );
    let value = serde_json::to_value(command).unwrap();

    assert_eq!(value["name"], "demo");
    assert_eq!(value["description"], "A demo");
    assert_eq!(value["options"].as_array().unwrap().len(), 1);
    assert_eq!(value["options"][0]["name"], "thing");
    assert_eq!(value["options"][0]["required"], true);
}

#[test]
fn option_types_match_what_the_handlers_read() {
    let find = |name: &str| {
        create_commands()
            .into_iter()
            .map(|command| serde_json::to_value(command).unwrap())
            .find(|command| command["name"] == name)
            .unwrap()
    };

    assert_eq!(
        find("set_foundry_status_channel")["options"][0]["name"],
        "channel"
    );
    assert_eq!(find("add_dm")["options"][0]["name"], "user");
    assert_eq!(find("remove_dm")["options"][0]["name"], "user");
    assert_eq!(find("add_admin")["options"][0]["name"], "user");
    assert_eq!(find("remove_admin")["options"][0]["name"], "user");
    assert_eq!(find("set_world_id")["options"][0]["name"], "id");
    assert_eq!(find("roll")["options"][0]["name"], "formula");

    let roll = find("roll");
    assert!(roll["options"][0]["choices"].as_array().unwrap().is_empty());
    assert_eq!(roll["options"][1]["name"], "ability");
    let roll_choices = roll["options"][1]["choices"].as_array().unwrap();
    assert_eq!(roll_choices.len(), 6);
    assert_eq!(roll_choices[0]["name"], "Strength");
    assert_eq!(roll_choices[3]["name"], "Intelligence");
    assert_eq!(roll_choices[5]["name"], "Charisma");
    assert_eq!(roll_choices[3]["value"], "int");

    assert_eq!(roll["options"][2]["name"], "skill");
    let skill_choices = roll["options"][2]["choices"].as_array().unwrap();
    assert_eq!(skill_choices.len(), 18);
    assert_eq!(skill_choices[0]["name"], "Acrobatics");
    assert_eq!(skill_choices[2]["name"], "Arcana");
    assert_eq!(skill_choices[2]["value"], "arc");
}

#[test]
fn only_the_admin_list_commands_are_locked_by_default() {
    let find = |name: &str| {
        create_commands()
            .into_iter()
            .map(|command| serde_json::to_value(command).unwrap())
            .find(|command| command["name"] == name)
            .unwrap()
    };
    let locked = |name: &str| !find(name)["default_member_permissions"].is_null();

    assert!(locked("add_admin"));
    assert!(locked("remove_admin"));
    assert!(!locked("add_dm"));
    assert!(!locked("set_world_id"));
}

#[test]
fn admin_check_requires_a_member() {
    assert_eq!(
        admin_check(&Config::default(), None),
        Err("Internal Server Error")
    );
}

#[test]
fn admin_check_accepts_discord_administrators_and_bot_admins() {
    let mut config = Config::default();
    config.set_admins(vec![UserId::new(5)]);

    assert_eq!(
        admin_check(
            &config,
            Some((UserId::new(1), Some(Permissions::ADMINISTRATOR)))
        ),
        Ok(())
    );
    assert_eq!(admin_check(&config, Some((UserId::new(5), None))), Ok(()));
}

#[test]
fn admin_check_rejects_everyone_else() {
    let mut config = Config::default();
    config.set_dms(vec![UserId::new(7)]);

    assert_eq!(
        admin_check(&config, Some((UserId::new(7), None))),
        Err(NOT_ADMIN)
    );
    assert_eq!(
        admin_check(
            &config,
            Some((UserId::new(1), Some(Permissions::SEND_MESSAGES)))
        ),
        Err(NOT_ADMIN)
    );
}

#[test]
fn caller_reads_the_member() {
    let interaction = command("add_dm", user_option(50), 9, ADMIN);

    assert_eq!(
        caller(&interaction),
        Some((UserId::new(9), Some(Permissions::ADMINISTRATOR)))
    );
}

#[tokio::test]
async fn admins_can_add_a_dm() {
    let bot = test_bot().await;
    let interaction = command("add_dm", user_option(50), 1, ADMIN);

    let text = content(add_dm_inner(&bot, &interaction).await);
    let config = load(bot.get_db()).await.unwrap();

    assert_eq!(text, "Successfully made <@50> a DM");
    assert_eq!(config.get_dms(), vec![UserId::new(50)]);
    assert_eq!(config.get_guid(), &GuildId::new(GUILD));
}

#[tokio::test]
async fn adding_a_dm_twice_is_rejected() {
    let bot = test_bot().await;
    let interaction = command("add_dm", user_option(50), 1, ADMIN);

    add_dm_inner(&bot, &interaction).await;
    let text = content(add_dm_inner(&bot, &interaction).await);

    assert_eq!(text, "User is already a DM");
    assert_eq!(load(bot.get_db()).await.unwrap().get_dms().len(), 1);
}

#[tokio::test]
async fn non_admins_cannot_add_a_dm() {
    let bot = test_bot().await;
    let interaction = command("add_dm", user_option(50), 2, NONE);

    let text = content(add_dm_inner(&bot, &interaction).await);

    assert_eq!(text, NOT_ADMIN);
    assert!(load(bot.get_db()).await.is_err());
}

#[tokio::test]
async fn configured_admins_can_manage_dms() {
    let bot = test_bot().await;

    add_admin_inner(&bot, &command("add_admin", user_option(2), 1, ADMIN)).await;
    let text = content(add_dm_inner(&bot, &command("add_dm", user_option(50), 2, NONE)).await);

    assert_eq!(text, "Successfully made <@50> a DM");
}

#[tokio::test]
async fn dms_can_be_removed() {
    let bot = test_bot().await;
    let add = command("add_dm", user_option(50), 1, ADMIN);
    let remove = command("remove_dm", user_option(50), 1, ADMIN);

    add_dm_inner(&bot, &add).await;
    let text = content(remove_dm_inner(&bot, &remove).await);

    assert_eq!(text, "Removed <@50> as a DM");
    assert!(load(bot.get_db()).await.unwrap().get_dms().is_empty());
}

#[tokio::test]
async fn removing_someone_who_is_not_a_dm_is_reported() {
    let bot = test_bot().await;
    let remove = command("remove_dm", user_option(50), 1, ADMIN);

    assert_eq!(
        content(remove_dm_inner(&bot, &remove).await),
        "<@50> is not a DM"
    );
}

#[tokio::test]
async fn only_admins_can_remove_dms() {
    let bot = test_bot().await;

    add_dm_inner(&bot, &command("add_dm", user_option(50), 1, ADMIN)).await;
    let text =
        content(remove_dm_inner(&bot, &command("remove_dm", user_option(50), 2, NONE)).await);

    assert_eq!(text, NOT_ADMIN);
    assert_eq!(load(bot.get_db()).await.unwrap().get_dms().len(), 1);
}

#[tokio::test]
async fn dm_removal_keeps_the_other_dms() {
    let bot = test_bot().await;

    for id in [50, 51, 52] {
        add_dm_inner(&bot, &command("add_dm", user_option(id), 1, ADMIN)).await;
    }
    remove_dm_inner(&bot, &command("remove_dm", user_option(51), 1, ADMIN)).await;

    let dms = load(bot.get_db()).await.unwrap().get_dms();

    assert_eq!(dms, vec![UserId::new(50), UserId::new(52)]);
}

#[tokio::test]
async fn admins_can_be_added_and_removed() {
    let bot = test_bot().await;
    let add = command("add_admin", user_option(60), 1, ADMIN);
    let remove = command("remove_admin", user_option(60), 1, ADMIN);

    assert_eq!(
        content(add_admin_inner(&bot, &add).await),
        "Successfully made <@60> an Admin"
    );
    assert_eq!(
        content(add_admin_inner(&bot, &add).await),
        "User is already an Admin"
    );
    assert_eq!(
        load(bot.get_db()).await.unwrap().get_admins(),
        vec![UserId::new(60)]
    );

    assert_eq!(
        content(remove_admin_inner(&bot, &remove).await),
        "Removed <@60> as an Admin"
    );
    assert_eq!(
        content(remove_admin_inner(&bot, &remove).await),
        "<@60> is not an Admin"
    );
    assert!(load(bot.get_db()).await.unwrap().get_admins().is_empty());
}

#[tokio::test]
async fn dm_and_admin_lists_are_independent() {
    let bot = test_bot().await;

    add_dm_inner(&bot, &command("add_dm", user_option(50), 1, ADMIN)).await;
    add_admin_inner(&bot, &command("add_admin", user_option(60), 1, ADMIN)).await;

    let config = load(bot.get_db()).await.unwrap();

    assert_eq!(config.get_dms(), vec![UserId::new(50)]);
    assert_eq!(config.get_admins(), vec![UserId::new(60)]);
}

#[tokio::test]
async fn missing_user_option_is_reported_instead_of_panicking() {
    let bot = test_bot().await;

    let add = content(add_dm_inner(&bot, &command("add_dm", json!([]), 1, ADMIN)).await);
    let remove =
        content(remove_admin_inner(&bot, &command("remove_admin", json!([]), 1, ADMIN)).await);

    assert_eq!(add, "Missing the user option");
    assert_eq!(remove, "Missing the user option");
}

#[tokio::test]
async fn world_id_is_saved_for_admins() {
    let bot = test_bot().await;
    let options = json!([{ "name": "id", "type": 3, "value": "world-1" }]);

    let text = content(set_world_id_inner(&bot, &command("set_world_id", options, 1, ADMIN)).await);

    assert_eq!(text, "Successfully set World Id to: world-1");
    assert_eq!(load(bot.get_db()).await.unwrap().get_world_id(), "world-1");
}

#[tokio::test]
async fn world_id_keeps_the_rest_of_the_config() {
    let bot = test_bot().await;
    let options = json!([{ "name": "id", "type": 3, "value": "world-1" }]);

    add_dm_inner(&bot, &command("add_dm", user_option(50), 1, ADMIN)).await;
    set_world_id_inner(&bot, &command("set_world_id", options, 1, ADMIN)).await;

    let config = load(bot.get_db()).await.unwrap();

    assert_eq!(config.get_dms(), vec![UserId::new(50)]);
    assert_eq!(config.get_world_id(), "world-1");
}

#[tokio::test]
async fn world_id_is_rejected_for_non_admins() {
    let bot = test_bot().await;
    let options = json!([{ "name": "id", "type": 3, "value": "world-1" }]);

    let text = content(set_world_id_inner(&bot, &command("set_world_id", options, 2, NONE)).await);

    assert_eq!(text, NOT_ADMIN);
    assert!(load(bot.get_db()).await.is_err());
}

#[tokio::test]
async fn world_id_requires_the_id_option() {
    let bot = test_bot().await;

    let text =
        content(set_world_id_inner(&bot, &command("set_world_id", json!([]), 1, ADMIN)).await);

    assert_eq!(text, "Missing the id option");
}
