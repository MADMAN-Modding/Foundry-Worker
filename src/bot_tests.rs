use super::*;
use crate::util::test_support::memory_db;

#[test]
fn connection_change_only_fires_on_transitions() {
    assert_eq!(
        connection_change(false, true),
        Some(ConnectionChange::Reconnected)
    );
    assert_eq!(
        connection_change(true, false),
        Some(ConnectionChange::Disconnected)
    );
    assert_eq!(connection_change(true, true), None);
    assert_eq!(connection_change(false, false), None);
}

#[test]
fn changes_have_distinct_titles_and_colors() {
    let up = ConnectionChange::Reconnected;
    let down = ConnectionChange::Disconnected;

    assert_eq!(up.title(), "FoundryVTT has Reconnected");
    assert_eq!(down.title(), "FoundryVTT has Disconnected");
    assert_eq!(up.color(), Color::DARK_GREEN);
    assert_eq!(down.color(), Color::RED);
}

#[tokio::test]
async fn connection_state_starts_disconnected_and_tracks_updates() {
    let bot = Bot::new(memory_db().await, Arc::new(Http::new("token")));

    assert!(!bot.get_prev_con_state().await);

    // With no config stored there's nowhere to announce, so the state is left alone
    bot.send_disconnect(true).await;
    assert!(!bot.get_prev_con_state().await);
}

#[tokio::test]
async fn clones_share_the_database_and_connection_state() {
    let bot = Bot::new(memory_db().await, Arc::new(Http::new("token")));
    let clone = bot.clone();

    *bot.previous_con_state.lock().await = true;

    assert!(clone.get_prev_con_state().await);
}
