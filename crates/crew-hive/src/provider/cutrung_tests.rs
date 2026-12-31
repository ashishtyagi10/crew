//! A model cut at the token ceiling before a word, over a socket: the chain asks the next one.
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::super::openrouter::OpenRouterProvider;
use super::super::{Completion, CompletionRequest, Provider, ProviderError, ToolDef};

/// The reply as captured live (Flint on OpenRouter, 2026-12-31): 128 tokens, all of them thought.
const CUT: &str = r#"{"choices":[{"finish_reason":"length","message":{"role":"assistant","content":null,"reasoning":"We need"}}],"usage":{"prompt_tokens":26,"completion_tokens":128}}"#;
const EMPTY: &str = r#"{"choices":[{"finish_reason":"stop","message":{"content":""}}],"usage":{"prompt_tokens":26,"completion_tokens":0}}"#;
const GOOD: &str = r#"{"choices":[{"finish_reason":"stop","message":{"content":"SHAPE: reply"}}],"usage":{"prompt_tokens":26,"completion_tokens":5}}"#;
const CUT_SSE: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"\",\"reasoning\":\"We need\"},\"finish_reason\":null}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"\"},\"finish_reason\":\"length\"}],\"usage\":{\"prompt_tokens\":26,\"completion_tokens\":128}}\n\ndata: [DONE]\n\n";
const GOOD_SSE: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"SHAPE: reply\"},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":26,\"completion_tokens\":5}}\n\ndata: [DONE]\n\n";
const GONE: &str = r#"{"error":{"message":"No endpoints found for this model.","code":404}}"#;
const UNPAID: &str =
    r#"{"error":{"message":"You exceeded your current quota.","code":"insufficient_quota"}}"#;

type Asked = Arc<Mutex<Vec<String>>>;

/// Answers each model by its name, and keeps every name asked, `+s` when the ask streamed.
fn host() -> (std::net::SocketAddr, Asked) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let asked = Asked::default();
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
            let stream = body["stream"] == true;
            let (status, out) = match (model.trim_end_matches(char::is_numeric), stream) {
                ("cut", false) => ("200 OK", CUT),
                ("cut", true) => ("200 OK", CUT_SSE),
                ("empty", _) => ("200 OK", EMPTY),
                ("gone", _) => ("404 Not Found", GONE),
                ("unpaid", _) => ("402 Payment Required", UNPAID),
                (_, false) => ("200 OK", GOOD),
                (_, true) => ("200 OK", GOOD_SSE),
            };
            let kind = if stream {
                "text/event-stream"
            } else {
                "application/json"
            };
            let tag = if stream { "+s" } else { "" };
            log.lock().unwrap().push(format!("{model}{tag}"));
            let _ = write!(sock, "HTTP/1.1 {status}\r\ncontent-type: {kind}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{out}", out.len());
        }
    });
    (addr, asked)
}

/// Asks `chain` in order, streamed or not, with a tool on offer or not.
async fn ask(
    chain: &[&str],
    stream: bool,
    tools: bool,
) -> (Result<Completion, ProviderError>, Vec<String>) {
    ask_at("v1", chain, stream, tools).await
}

/// [`ask`], of the endpoint at `path`: a name in it is how a host's own fields are picked.
async fn ask_at(
    path: &str,
    chain: &[&str],
    stream: bool,
    tools: bool,
) -> (Result<Completion, ProviderError>, Vec<String>) {
    let (addr, asked) = host();
    let p = OpenRouterProvider::new("k".into())
        .with_endpoint(format!("http://{addr}/{path}/chat/completions"))
        .with_fallbacks(chain[1..].iter().map(|m| m.to_string()).collect());
    let tool = ToolDef {
        name: "sys_run".into(),
        description: "run".into(),
        input_schema: serde_json::json!({"type": "object"}),
    };
    let req = CompletionRequest {
        model: chain[0].into(),
        prompt: "hi".into(),
        max_tokens: 128,
        tools: tools.then_some(tool).into_iter().collect(),
        ..Default::default()
    };
    let run = match stream {
        true => p.complete_streaming(req, Arc::new(|_| {})),
        false => p.complete(req),
    };
    let got = tokio::time::timeout(Duration::from_secs(20), run).await;
    let asked = asked.lock().unwrap().clone();
    (got.expect("must not hang"), asked)
}

#[tokio::test]
async fn a_model_cut_before_a_word_hands_on_and_says_so() {
    for (stream, tools) in [(false, false), (true, false), (true, true)] {
        let (got, asked) = ask(&["cut", "good"], stream, tools).await;
        let c = got.expect("the second model answers");
        assert_eq!(c.text, "SHAPE: reply", "stream {stream} tools {tools}");
        assert_eq!(c.model, "good");
        assert_eq!(
            c.fell_back,
            "cut: cut off at the token limit before a word (128 tokens)"
        );
        // Both were billed.
        assert_eq!((c.input_tokens, c.output_tokens), (52, 133));
        let tag = if stream { "+s" } else { "" };
        assert_eq!(asked, [format!("cut{tag}"), format!("good{tag}")]);
    }
}

/// With nobody to hand on to, the reply is what it always was: cut, empty, and not an error.
#[tokio::test]
async fn the_only_models_cut_reply_comes_back_as_it_was() {
    for (stream, tools) in [(false, false), (true, false), (true, true)] {
        let (got, asked) = ask(&["cut"], stream, tools).await;
        let c = got.expect("a cut reply is a reply");
        assert!(c.truncated && c.text.is_empty(), "{c:?}");
        assert_eq!((c.model.as_str(), c.fell_back.as_str()), ("cut", ""));
        assert_eq!((c.input_tokens, c.output_tokens), (26, 128));
        assert_eq!(asked.len(), 1, "the same ceiling cuts it again");
    }
}

/// What came after a cut reply never makes it a failure, whatever that was.
#[tokio::test]
async fn a_cut_reply_outranks_the_failures_round_it() {
    for (chain, before) in [
        (&["cut", "gone"][..], ""),
        (&["gone", "cut"], "gone: No endpoints found for this model."),
        (&["cut", "unpaid", "good"], ""),
    ] {
        for stream in [false, true] {
            let (got, _) = ask(chain, stream, false).await;
            let c = got.unwrap_or_else(|e| panic!("{chain:?}: {e}"));
            assert!(c.truncated, "{chain:?}");
            assert_eq!((c.model.as_str(), c.fell_back.as_str()), ("cut", before));
        }
    }
}

/// A model with nothing to say below a cut one is no answer either: handed
/// back, it was asked for again, and the cut model with it.
#[tokio::test]
async fn an_empty_reply_below_a_cut_one_hands_on_too() {
    let (got, _) = ask(&["cut", "empty", "good"], false, false).await;
    let c = got.unwrap();
    assert_eq!(c.text, "SHAPE: reply");
    assert!(c.fell_back.ends_with("; empty: an empty reply"), "{c:?}");
    let (got, _) = ask(&["cut", "empty"], false, false).await;
    assert!(got.unwrap().truncated, "the cut reply stands");
    // Alone it is still the caller's to ask for again.
    let (got, asked) = ask(&["empty", "good"], false, false).await;
    assert_eq!((got.unwrap().text.as_str(), asked.len()), ("", 1));
}

/// Every model cut: the first one's reply, with what all of them used.
#[tokio::test]
async fn a_chain_cut_all_the_way_down_is_the_first_reply() {
    let (got, asked) = ask(&["cut", "cut2", "cut3"], false, false).await;
    let c = got.unwrap();
    assert_eq!((c.model.as_str(), c.fell_back.as_str()), ("cut", ""));
    assert_eq!((c.input_tokens, c.output_tokens), (78, 384));
    assert_eq!(asked, ["cut", "cut2", "cut3"]);
}

/// On DashScope the unstreamed ask turns the thinking off, so the cut model is
/// still asked that way before the chain moves on.
#[tokio::test]
async fn a_cut_model_is_asked_again_where_that_stops_its_thinking() {
    let (got, asked) = ask_at("dashscope", &["cut", "good"], true, true).await;
    assert_eq!(got.unwrap().text, "SHAPE: reply");
    assert_eq!(asked, ["cut+s", "cut", "good+s"]);
}
