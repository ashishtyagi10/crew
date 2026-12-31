//! A rung of the Anthropic ladder cut at the token ceiling while it still thinks (`cutrung`).
use std::sync::atomic::Ordering;
use std::time::Duration;

use super::tests::GONE;
use super::*;
use crate::provider::anthropic::retry_tests::{delta, error_event, events, serve, whole};

const CUT: &str = r#"{"type":"message","content":[{"type":"thinking","thinking":"We need","signature":"s"}],"stop_reason":"max_tokens","usage":{"input_tokens":26,"output_tokens":128}}"#;
const OK: &str = r#"{"type":"message","content":[{"type":"text","text":"ok"}],"stop_reason":"end_turn","usage":{"input_tokens":26,"output_tokens":5}}"#;
const BAD: &str =
    r#"{"type":"error","error":{"type":"invalid_request_error","message":"prompt is too long"}}"#;
const THINKING: &str = "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"We need\"}}\n\n";
const CEILING: &str = "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"max_tokens\"},\"usage\":{\"output_tokens\":128}}\n\n";

/// Asks Opus down the built-in ladder of a host that replies in this order:
/// the reply, and how many requests it took.
async fn ask(
    replies: Vec<Vec<Vec<u8>>>,
    stream: bool,
) -> (Result<Completion, ProviderError>, usize) {
    let (base, asked) = serve(replies);
    let p = AnthropicProvider::new("k".into())
        .with_base_url(&base)
        .with_fallbacks(Vec::new());
    let req = CompletionRequest {
        model: "claude-opus-5-6".into(),
        prompt: "hi".into(),
        max_tokens: 128,
        ..Default::default()
    };
    let run = match stream {
        true => p.complete_streaming(req, Arc::new(|_| {})),
        false => p.complete(req),
    };
    let got = tokio::time::timeout(Duration::from_secs(20), run).await;
    (got.expect("must not hang"), asked.load(Ordering::SeqCst))
}

fn cut_stream() -> Vec<Vec<u8>> {
    events(&[THINKING.as_bytes(), CEILING.as_bytes()])
}

/// Cut after a line break: nothing anyone could read was typed.
fn blank_line() -> Vec<Vec<u8>> {
    events(&[delta("\\n").as_bytes(), CEILING.as_bytes()])
}

#[tokio::test]
async fn a_rung_that_only_thought_hands_on() {
    let plain = vec![whole("200 OK", "", CUT), whole("200 OK", "", OK)];
    let streamed = vec![cut_stream(), events(&[delta("ok").as_bytes()])];
    for (replies, stream) in [(plain, false), (streamed, true)] {
        let (got, asked) = ask(replies, stream).await;
        let c = got.expect("the next rung answers");
        assert_eq!((c.text.as_str(), asked), ("ok", 2), "stream {stream}");
        assert_eq!(c.model, "claude-sonnet-5-6");
        assert_eq!(
            c.fell_back,
            "claude-opus-5-6: cut off at the token limit before a word (128 tokens)"
        );
    }
}

/// Whatever the rungs below do, the cut reply is what comes back: a request
/// they refuse, a model that is gone, a stream that dies in its thinking.
#[tokio::test]
async fn a_failure_below_a_cut_rung_does_not_become_the_answer() {
    let bad = || whole("400 Bad Request", "", BAD);
    let gone = || whole("404 Not Found", "", GONE);
    let died = || events(&[THINKING.as_bytes(), error_event().as_bytes()]);
    for (replies, stream) in [
        (vec![whole("200 OK", "", CUT), bad()], false),
        (vec![whole("200 OK", "", CUT), gone(), gone()], false),
        (vec![cut_stream(), bad()], true),
        (vec![blank_line(), gone(), gone()], true),
        (vec![cut_stream(), died(), died(), died(), gone()], true),
    ] {
        let (got, _) = ask(replies, stream).await;
        let c = got.expect("the cut reply stands");
        assert!(c.truncated && c.text.trim().is_empty(), "{c:?}");
        assert_eq!(
            (c.model.as_str(), c.fell_back.as_str()),
            ("claude-opus-5-6", "")
        );
    }
}

/// Words on screen are never followed by another model's: the failure stands.
#[tokio::test]
async fn a_rung_that_typed_a_word_after_a_cut_one_still_fails() {
    let died = events(&[delta("par").as_bytes(), error_event().as_bytes()]);
    let (got, asked) = ask(vec![cut_stream(), died, whole("200 OK", "", OK)], true).await;
    assert!(got.is_err(), "{got:?}");
    assert_eq!(asked, 2);
}
