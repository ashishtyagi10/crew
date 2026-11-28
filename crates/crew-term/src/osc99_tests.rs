use super::*;

fn seq(meta: &str, payload: &str) -> Vec<u8> {
    format!("{meta};{payload}").into_bytes()
}

fn one(meta: &str, payload: &str) -> Option<(String, String, bool)> {
    Osc99::default().accept(&seq(meta, payload))
}

#[test]
fn title_only_is_the_default_kind() {
    assert_eq!(
        one("i=1", "Build done"),
        Some(("Build done".into(), String::new(), false))
    );
    assert_eq!(one("", "bare"), Some(("bare".into(), String::new(), false)));
}

#[test]
fn title_and_body_in_chunks_with_one_id() {
    let mut o = Osc99::default();
    assert_eq!(o.accept(&seq("i=7:d=0", "Hello ")), None);
    assert_eq!(o.accept(&seq("i=7:d=0:p=body", "the ")), None);
    assert_eq!(o.accept(&seq("i=7:d=0", "world")), None);
    assert_eq!(
        o.accept(&seq("i=7:p=body", "body")),
        Some(("Hello world".into(), "the body".into(), false))
    );
    assert!(o.pending.is_empty(), "a finished id leaves nothing behind");
}

#[test]
fn interleaved_ids_stay_apart() {
    let mut o = Osc99::default();
    o.accept(&seq("i=a:d=0", "A"));
    o.accept(&seq("i=b:d=0", "B"));
    assert_eq!(
        o.accept(&seq("i=a", "1")),
        Some(("A1".into(), String::new(), false))
    );
    assert_eq!(
        o.accept(&seq("i=b", "2")),
        Some(("B2".into(), String::new(), false))
    );
}

#[test]
fn base64_payload_decodes_and_garbage_is_dropped() {
    assert_eq!(
        one("e=1:i=1", "SGVsbG8="),
        Some(("Hello".into(), String::new(), false))
    );
    assert_eq!(one("e=1", "!!not base64"), None);
    assert_eq!(
        one("e=1", "/w=="),
        Some(("\u{fffd}".into(), String::new(), false)),
        "not UTF-8: replaced, as any terminal draws it"
    );
    assert_eq!(
        one("e=1", "SGVsbG8"),
        Some(("Hello".into(), String::new(), false)),
        "padding is optional"
    );
}

#[test]
fn query_answers_with_only_what_is_implemented() {
    let mut o = Osc99::default();
    assert_eq!(o.accept(&seq("i=q1:p=?", "")), None);
    let r = o.take_replies();
    assert_eq!(r, format!("\x1b]99;i=q1:p=?;{CAPS}\x1b\\"));
    assert!(!r.contains("report"), "clicks are not routed back");
    assert!(o.take_replies().is_empty(), "drained once");
}

#[test]
fn query_id_cannot_inject_escapes() {
    let mut o = Osc99::default();
    o.accept("i=a\x1b]52:p=?;".as_bytes());
    assert!(!o.take_replies().contains("]52"));
}

#[test]
fn unknown_keys_are_ignored() {
    assert_eq!(
        one("i=1:zz=9:a=report,-focus:o=bogus:u=2:n=Zm9v:junk", "hi"),
        Some(("hi".into(), String::new(), false))
    );
}

#[test]
fn oversized_text_is_bounded() {
    let mut o = Osc99::default();
    let big = "x".repeat(4000);
    for _ in 0..10 {
        o.accept(&seq("i=1:d=0", &big));
    }
    let (t, _, _) = o.accept(&seq("i=1", "")).unwrap();
    assert_eq!(t.len(), MAX_TEXT);
}

#[test]
fn many_pending_ids_are_bounded() {
    let mut o = Osc99::default();
    for n in 0..100 {
        o.accept(&seq(&format!("i=n{n}:d=0"), "x"));
    }
    assert_eq!(o.pending.len(), MAX_PENDING);
    assert_eq!(o.pending[0].id, "n92", "oldest evicted first");
}

#[test]
fn close_drops_its_id_and_other_kinds_touch_nothing() {
    let mut o = Osc99::default();
    o.accept(&seq("i=3:d=0", "half"));
    assert_eq!(o.accept(&seq("i=3:p=close", "")), None);
    assert!(o.pending.is_empty());
    assert_eq!(o.accept(&seq("i=4:p=alive", "")), None);
    // An icon (or buttons, or an anonymous close) between the title and the body must not
    // lose the title already sent.
    o.accept(&seq("i=5:d=0", "Title"));
    o.accept(&seq("i=5:p=icon:d=0", "aWNvbg=="));
    o.accept(&seq("p=close", ""));
    assert_eq!(
        o.accept(&seq("i=5:p=body", "Body")),
        Some(("Title".into(), "Body".into(), false))
    );
    assert_eq!(one("p=title", "  "), None, "blank is not a notification");
}

#[test]
fn unfocused_only_is_carried_on_any_chunk_and_reset_per_notification() {
    let mut o = Osc99::default();
    o.accept(&seq("i=1:d=0:o=unfocused", "A"));
    assert_eq!(
        o.accept(&seq("i=1", "B")),
        Some(("AB".into(), String::new(), true))
    );
    assert_eq!(
        one("o=always", "x"),
        Some(("x".into(), String::new(), false))
    );
    assert_eq!(
        one("o=invisible", "x"),
        Some(("x".into(), String::new(), false))
    );
}

#[test]
fn base64_chunked_after_encoding_or_inside_a_character_still_decodes() {
    // "héllo wörld" encoded, then cut at 5 and 11 chars: neither on a 4-char group.
    let mut o = Osc99::default();
    let enc = "aMOpbGxvIHfDtnJsZA==";
    assert_eq!(o.accept(&seq("i=1:e=1:d=0", &enc[..5])), None);
    assert_eq!(o.accept(&seq("i=1:e=1:d=0", &enc[5..11])), None);
    assert_eq!(
        o.accept(&seq("i=1:e=1", &enc[11..])),
        Some(("h\u{e9}llo w\u{f6}rld".into(), String::new(), false))
    );
    // Before encoding: raw "h\xc3" | "\xa9llo" each padded alone — a split character.
    assert_eq!(o.accept(&seq("i=2:e=1:d=0", "aMM=")), None);
    assert_eq!(
        o.accept(&seq("i=2:e=1", "qWxsbw==")),
        Some(("h\u{e9}llo".into(), String::new(), false))
    );
}

#[test]
fn a_query_without_an_id_answers_without_one_and_control_bytes_never_reach_the_toast() {
    let mut o = Osc99::default();
    o.accept(&seq("p=?", ""));
    assert_eq!(o.take_replies(), format!("\x1b]99;p=?;{CAPS}\x1b\\"));
    assert!(
        !CAPS.contains("u="),
        "urgency is read as nothing, so it is not claimed"
    );
    assert_eq!(
        one("p=title", "a\rb\x08c"),
        Some(("abc".into(), String::new(), false))
    );
    assert_eq!(
        one("p=body", "line1\nline2"),
        Some((String::new(), "line1\nline2".into(), false))
    );
}
