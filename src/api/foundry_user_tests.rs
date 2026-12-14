use super::*;

fn user() -> FoundryUser {
    FoundryUser::new(UserId::new(1), "foundry".to_string(), "actor".to_string())
}

#[test]
fn accessors_return_what_was_stored() {
    let user = user();

    assert_eq!(user.get_discord_id(), &UserId::new(1));
    assert_eq!(user.get_foundry_id(), "foundry");
    assert_eq!(user.get_actor_id(), "actor");
}

#[test]
fn setters_replace_values() {
    let mut user = user();

    user.set_actor_id("other".to_string());

    assert_eq!(user.get_actor_id(), "other");
}
