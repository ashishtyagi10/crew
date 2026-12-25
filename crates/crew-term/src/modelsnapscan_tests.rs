use super::*;

fn tail(s: &[u8]) -> Vec<u8> {
    let mut t = Tail::default();
    t.feed(s);
    t.bytes().to_vec()
}

/// However the pty cuts the stream into reads, the answer is the same.
#[test]
fn a_sequence_split_over_reads_is_held_whole() {
    let s = "ab\u{65e5}\x1b[38;5;1".as_bytes();
    for cut in 0..=s.len() {
        let mut t = Tail::default();
        t.feed(&s[..cut]);
        t.feed(&s[cut..]);
        assert_eq!(t.bytes(), b"\x1b[38;5;1", "cut at {cut}");
    }
}

/// An ESC in a string may be its ST, so the string stays until the next
/// byte; if that is no `\`, the string is over and only the escape is held.
#[test]
fn an_escape_in_a_string_waits_for_the_byte_after_it() {
    assert_eq!(tail(b"\x1b]2;t\x1b"), b"\x1b]2;t\x1b");
    assert_eq!(tail(b"\x1b]2;t\x1b["), b"\x1b[");
    assert_eq!(tail(b"\x1b]2;t\x1b\\"), b"");
}

/// A string that never ends holds a bounded prefix, and still ends.
#[test]
fn an_endless_string_is_held_to_a_cap() {
    let mut t = Tail::default();
    t.feed(b"\x1b_Ga=T;");
    for _ in 0..3 {
        t.feed(&vec![b'A'; TAIL_CAP / 2]);
    }
    assert_eq!(t.bytes().len(), TAIL_CAP);
    assert!(t.bytes().starts_with(b"\x1b_Ga=T;AAA"));
    t.feed(b"\x1b\\text");
    assert_eq!(t.bytes(), b"");
}

/// The ESC of an ST is kept past the cap: without it a client attaching
/// between the ST's two bytes would read `\\` as payload and swallow
/// everything after it.
#[test]
fn a_string_past_the_cap_still_ends_for_a_client_at_its_st() {
    for open in ["\x1b_G", "\x1bPq", "\x1b]2;"] {
        let mut t = Tail::default();
        t.feed(open.as_bytes());
        t.feed(&vec![b'A'; TAIL_CAP + 9]);
        t.feed(b"\x1b");
        assert!(t.bytes().ends_with(b"A\x1b"), "{open:?}");
        assert_eq!(t.bytes().len(), TAIL_CAP + 1);
    }
    // A stray ESC in a picture is payload, and the cap holds again.
    let mut t = Tail::default();
    t.feed(b"\x1b_G");
    t.feed(&vec![b'A'; TAIL_CAP]);
    t.feed(b"\x1bAA");
    assert_eq!(t.bytes().len(), TAIL_CAP);
    assert!(t.bytes().ends_with(b"A"));
}
