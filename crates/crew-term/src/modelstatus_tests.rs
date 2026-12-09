use crate::model::{GridSize, HeadlessTerm, TermModel};
use crate::ProgState;

/// The detect reply goes back through the model's reply path, once.
#[test]
fn the_query_is_answered_on_the_pty_reply_path() {
    let mut t = HeadlessTerm::new(GridSize { cols: 10, rows: 3 });
    t.feed(b"\x1b]7501;?\x1b\\");
    assert_eq!(t.take_replies().as_deref(), Some(crate::osc7501::REPLY));
    t.feed(b"x");
    assert_eq!(t.take_replies(), None);
    t.feed(b"\x1b]7501;state=blocked\x07");
    assert_eq!(
        t.status().get("").map(|r| r.state),
        Some(ProgState::Blocked)
    );
    assert_eq!(t.take_status_changes().len(), 1);
}

/// The spec's fallback: `?` then `CSI c`; the 7501 answer must come first or
/// the program decides crew lacks it.
#[test]
fn the_detect_reply_precedes_the_device_attributes_reply() {
    let mut t = HeadlessTerm::new(GridSize { cols: 10, rows: 3 });
    t.feed(b"\x1b]7501;?\x1b\\\x1b[c");
    let replies = t.take_replies().unwrap_or_default();
    assert!(replies.starts_with(crate::osc7501::REPLY), "{replies:?}");
    assert!(
        replies.len() > crate::osc7501::REPLY.len(),
        "no DA reply at all: {replies:?}"
    );
}
