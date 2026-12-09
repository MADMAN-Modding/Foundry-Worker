use crate::{
    api,
    bot::bot::Bot,
    util::{
        database,
        wrappers::{get_formula_arg, quick_create_interaction_response},
    },
};
use log::warn;
use serde_json::{Number, Value};
use serenity::all::{
    CommandInteraction, CommandOptionType, Context, CreateCommand, CreateCommandOption,
    CreateInteractionResponse,
};

pub fn roll_command() -> CreateCommand {
    CreateCommand::new("roll")
        .description("Roll a dice using the formula ")
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "formula",
                "Dice formula (for example, 2d6)",
            )
            .required(true),
        )
}

pub async fn roll(
    bot: &Bot,
    _ctx: &Context,
    command: &CommandInteraction,
) -> CreateInteractionResponse {
    let user = &command.user;

    // Get foundry_id and actor_id for rolling
    let (foundry_id, actor_id) = match database::load_foundry_user(bot.get_db(), user.id).await {
        Ok(Some(foundry_user)) => (foundry_user.get_foundry_id(), foundry_user.get_actor_id()),
        Ok(None) => {
            return quick_create_interaction_response(
                "User is not linked to a Foundry Player".to_string(),
                true,
            );
        }
        Err(e) => {
            return quick_create_interaction_response(e.to_string(), true);
        }
    };


    if command.guild_id.is_none() {
        return quick_create_interaction_response("Guild ID error".to_string(), true);
    }

    // Get the id of the world
    let world_id = database::load_config(bot.get_db(), command.guild_id.unwrap())
        .await
        .get_world_id()
        .clone();

    let Some(formula) = get_formula_arg(command) else {
        return quick_create_interaction_response("Missing the formula option".to_string(), true);
    };

    let roll_res = api::pull_character_data::roll(&world_id, formula, &foundry_id, &actor_id).await;

    // Try to roll
    match roll_res {
        Ok(v) => {
            let total = format_roll_response(v);
            if total.is_none() {
                return quick_create_interaction_response("Failed to Roll".to_string(), true)
            }
            quick_create_interaction_response(format!("You rolled a(n): {}", total.unwrap()), true)
        },
        Err(e) => {
            warn!("Error rolling: {e:?}");

            quick_create_interaction_response("Failed to Roll".to_string(), true)
        }
    }
}

/// Parses the response data from the json
fn format_roll_response(response: Value) -> Option<Number> {
    let roll = response.get("data")?.get("roll")?;

    Some(roll.get("total")?.as_number()?.to_owned())
}
