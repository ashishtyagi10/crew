use super::*;

fn bells(ring: &mut Ring, n: u64) {
    for i in 0..n {
        ring.push(7, i, Kind::Bell);
    }
}

/// 1030 events into a ring of 1024: a client from the start gets the newest
/// 1024 and is told 6 fell off, not silently handed a false history.
#[test]
fn a_client_that_fell_behind_is_told_how_many_it_missed() {
    let mut ring = Ring::default();
    bells(&mut ring, 1030);
    let s = ring.since(Some(0), None, false);
    assert_eq!(s.events.len(), 1024);
    assert_eq!(s.events[0].seq, 7);
    assert_eq!((s.next, s.dropped), (1030, 6));
    // One that kept up misses nothing.
    assert_eq!(ring.since(Some(1029), None, false).dropped, 0);
}

/// No cursor is "from now on": the backlog is not replayed, and the next
/// poll from the cursor it gave sees only what came after.
#[test]
fn no_cursor_starts_at_the_head() {
    let mut ring = Ring::default();
    bells(&mut ring, 3);
    let first = ring.since(None, None, false);
    assert!(first.events.is_empty());
    assert_eq!(first.next, 3);
    ring.push(8, 0, Kind::Bell);
    let s = ring.since(Some(first.next), None, false);
    assert_eq!(s.events.iter().map(|e| e.seq).collect::<Vec<_>>(), vec![4]);
}

/// A cursor past the newest event is from a crew before `/restart`: the
/// client gets what this one kept instead of waiting forever.
#[test]
fn a_cursor_from_before_a_restart_reads_from_the_start() {
    let mut ring = Ring::default();
    bells(&mut ring, 2);
    let s = ring.since(Some(500), None, false);
    assert_eq!(s.events.len(), 2);
    assert_eq!((s.next, s.dropped), (2, 0));
}

#[test]
fn focus_moves_only_with_all_and_a_pane_filter_keeps_its_own() {
    let mut ring = Ring::default();
    ring.push(1, 0, Kind::FocusChanged);
    ring.push(2, 0, Kind::Bell);
    let types = |all: bool, pane: Option<&str>| -> Vec<String> {
        let s = ring.since(Some(0), pane, all);
        s.events.iter().map(|e| e.pane.clone()).collect()
    };
    assert_eq!(types(false, None), vec!["pane:2"]);
    assert_eq!(types(true, None), vec!["pane:1", "pane:2"]);
    assert_eq!(types(true, Some("pane:1")), vec!["pane:1"]);
}

/// The wire line is the plan's flat shape, and reads back.
#[test]
fn an_event_is_one_flat_json_line() {
    let mut ring = Ring::default();
    ring.push(7, 5, Kind::Bell);
    let code = Some(1);
    let cmd = "cargo test".to_string();
    ring.push(
        7,
        6,
        Kind::CommandFinished {
            cmd: Some(cmd),
            code,
        },
    );
    let s = ring.since(Some(0), None, false);
    let bell = serde_json::to_string(&s.events[0]).unwrap();
    assert_eq!(bell, r#"{"seq":1,"ms":5,"pane":"pane:7","type":"bell"}"#);
    let done = serde_json::to_string(&s.events[1]).unwrap();
    assert_eq!(
        done,
        r#"{"seq":2,"ms":6,"pane":"pane:7","type":"command_finished","cmd":"cargo test","code":1}"#
    );
    let back: PaneEvent = serde_json::from_str(&done).unwrap();
    assert_eq!(back, s.events[1]);
}

/// A title cannot drive the reader's terminal, and a long multibyte one is
/// cut on a character boundary under the cap rather than panicking.
#[test]
fn text_loses_controls_and_is_cut_on_a_char_boundary() {
    assert_eq!(clean("a\x1b]0;pwn\x07b\nc"), "a]0;pwnbc");
    let long = "あ".repeat(1000); // 3000 bytes
    let cut = clean(&long);
    assert_eq!(cut.len(), 2046);
    assert!(cut.chars().all(|c| c == 'あ'));
}

#[test]
fn drained_bells_and_notifications_are_queued_and_capped() {
    let mut notes = Vec::new();
    let asked = ("Build\x1b".to_string(), "done".to_string(), false);
    note_drained(&mut notes, 3, true, Some(&asked));
    let notify = Kind::Notify {
        title: "Build".into(),
        body: "done".into(),
    };
    assert_eq!(notes, vec![(3, Kind::Bell), (3, notify)]);
    for _ in 0..CAP {
        note_drained(&mut notes, 4, true, None);
    }
    assert_eq!(notes.len(), CAP);
    assert_eq!(notes.last(), Some(&(4, Kind::Bell)));
}
