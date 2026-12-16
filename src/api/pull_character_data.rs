use std::{sync::LazyLock, time::Duration};

use log::{debug, warn};
use reqwest::Client;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
#[cfg(test)]
#[path = "pull_character_data_tests.rs"]
mod tests;

use crate::{
    commands::sheet,
    constants::{API_KEY, URL},
};

// One shared client so connections get reused between commands
static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap()
});

#[derive(Debug, Deserialize)]
pub struct ActorSummary {
    pub uuid: String,
    pub name: String,
}

/// The `{ "data": ... }` envelope most relay endpoints wrap their payload in
#[derive(Deserialize)]
struct Data<T> {
    data: T,
}

#[derive(Debug, Deserialize)]
pub struct PlayerCharacter {
    #[serde(rename = "_id")]
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct FoundryPlayer {
    pub id: String,
    pub name: String,
    pub character: Option<PlayerCharacter>,
}

#[derive(Debug, Deserialize)]
struct ClientEntry {
    #[serde(rename = "clientId")]
    client_id: String,
    #[serde(rename = "worldId")]
    world_id: String,
    #[serde(default, rename = "isOnline")]
    is_online: bool,
}

#[derive(Deserialize)]
struct ClientsResponse {
    #[serde(default)]
    clients: Vec<ClientEntry>,
}

// e.g. http://relay:3010 when the bot and relay share a compose network
fn base_url() -> String {
    URL.get().unwrap().to_string()
}

fn api_key() -> String {
    API_KEY.get().unwrap().to_string()
}

/// GET `path` on the relay and decode the JSON body as `T`
async fn get_json<T: DeserializeOwned>(
    path: &str,
    query: &[(&str, &str)],
) -> Result<T, reqwest::Error> {
    HTTP.get(format!("{}{}", base_url(), path))
        .header("x-api-key", api_key())
        .query(query)
        .send()
        .await?
        .error_for_status()?
        .json::<T>()
        .await
}

/// GET `path` and unwrap the `data` envelope
async fn get_data<T: DeserializeOwned>(
    path: &str,
    query: &[(&str, &str)],
) -> Result<T, reqwest::Error> {
    get_json::<Data<T>>(path, query).await.map(|res| res.data)
}

fn find_online_client(clients: Vec<ClientEntry>, world_id: &str) -> Option<String> {
    clients
        .into_iter()
        .find(|client| client.world_id == world_id && client.is_online)
        .map(|client| client.client_id)
}

pub async fn resolve_client_id(world_id: &str) -> Result<Option<String>, reqwest::Error> {
    let res = get_json::<ClientsResponse>("/clients", &[]).await?;

    Ok(find_online_client(res.clients, world_id))
}

/// List the users
/// Note: this returns every user's full actor, so the payload is large. Only call it when binding.
pub async fn list_users(client_id: &str) -> Result<Vec<FoundryPlayer>, reqwest::Error> {
    get_data("/users", &[("clientId", client_id)]).await
}

pub async fn get_actor(client_id: &str, uuid: &str) -> Result<Value, reqwest::Error> {
    get_data("/get", &[("clientId", client_id), ("uuid", uuid)]).await
}

async fn get_actor_details(
    client_id: &str,
    actor_uuid: &str,
    details: &str,
) -> Result<Value, reqwest::Error> {
    get_data(
        "/dnd5e/get-actor-details",
        &[
            ("clientId", client_id),
            ("actorUuid", actor_uuid),
            ("details", details),
        ],
    )
    .await
}

fn roll_body(formula: &str, actor_id: &str) -> Value {
    debug!("Formula: {formula}");
    json!({
        "formula": formula,
        "speaker": format!("Actor.{actor_id}"),
        "createChatMessage": true,
    })
}

/// Validates the input for abilities
fn validate_ability(ability: &str) -> Result<(), std::io::Error> {
    let abilities = sheet::ABILITIES.map(|(key, _)| key);

    if !abilities.contains(&ability) {
        return Err(std::io::Error::other(format!(
            "Unsupported ability: {ability}"
        )));
    }

    Ok(())
}

/// Calculates the ability modifier for the given actor and ability
fn ability_modifier(actor: &Value, ability: &str) -> Result<i64, std::io::Error> {
    validate_ability(ability)?;

    let score = actor
        .pointer(&format!("/system/abilities/{ability}/value"))
        .and_then(Value::as_i64)
        .ok_or_else(|| std::io::Error::other(format!("Missing {ability} ability score")))?;

    Ok((score - 10).div_euclid(2))
}

/// Validates the input for skills
fn validate_skill(skill: &str) -> Result<(), std::io::Error> {
    let skills = sheet::SKILLS.map(|(key, _)| key);

    if !skills.contains(&skill) {
        return Err(std::io::Error::other(format!("Unsupported skill: {skill}")));
    }

    Ok(())
}

/// Calculates the skill modifier for the given actor and skill
fn skill_modifier(actor: &Value, skill: &str) -> Result<i64, std::io::Error> {
    validate_skill(skill)?;

    if let Some(modifier) = actor
        .pointer(&format!("/system/skills/{skill}/total"))
        .and_then(Value::as_i64)
    {
        return Ok(modifier);
    }

    let has_skill_data = actor
        .pointer(&format!("/system/skills/{skill}/ability"))
        .and_then(Value::as_str)
        .is_some()
        && actor
            .pointer(&format!("/system/skills/{skill}/value"))
            .and_then(Value::as_f64)
            .is_some();

    if !has_skill_data {
        return Err(std::io::Error::other(format!(
            "Missing {skill} skill total, modifier, and source data"
        )));
    }

    let ability = actor
        .pointer(&format!("/system/skills/{skill}/ability"))
        .and_then(Value::as_str)
        .unwrap_or("int");
    let modifier = sheet::skill_modifier(actor, skill);
    debug!(
        "Derived {skill} modifier {modifier} from {ability} ability data: {:?}",
        actor.pointer(&format!("/system/abilities/{ability}"))
    );

    Ok(modifier)
}

fn formula_with_modifiers(
    formula: &str,
    modifier: Option<i64>,
    saving_bonus: Option<i64>,
) -> String {
    [modifier, saving_bonus]
        .into_iter()
        .flatten()
        .fold(formula.to_string(), |formula, modifier| {
            format!("{formula} {modifier:+}")
        })
}

pub async fn roll(
    world_id: &str,
    formula: &str,
    ability: Option<&str>,
    skill: Option<&str>,
    foundry_id: &str,
    actor_id: &str,
    is_saving: bool,
) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
    let client_id = match resolve_client_id(world_id).await {
        Ok(Some(v)) => v,
        Ok(None) => {
            return Err(std::io::Error::other("Failed to derive client_id").into());
        }
        Err(e) => return Err(e.into()),
    };

    let (modifier, saving_bonus) = match (ability, skill) {
        (Some(ability), None) => {
            validate_ability(ability)?;
            let actor_uuid = format!("Actor.{actor_id}");
            let modifier = match get_actor_details(&client_id, &actor_uuid, "[\"abilities\"]").await
            {
                Ok(details) => {
                    let modifier = details
                        .pointer(&format!("/abilities/{ability}/mod"))
                        .and_then(Value::as_i64);
                    if modifier.is_none() {
                        warn!(
                            "Foundry ability modifier unavailable for {ability} on {actor_uuid}; falling back to the ability score"
                        );
                    }
                    modifier
                }
                Err(error) => {
                    warn!(
                        "Failed to fetch Foundry ability modifier for {ability} on {actor_uuid}: {error}; falling back to the ability score"
                    );
                    None
                }
            };

            let actor = get_actor(&client_id, &actor_uuid).await?;

            let saving_bonus = if is_saving {
                Some(proficiency_bonus(total_level(&actor)))
            } else {
                None
            };

            match modifier {
                Some(modifier) => (Some(modifier), saving_bonus),
                None => (Some(ability_modifier(&actor, ability)?), saving_bonus),
            }
        }
        (None, Some(skill)) => {
            validate_skill(skill)?;
            let actor_uuid = format!("Actor.{actor_id}");
            let total = match get_actor_details(&client_id, &actor_uuid, "[\"skills\"]").await {
                Ok(details) => {
                    let total = details
                        .pointer(&format!("/skills/{skill}/total"))
                        .and_then(Value::as_i64);
                    if total.is_none() {
                        warn!(
                            "Foundry skill total unavailable for {skill} on {actor_uuid}; falling back to actor skill data"
                        );
                    }
                    total
                }
                Err(error) => {
                    warn!(
                        "Failed to fetch Foundry skill total for {skill} on {actor_uuid}: {error}; falling back to actor skill data"
                    );
                    None
                }
            };

            match total {
                Some(total) => (Some(total), None),
                None => {
                    let actor = get_actor(&client_id, &actor_uuid).await?;
                    (Some(skill_modifier(&actor, skill)?), None)
                }
            }
        }
        (None, None) => (None, None),
        (Some(_), Some(_)) => {
            return Err(std::io::Error::other("Choose either an ability or a skill").into());
        }
    };
    let formula = formula_with_modifiers(formula, modifier, saving_bonus);

    let response = HTTP
        .post(format!("{}/roll", base_url()))
        .header("x-api-key", api_key())
        .query(&[("clientId", client_id.as_str())])
        .query(&[("userId", foundry_id)])
        .json(&roll_body(&formula, actor_id))
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;

    Ok(response)
}

/// Get the total level by summing all class levels
fn total_level(actor: &Value) -> i64 {
    actor["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["type"].as_str() == Some("class"))
        .filter_map(|item| item.pointer("/system/levels").and_then(Value::as_i64))
        .sum()
}

fn proficiency_bonus(level: i64) -> i64 {
    2 + ((level - 1).max(0) / 4)
}
