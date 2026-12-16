use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::{Mutex, OnceLock},
    thread,
};

use serde_json::{Value, json};

use crate::{
    api::pull_character_data::{
        ClientEntry, ClientsResponse, Data, FoundryPlayer, ability_modifier, find_online_client,
        formula_with_modifiers, get_actor, get_actor_details, get_json, list_users,
        resolve_client_id, roll, roll_body, skill_modifier,
    },
    constants::{API_KEY, URL},
};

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
                            "str": { "value": 15, "proficient": 1 },
                            "dex": { "value": 10, "proficient": 1 },
                            "con": { "value": 9, "proficient": 0 },
                            "int": { "value": 13, "proficient": 0 },
                            "wis": { "value": 10, "proficient": 0 },
                            "cha": { "value": 10, "proficient": 0 }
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
fn formula_with_modifiers_keeps_each_modifier_separate() {
    assert_eq!(
        formula_with_modifiers("1d20", Some(2), Some(3)),
        "1d20 +2 +3"
    );
    assert_eq!(
        formula_with_modifiers("1d20", Some(-1), Some(2)),
        "1d20 -1 +2"
    );
    assert_eq!(formula_with_modifiers("1d20", None, None), "1d20");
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

    let result = roll("w1", "2d6", None, None, "abcd", "1234", false).await.unwrap();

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

    roll("w1", "1d20", Some("con"), None, "modifier-test", "1234", false)
        .await
        .unwrap();

    let (_, _, _, body) = seen("POST", "/roll?clientId=c1&userId=modifier-test").unwrap();
    let body: Value = serde_json::from_str(&body).unwrap();

    assert_eq!(body["formula"], "1d20 -1");
}

#[tokio::test]
async fn roll_uses_foundry_ability_modifier() {
    relay().await;

    roll("w1", "1d20", Some("str"), None, "ability-test", "1234", false)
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

    roll("w1", "1d20", None, Some("ste"), "skill-test", "1234", false)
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
        false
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
        false
    )
    .await;

    assert!(result.is_err());
    assert!(seen("POST", "/roll?clientId=c1&userId=both-modifiers-test").is_none());
}

#[tokio::test]
async fn roll_errors_when_world_has_no_online_client() {
    relay().await;

    assert!(
        roll("missing", "2d6", None, None, "abcd", "1234", false)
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
