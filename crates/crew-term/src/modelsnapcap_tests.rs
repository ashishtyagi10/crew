//! The cap: a snapshot over budget leaves out the OLDEST scrollback, whole
//! logical lines at a time, and nothing else.
use super::tests::SIZE;
use crate::{HeadlessTerm, TermModel, SNAPSHOT_CAP};

/// `n` lines with a colour change on every cell: the costliest bytes per row.
pub(super) fn worst(n: usize) -> String {
    let mut s = String::new();
    for i in 0..n {
        for j in 0..100 {
            let (f, b) = ((i + j) % 256, (i * 7 + j) % 256);
            s.push_str(&format!(
                "\x1b[38;5;{f};48;5;{b}m{}",
                (b'a' + (j % 26) as u8) as char
            ));
        }
        s.push_str("\x1b[0m\r\n");
    }
    s
}

fn fed(bytes: &[u8]) -> HeadlessTerm {
    let mut t = HeadlessTerm::new(SIZE);
    t.set_scrollback(100_000);
    t.feed(bytes);
    t
}

/// The dump's cell lines on rows at or below `top` (a negative row is
/// scrollback), every other line, and the primary cursor (from the history
/// header, whose row count differs by design).
fn view(t: &HeadlessTerm, top: i32) -> Vec<String> {
    let row = |l: &str| -> Option<i32> {
        let (_, rest) = l.split_once(' ')?;
        rest.split_once(',')?.0.parse().ok()
    };
    let dump = t.snap_state();
    let keep = |l: &&str| match row(l) {
        Some(r) => r >= top,
        None => !l.starts_with("primary: history"),
    };
    let mut v: Vec<String> = dump.lines().filter(keep).map(str::to_owned).collect();
    // The header carries the live cursor; keep it, minus the row count.
    let head = dump
        .lines()
        .find(|l| l.starts_with("primary: history "))
        .unwrap();
    v.push(head.split_once(" cursor ").unwrap().1.to_owned());
    v
}

/// The primary grid's scrollback rows, even while the alt screen is up
/// (`history_lines` counts the active grid's, and the alt one has none).
fn history(t: &HeadlessTerm) -> usize {
    let dump = t.snap_state();
    let line = dump
        .lines()
        .find(|l| l.starts_with("primary: history "))
        .unwrap();
    line["primary: history ".len()..]
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

/// Feed `stream`, snapshot it under `cap`, rebuild; check the count adds up
/// and every kept row and all other state match. The trimmed count.
fn capped(stream: &[u8], cap: usize) -> usize {
    let mut a = fed(stream);
    let snap = a.snapshot(cap, &[]);
    // The smallest snapshot there is: what always goes, past any cap.
    let floor = a.snapshot(0, &[]).bytes.len();
    assert!(
        snap.bytes.len() <= cap.max(floor),
        "{} bytes > cap {cap}",
        snap.bytes.len()
    );
    let b = fed(&snap.bytes);
    assert_eq!(
        history(&b) + snap.trimmed,
        history(&a),
        "trimmed + kept = all"
    );
    let kept = -(history(&b) as i32);
    assert_eq!(
        view(&a, kept),
        view(&b, kept),
        "kept rows are the newest, cell for cell"
    );
    snap.trimmed
}

#[test]
fn an_over_budget_snapshot_keeps_exactly_the_newest_rows() {
    let s = worst(300);
    let full = fed(s.as_bytes()).snapshot(usize::MAX, &[]).bytes.len();
    let cap = full / 3;
    let mut a = fed(s.as_bytes());
    let snap = a.snapshot(cap, &[]);
    assert!(snap.bytes.len() <= cap, "{} > {cap}", snap.bytes.len());
    assert!(
        snap.bytes.len() > cap * 9 / 10,
        "a row's worth from the cap, not far under"
    );
    let trimmed = capped(s.as_bytes(), cap);
    assert!(
        trimmed > 0 && trimmed < a.history_lines(),
        "trimmed {trimmed}"
    );
}

#[test]
fn a_soft_wrapped_line_is_kept_or_dropped_whole() {
    // 250 columns on a 100-column screen: every logical line is 3 rows.
    let line = |i: usize| format!("\x1b[3{}m{}\x1b[0m\r\n", i % 8, "w".repeat(250));
    let s: String = (0..200).map(line).collect();
    let full = fed(s.as_bytes()).snapshot(usize::MAX, &[]).bytes.len();
    // Caps a few bytes apart across more than a line's worth (~300 bytes),
    // so a row-at-a-time cut would land inside a line for most of them; and
    // a cap below the screens, where the line that wraps onto the screen's
    // top row (601 rows put one there) still goes whole.
    for cap in [10].into_iter().chain((0..24).map(|i| full / 2 + i * 29)) {
        let trimmed = capped(s.as_bytes(), cap);
        // Nothing scrolled off the 100k scrollback, so the history's top
        // row is the first line's start, and a cut at a line start drops 3k.
        assert!(trimmed > 0, "the cap bit");
        assert_eq!(
            trimmed % 3,
            0,
            "cap {cap}: trimmed {trimmed} rows cuts a line"
        );
    }
}

#[test]
fn with_the_alt_screen_up_only_the_primary_history_is_trimmed() {
    let mut s = worst(200);
    s.push_str(
        "\x1b[?1049h\x1b[2J\x1b[H\x1b[1;32m┌──┐ alt\x1b[0m\x1b[10;20Hmid\x1b[?1002h\x1b[>1u",
    );
    let full = fed(s.as_bytes()).snapshot(usize::MAX, &[]).bytes.len();
    // `capped` compares every row at or below the kept top, so the alt
    // screen, its cursor and the modes are checked whole there.
    assert!(
        capped(s.as_bytes(), full / 2) > 0,
        "the primary history was trimmed"
    );
    let a = fed(s.as_bytes());
    assert!(
        a.snap_state().lines().any(|l| l.starts_with("alt ")),
        "fixture: alt is up"
    );
}

#[test]
fn a_budget_below_the_screens_drops_all_history_and_keeps_the_screen() {
    let s = worst(120);
    let mut a = fed(s.as_bytes());
    let snap = a.snapshot(10, &[]);
    assert_eq!(
        snap.trimmed,
        a.history_lines(),
        "every history row left out"
    );
    let b = fed(&snap.bytes);
    assert_eq!(b.history_lines(), 0);
    assert_eq!(view(&a, 0), view(&b, 0), "the screen and the modes whole");
}

/// Just past the real cap: the snapshot stays inside it.
#[test]
fn the_worst_stream_past_the_cap_stays_inside_it() {
    let s = worst(2_500);
    assert!(
        s.len() > SNAPSHOT_CAP,
        "fixture is past the cap: {}",
        s.len()
    );
    let mut a = fed(s.as_bytes());
    let snap = a.snapshot(SNAPSHOT_CAP, &[]);
    assert!(snap.bytes.len() <= SNAPSHOT_CAP && snap.trimmed > 0);
}
