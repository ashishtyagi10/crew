use super::*;
use crate::pane::{Pane, PaneContent};
use crate::panerecord::tests::live;

fn drained(p: &mut Pane) -> (Vec<Kind>, Option<(NotifyKind, String)>) {
    let PaneContent::Terminal(t) = &mut p.content else {
        unreachable!()
    };
    let mut notes = Vec::new();
    let toast = drain(t, 7, &mut notes);
    assert!(notes.iter().all(|n| n.0 == 7));
    (notes.into_iter().map(|n| n.1).collect(), toast)
}

#[test]
fn one_toast_per_pane_per_five_seconds() {
    let mut t = Toasts::default();
    assert!(t.allow(1, 10_000));
    assert!(!t.allow(1, 11_000), "1 s later: held");
    assert!(t.allow(2, 11_000), "another pane is not held by the first");
    assert!(t.allow(1, 15_000), "5 s later: again");
    assert!(!t.allow(1, 19_999));
}

/// Every change is an event with its own words; `done` owes a toast naming
/// the app, `blocked` owes none (the blocked check raises that one).
#[cfg(unix)]
#[test]
fn changes_become_events_and_done_a_toast() {
    // "Run rm?" = UnVuIHJtPw==
    let script = "printf '\\033]7501;state=blocked:kind=permission:app=claude:msg=UnVuIHJtPw==\\007'; \
                  sleep 1; printf '\\033]7501;state=done:app=claude\\007\\033]7501;state=clear\\007'; sleep 30";
    let mut p = live(script, |t| !t.pty.status().is_empty());
    let (events, toast) = drained(&mut p);
    assert_eq!(
        events,
        [Kind::StatusChanged {
            id: String::new(),
            state: "blocked".into(),
            kind: Some("permission".into()),
            app: Some("claude".into()),
            msg: Some("Run rm?".into()),
        }]
    );
    assert_eq!(toast, None, "blocked is the blocked check's to announce");

    let PaneContent::Terminal(t) = &mut p.content else {
        unreachable!()
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !t.pty.status().is_empty() || !t.pty.status().seen() {
        assert!(std::time::Instant::now() < deadline, "no done/clear");
        t.pty.try_read();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let (events, toast) = drained(&mut p);
    let done = Kind::StatusChanged {
        id: String::new(),
        state: "done".into(),
        kind: None,
        app: Some("claude".into()),
        msg: None,
    };
    let gone = Kind::StatusRemoved { id: String::new() };
    assert_eq!(events, [done, gone]);
    assert_eq!(toast, Some((NotifyKind::AgentDone, "claude".into())));
}

/// A new `msg` on the same state is an event, not a second toast.
#[cfg(unix)]
#[test]
fn new_words_on_the_same_state_are_no_toast() {
    let script = "printf '\\033]7501;state=error:msg=b2s=\\007'; sleep 1; \
                  printf '\\033]7501;state=error:msg=bm8=\\007'; sleep 30";
    let mut p = live(script, |t| !t.pty.status().is_empty());
    let (_, first) = drained(&mut p);
    assert_eq!(first, Some((NotifyKind::Failed, "a program".into())));
    let mut p = {
        let PaneContent::Terminal(t) = &mut p.content else {
            unreachable!()
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while t.pty.status().get("").and_then(|r| r.msg.as_deref()) != Some("no") {
            assert!(std::time::Instant::now() < deadline, "no second report");
            t.pty.try_read();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        p
    };
    let (events, second) = drained(&mut p);
    assert_eq!(events.len(), 1);
    assert_eq!(second, None);
}

/// The run wrappers' `error` is an event but no toast (`agent_done` tells
/// that end, with how long it took); the same `error` at the root is one.
#[cfg(unix)]
#[test]
fn the_wrappers_report_is_an_event_not_a_toast() {
    for (id, toasts) in [(crate::panerun::RUN_ID, false), ("other", true)] {
        let script = format!("printf '\\033]7501;id={id}:state=error\\007'; sleep 30");
        let mut p = live(&script, |t| !t.pty.status().is_empty());
        let (events, toast) = drained(&mut p);
        assert!(
            matches!(&events[..], [Kind::StatusChanged { id: got, state, .. }] if got == id && state == "error"),
            "{events:?}"
        );
        assert_eq!(toast.is_some(), toasts, "{id}");
    }
}
