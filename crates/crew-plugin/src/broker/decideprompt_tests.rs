//! The note rides every hop's prompt verbatim, and a compaction cannot touch
//! it: here the summarizer drops it on purpose, as a lossy model might.
use std::sync::{Arc, Mutex};

use super::*;
use crate::broker::compact::Summarize;
use crate::broker::hop::Hop;
use crate::broker::{Adapter, Broker, Registry};

const RULE: &str = "use parking_lot, not std Mutex";

/// An agent that records every prompt, and may file a decision on its first call (as
/// `sys:decide` does mid-turn).
pub(super) struct Pinning {
    pub(super) name: &'static str,
    pub(super) calls: Arc<Mutex<Vec<String>>>,
    pub(super) pin: Option<(Arc<Decisions>, &'static str)>,
}

impl Adapter for Pinning {
    fn name(&self) -> &str {
        self.name
    }
    fn probe(&self) -> bool {
        true
    }
    fn call(&self, body: &str, _t: std::time::Duration) -> Result<String, String> {
        let mut calls = self.calls.lock().unwrap();
        if let (Some((d, text)), 0) = (&self.pin, calls.len()) {
            d.add(text).unwrap();
        }
        calls.push(body.to_string());
        let other = if self.name == "claude" {
            "codex"
        } else {
            "claude"
        };
        Ok(match calls.len() > 11 && self.name == "claude" {
            true => "all done\n@done".into(),
            false => format!("{} step {} done\n@next {other}", self.name, calls.len()),
        })
    }
}

/// A 24-hop ping-pong whose summarizer forgets everything it was given: the
/// hops it reported and the prompts `claude` saw.
fn relay_hops(d: &Arc<Decisions>) -> (Vec<Hop>, Vec<String>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let claude = Pinning {
        name: "claude",
        calls: Arc::clone(&seen),
        pin: Some((Arc::clone(d), RULE)),
    };
    let codex = Pinning {
        name: "codex",
        calls: Arc::default(),
        pin: None,
    };
    let forgetful: Summarize = Arc::new(|_| Ok("done: some steps".into()));
    let broker = Broker::new(
        Registry::new(vec![Box::new(claude), Box::new(codex)]),
        60,
        std::time::Duration::from_secs(1),
    )
    .with_summarizer(Some(forgetful))
    .with_decisions(Arc::clone(d));
    let mut hops = Vec::new();
    let tick = crate::broker::tick::noop_tick_emit();
    broker.run("user", "claude", "keep relaying", "t1", &tick, &mut |h| {
        hops.push(h)
    });
    let prompts = seen.lock().unwrap().clone();
    (hops, prompts)
}

#[test]
fn the_note_is_in_the_next_prompt_and_still_there_after_a_compaction() {
    let d = Arc::new(Decisions::default());
    let prompts = relay_hops(&d).1;
    assert!(
        prompts.len() > 8,
        "the relay must run long enough to compact"
    );
    let want = format!("{}\n1. {RULE}", block::HEADER);
    // Filed during hop 1, so absent from that prompt and present in every one after.
    assert!(!prompts[0].contains("Notes you pinned"), "{}", prompts[0]);
    for p in &prompts[1..] {
        assert!(p.contains(&want), "the note fell out of a prompt:\n{p}");
    }
    let last = prompts.last().unwrap();
    assert!(
        last.contains("[compacted"),
        "no compaction happened:\n{last}"
    );
    let summary = last.split("[compacted").nth(1).unwrap();
    assert!(
        !summary.contains(RULE),
        "the summary must not carry it:\n{last}"
    );
}

#[test]
fn a_decision_filed_mid_relay_shows_one_row_under_the_reply_of_its_hop() {
    let d = Arc::new(Decisions::default());
    let (hops, _) = relay_hops(&d);
    let said: Vec<&Hop> = hops
        .iter()
        .filter(|h| !h.usage.decided.is_empty())
        .collect();
    assert_eq!(said.len(), 1, "one row, once");
    assert_eq!(said[0].from, "claude");
    // The path `? unsure:` takes: smith's own message under that reply.
    let row = crate::broker::fellback::Told::default().line("claude", &said[0].usage);
    match row {
        Some(crate::PluginEvent::Message { sender, text, .. }) => {
            assert_eq!(sender, "agent smith");
            assert_eq!(text, format!("◆ decided: {RULE}"));
        }
        other => panic!("no row: {other:?}"),
    }
}

#[test]
fn a_session_with_a_note_gives_the_first_hop_of_its_next_task_the_note() {
    let d = Arc::new(Decisions::default());
    d.add(RULE).unwrap();
    let claude = Pinning {
        name: "claude",
        calls: Arc::default(),
        pin: None,
    };
    let seen = Arc::clone(&claude.calls);
    let broker = Broker::new(
        Registry::new(vec![Box::new(claude)]),
        10,
        std::time::Duration::from_secs(1),
    )
    .with_decisions(d);
    broker.run(
        "user",
        "claude",
        "next task",
        "t2",
        &crate::broker::tick::noop_tick_emit(),
        &mut |_| {},
    );
    assert!(seen.lock().unwrap()[0].contains(&format!("1. {RULE}")));
}
