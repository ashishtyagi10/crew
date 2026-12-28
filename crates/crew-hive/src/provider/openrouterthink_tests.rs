//! What each door tells OpenRouter about thinking, read off the wire: the
//! field is chosen per call site, so a test of `thinking` alone cannot see
//! the two doors swapped.
use std::sync::{Arc, Mutex};

use super::tests::read_request;
use super::OpenRouterProvider;
use crate::provider::{Chunk, ChunkFn, CompletionRequest, Provider};

/// A loopback server that answers its Nth connection with `replies[N]` and
/// keeps every request body. Its URL has `openrouter.ai` in the path, which
/// is all the endpoint checks look for.
fn openrouter(replies: Vec<String>) -> (String, Arc<Mutex<Vec<serde_json::Value>>>) {
    use tokio::io::AsyncWriteExt;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let listener = tokio::net::TcpListener::from_std(listener).unwrap();
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let log = bodies.clone();
    tokio::spawn(async move {
        for reply in replies {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let req = read_request(&mut sock).await;
            let text = String::from_utf8_lossy(&req);
            let json = text.split("\r\n\r\n").nth(1).unwrap_or("");
            log.lock()
                .unwrap()
                .push(serde_json::from_str(json).unwrap_or_default());
            let _ = sock.write_all(reply.as_bytes()).await;
            let _ = sock.shutdown().await;
        }
    });
    (format!("http://{addr}/openrouter.ai/chat"), bodies)
}

fn http(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nconnection: close\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    )
}

const ANSWER: &str = r#"{"choices":[{"message":{"content":"SHAPE: reply"}}],"usage":{"prompt_tokens":9,"completion_tokens":4}}"#;

fn router_call() -> CompletionRequest {
    CompletionRequest {
        model: "m".into(),
        prompt: "route this".into(),
        max_tokens: 128,
        ..Default::default()
    }
}

#[tokio::test]
async fn a_one_shot_is_told_not_to_think() {
    let (url, bodies) = openrouter(vec![http("200 OK", ANSWER)]);
    let p = OpenRouterProvider::new("k".into()).with_endpoint(url);
    let done = p.complete(router_call()).await.unwrap();
    assert_eq!(done.text, "SHAPE: reply");
    let sent = bodies.lock().unwrap()[0].clone();
    assert_eq!(sent["reasoning"], serde_json::json!({"enabled": false}));
    assert_eq!(sent["max_tokens"], 128);
}

#[tokio::test]
async fn a_streamed_turn_is_not_told_to_stop_thinking() {
    let (url, bodies) = openrouter(vec![http("200 OK", ANSWER)]);
    let p = OpenRouterProvider::new("k".into()).with_endpoint(url);
    let on_chunk: ChunkFn = Arc::new(|_: Chunk<'_>| {});
    p.complete_streaming(router_call(), on_chunk).await.unwrap();
    let sent = bodies.lock().unwrap()[0].clone();
    assert_eq!(sent["stream"], true);
    // Not `true`: that would fail under an exported `CREW_THINKING=0`.
    assert_ne!(sent["reasoning"]["enabled"], false, "{sent}");
}

/// A code review does not stream either, but it has 4096 tokens of room.
#[tokio::test]
async fn a_long_reply_that_does_not_stream_may_still_think() {
    let (url, bodies) = openrouter(vec![http("200 OK", ANSWER)]);
    let p = OpenRouterProvider::new("k".into()).with_endpoint(url);
    let review = CompletionRequest {
        max_tokens: 4096,
        ..router_call()
    };
    p.complete(review).await.unwrap();
    let sent = bodies.lock().unwrap()[0].clone();
    assert_ne!(sent["reasoning"]["enabled"], false, "{sent}");
}

/// GLM 5.3's own words (live, 2026-12-28): a model that only thinks refuses
/// the no, and the call is asked again without the field, not failed.
#[tokio::test]
async fn a_model_that_must_think_is_asked_again_without_the_field() {
    let refusal = r#"{"error":{"message":"Reasoning is mandatory for this endpoint and cannot be disabled.","code":400}}"#;
    let (url, bodies) = openrouter(vec![
        http("400 Bad Request", refusal),
        http("200 OK", ANSWER),
    ]);
    let p = OpenRouterProvider::new("k".into()).with_endpoint(url);
    assert_eq!(
        p.complete(router_call()).await.unwrap().text,
        "SHAPE: reply"
    );
    let sent = bodies.lock().unwrap().clone();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0]["reasoning"]["enabled"], false);
    assert!(sent[1].get("reasoning").is_none(), "{}", sent[1]);
}
