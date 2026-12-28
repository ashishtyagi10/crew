//! End-to-end smoke tests of the relay through the real `crew-broker-plugin`
//! binary, addressing a specialist seeded into the isolated project store
//! (see `common::seed_specialists` — smith is the only inbuilt agent) and backed by
//! the `CREW_BROKER_MOCK_REPLY` fixed-reply mock (no network). The multi-hop
//! relay logic itself — A→B, B→A, the 3-way relay, the loop guard — is covered
//! exhaustively by the engine unit tests (`broker::engine::tests`); here we
//! prove the real binary streams the protocol end to end and surfaces the
//! cost summary.
mod common;
use common::{has_leg, messages, run_broker, seed_specialists, unique_dir, PluginEvent};

// `@`-addressed so it routes to the relay (a plain, unaddressed message is now
// the default swarm; the relay owns explicit `@agent` addressing). `planner`
// must be seeded into the test's store first — see `seed_specialists`.
const SEND: &str = r#"{"type":"send","channel":"crew","text":"@planner do it"}"#;

#[test]
fn relay_runs_through_the_binary_and_finishes() {
    let dir = unique_dir("relay-done");
    seed_specialists(&dir, &["planner"]);
    let mock = ("CREW_BROKER_MOCK_REPLY", "did the work\n@done");
    let ev = run_broker(&dir, &[mock], &[SEND]);
    let msgs = messages(&ev);
    // The addressed agent (planner) ran and finished back to the user.
    assert!(has_leg(&ev, "planner → user"), "{msgs:?}");
    // The done leg carries the answer with the control line stripped.
    assert!(
        msgs.iter()
            .any(|(s, t)| s == "planner → user" && t.contains("did the work")),
        "{msgs:?}"
    );
    // One agent answered alone, so no `turn done` line repeats the answer
    // card's usage; the cost travels on a structured Stats event for the
    // host's token meter.
    assert!(
        !msgs
            .iter()
            .any(|(s, t)| s == "agent smith" && t.starts_with("turn done")),
        "{msgs:?}"
    );
    assert!(
        ev.iter()
            .any(|e| matches!(e, PluginEvent::Stats { exchanges, tokens, .. } if *exchanges > 0 && *tokens > 0)),
        "{ev:?}"
    );
}

#[test]
fn stop_with_nothing_running_reports_idle() {
    let dir = unique_dir("relay-stop");
    let mock = ("CREW_BROKER_MOCK_REPLY", "ok\n@done");
    let stop = r#"{"type":"send","channel":"crew","text":"/stop"}"#;
    let ev = run_broker(&dir, &[mock], &[stop]);
    let msgs = messages(&ev);
    assert!(
        msgs.iter()
            .any(|(s, t)| s == "agent smith" && t.contains("nothing is running")),
        "{msgs:?}"
    );
}

#[test]
fn dialing_is_streamed_as_a_live_activity() {
    let dir = unique_dir("relay-stream");
    seed_specialists(&dir, &["planner"]);
    let mock = ("CREW_BROKER_MOCK_REPLY", "ok\n@done");
    let ev = run_broker(&dir, &[mock], &[SEND]);
    // The broker streams a thinking activity as it dials the agent, naming
    // who handed it the work…
    assert!(
        ev.iter().any(|e| matches!(
            e,
            PluginEvent::Activity { agent, state, from }
                if agent == "planner" && state == "thinking" && from == "user"
        )),
        "{ev:?}"
    );
    // …and clears it when the turn ends.
    assert!(
        ev.iter().any(|e| matches!(
            e,
            PluginEvent::Activity { agent, state, .. } if agent.is_empty() && state == "idle"
        )),
        "{ev:?}"
    );
}

/// The model's reasoning crosses the wire as its own `thought` event, before
/// the reply it led to — and never inside the reply's text.
#[test]
fn reasoning_is_streamed_as_a_thought_before_the_reply() {
    let dir = unique_dir("relay-thought");
    seed_specialists(&dir, &["planner"]);
    let mock = (
        "CREW_BROKER_MOCK_REPLY",
        "<think>weighing the options</think>did the work\n@done",
    );
    let ev = run_broker(&dir, &[mock], &[SEND]);
    let thought = ev
        .iter()
        .position(|e| matches!(e, PluginEvent::Thought { agent, text } if agent == "planner" && text.contains("weighing the options")))
        .unwrap_or_else(|| panic!("no thought event on the wire: {ev:?}"));
    let reply = ev
        .iter()
        .position(
            |e| matches!(e, PluginEvent::Message { sender, .. } if sender == "planner → user"),
        )
        .unwrap_or_else(|| panic!("no reply: {ev:?}"));
    assert!(thought < reply, "the thought precedes the reply it led to");
    let msgs = messages(&ev);
    assert!(
        msgs.iter()
            .all(|(_, t)| !t.contains("weighing the options")),
        "the working never lands in a reply card: {msgs:?}"
    );
}
