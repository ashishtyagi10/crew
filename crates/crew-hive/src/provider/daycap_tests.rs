//! The spent free day, on the body OpenRouter sent on 2026-12-30.
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::{draws_on, ends, spent};
use crate::provider::{api_message, CompletionRequest, OpenRouterProvider, Provider};
use crate::provider::{Completion, ProviderError};

/// As captured, with one of its `previous_errors` kept.
const DAY: &str = r#"{"error":{"message":"Rate limit exceeded: free-models-per-day. Add 10 credits to unlock 1000 free model requests per day: https://openrouter.ai/settings/credits?utm_source=api&utm_campaign=free_daily_limit","code":429,"metadata":{"headers":{"X-RateLimit-Limit":"50","X-RateLimit-Remaining":"0","X-RateLimit-Reset":"1798675200000"},"limit_source":"openrouter_free_tier_daily","provider_name":null,"previous_errors":[{"code":429,"message":"Rate limit exceeded: free-models-per-day."}]}}}"#;

/// One model busy, after another met the day's limit: this one passes.
const BUSY: &str = r#"{"error":{"message":"Provider returned error","code":429,"metadata":{"previous_errors":[{"code":429,"message":"Rate limit exceeded: free-models-per-day."}]}}}"#;

#[test]
fn only_the_errors_own_words_say_the_day_is_spent() {
    assert!(spent(DAY));
    // Either sign alone is enough: the sentence, or the source.
    assert!(spent(
        r#"{"error":{"message":"Rate limit exceeded: free-models-per-day. Add 10 credits"}}"#
    ));
    assert!(spent(
        r#"{"error":{"message":"No more today","metadata":{"limit_source":"openrouter_free_tier_daily"}}}"#
    ));
    assert!(!spent(BUSY));
    assert!(!spent(
        r#"{"error":{"message":"Rate limit exceeded: free-models-per-min.","code":429}}"#
    ));
    // A reply that talks about the limit is a reply.
    assert!(!spent(
        r#"{"choices":[{"message":{"content":"free-models-per-day is a daily limit"}}]}"#
    ));
    assert!(!spent("free-models-per-day"));
}

#[test]
fn the_reset_is_read_as_a_utc_clock() {
    assert_eq!(ends(DAY).as_deref(), Some("00:00 UTC"));
    let at = DAY.replace("\"1798675200000\"", "1798709820000");
    assert_eq!(ends(&at).as_deref(), Some("09:37 UTC"), "a bare number too");
    assert_eq!(ends(&DAY.replace("1798675200000", "soon")), None);
    assert_eq!(ends(BUSY), None);
}

#[test]
fn the_hint_says_when_and_never_wait_a_minute() {
    let said = api_message(DAY);
    assert!(
        said.ends_with(
            "today's free requests are spent until 00:00 UTC; /model picks another provider"
        ),
        "{said}"
    );
    let said = api_message(&DAY.replace("X-RateLimit-Reset", "X-Other"));
    assert!(
        said.ends_with("requests are spent; /model picks another provider"),
        "{said}"
    );
    assert!(api_message(BUSY).contains("wait a minute"));
}

#[test]
fn a_spent_day_does_not_pass_and_a_busy_model_does() {
    assert!(!ProviderError::Api(DAY.into()).is_transient());
    assert!(ProviderError::Api(BUSY.into()).is_transient());
}

#[test]
fn free_variants_and_the_free_router_share_the_day() {
    assert!(draws_on("google/gemma-4-31b-it:free"));
    assert!(draws_on("openrouter/free"));
    assert!(!draws_on("google/gemma-4-31b-it"));
    assert!(!draws_on("openrouter/auto"));
}

/// Answers `first` to a free model and a reply to a paid one, and keeps the
/// name of every model asked for.
fn host(first: &'static str) -> (std::net::SocketAddr, Arc<Mutex<Vec<String>>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = asked.clone();
    std::thread::spawn(move || {
        for sock in l.incoming() {
            let mut sock = sock.unwrap();
            let (mut got, mut buf) = (Vec::new(), [0u8; 4096]);
            let body: serde_json::Value = loop {
                let n = sock.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got);
                let sent = text.split_once("\r\n\r\n").map(|(_, b)| b);
                if let Some(v) = sent.and_then(|b| serde_json::from_str(b).ok()) {
                    break v;
                }
                if n == 0 {
                    return;
                }
            };
            let model = body["model"].as_str().unwrap().to_string();
            let (status, out) = match draws_on(&model) {
                true => ("429 Too Many Requests", first),
                false => (
                    "200 OK",
                    r#"{"choices":[{"message":{"content":"paid"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#,
                ),
            };
            log.lock().unwrap().push(model);
            let _ = write!(sock, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{out}", out.len());
        }
    });
    (addr, asked)
}

async fn ask(
    addr: std::net::SocketAddr,
    rest: &[&str],
    stream: bool,
) -> Result<Completion, ProviderError> {
    let p = OpenRouterProvider::new("k".into())
        .with_endpoint(format!("http://{addr}/v1/chat/completions"))
        .with_fallbacks(rest.iter().map(|m| m.to_string()).collect());
    let req = CompletionRequest {
        model: "a:free".into(),
        prompt: "hi".into(),
        max_tokens: 8,
        ..Default::default()
    };
    let run = match stream {
        true => p.complete_streaming(req, Arc::new(|_| {})),
        false => p.complete(req),
    };
    tokio::time::timeout(Duration::from_secs(20), run)
        .await
        .expect("must not hang")
}

/// What a chain that nobody answered reports, for the errors in this order.
fn reported(errors: &[&str]) -> ProviderError {
    let mut walk = crate::provider::fellback::Walk::default();
    for e in errors {
        walk.failed("m", ProviderError::Api(e.to_string()));
    }
    walk.exhausted().expect_err("no model answered")
}

#[test]
fn the_error_reported_is_the_one_that_says_what_helps() {
    const UNPAID: &str = r#"{"error":{"message":"Insufficient credits.","code":402}}"#;
    // A busy paid model may answer the next run, wherever it stood.
    for errors in [&[BUSY, DAY][..], &[DAY, BUSY], &[BUSY, DAY, UNPAID]] {
        assert!(reported(errors).is_transient(), "{errors:?}");
    }
    // One that will not answer leaves the day, and when it turns.
    for errors in [&[DAY, UNPAID][..], &[UNPAID, DAY], &[UNPAID, DAY, UNPAID]] {
        let said = reported(errors).to_string();
        assert!(said.contains("until 00:00 UTC"), "{errors:?}: {said}");
    }
    // With no spent day the last error stands, as ever.
    let said = reported(&[BUSY, UNPAID]).to_string();
    assert!(said.contains("Insufficient credits"), "{said}");
}

/// Four free models, one refusal: it was twelve requests and twelve seconds.
#[tokio::test]
async fn a_spent_day_is_asked_about_once() {
    for stream in [false, true] {
        let (addr, asked) = host(DAY);
        let e = ask(addr, &["b:free", "c:free", "openrouter/free"], stream)
            .await
            .expect_err("no free model answers");
        assert!(e.to_string().contains("until 00:00 UTC"), "{e}");
        assert_eq!(*asked.lock().unwrap(), ["a:free"], "stream {stream}");
    }
}

/// A paid model on the same key has no daily limit: it is still asked, and
/// the reply says which model it stands in for.
#[tokio::test]
async fn a_paid_model_later_in_the_chain_still_answers() {
    for stream in [false, true] {
        let (addr, asked) = host(DAY);
        let c = ask(addr, &["b:free", "paid"], stream).await;
        let c = c.expect("the paid model answers");
        assert_eq!(c.text, "paid", "stream {stream}");
        let why = &c.fell_back;
        assert!(why.starts_with("a:free: Rate limit"), "{why}");
        assert_eq!(*asked.lock().unwrap(), ["a:free", "paid"]);
    }
}

/// A busy minute is still waited out, on every free model of the chain.
#[tokio::test]
async fn a_busy_model_is_still_retried_and_walked_past() {
    let (addr, asked) =
        host(r#"{"error":{"message":"busy","code":429,"metadata":{"retry_after_seconds":0}}}"#);
    let _ = ask(addr, &["b:free"], false).await.expect_err("busy");
    let want = ["a:free", "a:free", "a:free", "b:free", "b:free", "b:free"];
    assert_eq!(*asked.lock().unwrap(), want);
}
