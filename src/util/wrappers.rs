use serenity::{
    builder::{CreateInteractionResponse, CreateInteractionResponseMessage},
    model::{
        application::{CommandData, CommandInteraction, ResolvedValue},
        channel::PartialChannel,
        user::User,
    },
};

/// Quickly build a CreateInteractionResponse of type Message
pub fn quick_create_interaction_response(
    content: String,
    ephemeral: bool,
) -> CreateInteractionResponse {
    CreateInteractionResponse::Message(
        CreateInteractionResponseMessage::new()
            .content(content)
            .ephemeral(ephemeral),
    )
}

/// Finds the option called `name` and converts its resolved value with `extract`
pub fn get_arg<'a, T>(
    data: &'a CommandData,
    name: &str,
    extract: impl FnOnce(ResolvedValue<'a>) -> Option<T>,
) -> Option<T> {
    data.options()
        .into_iter()
        .find(|option| option.name == name)
        .and_then(|option| extract(option.value))
}

/// Defines a typed getter for a named slash command option
macro_rules! arg_getter {
    ($(#[$attr:meta])* $fn_name:ident, $name:literal, $variant:pat => $value:expr, $out:ty) => {
        $(#[$attr])*
        pub fn $fn_name(command: &CommandInteraction) -> Option<$out> {
            get_arg(&command.data, $name, |value| match value {
                $variant => Some($value),
                _ => None,
            })
        }
    };
}

arg_getter!(
    /// The `user` option
    get_user_arg, "user", ResolvedValue::User(user, _) => user, &User
);
arg_getter!(
    /// The `channel` option
    get_channel_arg, "channel", ResolvedValue::Channel(channel) => channel, &PartialChannel
);
arg_getter!(
    /// The `id` option
    get_id_arg, "id", ResolvedValue::String(id) => id, &str
);
arg_getter!(
    /// The `formula` option
    get_formula_arg, "formula", ResolvedValue::String(formula) => formula, &str
);
arg_getter!(
    /// The optional ability option
    get_ability_arg, "ability", ResolvedValue::String(ability) => ability, &str
);
arg_getter!(
    // The optional skill option
    get_skill_arg, "skill", ResolvedValue::String(skill) => skill, &str
);

arg_getter!(
    // The optional saving bonus option
    get_saving_arg, "saving", ResolvedValue::Boolean(saving) => saving, bool
);

#[cfg(test)]
#[path = "wrappers_tests.rs"]
mod tests;
