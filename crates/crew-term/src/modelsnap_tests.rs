//! The round trip: cut each stream at many offsets, snapshot, feed the
//! snapshot to a fresh core, and compare everything; then feed both the
//! rest of the stream and a probe, resize both (reflow), and compare again.
use crate::{GridSize, HeadlessTerm, Tail, TermModel};

pub(super) const SIZE: GridSize = GridSize {
    cols: 100,
    rows: 30,
};

/// Leave the alt screen, restore the saved cursor, tab, LF past the region
/// bottom, pop a kitty mode, print, then shrink and grow (reflow).
const PROBE: &[u8] = b"\x1b[?1049l\x1b8\tP\x1b[999B\n\n\nQ\x1b[<u\x1b[<uR\x0fS";

fn synthetic() -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<(String, Vec<u8>)> = Vec::new();
    let mut add = |n: &str, s: String| v.push((n.into(), s.into_bytes()));
    add("sgr", "plain \x1b[1;31mred bold\x1b[0m \x1b[38;5;123midx\x1b[48;2;10;20;30m rgb \x1b[4:3;58;5;9mcurl\x1b[0m \x1b[2;3;7;9mdis\x1b[0m \x1b[91;102mbr\x1b[8mhid\x1b[0m \x1b[38;5;1mi1\x1b[31mn1\x1b[0m\r\n\x1b[44m\x1b[Kbce line\x1b[0m\r\n".into());
    add(
        "wide",
        "日本語テキスト e\u{301} a\u{308}\u{323} 👍🏽 x".repeat(9),
    );
    let mut sb = String::new();
    for i in 0..400 {
        sb.push_str(&format!(
            "\x1b[3{}mline {i} {}\x1b[0m\r\n",
            i % 8,
            "word ".repeat(i % 37)
        ));
    }
    add("scrollback", sb);
    add("alt", "primary text\r\nmore\x1b7\x1b[33m\x1b[5;6Hsaved?\x1b[?1049h\x1b[2J\x1b[H┌──┐\r\n│ab│\x1b[10;20Hmid\x1b[?25l\x1b[?1002h\x1b[?1006h\x1b[?2004h\x1b[>1u\x1b[>5u\x1b[12;4H".into());
    add("region", "\x1b[5;15r\x1b[3g\x1b[5G\x1bH\x1b[17G\x1bH\x1b[1;1Ha\tb\tc\x1b[?6h\x1b[3;4H\x1b[35msaved\x1b7\x1b[0m\x1b[1;1Hz".into());
    add(
        "charset",
        "\x1b(0lqqk\x1b(B text \x1b)0\x0eqqq\x0f ascii\x1b)0\x0e".into(),
    );
    add("link", "\x1b]8;id=a;https://x.y\x1b\\link\x1b]8;;\x1b\\ \x1b]8;;https://z\x1b\\anon\x1b]8;;\x1b\\ open \x1b]8;;https://open\x1b\\".into());
    add("palette", "\x1b]4;1;rgb:12/34/56\x1b\\\x1b]11;rgb:00/00/20\x1b\\\x1b]2;one\x1b\\\x1b[22t\x1b]2;two\x1b\\\x1b[31mx".into());
    add(
        "wrap",
        format!("{}\x1b[2;1H{}", "x".repeat(100), "y".repeat(250)),
    );
    add("modes", "\x1b[5 q\x1b[4h\x1b[20h\x1b=\x1b[?1h\x1b[?7l\x1b[?1004h\x1b[?2031h\x1b[?1016h\x1b[>4;2m\x1b]22;pointer\x1b\\abc\x1b[1;1Hins".into());
    add(
        "sync",
        "before\x1b[?2026h\x1b[2J\x1b[Hframe one\x1b[3;3Hmore\x1b[?2026lafter\x1b[?2026hsecond"
            .into(),
    );
    // Emoji written with mode 2027 on, off, and on again, wrapping at odd columns.
    let emoji =
        "ab⚠\u{fe0f}👍🏽 👨\u{200d}👩\u{200d}👧漢🏳\u{fe0f}\u{200d}🌈1\u{fe0f}\u{20e3}x".repeat(9);
    add(
        "clusters",
        format!("{emoji}\x1b[?2027h{emoji}\r\n{emoji}\x1b[?2027l\r\n{emoji}\x1b[?2027h{emoji}"),
    );
    add(
        "kittyalt",
        "\x1b[?1049h\x1b[>3u\x1b[?1049lprimary\x1b[>1u".into(),
    );
    v
}

/// The synthetic streams, plus the pty recordings in `$SNAP_CORPUS` when
/// set (they hold a home path and an account, so they are never committed).
fn corpus() -> Vec<(String, Vec<u8>)> {
    let mut v = synthetic();
    if let Ok(dir) = std::env::var("SNAP_CORPUS") {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            v.push((name, std::fs::read(e.path()).unwrap()));
        }
    }
    v
}

/// The first line where `a` and `b` differ.
pub(super) fn diff(a: &str, b: &str) -> Option<String> {
    let (al, bl): (Vec<_>, Vec<_>) = (a.lines().collect(), b.lines().collect());
    for i in 0..al.len().max(bl.len()) {
        let (x, y) = (al.get(i).unwrap_or(&""), bl.get(i).unwrap_or(&""));
        if x != y {
            return Some(format!("- {x}\n+ {y}"));
        }
    }
    None
}

/// What a pane fed `head` holds unfinished.
fn pending_tail(head: &[u8]) -> Vec<u8> {
    let mut t = Tail::default();
    t.feed(head);
    t.bytes().to_vec()
}

/// One cut: `None` when every stage matches, else the stage and the diff.
fn check(stream: &[u8], cut: usize) -> Option<String> {
    let (head, tail) = stream.split_at(cut);
    let mut a = HeadlessTerm::new(SIZE);
    a.feed(head);
    let _ = a.take_replies();
    let snap = a.snapshot(usize::MAX, &pending_tail(head));
    assert_eq!(snap.trimmed, 0, "an unbounded snapshot trims nothing");
    let mut b = HeadlessTerm::new(SIZE);
    b.feed(&snap.bytes);
    if let Some(r) = b.take_replies() {
        return Some(format!("snapshot provoked replies {r:?}"));
    }
    if pending_tail(head).is_empty() {
        if let Some(d) = diff(&a.snap_state(), &b.snap_state()) {
            return Some(format!("snapshot\n{d}"));
        }
    }
    for (stage, bytes) in [("tail", tail), ("probe", PROBE)] {
        a.feed(bytes);
        b.feed(bytes);
        if let Some(d) = diff(&a.snap_state(), &b.snap_state()) {
            return Some(format!("{stage}\n{d}"));
        }
    }
    for size in [GridSize { cols: 93, rows: 25 }, SIZE] {
        a.resize(size);
        b.resize(size);
        if let Some(d) = diff(&a.snap_state(), &b.snap_state()) {
            return Some(format!("resize {size:?}\n{d}"));
        }
    }
    None
}

/// `n` evenly spaced cuts, the end, and `n / 4` cuts sampled from inside
/// escapes and UTF-8 characters (one and three bytes past their first byte),
/// so a thin debug run still cuts mid-sequence.
fn cuts(s: &[u8], n: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (0..=s.len()).step_by((s.len() / n).max(1)).collect();
    let starts: Vec<usize> = (0..s.len())
        .filter(|&i| s[i] == 0x1b || s[i] >= 0xc0)
        .collect();
    let every = (starts.len() / (n / 4).max(1)).max(1);
    for &i in starts.iter().step_by(every) {
        v.extend([i + 1, i + 3].into_iter().filter(|&c| c <= s.len()));
    }
    v.push(s.len());
    v
}

/// The count of bad cuts across `streams`, `n` even cuts each.
pub(super) fn round_trip(streams: Vec<(String, Vec<u8>)>, n: usize) -> usize {
    let mut bad = 0;
    for (name, s) in streams {
        let (mut k, mut mid, mut first) = (0, 0, None);
        for cut in cuts(&s, n) {
            mid += usize::from(!pending_tail(&s[..cut]).is_empty());
            if let Some(why) = check(&s, cut) {
                k += 1;
                first.get_or_insert((cut, why));
            }
        }
        assert!(
            mid > 0 || s.is_ascii(),
            "{name}: no cut landed mid-sequence"
        );
        if let Some((cut, why)) = first {
            let why: String = why.chars().take(600).collect();
            println!("{name}: {k} bad cuts; first at {cut}: {why}");
        }
        bad += k;
    }
    bad
}

/// Every synthetic stream, cut at many places, mid-sequence cuts and held
/// synchronized updates included: zero differences anywhere. (The spike ran
/// 400 cuts a stream in release; a debug gate takes 40 plus
/// the sampled mid-sequence cuts: about 30 s, not 160.)
#[test]
fn snapshot_round_trips_every_synthetic_stream() {
    assert_eq!(round_trip(synthetic(), CUTS), 0);
}

const CUTS: usize = if cfg!(debug_assertions) { 40 } else { 400 };

/// The recordings too. Run as: SNAP_CORPUS=dir cargo test --release -p
/// crew-term snapshot_round_trips_the_corpus -- --ignored --nocapture
#[test]
#[ignore]
fn snapshot_round_trips_the_corpus() {
    assert_eq!(round_trip(corpus(), CUTS), 0);
}
