//! Cuts where the parser and a rough reading of it part ways.
use super::tests::round_trip;

/// Streams that stop in the odd places: where a scanner that only roughly
/// knows the parser's rules calls the wrong bytes unfinished. Each is cut at
/// EVERY byte.
fn awkward() -> Vec<(String, Vec<u8>)> {
    [
        // A new escape ends an unterminated title (no ST), and text follows.
        (
            "osc cut by an escape",
            &b"\x1b]2;one\x1b[31mred\r\ntext \x1b[0mend"[..],
        ),
        ("a pointer shape's ST", b"a\x1b]22;pointer\x1b\\b"),
        // BEL ends an OSC or an APC, but is payload in a DCS or a PM.
        ("bel in a dcs", b"a\x1bP1$tx\x07still\x1b\\b"),
        ("bel in a pm", b"a\x1b^x\x07still\x1b\\b"),
        ("bel ends an apc", b"a\x1b_Ga=q;AAAA\x07b\x1b_x\x07c"),
        ("an escape in an apc", b"a\x1b_x\x1b[31my\x18z\x1b\\b"),
        (
            "an iterm picture",
            b"a\x1b]1337;File=:AA\x1b[31mA\x18A\x07b",
        ),
        ("another 1337", b"a\x1b]1337;SetMark\x1b[31mb"),
        // C1's one-byte ST ends a DCS, but not its header, and not a sixel.
        ("st in a dcs", b"a\x1bP1$tx\x9cb"),
        ("st in a dcs header", b"a\x1bP1\x9c$tx\x1b\\b"),
        ("st in a sixel", b"a\x1bP0;1q~\x9c~\x1b\\b"),
        ("a sixel cut by an escape", b"a\x1bPq~~\x1b[31mb"),
        // Controls inside a sequence act at once and the sequence goes on.
        ("lf in a csi", b"ab\x1b[3\n1mred\x1b[0m"),
        ("lf in an escape", b"ab\x1b\n[31mred\x1b[0m"),
        ("two escapes", b"ab\x1b\x1b[31mred\x1b[0m"),
        ("cancelled", b"ab\x1b[3\x18cd\x1b]2;t\x1aef"),
        ("a charset named [", b"a\x1b([b\x1b(Bc"),
        // A character broken off by a control, an escape or another one.
        (
            "broken utf-8",
            b"a\xe2\x82\nb\x1b[31mc\xe2\xe2\x82\xacd\x80e\xf0\x90\x80",
        ),
    ]
    .map(|(n, s)| (n.to_string(), s.to_vec()))
    .to_vec()
}

#[test]
fn a_cut_at_every_byte_of_an_awkward_stream_round_trips() {
    assert_eq!(round_trip(awkward(), usize::MAX), 0);
}
