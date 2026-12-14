use super::*;

#[derive(Debug)]
struct Boom;

impl fmt::Display for Boom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "boom")
    }
}

impl Error for Boom {}

#[test]
fn ok_results_log_the_plain_message_at_info() {
    let result: Result<(), Boom> = Ok(());

    assert_eq!(
        result_message(&result, "Load Config"),
        (Level::Info, "Load Config".to_string())
    );
}

#[test]
fn errors_log_the_message_and_cause_at_warn() {
    let result: Result<(), Boom> = Err(Boom);

    assert_eq!(
        result_message(&result, "Load Config"),
        (Level::Warn, "Failed to Load Config: boom".to_string())
    );
}

#[test]
fn logging_helpers_do_not_panic() {
    log_result(&Ok::<(), Boom>(()), "ok");
    log_result(&Err::<(), Boom>(Boom), "err");
    log_option(&Some(1), "some");
    log_option(&None::<i32>, "none");
}
