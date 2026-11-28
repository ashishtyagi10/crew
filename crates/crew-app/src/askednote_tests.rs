use super::text;
use crate::notify::{Notifier, NotifyKind};
use crew_term::{GridSize, HeadlessTerm, TermModel};
use std::time::Instant;

/// What a pane's program asked for, as the poll loop would see it.
fn asked(bytes: &[u8]) -> (String, String, bool) {
    let mut t = HeadlessTerm::new(GridSize { cols: 20, rows: 4 });
    t.feed(bytes);
    t.take_notify()
        .expect("the program asked for a notification")
}

fn recorded(bytes: &[u8]) -> Option<String> {
    let (head, body, _) = asked(bytes);
    Notifier::default().record(
        NotifyKind::Requested,
        "pane".into(),
        text(&head, &body),
        Instant::now(),
    )
}

/// OSC 99 is a source, not a notifier: it must produce the very message the
/// 777 spelling of the same words does, through the same `Notifier`.
#[test]
fn osc99_reaches_the_same_notifier_as_osc777() {
    let via777 = recorded(b"\x1b]777;notify;Build;done\x07");
    assert!(via777.is_some());
    assert_eq!(
        recorded(b"\x1b]99;i=1:d=0;Build\x1b\\\x1b]99;i=1:p=body;done\x1b\\"),
        via777
    );
    assert_eq!(
        recorded(b"\x1b]99;e=1;QnVpbGQ=\x07"),
        recorded(b"\x1b]777;notify;Build\x07")
    );
}

/// `o=unfocused` is held back only while that very pane is being looked at.
#[test]
fn unfocused_only_waits_for_the_user_to_look_away() {
    use super::wanted;
    assert!(wanted(false, true, Some(true)), "always shows");
    assert!(!wanted(true, true, Some(true)), "watching this pane");
    assert!(!wanted(true, true, None), "not told yet counts as focused");
    assert!(wanted(true, false, Some(true)), "another pane is focused");
    assert!(wanted(true, true, Some(false)), "window in the background");
}
