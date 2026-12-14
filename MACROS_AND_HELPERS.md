# Macros and Helper Functions

This project uses small macros and helpers to reduce repeated Rust source, keep
command handlers consistent, and make focused tests easier to write.

## Using helpers and macros

Prefer a helper or macro when the same pattern appears in several places.
Prefer a normal function when behavior is runtime-dependent or does not need
source-level expansion.

### Efficiency guidelines

- Put the stable, reusable behavior in a helper. Pass small values, slices, or
  references instead of cloning owned data.
- Use `&str`, `&[T]`, and `&Option<T>` for read-only inputs. Return owned values
  only when the caller needs ownership.
- Use `add_unique` or `remove_item` instead of reimplementing vector membership
  and removal logic.
- Use `quick_create_interaction_response` for ordinary ephemeral or public
  message responses.
- Use `get_arg` when a handler needs custom conversion. Use a generated getter
  such as `get_id_arg` when a slash-command option has a fixed type.
- Use macros for fixed repetitive structure, not for a large amount of complex
  logic. Generated code must remain easy to read in compiler diagnostics.
- Macros reduce repeated source text and write time, but macro expansion creates
  concrete implementations. They do not automatically reduce the final binary.
  Favor common runtime helpers for code that must have only one implementation.
- Keep test-only construction in `util/test_support.rs`; do not make production
  behavior depend on test helpers.

## Public macros

### `getset!`

Defined in `src/util/structures.rs`, `getset!` declares a struct, a constructor,
and accessors:

```rust
getset! {
    #[derive(Default)]
    pub struct Player {
        name: String => clone,
        hp: i32 => copy,
        inventory: Vec<String>,
    }
}
```

Generated members:

- `Player::new(...)` accepts fields in declaration order.
- `get_<field>()` returns `&FieldType` by default.
- `get_<field>()` returns a copied value for `=> copy`.
- `get_<field>()` returns a cloned value for `=> clone`.
- `set_<field>(value)` replaces the field.

Use `clone` for cheap-to-clone strings or collections only when the getter must
not expose a reference. Use `copy` for `Copy` types. The default reference form
avoids an allocation or copy.

Struct attributes and field attributes are forwarded to the generated struct
and fields. `__getter_impl!` is hidden implementation detail and should not be
invoked directly.

## Wrapper macros

### `arg_getter!`

Defined in `src/util/wrappers.rs`, `arg_getter!` generates a typed function for
reading one named resolved slash-command option.

```rust
arg_getter!(
    get_id_arg,
    "id",
    ResolvedValue::String(id) => id,
    &str
);
```

The generated function:

1. Calls `get_arg(&command.data, name, extractor)`.
2. Matches the resolved value variant.
3. Returns `Some(value)` for the correct variant.
4. Returns `None` for a missing option or a wrong value type.

Existing generated getters are `get_user_arg`, `get_channel_arg`, `get_id_arg`,
`get_formula_arg`, and `get_ability_modifier_arg`.

## Routing macros

### `route_commands!`

Defined in `src/bot/bot.rs`, `route_commands!` dispatches a slash command to
its async handler and creates a Discord response:

```rust
route_commands!(self, ctx, command, {
    "roll" => roll,
    "sheet" => sheet,
});
```

It also handles unknown command names with an ephemeral
`"Invalid Command"` response. Each handler must match the generated call shape:

```rust
async fn handler(
    bot: &Bot,
    ctx: &Context,
    command: &CommandInteraction,
) -> CreateInteractionResponse
```

Use this macro for command names that map directly to one handler.

### `route_components!`

Defined in `src/bot/bot.rs`, `route_components!` dispatches message components
by custom-ID prefix:

```rust
route_components!(self, ctx, component, {
    BIND_PREFIX => bind_foundry_select,
    SHEET_PREFIX => sheet_page,
});
```

Prefixes are checked in declaration order. Each handler must match:

```rust
async fn handler(
    bot: &Bot,
    ctx: &Context,
    component: &ComponentInteraction,
) -> CreateInteractionResponse
```

Use a prefix constant as the first argument of `starts_with`; do not duplicate
string literals in handlers.

## Handler-generation macros

### `role_handlers!`

Defined in `src/bot/commands.rs`, `role_handlers!` generates public add/remove
handlers plus testable inner handlers for a Config user list:

```rust
role_handlers!(
    add_dm, remove_dm, get_dms, set_dms,
    noun: "a DM",
    log: "Set DMs",
    guarded: true
);
```

It receives the public function names, Config getter/setter names, a response
noun, a log label, and whether `admin_check` should run.

The generated inner functions:

- Read and validate the `user` option.
- Load the guild Config.
- Optionally enforce admin access.
- Add or remove the Discord user ID with `add_unique` or `remove_item`.
- Persist the Config.
- Log the database result.
- Return an ephemeral success or validation response.

Use this macro for genuinely similar list operations. For behavior with a
different permission flow or response shape, implement a dedicated function.

## Common utility helpers

### Interaction wrappers

In `src/util/wrappers.rs`:

- `quick_create_interaction_response(content, ephemeral)` creates a message
  interaction response.
- `get_arg(command_data, name, extractor)` finds a named option and converts its
  resolved value. It is the custom-conversion fallback behind `arg_getter!`.

### Collection helpers

In `src/util/collections.rs`:

- `add_unique(list, item)` appends once and returns `true` when it adds an item.
- `remove_item(list, item)` removes every matching item and reports whether a
  change occurred.

Both are generic and avoid separate implementation code for `UserId`,
`String`, or any other `PartialEq` type.

### Logging helpers

In `src/util/logging.rs`:

- `result_message(result, message)` converts `Ok` to an info level and `Err` to
  a warning containing the error.
- `log_result(result, message)` logs a `Result` using `result_message`.
- `log_option(option, message)` logs an `Option` as info or warning.

Use `log_result` for database and Discord operations that expose an error.
Use `log_option` only for optional values with a clear success or failure
message.

### Database helpers

In `src/util/database.rs`:

- `ids_to_json(ids)` serializes Discord ID types as JSON integers.
- `ids_from_json(column, json)` decodes those IDs and preserves a useful column
  name in decode errors.
- `insert_struct(db, config)` replaces the Config row.
- `insert_foundry_user(db, user)` inserts or updates a Foundry binding.
- `load_foundry_user(db, discord_id)` loads an optional binding.
- `load(db)` loads the single Config row.
- `load_config(db, guid)` loads Config or creates a default for a guild.
- `get_all_config(db)` loads every Config row.

Use `load_config` for guild command handlers. Use `load` when an empty or
missing table should remain an error. Use the ID conversion helpers instead of
repeating JSON conversion code.

## Other small reusable helpers

- `connection_change(previous, current)` in `src/bot/bot.rs` maps a status
  transition to `Reconnected`, `Disconnected`, or `None`.
- `single_option_command(...)` in `src/bot/commands.rs` builds required
  single-option slash commands.
- `caller(...)` extracts guild caller ID and permissions.
- `admin_check(...)` applies Config and Discord administrator permissions.
- `missing_option(name)` creates a consistent ephemeral missing-option response.
- `build_roll_formula(...)` in `src/commands/roll.rs` combines a formula with an
  optional ability modifier.
- `format_roll_response(...)` extracts the useful numeric roll result.
- Character binding helpers in `src/commands/character.rs` parse component IDs,
  split select values, and build bounded player select options.
- Sheet helpers in `src/commands/sheet.rs` perform actor parsing, D&D
  calculations, text clipping, grouped fields, embeds, and navigation.
- API helpers in `src/api/pull_character_data.rs` handle URL and API-key
  configuration, JSON envelopes, online-client lookup, and request bodies.

These local helpers should stay near their feature. Extract another utility
helper only when at least two unrelated modules use the behavior.

## Test helpers

`src/util/test_support.rs` is for tests:

- `memory_db()` creates an isolated in-memory SQLite database with migrations.
- `test_bot()` creates a bot with the memory database and a non-networking HTTP
  client.
- `command(...)` constructs a guild slash command interaction.
- `user_option(id)` constructs a Discord user option.
- `content(response)` extracts the visible response text.

Test support centralizes fixtures and avoids repeated JSON construction.
