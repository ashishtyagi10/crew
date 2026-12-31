//! The re-ask for a forgotten control line, cut at the token limit before a word.
use super::*;
use crate::broker::{Adapter, Registry};
use crew_hive::provider::cutoff::CUT_OFF;
use std::sync::Mutex;
use std::time::Duration;

/// Says its replies in turn, last one first.
struct Lines(&'static str, Mutex<Vec<&'static str>>);

impl Adapter for Lines {
    fn name(&self) -> &str {
        self.0
    }
    fn probe(&self) -> bool {
        true
    }
    fn call(&self, _: &str, _: Duration) -> Result<String, String> {
        Ok(self.1.lock().unwrap().pop().unwrap_or_default().into())
    }
}

/// The answer it already had stands, and the cut re-ask is still counted.
#[test]
fn a_re_ask_cut_before_a_word_keeps_the_answer() {
    let agent = |name, said: &[&'static str]| -> Box<dyn Adapter> {
        Box::new(Lines(name, Mutex::new(said.to_vec())))
    };
    let reg = Registry::new(vec![
        agent("claude", &["a draft\n@next codex"]),
        agent("codex", &[CUT_OFF, "a whole answer"]),
    ]);
    let mut hops = Vec::new();
    let tick = crate::broker::tick::noop_tick_emit();
    let stats = Broker::new(reg, 6, Duration::from_secs(1)).run(
        "user",
        "claude",
        "task",
        "t",
        &tick,
        &mut |h| hops.push(h),
    );
    assert_eq!(stats.exchanges, 3);
    let last = hops.last().unwrap();
    assert_eq!(
        (last.kind, last.text.as_str()),
        (HopKind::Done, "a whole answer")
    );
}
