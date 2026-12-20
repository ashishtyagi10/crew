//! What the pane server leans on, measured: the attach time the cap buys,
//! and that two cores fed one stream answer each query once.
use super::cap_tests::worst;
use super::tests::SIZE;
use crate::{HeadlessTerm, TermModel, SNAPSHOT_CAP};

/// The figure behind `SNAPSHOT_CAP`: 50k worst-case lines (101 MB of
/// output), capped, then fed to a fresh core. A timing, so release only and
/// ignored (a CI runner's clock would flake the gate): run as `cargo test
/// --release -p crew-term snapshot_cap_feed_time -- --ignored --nocapture`.
#[test]
#[ignore]
fn snapshot_cap_feed_time() {
    use std::time::Instant;
    let s = worst(50_000);
    let mut a = HeadlessTerm::new(SIZE);
    a.set_scrollback(50_000);
    a.feed(s.as_bytes());
    let t0 = Instant::now();
    let snap = a.snapshot(SNAPSHOT_CAP, &[]);
    let write = t0.elapsed();
    let mut b = HeadlessTerm::new(SIZE);
    b.set_scrollback(50_000);
    let t1 = Instant::now();
    b.feed(&snap.bytes);
    let feed = t1.elapsed();
    println!(
        "worst: output {:.1} MB, snapshot {:.2} MB, kept {} trimmed {} rows, write {write:?}, feed {feed:?}",
        s.len() as f64 / 1e6,
        snap.bytes.len() as f64 / 1e6,
        b.history_lines(),
        snap.trimmed
    );
    assert!(feed.as_millis() <= 150, "attach over budget: {feed:?}");
}

/// (d) Two cores on one stream. Every query the parser or crew's sniffers
/// answer goes through one queue (`take_replies`), so the server's core
/// answers exactly what one core answers today, the GUI's core would
/// answer each query a second time unless its queue is a sink, and a GUI
/// core fed a snapshot owes nothing. OSC 11 answers whichever theme was set
/// last in the process: the server sets the one a GUI last pushed.
#[test]
fn two_cores_answer_once_and_a_snapshot_owes_nothing() {
    let _theme = crate::testtheme::lock();
    use crew_theme::{set_theme, ThemeId};
    const Q: &[u8] =
        b"\x1b[6n\x1b[c\x1b]11;?\x1b\\\x1bP$qm\x1b\\\x1b[?2031$p\x1b[?1016$p\x1b[?u\x1b[16t";
    let replies = |t: &mut HeadlessTerm, b: &[u8]| {
        t.feed(b);
        t.take_replies().unwrap_or_default()
    };
    set_theme(ThemeId::PaperDark);
    let one = replies(&mut HeadlessTerm::new(SIZE), Q);
    let (mut server, mut gui) = (HeadlessTerm::new(SIZE), HeadlessTerm::new(SIZE));
    let from_server = replies(&mut server, Q);
    let from_gui = replies(&mut gui, Q);
    assert_eq!(from_server, one, "the server answers as one core does");
    assert_eq!(from_gui, one, "so an unsunk GUI core would answer twice");
    let mut late = HeadlessTerm::new(SIZE);
    assert_eq!(
        replies(&mut late, &server.snapshot(usize::MAX, &[]).bytes),
        "",
        "a snapshot provokes nothing"
    );
    let dark = replies(&mut server, b"\x1b]11;?\x1b\\");
    set_theme(ThemeId::PaperLight);
    let light = replies(&mut server, b"\x1b]11;?\x1b\\");
    assert_ne!(dark, light, "the last theme set answers");
    set_theme(ThemeId::PaperDark);
}
