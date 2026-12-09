use super::*;

fn set_of(bytes: &[u8]) -> crate::osc::OscScanner {
    let mut s = crate::osc::OscScanner::default();
    s.feed(bytes);
    s
}

fn state(s: &StatusSet, id: &str) -> Option<ProgState> {
    s.get(id).map(|r| r.state)
}

/// A discarded report leaves the record as it was, not emptied.
#[test]
fn a_discarded_report_keeps_the_previous_record() {
    // msg "a\nb" = YQpi
    let s = set_of(b"\x1b]7501;state=working:msg=b2s=\x07\x1b]7501;state=blocked:msg=YQpi\x07");
    let r = s.status.get("").unwrap();
    assert_eq!(
        (r.state, r.msg.as_deref()),
        (ProgState::Working, Some("ok"))
    );
}

#[test]
fn a_report_replaces_its_record_whole() {
    let s = set_of(b"\x1b]7501;state=working:app=cargo:msg=b2s=\x07\x1b]7501;state=done\x1b\\");
    let r = s.status.get("").unwrap();
    assert_eq!(
        (r.state, r.app.as_deref(), r.msg.as_deref()),
        (ProgState::Done, None, None)
    );
}

/// The oldest UPDATED goes, not the oldest created: record 0 is touched last.
#[test]
fn past_the_cap_the_least_recently_updated_is_evicted() {
    let mut s = StatusSet::default();
    for i in 0..256 {
        s.accept(format!("state=idle:id=r{i}").as_bytes(), 1);
    }
    s.accept(b"state=working:id=r0", 1);
    s.accept(b"state=idle:id=r256", 1);
    assert_eq!(s.iter().count(), 256);
    assert!(
        s.get("r0").is_some(),
        "the freshly updated record was evicted"
    );
    assert!(s.get("r1").is_none(), "the stalest record survived");
    // Updating an existing record at the cap evicts nothing.
    s.accept(b"state=done:id=r2", 1);
    assert_eq!(s.iter().count(), 256);
}

#[test]
fn clear_takes_the_id_and_its_children_only() {
    let mut s = StatusSet::default();
    for id in ["build", "build/test", "buildx", "other"] {
        s.accept(format!("state=working:id={id}").as_bytes(), 1);
    }
    s.accept(b"state=idle", 1);
    s.accept(b"state=clear:id=build", 1);
    let left: Vec<&str> = s.iter().map(|(id, _)| id).collect();
    assert_eq!(left, ["buildx", "other", ""]);
    s.accept(b"state=clear", 1);
    assert!(s.is_empty());
}

#[test]
fn a_child_inherits_app_from_its_nearest_ancestor() {
    let mut s = StatusSet::default();
    s.accept(b"state=working:app=deploy", 1);
    s.accept(b"state=working:id=eu/west", 1);
    s.accept(b"state=working:id=eu:app=edge", 1);
    assert_eq!(s.app_of("eu/west"), Some("edge"));
    assert_eq!(s.app_of("us"), Some("deploy"));
    assert_eq!(
        s.get("eu/west").unwrap().app,
        None,
        "inheritance is on read, not stored"
    );
}

/// A prompt drops what was live and keeps what is unseen; a key drops the rest.
#[test]
fn a_prompt_drops_working_and_blocked_but_not_done_or_error() {
    let mut s = set_of(
        b"\x1b]7501;state=working\x07\x1b]7501;state=blocked:id=b\x07\x1b]7501;state=done:id=d\x07\x1b]7501;state=error:id=e\x07\x1b]133;A\x07",
    );
    assert_eq!(state(&s.status, ""), None);
    assert_eq!(state(&s.status, "b"), None);
    assert_eq!(state(&s.status, "d"), Some(ProgState::Done));
    assert_eq!(state(&s.status, "e"), Some(ProgState::Error));
    s.status.acknowledge();
    assert!(s.status.is_empty());
}

/// Order inside one chunk: a report after the prompt mark survives it.
#[test]
fn reports_and_prompt_marks_apply_in_byte_order() {
    let s = set_of(b"\x1b]133;A\x07\x1b]7501;state=working\x07");
    assert_eq!(state(&s.status, ""), Some(ProgState::Working));
}

#[test]
fn a_report_split_across_chunks_is_still_one_report() {
    let mut s = crate::osc::OscScanner::default();
    s.feed(b"\x1b]75");
    s.feed(b"01;state=blo");
    s.feed(b"cked:kind=auth\x1b");
    s.feed(b"\\");
    assert_eq!(
        s.status.get("").and_then(|r| r.kind),
        Some(crate::osc7501::BlockKind::Auth)
    );
}

#[test]
fn ris_clears_every_record_and_the_seen_flag_but_decstr_does_not() {
    let mut s = set_of(b"\x1b]7501;state=done\x07\x1b[!p\x1b[?1049h");
    assert!(s.status.seen() && !s.status.is_empty());
    s.feed(b"\x1bc");
    assert!(!s.status.seen() && s.status.is_empty());
    assert!(
        !set_of(b"\x1b]7501;?\x07").status.seen(),
        "a query is not a report"
    );
}

#[test]
fn changes_report_each_move_once() {
    let mut s = set_of(b"\x1b]7501;state=working\x07\x1b]7501;state=working\x07\x1b]7501;state=done\x07\x1b]7501;state=clear\x07");
    let moves: Vec<_> = s
        .status
        .take_changes()
        .into_iter()
        .map(|c| (c.before, c.after))
        .collect();
    use ProgState::*;
    assert_eq!(
        moves,
        [
            (None, Some(Working)),
            (Some(Working), Some(Done)),
            (Some(Done), None)
        ]
    );
    assert!(s.status.take_changes().is_empty());
}

/// 4096 bytes OSC through ST: the terminator's own length counts.
#[test]
fn the_sequence_limit_counts_the_terminator_the_scanner_saw() {
    let body = format!("state=done:x={}", "a".repeat(4096 - 7 - 1 - 13));
    let bel = set_of(format!("\x1b]7501;{body}\x07").as_bytes());
    assert!(bel.status.get("").is_some(), "4096 bytes with BEL is legal");
    let st = set_of(format!("\x1b]7501;{body}\x1b\\").as_bytes());
    assert!(st.status.get("").is_none(), "4097 bytes with ESC \\ is not");
}

/// A second permission prompt with a new msg is news even though the state
/// stayed `blocked`; the same report sent twice is not.
#[test]
fn a_changed_msg_is_a_change_and_a_repeat_is_not() {
    let mut s = set_of(b"\x1b]7501;state=blocked:msg=b25l\x07\x1b]7501;state=blocked:msg=b25l\x07");
    assert_eq!(s.status.take_changes().len(), 1, "a repeat counted");
    s.feed(b"\x1b]7501;state=blocked:msg=dHdv\x07");
    let c = s.status.take_changes();
    assert_eq!(c.len(), 1, "a new msg went unreported");
    assert_eq!(
        (c[0].before, c[0].after),
        (Some(ProgState::Blocked), Some(ProgState::Blocked))
    );
}

/// Each change carries the record as IT left it: two reports in one chunk
/// give two msgs, not the second one twice; a child inherits its app.
#[test]
fn a_change_carries_its_own_record() {
    // "ok" = b2s=, "no" = bm8=
    let mut s = set_of(
        b"\x1b]7501;state=working:app=claude\x07\
          \x1b]7501;state=blocked:id=a:msg=b2s=\x07\x1b]7501;state=blocked:id=a:msg=bm8=\x07",
    );
    let got: Vec<_> = s
        .status
        .take_changes()
        .into_iter()
        .filter(|c| c.id == "a")
        .map(|c| c.record.map(|r| (r.msg, r.app)))
        .collect();
    let app = Some("claude".to_string());
    assert_eq!(
        got,
        [
            Some((Some("ok".to_string()), app.clone())),
            Some((Some("no".to_string()), app))
        ]
    );
    s.status.accept(b"state=clear:id=a", 1);
    let gone = s.status.take_changes();
    assert_eq!((gone[0].after, &gone[0].record), (None, &None));
}
