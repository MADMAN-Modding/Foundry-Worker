use std::{sync::LazyLock, time::Duration};

use log::{debug, warn};
use reqwest::Client;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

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

fn validate_ability(ability: &str) -> Result<(), std::io::Error> {
    let abilities = sheet::ABILITIES.map(|(key, _)| key);

    if !abilities.contains(&ability) {
        return Err(std::io::Error::other(format!(
            "Unsupported ability: {ability}"
        )));
    }

    Ok(())
}

fn ability_modifier(actor: &Value, ability: &str) -> Result<i64, std::io::Error> {
    validate_ability(ability)?;

    let score = actor
        .pointer(&format!("/system/abilities/{ability}/value"))
        .and_then(Value::as_i64)
        .ok_or_else(|| std::io::Error::other(format!("Missing {ability} ability score")))?;

    Ok((score - 10).div_euclid(2))
}

fn validate_skill(skill: &str) -> Result<(), std::io::Error> {
    let skills = sheet::SKILLS.map(|(key, _)| key);

    if !skills.contains(&skill) {
        return Err(std::io::Error::other(format!("Unsupported skill: {skill}")));
    }

    Ok(())
}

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

fn formula_with_modifier(formula: &str, modifier: i64) -> String {
    format!("{formula} {modifier:+}")
}

pub async fn roll(
    world_id: &str,
    formula: &str,
    ability: Option<&str>,
    skill: Option<&str>,
    foundry_id: &str,
    actor_id: &str,
) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
    let client_id = match resolve_client_id(world_id).await {
        Ok(Some(v)) => v,
        Ok(None) => {
            return Err(std::io::Error::other("Failed to derive client_id").into());
        }
        Err(e) => return Err(e.into()),
    };

    let modifier = match (ability, skill) {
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

            match modifier {
                Some(modifier) => Some(modifier),
                None => {
                    let actor = get_actor(&client_id, &actor_uuid).await?;
                    Some(ability_modifier(&actor, ability)?)
                }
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
                Some(total) => Some(total),
                None => {
                    let actor = get_actor(&client_id, &actor_uuid).await?;
                    Some(skill_modifier(&actor, skill)?)
                }
            }
        }
        (None, None) => None,
        (Some(_), Some(_)) => {
            return Err(std::io::Error::other("Choose either an ability or a skill").into());
        }
    };
    let formula = modifier.map_or_else(
        || formula.to_string(),
        |modifier| formula_with_modifier(formula, modifier),
    );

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

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        sync::{Mutex, OnceLock},
        thread,
    };

    use super::*;

    const KEY: &str = "secret-key";

    // Every request the mock relay has seen: (method, path with query, lowercase headers, body)
    type Seen = (String, String, String, String);

    static REQUESTS: Mutex<Vec<Seen>> = Mutex::new(Vec::new());
    static SERVER: OnceLock<String> = OnceLock::new();

    fn respond(method: &str, target: &str) -> (u16, String) {
        let path = target.split('?').next().unwrap();

        match (method, path) {
            ("GET", "/clients") => (
                200,
                json!({ "clients": [
                    { "clientId": "offline", "worldId": "w1", "isOnline": false },
                    { "clientId": "c1", "worldId": "w1", "isOnline": true },
                    { "clientId": "c2", "worldId": "w2" },
                ]})
                .to_string(),
            ),
            ("GET", "/users") => (
                200,
                json!({ "data": [
                    { "id": "u1", "name": "Alice", "character": { "_id": "a1", "name": "Bob" } },
                    { "id": "u2", "name": "Bob", "character": null },
                ]})
                .to_string(),
            ),
            ("GET", "/get") => (
                200,
                json!({
                    "data": {
                        "name": "Bob",
                        "system": {
                            "abilities": {
                                "str": { "value": 15 },
                                "dex": { "value": 10 },
                                "con": { "value": 9 },
                                "int": { "value": 13 },
                                "wis": { "value": 10 },
                                "cha": { "value": 10 }
                            },
                            "skills": {
                                "ste": { "total": 5 },
                                "arc": { "mod": 2, "ability": "int", "value": 1.0 }
                            }
                        },
                        "items": [
                            { "type": "class", "system": { "levels": 1 } }
                        ]
                    }
                })
                .to_string(),
            ),
            ("GET", "/dnd5e/get-actor-details") => (
                200,
                json!({
                    "data": {
                        "uuid": "Actor.1234",
                        "skills": {
                            "ste": { "total": 6 },
                            "arc": {}
                        },
                        "abilities": {
                            "str": { "mod": 4 }
                        }
                    }
                })
                .to_string(),
            ),
            ("POST", "/roll") => (200, json!({ "total": 14 }).to_string()),
            ("GET", "/garbage") => (200, "not json".to_string()),
            _ => (500, "{}".to_string()),
        }
    }

    fn handle(mut stream: std::net::TcpStream) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut request_line = String::new();
        reader.read_line(&mut request_line).unwrap();

        let mut headers = String::new();
        let mut length = 0;

        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();

            if line.trim().is_empty() {
                break;
            }

            if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }

            headers.push_str(&line.to_lowercase());
        }

        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();

        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap().to_string();
        let target = parts.next().unwrap().to_string();

        let authorized = headers.contains(&format!("x-api-key: {}", KEY));
        let (status, payload) = if authorized {
            respond(&method, &target)
        } else {
            (401, "{}".to_string())
        };

        REQUESTS
            .lock()
            .unwrap()
            .push((method, target, headers, String::from_utf8(body).unwrap()));

        let response = format!(
            "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{payload}",
            payload.len()
        );
        stream.write_all(response.as_bytes()).unwrap();
    }

    /// Starts (once) a mock relay on its own thread and points the globals at it
    async fn relay() {
        let address = SERVER.get_or_init(|| {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}", listener.local_addr().unwrap());

            thread::spawn(move || {
                for stream in listener.incoming() {
                    thread::spawn(move || handle(stream.unwrap()));
                }
            });

            address
        });

        URL.get_or_init(|| async { address.clone() }).await;
        API_KEY.get_or_init(|| async { KEY.to_string() }).await;
    }

    fn seen(method: &str, target: &str) -> Option<Seen> {
        REQUESTS
            .lock()
            .unwrap()
            .iter()
            .find(|(m, t, _, _)| m == method && t == target)
            .cloned()
    }

    fn clients(value: Value) -> Vec<ClientEntry> {
        serde_json::from_value::<ClientsResponse>(json!({ "clients": value }))
            .unwrap()
            .clients
    }

    #[test]
    fn online_client_matches_world_and_status() {
        let list = clients(json!([
            { "clientId": "a", "worldId": "w1", "isOnline": false },
            { "clientId": "b", "worldId": "w1", "isOnline": true },
            { "clientId": "c", "worldId": "w2", "isOnline": true },
        ]));

        assert_eq!(find_online_client(list, "w1").as_deref(), Some("b"));
    }

    #[test]
    fn offline_or_unknown_worlds_resolve_to_none() {
        let list = || {
            clients(json!([
                { "clientId": "a", "worldId": "w1", "isOnline": false },
                { "clientId": "b", "worldId": "w2" },
            ]))
        };

        assert!(find_online_client(list(), "w1").is_none());
        assert!(find_online_client(list(), "w2").is_none());
        assert!(find_online_client(list(), "nope").is_none());
        assert!(find_online_client(Vec::new(), "w1").is_none());
    }

    #[test]
    fn clients_response_defaults_to_no_clients() {
        let response: ClientsResponse = serde_json::from_value(json!({})).unwrap();

        assert!(response.clients.is_empty());
    }

    #[test]
    fn players_deserialize_with_and_without_characters() {
        let players: Vec<FoundryPlayer> = serde_json::from_value(json!([
            { "id": "1", "name": "A", "character": { "_id": "c", "name": "Char" } },
            { "id": "2", "name": "B" },
            { "id": "3", "name": "C", "character": null },
        ]))
        .unwrap();

        assert_eq!(players[0].character.as_ref().unwrap().id, "c");
        assert!(players[1].character.is_none());
        assert!(players[2].character.is_none());
    }

    #[test]
    fn data_envelope_unwraps_any_payload() {
        let numbers: Data<Vec<u8>> = serde_json::from_value(json!({ "data": [1, 2] })).unwrap();
        let text: Data<String> = serde_json::from_value(json!({ "data": "x" })).unwrap();

        assert_eq!(numbers.data, vec![1, 2]);
        assert_eq!(text.data, "x");
    }

    #[test]
    fn roll_body_has_the_relay_shape() {
        assert_eq!(
            roll_body("1d20+5", "1234"),
            json!({
                "formula": "1d20+5",
                "speaker": "Actor.1234",
                "createChatMessage": true,
            })
        );
    }

    #[test]
    fn ability_modifier_uses_the_actor_score_and_rounds_down() {
        let actor = json!({
            "system": {
                "abilities": {
                    "con": { "value": 9 },
                    "str": { "value": 15 }
                }
            }
        });

        assert_eq!(ability_modifier(&actor, "con").unwrap(), -1);
        assert_eq!(ability_modifier(&actor, "str").unwrap(), 2);
    }

    #[test]
    fn ability_modifier_rejects_unknown_or_missing_scores() {
        let actor = json!({ "system": { "abilities": {} } });

        assert!(ability_modifier(&actor, "luck").is_err());
        assert!(ability_modifier(&actor, "con").is_err());
    }

    #[test]
    fn skill_modifier_uses_foundry_total() {
        let actor = json!({
            "system": {
                "skills": {
                    "ste": { "total": 5 }
                }
            }
        });

        assert_eq!(skill_modifier(&actor, "ste").unwrap(), 5);
    }

    #[test]
    fn skill_modifier_uses_source_data_instead_of_skill_mod() {
        let actor = json!({
            "system": {
                "abilities": {
                    "int": { "value": 13 }
                },
                "skills": {
                    "ste": { "mod": 2, "ability": "int", "value": 1 }
                }
            },
            "items": [
                { "type": "class", "system": { "levels": 1 } }
            ]
        });

        assert_eq!(skill_modifier(&actor, "ste").unwrap(), 3);
    }

    #[test]
    fn skill_modifier_uses_actor_skill_data_when_foundry_total_is_unavailable() {
        let actor = json!({
            "system": {
                "abilities": {
                    "int": { "value": 12 }
                },
                "skills": {
                    "arc": { "ability": "int", "value": 0.5 }
                }
            },
            "items": [
                { "type": "class", "system": { "levels": 5 } }
            ]
        });

        assert_eq!(skill_modifier(&actor, "arc").unwrap(), 2);
    }

    #[test]
    fn skill_modifier_rejects_unknown_or_missing_values() {
        let actor = json!({ "system": { "skills": {} } });

        assert!(skill_modifier(&actor, "luck").is_err());
        assert!(skill_modifier(&actor, "ste").is_err());
    }

    #[test]
    fn formula_with_modifier_formats_positive_and_negative_values() {
        assert_eq!(formula_with_modifier("1d20", 2), "1d20 +2");
        assert_eq!(formula_with_modifier("1d20", -1), "1d20 -1");
    }

    #[tokio::test]
    async fn resolve_client_id_finds_the_online_client() {
        relay().await;

        assert_eq!(
            resolve_client_id("w1").await.unwrap().as_deref(),
            Some("c1")
        );
        assert_eq!(resolve_client_id("w2").await.unwrap(), None);
        assert_eq!(resolve_client_id("missing").await.unwrap(), None);
    }

    #[tokio::test]
    async fn requests_carry_the_api_key() {
        relay().await;

        resolve_client_id("w1").await.unwrap();

        let (_, _, headers, _) = seen("GET", "/clients").unwrap();

        assert!(headers.contains("x-api-key: secret-key"));
    }

    #[tokio::test]
    async fn list_users_unwraps_the_data_envelope() {
        relay().await;

        let players = list_users("client-1").await.unwrap();

        assert_eq!(players.len(), 2);
        assert_eq!(players[0].name, "Alice");
        assert!(seen("GET", "/users?clientId=client-1").is_some());
    }

    #[tokio::test]
    async fn get_actor_sends_both_query_params() {
        relay().await;

        let actor = get_actor("client-2", "Actor.xyz").await.unwrap();

        assert_eq!(actor["name"], "Bob");
        assert!(seen("GET", "/get?clientId=client-2&uuid=Actor.xyz").is_some());
    }

    #[tokio::test]
    async fn get_actor_details_requests_selected_values() {
        relay().await;

        let details = get_actor_details("client-2", "Actor.xyz", "[\"skills\"]")
            .await
            .unwrap();

        assert_eq!(details["skills"]["ste"]["total"], 6);
        assert!(seen(
            "GET",
            "/dnd5e/get-actor-details?clientId=client-2&actorUuid=Actor.xyz&details=%5B%22skills%22%5D"
        )
        .is_some());
    }

    #[tokio::test]
    async fn roll_posts_the_formula_as_json() {
        relay().await;

        let result = roll("w1", "2d6", None, None, "abcd", "1234").await.unwrap();

        assert_eq!(result["total"], 14);

        let (_, _, _, body) = seen("POST", "/roll?clientId=c1&userId=abcd").unwrap();

        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap(),
            roll_body("2d6", "1234")
        );
    }

    #[tokio::test]
    async fn roll_falls_back_to_actor_score_when_foundry_modifier_is_unavailable() {
        relay().await;

        roll("w1", "1d20", Some("con"), None, "modifier-test", "1234")
            .await
            .unwrap();

        let (_, _, _, body) = seen("POST", "/roll?clientId=c1&userId=modifier-test").unwrap();
        let body: Value = serde_json::from_str(&body).unwrap();

        assert_eq!(body["formula"], "1d20 -1");
    }

    #[tokio::test]
    async fn roll_uses_foundry_ability_modifier() {
        relay().await;

        roll("w1", "1d20", Some("str"), None, "ability-test", "1234")
            .await
            .unwrap();

        let (_, _, _, body) = seen("POST", "/roll?clientId=c1&userId=ability-test").unwrap();
        let body: Value = serde_json::from_str(&body).unwrap();

        assert_eq!(body["formula"], "1d20 +4");
        assert!(seen(
            "GET",
            "/dnd5e/get-actor-details?clientId=c1&actorUuid=Actor.1234&details=%5B%22abilities%22%5D"
        )
        .is_some());
    }

    #[tokio::test]
    async fn roll_adds_foundry_skill_total() {
        relay().await;

        roll("w1", "1d20", None, Some("ste"), "skill-test", "1234")
            .await
            .unwrap();

        let (_, _, _, body) = seen("POST", "/roll?clientId=c1&userId=skill-test").unwrap();
        let body: Value = serde_json::from_str(&body).unwrap();

        assert_eq!(body["formula"], "1d20 +6");
        assert!(
            seen(
                "GET",
                "/dnd5e/get-actor-details?clientId=c1&actorUuid=Actor.1234&details=%5B%22skills%22%5D"
            )
            .is_some()
        );
    }

    #[tokio::test]
    async fn roll_uses_actor_skill_data_when_foundry_total_is_unavailable() {
        relay().await;

        roll(
            "w1",
            "1d20",
            None,
            Some("arc"),
            "derived-skill-test",
            "1234",
        )
        .await
        .unwrap();

        let (_, _, _, body) = seen("POST", "/roll?clientId=c1&userId=derived-skill-test").unwrap();
        let body: Value = serde_json::from_str(&body).unwrap();

        assert_eq!(body["formula"], "1d20 +3");
    }

    #[tokio::test]
    async fn roll_rejects_both_ability_and_skill() {
        relay().await;

        let result = roll(
            "w1",
            "1d20",
            Some("con"),
            Some("ste"),
            "both-modifiers-test",
            "1234",
        )
        .await;

        assert!(result.is_err());
        assert!(seen("POST", "/roll?clientId=c1&userId=both-modifiers-test").is_none());
    }

    #[tokio::test]
    async fn roll_errors_when_world_has_no_online_client() {
        relay().await;

        assert!(
            roll("missing", "2d6", None, None, "abcd", "1234")
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn http_errors_surface_as_errors() {
        relay().await;

        let res = get_json::<Value>("/unknown", &[]).await;

        assert!(res.unwrap_err().is_status());
    }

    #[tokio::test]
    async fn invalid_json_is_a_decode_error() {
        relay().await;

        let res = get_json::<Value>("/garbage", &[]).await;

        assert!(res.unwrap_err().is_decode());
    }
}
