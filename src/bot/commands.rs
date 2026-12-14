#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;

use serenity::{
    all::{
        CommandInteraction, CommandOptionType, CreateCommand, CreateCommandOption,
        CreateInteractionResponse, prelude::Context,
    },
    builder::{CreateEmbed, CreateInteractionResponseMessage, CreateMessage},
    model::{Color, Permissions, id::UserId},
};

use crate::{
    bot::Bot,
    commands::{character::bind_foundry_user_command, roll::roll_command, sheet::sheet_command},
    database::config::Config,
    util::{
        collections::{add_unique, remove_item},
        database::{insert_struct, load_config},
        logging::log_result,
        wrappers::{get_channel_arg, get_id_arg, get_user_arg, quick_create_interaction_response},
    },
};

const NOT_ADMIN: &str = "Invalid Permission Level you must be an Administrator";

pub fn create_commands() -> Vec<CreateCommand> {
    vec![
        set_foundry_status_channel_command(),
        add_dm_command(),
        remove_dm_command(),
        add_admin_command(),
        remove_admin_command(),
        set_world_id_command(),
        bind_foundry_user_command(),
        sheet_command(),
        roll_command(),
    ]
}

/// Builds a command that takes a single required option of the given type
fn single_option_command(
    name: &str,
    description: &str,
    kind: CommandOptionType,
    option: &str,
    option_description: &str,
) -> CreateCommand {
    CreateCommand::new(name)
        .description(description)
        .add_option(CreateCommandOption::new(kind, option, option_description).required(true))
}

/// The invoking member's id and Discord permissions, if the command came from a guild
fn caller(command: &CommandInteraction) -> Option<(UserId, Option<Permissions>)> {
    command
        .member
        .as_ref()
        .map(|member| (member.user.id, member.permissions))
}

/// Ok when the caller is a Discord or bot admin, otherwise the message to show them
fn admin_check(
    config: &Config,
    caller: Option<(UserId, Option<Permissions>)>,
) -> Result<(), &'static str> {
    let (id, permissions) = caller.ok_or("Internal Server Error")?;

    if config.has_admin_access(id, permissions) {
        Ok(())
    } else {
        Err(NOT_ADMIN)
    }
}

fn missing_option(name: &str) -> CreateInteractionResponse {
    quick_create_interaction_response(format!("Missing the {} option", name), true)
}

fn set_foundry_status_channel_command() -> CreateCommand {
    single_option_command(
        "set_foundry_status_channel",
        "Channel for Foundry status data to be sent",
        CommandOptionType::Channel,
        "channel",
        "Channel to send Status Updates to",
    )
}

pub async fn set_foundry_status_channel(
    bot: &Bot,
    ctx: &Context,
    command: &CommandInteraction,
) -> CreateInteractionResponse {
    let guid = command.guild_id.unwrap();

    let Some(channel_id) = get_channel_arg(command) else {
        return missing_option("channel");
    };

    // Fetch the channel and make sure it's a guild channel
    let channel = channel_id.id.to_channel(&ctx.http).await.unwrap();
    let Some(guild_channel) = channel.guild() else {
        return CreateInteractionResponse::Message(
            CreateInteractionResponseMessage::new()
                .content("That's not a valid text channel.")
                .ephemeral(true),
        );
    };

    // Fetch guild + bot member to compute effective permissions
    let bot_id = ctx.cache.current_user().id;
    let guild = guid.to_partial_guild(&ctx.http).await.unwrap();
    let bot_member = guild.member(&ctx.http, bot_id).await.unwrap();
    let permissions = guild.user_permissions_in(&guild_channel, &bot_member);

    if !permissions.send_messages() {
        return CreateInteractionResponse::Message(
            CreateInteractionResponseMessage::new().content(format!(
                "I don't have permission to send messages in <#{}>. Please update my permissions and try again.",
                channel_id.id
            )).ephemeral(true),
        );
    }

    let mut config = load_config(bot.get_db(), guid).await;

    config.set_foundry_status_channel(channel_id.id);

    insert_struct(bot.get_db(), config).await.unwrap();

    let embed = CreateEmbed::new()
        .title("This is now the FoundryVTT Status Channel")
        .color(Color::BLITZ_BLUE);
    let builder = CreateMessage::new().embed(embed).tts(true);

    let res = channel_id.id.send_message(&ctx.http, builder).await;

    log_result(
        &res,
        &format!("Foundry VTT Status Channel set to: {}", channel_id.id),
    );

    CreateInteractionResponse::Message(
        CreateInteractionResponseMessage::new()
            .content(format!("Channel Updated to <#{}>", channel_id.id))
            .ephemeral(true),
    )
}

fn add_dm_command() -> CreateCommand {
    single_option_command(
        "add_dm",
        "Add a Dungeon Master to allow them to run DM-level Commands",
        CommandOptionType::User,
        "user",
        "User to become a DM",
    )
}

fn remove_dm_command() -> CreateCommand {
    single_option_command(
        "remove_dm",
        "Remove a user from the DM list",
        CommandOptionType::User,
        "user",
        "User to remove from DM list",
    )
}

fn add_admin_command() -> CreateCommand {
    single_option_command(
        "add_admin",
        "Add an Admin to allow them to run Admin-level Commands",
        CommandOptionType::User,
        "user",
        "User to become an Admin",
    )
    .default_member_permissions(Permissions::ADMINISTRATOR)
}

fn remove_admin_command() -> CreateCommand {
    single_option_command(
        "remove_admin",
        "Remove a user from the Admin list",
        CommandOptionType::User,
        "user",
        "User to remove from Admin list",
    )
    .default_member_permissions(Permissions::ADMINISTRATOR)
}

/// Generates the add and remove handlers for a list of users stored in the config.
/// `guarded` makes both handlers require an admin; the admin list itself relies on
/// the command's default member permissions instead.
macro_rules! role_handlers {
    (
        $add:ident, $remove:ident, $get:ident, $set:ident,
        noun: $noun:literal, log: $log:literal, guarded: $guarded:literal
    ) => {
        pub async fn $add(
            bot: &Bot,
            _ctx: &Context,
            command: &CommandInteraction,
        ) -> CreateInteractionResponse {
            $crate::pastey::paste! { [<$add _inner>](bot, command).await }
        }

        pub async fn $remove(
            bot: &Bot,
            _ctx: &Context,
            command: &CommandInteraction,
        ) -> CreateInteractionResponse {
            $crate::pastey::paste! { [<$remove _inner>](bot, command).await }
        }

        $crate::pastey::paste! {
        // The handlers above only forward here so tests can run without a Discord context
        async fn [<$add _inner>](
            bot: &Bot,
            command: &CommandInteraction,
        ) -> CreateInteractionResponse {
            let Some(user) = get_user_arg(command) else {
                return missing_option("user");
            };

            let mut config = load_config(bot.get_db(), command.guild_id.unwrap()).await;

            if $guarded {
                if let Err(message) = admin_check(&config, caller(command)) {
                    return quick_create_interaction_response(message.to_string(), true);
                }
            }

            let mut users = config.$get();

            if !add_unique(&mut users, user.id) {
                return quick_create_interaction_response(
                    format!("User is already {}", $noun),
                    true,
                );
            }

            config.$set(users);

            let res = insert_struct(bot.get_db(), config).await;
            log_result(&res, $log);

            quick_create_interaction_response(
                format!("Successfully made <@{}> {}", user.id, $noun),
                true,
            )
        }

        async fn [<$remove _inner>](
            bot: &Bot,
            command: &CommandInteraction,
        ) -> CreateInteractionResponse {
            let mut config = load_config(bot.get_db(), command.guild_id.unwrap()).await;

            if $guarded {
                if let Err(message) = admin_check(&config, caller(command)) {
                    return quick_create_interaction_response(message.to_string(), true);
                }
            }

            let Some(target) = get_user_arg(command) else {
                return missing_option("user");
            };

            let mut users = config.$get();

            if !remove_item(&mut users, &target.id) {
                return quick_create_interaction_response(
                    format!("<@{}> is not {}", target.id.get(), $noun),
                    true,
                );
            }

            config.$set(users);

            let res = insert_struct(bot.get_db(), config).await;
            log_result(&res, $log);

            quick_create_interaction_response(
                format!("Removed <@{}> as {}", target.id, $noun),
                true,
            )
        }
        }
    };
}

role_handlers!(
    add_dm, remove_dm, get_dms, set_dms,
    noun: "a DM", log: "Set DMs", guarded: true
);
// Admin management, add and remove hidden by 
role_handlers!(
    add_admin, remove_admin, get_admins, set_admins,
    noun: "an Admin", log: "Set Admins", guarded: false
);

fn set_world_id_command() -> CreateCommand {
    single_option_command(
        "set_world_id",
        "Set the id of the World for API calls",
        CommandOptionType::String,
        "id",
        "WorldId to use in the API calls",
    )
}

pub async fn set_world_id(
    bot: &Bot,
    _ctx: &Context,
    command: &CommandInteraction,
) -> CreateInteractionResponse {
    set_world_id_inner(bot, command).await
}

async fn set_world_id_inner(bot: &Bot, command: &CommandInteraction) -> CreateInteractionResponse {
    let Some(world_id) = get_id_arg(command) else {
        return missing_option("id");
    };

    let mut config = load_config(bot.get_db(), command.guild_id.unwrap()).await;

    if let Err(message) = admin_check(&config, caller(command)) {
        return quick_create_interaction_response(message.to_string(), true);
    }

    config.set_world_id(world_id.to_string());

    let res = insert_struct(bot.get_db(), config).await;

    log_result(&res, "Set World Id");

    quick_create_interaction_response(format!("Successfully set World Id to: {}", world_id), true)
}