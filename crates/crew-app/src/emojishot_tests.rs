//! Off-screen render of emoji made of several characters, in a terminal.
//!
//! `#[ignore]`d (needs a GPU adapter, writes PNGs):
//! `CREW_SHOT_DIR=<dir> cargo test -p crew-app --bin crew emoji_shot -- --ignored`
use super::*;

/// Emoji of several characters, each before a bar a program put where it
/// counts the emoji to end: with mode 2027 the bars line up, and without it
/// each character still has its own cells.
#[test]
#[ignore = "needs a GPU adapter; writes PNGs"]
fn emoji_shot_term() {
    let rows = [
        "⚠\u{fe0f}",
        "1\u{fe0f}\u{20e3}",
        "▶\u{fe0f}",
        "👍🏽",
        "👨\u{200d}👩\u{200d}👧\u{200d}👦",
        "🏳\u{fe0f}\u{200d}🌈",
        "🤷🏽\u{200d}♀\u{fe0f}",
        "🇮🇳",
        "👍",
        "漢",
    ];
    each_theme(|theme| {
        let name = format!("emoji-{theme}");
        shot_at(&name, 700, 560, 13.0, "zsh", |cols, height, _| {
            let mut t = HeadlessTerm::new(GridSize { cols, rows: height });
            for on in ["\x1b[?2027h", "\x1b[?2027l"] {
                t.feed(on.as_bytes());
                for e in rows {
                    t.feed(
                        format!("│{e}│ \x1b[44m{e}\x1b[0m, \x1b[4m{e}\x1b[0m {e} {e}{e} end\r\n")
                            .as_bytes(),
                    );
                }
            }
            (to_cellviews(&t.cells(true)), Vec::new())
        })
    });
}
