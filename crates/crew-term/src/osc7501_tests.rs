use super::*;

fn b64(s: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(s)
}

fn set(body: &str) -> Record {
    match parse(body.as_bytes(), 2) {
        Some(Report::Set(_, r)) => r,
        other => panic!("{body:?} parsed to {other:?}"),
    }
}

/// The spec's own example, msg decoded exactly.
#[test]
fn the_terraform_example_parses() {
    let r = set("state=blocked:kind=permission:app=terraform:msg=QXBwbHkgMyB0byBhZGQsIDEgdG8gY2hhbmdlLCAwIHRvIGRlc3Ryb3k/");
    assert_eq!(r.state, ProgState::Blocked);
    assert_eq!(r.kind, Some(BlockKind::Permission));
    assert_eq!(r.app.as_deref(), Some("terraform"));
    assert_eq!(
        r.msg.as_deref(),
        Some("Apply 3 to add, 1 to change, 0 to destroy?")
    );
}

#[test]
fn a_missing_or_unknown_state_ignores_the_report() {
    assert_eq!(parse(b"app=x", 1), None);
    assert_eq!(parse(b"state=sleeping", 1), None);
    assert_eq!(parse(b"state=", 1), None);
}

/// Controls are refused in decoded text: newline, DEL and C1 alike.
#[test]
fn a_control_character_in_text_discards_the_report() {
    for bad in ["a\nb", "a\tb", "a\u{7f}b", "a\u{85}b"] {
        assert_eq!(
            parse(format!("state=idle:msg={}", b64(bad)).as_bytes(), 1),
            None,
            "{bad:?}"
        );
        assert_eq!(
            parse(format!("state=idle:title={}", b64(bad)).as_bytes(), 1),
            None,
            "{bad:?}"
        );
    }
    assert!(
        parse(b"state=idle:msg=QQ", 1).is_some(),
        "padding is optional"
    );
    assert_eq!(
        parse(b"state=idle:msg=@@@@", 1),
        Some(Report::Set(
            String::new(),
            Record {
                state: ProgState::Idle,
                kind: None,
                progress: None,
                app: None,
                title: None,
                msg: None,
            }
        )),
        "a pair outside the value set is skipped, not fatal"
    );
    assert_eq!(
        parse(b"state=idle:msg=====", 1),
        None,
        "in the set but not base64"
    );
}

#[test]
fn malformed_pairs_are_skipped_and_the_last_repeat_wins() {
    let r = set(" state = working :junk:Upper=1:=x:app=a:app=cargo:future=1");
    assert_eq!(r.state, ProgState::Working);
    assert_eq!(r.app.as_deref(), Some("cargo"));
}

/// A bad id must never land on the root.
#[test]
fn a_malformed_id_ignores_the_whole_report() {
    let long = vec!["x".repeat(32); 4].join("/"); // 131 bytes, every segment legal
    for id in [
        long.as_str(),
        "",
        "a//b",
        "a b",
        "a=b",
        "x".repeat(33).as_str(),
        "a/b/c/d/e/f/g/h/i",
    ] {
        assert_eq!(
            parse(format!("state=done:id={id}").as_bytes(), 1),
            None,
            "{id:?}"
        );
    }
    assert_eq!(
        parse(b"state=done:id=a/b/c/d/e/f/g/h", 1).map(|r| matches!(r, Report::Set(..))),
        Some(true),
        "eight levels is legal"
    );
    assert_eq!(
        parse(b"state=clear:id=build/test", 1),
        Some(Report::Clear(Some("build/test".into())))
    );
    assert_eq!(parse(b"state=clear", 1), Some(Report::Clear(None)));
}

#[test]
fn kind_and_progress_count_only_where_the_spec_puts_them() {
    let r = set("state=working:kind=auth:progress=40");
    assert_eq!((r.kind, r.progress), (None, Some(40)));
    let r = set("state=done:progress=40");
    assert_eq!(r.progress, None);
    let r = set("state=blocked:kind=nope:progress=101");
    assert_eq!(
        (r.kind, r.progress),
        (None, None),
        "unknown = absent, not a discard"
    );
    assert_eq!(set("state=blocked:progress=+5").progress, None);
    assert_eq!(
        set("state=idle:app=a/b").app,
        None,
        "app outside its set is absent"
    );
}

#[test]
fn every_limit_discards_the_report_whole() {
    let long_key = format!("state=idle:{}=1", "k".repeat(17));
    assert_eq!(parse(long_key.as_bytes(), 1), None);
    assert!(parse(format!("state=idle:{}=1", "k".repeat(16)).as_bytes(), 1).is_some());
    assert_eq!(
        parse(format!("state=idle:app={}", "a".repeat(33)).as_bytes(), 1),
        None
    );
    assert_eq!(
        parse(
            format!("state=idle:msg={}", b64(&"m".repeat(2049))).as_bytes(),
            1
        ),
        None
    );
    assert!(parse(
        format!("state=idle:msg={}", b64(&"m".repeat(2048))).as_bytes(),
        1
    )
    .is_some());
    assert_eq!(
        parse(
            format!("state=idle:title={}", b64(&"t".repeat(193))).as_bytes(),
            1
        ),
        None
    );
    // 4096 bytes OSC through ST: 7 + body + terminator.
    let fits = format!("state=idle:x={}", "a".repeat(4096 - 7 - 2 - 13));
    assert!(parse(fits.as_bytes(), 2).is_some());
    assert_eq!(parse(fits.as_bytes(), 3), None);
}

#[test]
fn the_query_is_recognised_and_the_reply_has_no_spaces() {
    assert_eq!(parse(b"?", 1), Some(Report::Query));
    assert!(!REPLY.contains(' '));
    assert!(REPLY.starts_with("\x1b]7501;?:") && REPLY.ends_with("\x1b\\"));
}

/// `msg=` with nothing in it has nothing to show: absent, not `Some("")`.
#[test]
fn an_empty_text_value_is_absent() {
    let r = set("state=blocked:msg=:title=");
    assert_eq!((r.msg, r.title), (None, None));
}
