//! The lane keeps the turn's phases in the order they fell.
use super::*;
use crew_hive::HiveEvent;

fn call(label: &str) -> PluginEvent {
    PluginEvent::Hive {
        event: HiveEvent::ToolCall {
            agent: crew_hive::AgentId::minted("claude"),
            label: label.into(),
            args: "{}".into(),
        },
    }
}

fn thought() -> PluginEvent {
    PluginEvent::Thought {
        agent: "claude".into(),
        text: "hm".into(),
    }
}

#[test]
fn runs_fall_in_order_and_one_kind_in_a_row_is_one_run() {
    let mut l = Lane::start(1_000);
    l.hear(&call("Read"), 3_000);
    l.hear(&call("sys:grep"), 3_500); // still reading
    l.hear(&call("Edit"), 5_000);
    l.hear(&thought(), 6_000);
    assert_eq!(
        l.runs_at(8_000),
        vec![
            (Kind::Think, 0, 2_000),
            (Kind::Read, 2_000, 4_000),
            (Kind::Edit, 4_000, 5_000),
            (Kind::Think, 5_000, 7_000),
        ]
    );
    assert_eq!(l.current(), Some(Kind::Think));
}

#[test]
fn a_lane_no_turn_started_hears_nothing() {
    let mut l = Lane::default();
    l.hear(&call("Read"), 3_000);
    assert!(l.runs_at(4_000).is_empty());
    assert_eq!(l.current(), None);
}

#[test]
fn a_busy_turn_stays_bounded_and_keeps_its_ends() {
    let mut l = Lane::start(0);
    for i in 0..200u64 {
        let ev = if i % 2 == 0 { call("Read") } else { thought() };
        l.hear(&ev, 1_000 + i * 10);
    }
    let runs = l.runs_at(10_000);
    assert!(runs.len() <= MAX_RUNS, "{}", runs.len());
    assert_eq!(runs[0].1, 0, "the turn still starts at zero");
    assert_eq!(
        runs.last().unwrap().2,
        10_000,
        "and the open run reaches now"
    );
    assert!(runs
        .windows(2)
        .all(|w| w[0].0 != w[1].0 && w[0].2 == w[1].1));
}

#[test]
fn the_span_steps_up_before_the_head_reaches_the_end() {
    assert_eq!(span_ms(0), 15_000);
    assert_eq!(span_ms(12_750), 15_000);
    assert_eq!(span_ms(12_751), 30_000);
    assert_eq!(span_ms(51_001), 120_000);
    assert_eq!(span_ms(3 * 3_600_000), 4 * 3_600_000);
    for ms in (0..20_000_000).step_by(7_919) {
        assert!(ms as f64 <= HEADROOM * span_ms(ms) as f64, "{ms}");
    }
}
