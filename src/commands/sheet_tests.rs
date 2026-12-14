use serde_json::json;

use super::*;

fn actor() -> Value {
    json!({
        "name": "Bob",
        "system": {
            "abilities": {
                "str": { "value": 8, "proficient": 0 },
                "dex": { "value": 16, "proficient": 1 },
                "con": { "value": 14, "proficient": 1 },
                "int": { "value": 12 },
                "wis": { "value": 10 },
                "cha": { "value": 9 },
            },
            "attributes": { "hp": { "value": 20, "temp": 5 }, "ac": { "calc": "default" } },
            "details": { "race": "race1", "background": "bg1" },
            "skills": {
                "acr": { "ability": "dex", "value": 1 },
                "ste": { "ability": "dex", "value": 2 },
                "arc": { "ability": "int", "value": 0.5 },
            },
            "currency": { "gp": 15, "sp": 3 },
        },
        "items": [
            {
                "_id": "c1", "type": "class", "name": "Fighter",
                "system": {
                    "levels": 3,
                    "hd": { "denomination": "d10" },
                    "advancement": { "a": { "type": "HitPoints", "value": { "1": "max", "2": "avg", "3": 7 } } },
                },
            },
            {
                "_id": "c2", "type": "class", "name": "Wizard",
                "system": {
                    "levels": 2,
                    "hd": { "denomination": "d6" },
                    "advancement": { "a": { "type": "HitPoints", "value": { "1": "max", "2": "avg" } } },
                },
            },
            { "_id": "race1", "type": "race", "name": "Elf" },
            { "_id": "bg1", "type": "background", "name": "Sage" },
            { "type": "feat", "name": "Second Wind", "system": { "type": { "value": "class" } } },
            { "type": "feat", "name": "Darkvision", "system": { "type": { "value": "race" } } },
            { "type": "feat", "name": "Alert", "system": { "type": { "value": "feat" } } },
            { "type": "spell", "name": "Fire Bolt", "system": { "level": 0 } },
            { "type": "spell", "name": "Shield", "system": { "level": 1 } },
            { "type": "spell", "name": "Magic Missile", "system": { "level": 1 } },
            { "type": "spell", "system": { "level": 1 } },
            { "type": "weapon", "name": "Longsword", "system": { "quantity": 1 } },
            { "type": "consumable", "name": "Potion", "system": { "quantity": 3 } },
            { "type": "loot", "name": "Gem" },
        ],
    })
}

fn embed(builder: PageBuilder) -> Value {
    serde_json::to_value(builder(&actor())).unwrap()
}

fn field<'a>(embed: &'a Value, name: &str) -> Option<&'a str> {
    embed["fields"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|field| field["name"] == name)
        .and_then(|field| field["value"].as_str())
}

#[test]
fn modifier_rounds_down_around_ten() {
    let cases = [
        (1, -5),
        (7, -2),
        (8, -1),
        (9, -1),
        (10, 0),
        (11, 0),
        (12, 1),
        (20, 5),
    ];

    for (score, expected) in cases {
        assert_eq!(modifier(score), expected, "score {score}");
    }
}

#[test]
fn proficiency_scales_with_level() {
    let cases = [
        (-3, 2),
        (0, 2),
        (1, 2),
        (4, 2),
        (5, 3),
        (8, 3),
        (9, 4),
        (13, 5),
        (17, 6),
        (20, 6),
    ];

    for (level, expected) in cases {
        assert_eq!(proficiency(level), expected, "level {level}");
    }
}

#[test]
fn hp_bar_fills_proportionally() {
    assert_eq!(hp_bar(5, 10), "▰▰▰▰▰▱▱▱▱▱");
    assert_eq!(hp_bar(10, 10), "▰▰▰▰▰▰▰▰▰▰");
    assert_eq!(hp_bar(1, 3), "▰▰▰▱▱▱▱▱▱▱");
}

#[test]
fn hp_bar_clamps_and_handles_zero_max() {
    assert_eq!(hp_bar(0, 10), "▱▱▱▱▱▱▱▱▱▱");
    assert_eq!(hp_bar(-4, 10), "▱▱▱▱▱▱▱▱▱▱");
    assert_eq!(hp_bar(99, 10), "▰▰▰▰▰▰▰▰▰▰");
    assert_eq!(hp_bar(5, 0), "▱▱▱▱▱▱▱▱▱▱");
}

#[test]
fn clip_leaves_short_text_alone() {
    assert_eq!(clip("short".to_string()), "short");
    assert_eq!(clip("a".repeat(1000)), "a".repeat(1000));
}

#[test]
fn clip_truncates_long_text_with_an_ellipsis() {
    let clipped = clip("b".repeat(1001));

    assert_eq!(clipped.chars().count(), 1000);
    assert!(clipped.ends_with("bb..."));
}

#[test]
fn clip_counts_characters_not_bytes() {
    let text = "é".repeat(1000);

    assert_eq!(clip(text.clone()), text);
}

#[test]
fn proficiency_markers_cover_every_tier() {
    assert_eq!(proficiency_marker(0.0), "○");
    assert_eq!(proficiency_marker(0.5), "◐");
    assert_eq!(proficiency_marker(1.0), "●");
    assert_eq!(proficiency_marker(2.0), "◉");
}

#[test]
fn parse_page_reads_the_page_number() {
    assert_eq!(parse_page("sheet:0"), 0);
    assert_eq!(parse_page("sheet:3"), 3);
}

#[test]
fn parse_page_clamps_and_defaults() {
    assert_eq!(parse_page("sheet:99"), PAGES.len() - 1);
    assert_eq!(parse_page("sheet:label"), 0);
    assert_eq!(parse_page("sheet:-1"), 0);
    assert_eq!(parse_page("other:2"), 0);
}

#[test]
fn items_filters_by_type() {
    let actor = actor();

    assert_eq!(items(&actor, "class").len(), 2);
    assert_eq!(items(&actor, "spell").len(), 4);
    assert!(items(&actor, "vehicle").is_empty());
    assert!(items(&json!({}), "class").is_empty());
}

#[test]
fn item_name_resolves_ids_and_falls_back() {
    let actor = actor();

    assert_eq!(item_name(&actor, "/system/details/race"), "Elf");
    assert_eq!(item_name(&actor, "/system/details/background"), "Sage");
    assert_eq!(item_name(&actor, "/system/details/missing"), "-");
    assert_eq!(item_name(&json!({}), "/system/details/race"), "-");
}

#[test]
fn ability_scores_default_to_ten() {
    let actor = actor();

    assert_eq!(ability_score(&actor, "dex"), 16);
    assert_eq!(ability_score(&actor, "nope"), 10);
    assert_eq!(ability_score(&json!({}), "str"), 10);
}

#[test]
fn levels_add_up_across_classes() {
    let actor = actor();

    assert_eq!(total_level(&actor), 5);
    assert_eq!(total_level(&json!({})), 0);
    assert_eq!(class_levels(&json!({})), 0);
}

#[test]
fn max_hp_combines_hit_dice_advancement_and_constitution() {
    // Fighter: 10 + (10 / 2 + 1) + 7 = 23, Wizard: 6 + (6 / 2 + 1) = 10, plus +2 CON for 5 levels
    assert_eq!(max_hp(&actor()), 23 + 10 + 2 * 5);
}

#[test]
fn max_hp_ignores_missing_advancement_values() {
    let actor = json!({
        "items": [{ "type": "class", "system": { "levels": 2, "hd": { "denomination": "d8" } } }],
        "system": { "abilities": { "con": { "value": 12 } } },
    });

    assert_eq!(max_hp(&actor), 2);
    assert_eq!(max_hp(&json!({})), 0);
}

#[test]
fn overview_summarizes_the_character() {
    let embed = embed(overview_embed);

    assert_eq!(embed["title"], "Bob");
    assert_eq!(
        embed["description"],
        "Level 5 Fighter 3 / Wizard 2\nElf - Sage"
    );
    assert_eq!(field(&embed, "HP"), Some("▰▰▰▰▱▱▱▱▱▱ 20/43 (+5 temp)"));
    assert_eq!(field(&embed, "AC"), Some("13"));
    assert_eq!(field(&embed, "Initiative"), Some("+3"));
    assert_eq!(field(&embed, "Proficiency"), Some("+3"));
}

#[test]
fn overview_omits_temp_hp_when_there_is_none() {
    let mut actor = actor();
    actor["system"]["attributes"]["hp"]["temp"] = json!(0);

    let embed = serde_json::to_value(overview_embed(&actor)).unwrap();

    assert_eq!(field(&embed, "HP"), Some("▰▰▰▰▱▱▱▱▱▱ 20/43"));
}

#[test]
fn overview_uses_flat_armor_class_when_configured() {
    let mut actor = actor();
    actor["system"]["attributes"]["ac"] = json!({ "calc": "flat", "flat": 18 });

    let embed = serde_json::to_value(overview_embed(&actor)).unwrap();

    assert_eq!(field(&embed, "AC"), Some("18"));
}

#[test]
fn overview_survives_an_empty_actor() {
    let embed = serde_json::to_value(overview_embed(&json!({}))).unwrap();

    assert_eq!(embed["title"], "Unknown");
    assert_eq!(field(&embed, "AC"), Some("10"));
}

#[test]
fn abilities_show_scores_modifiers_and_saves() {
    let embed = embed(abilities_embed);

    assert_eq!(embed["title"], "Bob - Abilities");
    assert_eq!(embed["fields"].as_array().unwrap().len(), ABILITIES.len());
    assert_eq!(field(&embed, "Strength"), Some("8 (-1)\nSave -1"));
    assert_eq!(field(&embed, "Dexterity"), Some("16 (+3)\nSave +6 ●"));
    assert_eq!(field(&embed, "Constitution"), Some("14 (+2)\nSave +5 ●"));
    assert_eq!(field(&embed, "Charisma"), Some("9 (-1)\nSave -1"));
}

#[test]
fn skills_list_every_skill_with_bonuses() {
    let embed = embed(skills_embed);
    let description = embed["description"].as_str().unwrap();

    assert_eq!(description.lines().count(), SKILLS.len());
    assert!(description.contains("● `+6` Acrobatics (DEX)"));
    assert!(description.contains("◉ `+9` Stealth (DEX)"));
    assert!(description.contains("◐ `+2` Arcana (INT)"));
    assert!(description.contains("○ `+1` History (INT)"));
}

#[test]
fn features_are_grouped_by_origin() {
    let embed = embed(features_embed);

    assert_eq!(field(&embed, "Class Features"), Some("• Second Wind"));
    assert_eq!(field(&embed, "Species Traits"), Some("• Darkvision"));
    assert_eq!(field(&embed, "Feats"), Some("• Alert"));
}

#[test]
fn features_skip_empty_groups() {
    let embed = serde_json::to_value(features_embed(&json!({ "items": [] }))).unwrap();

    assert!(
        embed
            .get("fields")
            .is_none_or(|fields| fields.as_array().unwrap().is_empty())
    );
}

#[test]
fn spells_are_grouped_by_level() {
    let embed = embed(spells_embed);

    assert_eq!(field(&embed, "Cantrips"), Some("Fire Bolt"));
    assert_eq!(field(&embed, "Level 1"), Some("Shield, Magic Missile"));
    assert_eq!(field(&embed, "Level 2"), None);
    assert!(embed.get("description").is_none_or(Value::is_null));
}

#[test]
fn spells_without_any_say_so() {
    let embed = serde_json::to_value(spells_embed(&json!({ "name": "Bob" }))).unwrap();

    assert_eq!(embed["description"], "No spells");
}

#[test]
fn inventory_lists_coins_and_item_groups() {
    let embed = embed(inventory_embed);

    assert_eq!(embed["description"], "0 pp • 15 gp • 0 ep • 3 sp • 0 cp");
    assert_eq!(field(&embed, "Weapons"), Some("• Longsword x1"));
    assert_eq!(field(&embed, "Consumables"), Some("• Potion x3"));
    assert_eq!(field(&embed, "Loot"), Some("• Gem x1"));
    assert_eq!(field(&embed, "Tools"), None);
}

#[test]
fn long_item_lists_are_clipped() {
    let many: Vec<Value> = (0..200)
        .map(|i| json!({ "type": "loot", "name": format!("Trinket number {i}") }))
        .collect();

    let embed = serde_json::to_value(inventory_embed(&json!({ "items": many }))).unwrap();
    let loot = field(&embed, "Loot").unwrap();

    assert_eq!(loot.chars().count(), 1000);
    assert!(loot.ends_with("..."));
}

#[test]
fn grouped_fields_supports_any_key_type() {
    let embed = grouped_fields(
        CreateEmbed::new(),
        [
            (1, "Odd".to_string()),
            (2, "Even".to_string()),
            (3, "None".to_string()),
        ],
        "|",
        |n| match n {
            1 => vec!["a".to_string(), "b".to_string()],
            2 => vec!["c".to_string()],
            _ => Vec::new(),
        },
    );
    let embed = serde_json::to_value(embed).unwrap();

    assert_eq!(field(&embed, "Odd"), Some("a|b"));
    assert_eq!(field(&embed, "Even"), Some("c"));
    assert_eq!(field(&embed, "None"), None);
}

#[test]
fn every_page_builds_an_embed_for_an_empty_actor() {
    for (name, build) in PAGES {
        let embed = serde_json::to_value(build(&json!({}))).unwrap();

        assert!(embed["title"].is_string(), "{name} has no title");
    }
}

fn buttons(page: usize) -> Vec<Value> {
    let row = serde_json::to_value(nav_buttons(page)).unwrap();

    row["components"].as_array().unwrap().clone()
}

#[test]
fn first_page_disables_back() {
    let buttons = buttons(0);

    assert_eq!(buttons[0]["disabled"], true);
    assert_eq!(buttons[0]["custom_id"], "sheet:0");
    assert_eq!(buttons[1]["label"], "Overview");
    assert_eq!(buttons[2]["disabled"], false);
    assert_eq!(buttons[2]["custom_id"], "sheet:1");
}

#[test]
fn middle_pages_link_both_ways() {
    let buttons = buttons(2);

    assert_eq!(buttons[0]["custom_id"], "sheet:1");
    assert_eq!(buttons[0]["disabled"], false);
    assert_eq!(buttons[2]["custom_id"], "sheet:3");
    assert_eq!(buttons[2]["disabled"], false);
}

#[test]
fn last_page_disables_forward() {
    let last = PAGES.len() - 1;
    let buttons = buttons(last);

    assert_eq!(buttons[2]["disabled"], true);
    assert_eq!(buttons[2]["custom_id"], format!("sheet:{last}"));
    assert_eq!(buttons[1]["label"], "Inventory");
}

#[test]
fn nav_ids_always_parse_back_to_a_page() {
    for page in 0..PAGES.len() {
        for button in buttons(page) {
            let id = button["custom_id"].as_str().unwrap();

            assert!(id.starts_with(SHEET_PREFIX));
            assert!(parse_page(id) < PAGES.len());
        }
    }
}

#[test]
fn sheet_command_is_registered() {
    let command = serde_json::to_value(sheet_command()).unwrap();

    assert_eq!(command["name"], "sheet");
}

#[tokio::test]
async fn sheet_requires_a_binding() {
    let bot = crate::util::test_support::test_bot().await;

    let res = build_page(&bot, GuildId::new(1), UserId::new(2), 0).await;

    assert_eq!(
        res.err().as_deref(),
        Some("No character is linked to you, ask a DM to bind you")
    );
}
