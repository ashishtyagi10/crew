//! Rows a task never showed do not surface under a later, unrelated reply.
use std::sync::Arc;

use super::prompt_tests::Pinning;
use super::*;
use crate::broker::{Adapter, Broker, Registry};

/// One hop's `decided` rows over a whole run of `agent`.
fn rows_of(agent: Pinning, d: &Arc<Decisions>) -> Vec<String> {
    let broker = Broker::new(
        Registry::new(vec![Box::new(agent)]),
        10,
        std::time::Duration::from_secs(1),
    )
    .with_decisions(Arc::clone(d));
    let mut rows = Vec::new();
    let tick = crate::broker::tick::noop_tick_emit();
    broker.run("user", "claude", "task", "t", &tick, &mut |h| {
        rows.push(h.usage.decided)
    });
    rows.retain(|r| !r.is_empty());
    rows
}

fn quiet() -> Pinning {
    Pinning {
        name: "claude",
        calls: Arc::default(),
        pin: None,
    }
}

#[test]
fn rows_left_by_an_earlier_task_do_not_print_under_this_ones_reply() {
    let d = Arc::new(Decisions::default());
    d.add("left over from a task that never answered").unwrap();
    assert!(rows_of(quiet(), &d).is_empty());
    // The note itself is kept: only the unshown row went.
    assert_eq!(d.items().len(), 1);
}

/// Files a decision, then fails the dial.
struct Failing(Arc<Decisions>);

impl Adapter for Failing {
    fn name(&self) -> &str {
        "claude"
    }
    fn probe(&self) -> bool {
        true
    }
    fn call(&self, _b: &str, _t: std::time::Duration) -> Result<String, String> {
        self.0.add("filed on a hop that then failed").unwrap();
        Err("boom".into())
    }
}

#[test]
fn a_failed_hop_does_not_leave_its_rows_for_a_later_reply() {
    let d = Arc::new(Decisions::default());
    let broker = Broker::new(
        Registry::new(vec![Box::new(Failing(Arc::clone(&d)))]),
        10,
        std::time::Duration::from_secs(1),
    )
    .with_decisions(Arc::clone(&d));
    let tick = crate::broker::tick::noop_tick_emit();
    broker.run("user", "claude", "task", "t", &tick, &mut |_| {});
    assert_eq!(d.take_rows(), "", "rows must not outlive the failed hop");
    assert_eq!(d.items().len(), 1, "the note itself stays");
}
